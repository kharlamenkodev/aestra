// This fixture is included whole by several test binaries, each using a
// different subset of its collaborators; no single binary reads them all.
#![allow(dead_code)]
#[path = "../support/session.rs"]
mod session;
use serde_json::{Value, json};
use session::HttpSession;
use sls_server::{
    EvaluationFailure, EvaluationOutcome, EvaluationProgress, Exchange, Failure, HttpClient,
    HttpService, JobEvaluation, NumericalEvaluation, Service, ServiceRecord,
};
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

/// The number of initial tick boundaries every controlled evaluation pauses
/// at, real or synthetic. The catalog scenarios carry 20 000 and 30 000
/// frames; a handshake for every frame would turn a queue-ordering check
/// into a long numerical test.
const GATED_TICK_BOUNDARIES: u64 = 2;

/// Generous budget for one bounded wait across a gated scenario: a measured
/// full 20 000-tick real trajectory takes ~40 s in an unoptimized test
/// build, so a wait between the last gated boundary and the commit gate
/// must tolerate one complete run.
const BOUNDARY_BUDGET: Duration = Duration::from_secs(180);

pub enum Decision {
    Continue,
    Fail,
    Panic,
    Runtime,
    Unsupported,
}
struct Visit {
    job: String,
    completed: u64,
    phase: &'static str,
    permit: mpsc::Sender<Decision>,
}
impl Visit {
    fn new(
        job: String,
        completed: u64,
        phase: &'static str,
        permit: mpsc::Sender<Decision>,
    ) -> Self {
        Self {
            job,
            completed,
            phase,
            permit,
        }
    }
    fn release(&self, decision: Decision) -> Result<(), Failure> {
        self.permit.send(decision)?;
        Ok(())
    }
}
impl Drop for Visit {
    fn drop(&mut self) {
        let _ = self.permit.send(Decision::Continue);
    }
}
#[derive(Clone, Debug)]
struct BoundaryEvent {
    job: String,
    completed: u64,
    phase: &'static str,
}
impl BoundaryEvent {
    fn new(job: String, completed: u64, phase: &'static str) -> Self {
        Self {
            job,
            completed,
            phase,
        }
    }
}
impl Visit {
    fn event(&self) -> BoundaryEvent {
        BoundaryEvent::new(self.job.clone(), self.completed, self.phase)
    }
}
struct ObservedGate {
    gate: Visit,
    events: Vec<BoundaryEvent>,
}
impl ObservedGate {
    fn new(gate: Visit, events: Vec<BoundaryEvent>) -> Self {
        Self { gate, events }
    }
    fn release(&self, decision: Decision) -> Result<(), Failure> {
        self.gate.release(decision)
    }
}
/// One discarded budget observation: the report port is only a vehicle for
/// obtaining a genuinely core-generated scientific failure.
struct DiscardReport;
impl sls_core::BudgetReport for DiscardReport {
    type Observation = ();
    #[allow(clippy::unused_unit)]
    fn observation(
        &self,
        _endpoint_gains: [[f64; 3]; 2],
        _propagation: ([f64; 4], sls_core::LosBranch),
        _powers: [[f64; 2]; 2],
        _snr_db: f64,
    ) -> Self::Observation {
    }
}

/// A real core-generated link failure with typed scenario context: an actual
/// `LinkBudget` evaluation of a UE 5 m from the gNB, wrapped at tick 37.
struct CoreScenarioFailure<'a> {
    job: &'a Value,
}
impl CoreScenarioFailure<'_> {
    /// Bind the admitted job record whose scenario identity names the failure.
    fn new(job: &Value) -> CoreScenarioFailure<'_> {
        CoreScenarioFailure { job }
    }
    /// The evaluation failure of the bound job's scenario identity.
    fn failure(&self) -> EvaluationFailure {
        use sls_core::{
            Antenna, ArrayLink, BudgetEvaluation, BudgetRadio, LinkBudget, Orientation, Panel,
            Parameters, PositionedArray, Steering,
        };
        let parameters = Parameters::new(65.0, 65.0, 8.0, 30.0, 30.0);
        let antenna = |orientation: Orientation| Antenna::new(orientation, parameters.clone());
        let panel = Panel::new(4, 4, 0.5, 0.5);
        let link = ArrayLink::new(
            3.5e9,
            PositionedArray::new(
                [0.0, 0.0, 25.0],
                antenna(Orientation::new(0.0, 0.0, 0.0)),
                panel.clone(),
                Steering::Geometric,
            ),
            PositionedArray::new(
                [5.0, 0.0, 1.5],
                antenna(Orientation::new(0.0, 0.0, 0.0)),
                panel,
                Steering::LocalBoresight,
            ),
        );
        let cause = LinkBudget::new(link, BudgetRadio::new(46.0, 20e6, 30e3, 290.0, 7.0))
            .budget(&DiscardReport)
            .expect_err("a 5 m horizontal distance is outside the supported envelope");
        EvaluationFailure::Scenario(sls_server::ScenarioEvaluationError::link(
            self.job["scenario_id"]
                .as_str()
                .unwrap_or("controlled-scenario"),
            37,
            0.0185,
            "ue_1",
            sls_server::ScenarioCause::Budget(cause),
        ))
    }
}

/// The evaluator behind the controlled gates. Without a numerical delegate
/// it is a bounded, event-synchronized stand-in for the worker: it walks
/// only the progress checkpoints that observe a gated boundary, a
/// cancellation, or the admitted total, so queue-ordering and cancellation
/// races stay fast and deterministic. With the real numerical delegate it
/// forwards the scenario's frames to the real evaluator, pausing only at
/// the same gated boundaries, for contracts that commit a genuine result.
struct ControlledEvaluation {
    visits: mpsc::Sender<Visit>,
    numerical: Option<NumericalEvaluation<'static>>,
    final_gate: bool,
}
impl ControlledEvaluation {
    fn new(visits: mpsc::Sender<Visit>) -> Self {
        Self {
            visits,
            numerical: None,
            final_gate: false,
        }
    }
    fn with_numerical(
        visits: mpsc::Sender<Visit>,
        numerical: NumericalEvaluation<'static>,
    ) -> Self {
        Self {
            visits,
            numerical: Some(numerical),
            final_gate: false,
        }
    }
    /// Bind the real numerical delegate behind the same gates, additionally
    /// pausing at the final progress checkpoint (completed equals the admitted
    /// total) for final-checkpoint cancellation races.
    fn with_numerical_and_final_gate(
        visits: mpsc::Sender<Visit>,
        numerical: NumericalEvaluation<'static>,
    ) -> Self {
        Self {
            visits,
            numerical: Some(numerical),
            final_gate: true,
        }
    }
    fn decision(
        &self,
        job: &Value,
        completed: u64,
        phase: &'static str,
    ) -> Result<Decision, Failure> {
        let (permit, receiver) = mpsc::channel();
        self.visits.send(Visit::new(
            job["id"].as_str().ok_or("job ID missing")?.to_owned(),
            completed,
            phase,
            permit,
        ))?;
        Ok(receiver.recv_timeout(BOUNDARY_BUDGET)?)
    }
    fn total(&self, job: &Value) -> Result<u64, EvaluationFailure> {
        job["progress"]["total_points"]
            .as_u64()
            .ok_or_else(|| EvaluationFailure::Runtime("total missing".into()))
    }
    /// Walk the admitted scenario's progress without evaluating physics:
    /// checkpoint the gated prefix, one boundary observing a cancellation
    /// requested after the last gate, and the admitted total.
    fn synthetic(
        &self,
        job: &Value,
        progress: &dyn EvaluationProgress,
    ) -> Result<EvaluationOutcome, EvaluationFailure> {
        let total = self.total(job)?;
        let mut interrupted = false;
        for completed in 0..=GATED_TICK_BOUNDARIES {
            if !progress
                .checkpoint(completed)
                .map_err(EvaluationFailure::Runtime)?
            {
                interrupted = true;
                break;
            }
            if completed < GATED_TICK_BOUNDARIES {
                self.decision(job, completed, "point")
                    .map_err(EvaluationFailure::Runtime)?;
            }
        }
        if !interrupted
            && !progress
                .checkpoint(total)
                .map_err(EvaluationFailure::Runtime)?
        {
            interrupted = true;
        }
        self.decision(job, total, "commit")
            .map_err(EvaluationFailure::Runtime)?;
        if interrupted {
            return Ok(EvaluationOutcome::Cancelled);
        }
        Ok(EvaluationOutcome::Complete(json!({"rows": total})))
    }
}
impl JobEvaluation for ControlledEvaluation {
    fn evaluate(
        &self,
        job: &Value,
        directory: &std::path::Path,
        progress: &dyn EvaluationProgress,
    ) -> Result<EvaluationOutcome, EvaluationFailure> {
        match self
            .decision(job, 0, "start")
            .map_err(EvaluationFailure::Runtime)?
        {
            Decision::Fail => {
                return Err(EvaluationFailure::Existing(
                    "controlled evaluator rejection".into(),
                ));
            }
            Decision::Panic => panic!("controlled evaluator panic"),
            Decision::Runtime => {
                return Err(EvaluationFailure::Runtime(
                    "controlled runtime fault".into(),
                ));
            }
            Decision::Unsupported => {
                return Err(CoreScenarioFailure::new(job).failure());
            }
            Decision::Continue => {}
        }
        if let Some(numerical) = &self.numerical {
            let total = self.total(job)?;
            let outcome = numerical.evaluate(
                job,
                directory,
                &ControlledBoundary::new(self, job, progress),
            );
            self.decision(job, total, "commit")
                .map_err(EvaluationFailure::Runtime)?;
            return outcome;
        }
        self.synthetic(job, progress)
    }
}
/// Progress boundary that pauses the real numerical evaluation at the gated
/// tick boundaries and forwards every remaining frame to the worker. The gate
/// precedes the permission read: cancellation recorded while the evaluation
/// waits at the gate is observed by the delegate call below, never by a stale
/// permission fetched before the wait.
struct ControlledBoundary<'a> {
    evaluation: &'a ControlledEvaluation,
    job: &'a Value,
    progress: &'a dyn EvaluationProgress,
}
impl<'a> ControlledBoundary<'a> {
    fn new(
        evaluation: &'a ControlledEvaluation,
        job: &'a Value,
        progress: &'a dyn EvaluationProgress,
    ) -> Self {
        Self {
            evaluation,
            job,
            progress,
        }
    }
}
impl EvaluationProgress for ControlledBoundary<'_> {
    fn checkpoint(&self, completed: u64) -> Result<bool, Failure> {
        let total = self
            .evaluation
            .total(self.job)
            .map_err(|cause| cause.to_string())?;
        if completed < GATED_TICK_BOUNDARIES {
            self.evaluation.decision(self.job, completed, "point")?;
        } else if self.evaluation.final_gate && completed == total {
            self.evaluation.decision(self.job, completed, "final")?;
        }
        self.progress.checkpoint(completed)
    }
}
struct Readiness {
    sender: mpsc::Sender<Vec<u8>>,
}
impl Readiness {
    fn new(sender: mpsc::Sender<Vec<u8>>) -> Self {
        Self { sender }
    }
}
impl Write for Readiness {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.sender
            .send(bytes.to_vec())
            .map_err(std::io::Error::other)?;
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

struct ControlledBoot {
    scenario: &'static str,
    trajectory: bool,
    final_gate: bool,
}
impl ControlledBoot {
    pub fn new(scenario: &'static str) -> Self {
        Self {
            scenario,
            trajectory: false,
            final_gate: false,
        }
    }
    /// Bind the real numerical evaluator behind the same gates, for
    /// contracts that commit a genuine trajectory result.
    fn with_trajectory(scenario: &'static str) -> Self {
        Self {
            scenario,
            trajectory: true,
            final_gate: false,
        }
    }
    /// Bind the real numerical evaluator behind the same gates plus the final
    /// progress checkpoint, for final-checkpoint cancellation races.
    fn with_trajectory_and_final_gate(scenario: &'static str) -> Self {
        Self {
            scenario,
            trajectory: true,
            final_gate: true,
        }
    }
    fn launch(&self) -> Result<ControlledServer, Failure> {
        let runtime = if let Some(root) = std::env::var_os("SLS_TEST_RUNTIME_ROOT") {
            tempfile::tempdir_in(root)?
        } else {
            tempfile::tempdir()?
        };
        // The runtime directory must be private (0700); the default tempdir
        // permissions inherit the umask, which on some hosts leaves
        // group/other bits set and is rejected by RuntimeDirectory::prepare.
        std::fs::set_permissions(runtime.path(), std::fs::Permissions::from_mode(0o700))?;
        let first = tempfile::tempdir_in(runtime.path())?;
        let second = tempfile::tempdir_in(runtime.path())?;
        let path = runtime.path().to_owned();
        std::fs::write(runtime.path().join("server.toml"), "port = 0\n")?;
        let (ready, readiness) = mpsc::channel();
        let (sender, visits) = mpsc::channel();
        let evaluator = Arc::new(if self.final_gate {
            ControlledEvaluation::with_numerical_and_final_gate(
                sender,
                NumericalEvaluation::bundled(env!("CARGO_PKG_VERSION"))
                    .expect("parse the bundled scenarios"),
            )
        } else if self.trajectory {
            ControlledEvaluation::with_numerical(
                sender,
                NumericalEvaluation::bundled(env!("CARGO_PKG_VERSION"))
                    .expect("parse the bundled scenarios"),
            )
        } else {
            ControlledEvaluation::new(sender)
        });
        let thread = std::thread::spawn(move || {
            let home = tempfile::tempdir()?;
            let served =
                HttpService::with_evaluation(&path, evaluator, &sls_ui::StaticAssets, home.path())
                    .serve(&mut Readiness::new(ready));
            if let Err(cause) = &served {
                eprintln!("controlled boot serve failed before readiness: {cause}");
            }
            served
        });
        let lease = ServiceLease::new(runtime, thread, visits);
        let record: ServiceRecord =
            serde_json::from_slice(&readiness.recv_timeout(Duration::from_secs(30))?)?;
        let client = HttpSession::new(
            record.port,
            ureq::Agent::config_builder()
                .proxy(None)
                .max_redirects(0)
                .timeout_global(Some(Duration::from_secs(30)))
                .http_status_as_error(false)
                .build()
                .new_agent(),
        );
        let mut projects = Vec::new();
        for root in [&first, &second] {
            let (status, project) =
                client.exchange("POST", "/v1/projects", Some(&json!({"root":root.path()})))?;
            if status != 201 {
                return Err(format!("project registration {status}: {project}").into());
            }
            projects.push(format!(
                "/v1/projects/{}",
                project["id"].as_str().ok_or("project ID missing")?
            ));
        }
        let server = ControlledServer::new(client, lease, [first, second], projects, self.scenario);
        Ok(server)
    }
}
struct ServiceLease {
    visits: Option<mpsc::Receiver<Visit>>,
    thread: Option<std::thread::JoinHandle<Result<(), Failure>>>,
    runtime: tempfile::TempDir,
}
impl ServiceLease {
    fn new(
        runtime: tempfile::TempDir,
        thread: std::thread::JoinHandle<Result<(), Failure>>,
        visits: mpsc::Receiver<Visit>,
    ) -> Self {
        Self {
            visits: Some(visits),
            thread: Some(thread),
            runtime,
        }
    }
}
impl Drop for ServiceLease {
    fn drop(&mut self) {
        if let Ok(bytes) = std::fs::read(self.runtime.path().join("server.json"))
            && let Ok(record) = serde_json::from_slice::<ServiceRecord>(&bytes)
        {
            let client = HttpClient::new(record.port);
            let registrations = self
                .runtime
                .path()
                .join(format!("projects-{}", record.server_id));
            if let Ok(projects) = std::fs::read_dir(registrations) {
                for project in projects.flatten() {
                    if project.path().extension().is_some() {
                        continue;
                    }
                    if let Ok(bytes) = std::fs::read(project.path())
                        && let Ok(metadata) = serde_json::from_slice::<Value>(&bytes)
                        && let Some(root) = metadata["root"].as_str()
                        && let Ok(entries) =
                            std::fs::read_dir(std::path::Path::new(root).join(".sls/jobs"))
                    {
                        for entry in entries.flatten() {
                            if entry.path().extension().is_some() {
                                continue;
                            }
                            if let Ok(bytes) = std::fs::read(entry.path())
                                && let Ok(job) = serde_json::from_slice::<Value>(&bytes)
                                && let (Some(project), Some(id)) =
                                    (job["project_id"].as_str(), job["id"].as_str())
                            {
                                let _ = client.exchange(
                                    "POST",
                                    &format!("/v1/projects/{project}/jobs/{id}/cancel"),
                                    Some(&json!({})),
                                );
                            }
                        }
                    }
                }
            }
            let deadline = Instant::now() + Duration::from_secs(30);
            loop {
                if let Some(visits) = &self.visits {
                    for visit in visits.try_iter() {
                        let _ = visit.release(Decision::Continue);
                    }
                }
                match client.exchange("POST", "/v1/server/shutdown", Some(&json!({}))) {
                    Ok((409, _)) if Instant::now() < deadline => {}
                    _ => break,
                }
            }
        }
        self.visits.take();
        if let Some(thread) = self.thread.take() {
            match thread.join() {
                Ok(Ok(())) => {}
                Ok(Err(cause)) => eprintln!("controlled service teardown: {cause}"),
                Err(_) => eprintln!("controlled service teardown: thread panicked"),
            }
        }
    }
}

struct ControlledServer {
    client: HttpSession,
    lease: ServiceLease,
    _projects: [tempfile::TempDir; 2],
    projects: Vec<String>,
    scenario: &'static str,
}
impl ControlledServer {
    fn new(
        client: HttpSession,
        lease: ServiceLease,
        projects: [tempfile::TempDir; 2],
        project_paths: Vec<String>,
        scenario: &'static str,
    ) -> Self {
        Self {
            client,
            lease,
            _projects: projects,
            projects: project_paths,
            scenario,
        }
    }
    fn submit(&self, project: usize) -> Result<Value, Failure> {
        let (status, job) = self.client.exchange(
            "POST",
            &format!(
                "{}/scenarios/{}/jobs",
                self.projects[project], self.scenario
            ),
            Some(&json!({})),
        )?;
        if status != 202 {
            return Err(format!("admission {status}: {job}").into());
        }
        Ok(job)
    }
    fn visit(&self) -> Result<Visit, Failure> {
        Ok(self
            .lease
            .visits
            .as_ref()
            .ok_or("visit receiver closed")?
            .recv_timeout(BOUNDARY_BUDGET)?)
    }
    fn terminal(&self, project: usize, job: &Value) -> Result<Value, Failure> {
        let deadline = Instant::now() + BOUNDARY_BUDGET;
        loop {
            let (status, current) = self.exchange(project, job, "GET", "")?;
            if status != 200 {
                return Err(format!("inspection {status}: {current}").into());
            }
            if current["state"] != "queued" && current["state"] != "running" {
                return Ok(current);
            }
            if Instant::now() >= deadline {
                return Err(format!("terminal deadline: {current}").into());
            }
        }
    }
    fn exchange(
        &self,
        project: usize,
        job: &Value,
        method: &str,
        suffix: &str,
    ) -> Result<(u16, Value), Failure> {
        Ok(self.client.exchange(
            method,
            &format!(
                "{}/jobs/{}{}",
                self.projects[project],
                job["id"].as_str().ok_or("job ID missing")?,
                suffix
            ),
            (method == "POST").then_some(&json!({})),
        )?)
    }
    /// Whether the job-owned CSV artifact still exists in this project's job
    /// store: terminal handling discards partial output, so a cancelled job
    /// must leave no result file behind.
    fn artifact_exists(&self, project: usize, job: &Value) -> Result<bool, Failure> {
        Ok(self._projects[project]
            .path()
            .join(".sls/jobs")
            .join(format!(
                "{}.csv",
                job["id"].as_str().ok_or("job ID missing")?
            ))
            .exists())
    }
    fn finish(&self) -> Result<ObservedGate, Failure> {
        let mut events = Vec::new();
        loop {
            let visit = self.visit()?;
            events.push(visit.event());
            if visit.phase == "commit" {
                return Ok(ObservedGate::new(visit, events));
            }
            visit.release(Decision::Continue)?;
        }
    }
    fn exit(mut self) -> Result<String, Failure> {
        self.lease.visits.take();
        match self
            .lease
            .thread
            .take()
            .ok_or("worker handle missing")?
            .join()
        {
            Ok(Ok(())) => Ok("success".into()),
            Ok(Err(cause)) => Ok(cause.to_string()),
            Err(_) => Err("service panic".into()),
        }
    }
}

pub trait Observation {
    fn observation(&self) -> Result<Value, Failure>;
}
#[derive(Clone, Copy)]
pub enum CancelMoment {
    Queued,
    Running,
    Point,
    Completion,
    Succeeded,
    Failed,
}
pub struct Cancellation {
    scenario: &'static str,
    moment: CancelMoment,
    pointer: &'static str,
    repeated: bool,
}
impl Cancellation {
    pub fn new(
        scenario: &'static str,
        moment: CancelMoment,
        pointer: &'static str,
        repeated: bool,
    ) -> Self {
        Self {
            scenario,
            moment,
            pointer,
            repeated,
        }
    }
}
impl Cancellation {
    /// Late cancellation races arbitrate against a genuinely committed
    /// successful record, so the success moment runs the real trajectory.
    fn trajectory(&self) -> bool {
        matches!(self.moment, CancelMoment::Succeeded)
    }
    fn evidence(&self) -> Result<CancellationEvidence, Failure> {
        let server = if self.trajectory() {
            ControlledBoot::with_trajectory(self.scenario).launch()?
        } else {
            ControlledBoot::new(self.scenario).launch()?
        };
        let first = server.submit(0)?;
        let start = server.visit()?;
        let follower = if self.pointer == "continues_after_cancel" {
            Some(server.submit(1)?)
        } else {
            None
        };
        let job = if matches!(self.moment, CancelMoment::Queued) {
            server.submit(1)?
        } else {
            first.clone()
        };
        let project = usize::from(matches!(self.moment, CancelMoment::Queued));
        let final_gate = match self.moment {
            CancelMoment::Succeeded => {
                start.release(Decision::Continue)?;
                server.finish()?.release(Decision::Continue)?;
                server.terminal(0, &first)?;
                None
            }
            CancelMoment::Failed => {
                start.release(Decision::Fail)?;
                server.terminal(0, &first)?;
                None
            }
            CancelMoment::Point => {
                start.release(Decision::Continue)?;
                loop {
                    let visit = server.visit()?;
                    if visit.phase == "point" && visit.completed == 1 {
                        break Some(ObservedGate::new(visit, Vec::new()));
                    }
                    visit.release(Decision::Continue)?;
                }
            }
            CancelMoment::Completion => {
                start.release(Decision::Continue)?;
                Some(server.finish()?)
            }
            CancelMoment::Queued | CancelMoment::Running => None,
        };
        if self.pointer == "invalid_action" {
            return Ok(CancellationEvidence::Value(json!(
                server
                    .client
                    .exchange(
                        "POST",
                        &format!(
                            "{}/jobs/{}/cancel",
                            server.projects[project],
                            job["id"].as_str().ok_or("job ID missing")?
                        ),
                        Some(&json!({"force":true}))
                    )?
                    .0
            )));
        }
        if self.pointer == "foreign_cancel" {
            return Ok(CancellationEvidence::Value(json!(
                server.exchange(1 - project, &job, "POST", "/cancel")?.0
            )));
        }
        let before = if self.pointer == "terminal_response" || self.pointer == "terminal_record" {
            Some(server.exchange(project, &job, "GET", "")?.1)
        } else {
            None
        };
        let request = server.exchange(project, &job, "POST", "/cancel")?;
        let first_response = request.1.clone();
        let repeated = if self.repeated {
            server.exchange(project, &job, "POST", "/cancel")?
        } else {
            request
        };
        if matches!(self.moment, CancelMoment::Running | CancelMoment::Queued) {
            start.release(Decision::Continue)?;
            server.finish()?.release(Decision::Continue)?;
        }
        if let Some(gate) = final_gate {
            gate.release(Decision::Continue)?;
            if matches!(self.moment, CancelMoment::Point) {
                server.finish()?.release(Decision::Continue)?;
            }
        }
        let terminal = server.terminal(project, &job)?;
        if let Some(before) = before {
            let after = if self.pointer == "terminal_response" {
                repeated.1.clone()
            } else {
                terminal.clone()
            };
            return Ok(CancellationEvidence::Records { before, after });
        }
        if self.pointer == "repeat_response" {
            return Ok(CancellationEvidence::Records {
                before: first_response,
                after: repeated.1,
            });
        }
        if let Some(follower) = follower {
            let next = server.visit()?;
            let observed = [&first, &follower]
                .iter()
                .find(|job| job["id"] == next.job)
                .map(|job| job["admission_sequence"].clone())
                .unwrap_or_else(|| json!(next.job));
            return Ok(CancellationEvidence::Value(observed));
        }
        if self.pointer == "status" {
            return Ok(CancellationEvidence::Value(json!(repeated.0)));
        }
        if self.pointer == "response_state" {
            return Ok(CancellationEvidence::Value(repeated.1["state"].clone()));
        }
        if self.pointer == "requested" {
            return Ok(CancellationEvidence::Value(
                repeated.1["cancellation_requested"].clone(),
            ));
        }
        if self.pointer == "result_status" {
            return Ok(CancellationEvidence::Value(json!(
                server.exchange(project, &job, "GET", "/result")?.0
            )));
        }
        if self.pointer == "queued_execution" {
            let next = server.submit(1)?;
            let next_start = server.visit()?;
            let observed = [&first, &job, &next]
                .iter()
                .find(|job| job["id"] == next_start.job)
                .map(|job| job["admission_sequence"].clone())
                .unwrap_or_else(|| json!(next_start.job));
            return Ok(CancellationEvidence::Value(observed));
        }
        if self.pointer == "/progress/completed_points" {
            return Ok(CancellationEvidence::Value(json!({
                "completed": terminal["progress"]["completed_points"],
                "total": terminal["progress"]["total_points"]
            })));
        }
        Ok(CancellationEvidence::Value(
            terminal
                .pointer(self.pointer)
                .cloned()
                .unwrap_or(Value::Null),
        ))
    }
}
enum CancellationEvidence {
    Value(Value),
    Records { before: Value, after: Value },
}
pub trait RecordObservation {
    fn records<T>(&self, report: impl FnOnce(Value, Value) -> T) -> Result<T, Failure>;
}
impl Observation for Cancellation {
    fn observation(&self) -> Result<Value, Failure> {
        match self.evidence()? {
            CancellationEvidence::Value(value) => Ok(value),
            CancellationEvidence::Records { .. } => {
                Err("record evidence requires the record report port".into())
            }
        }
    }
}
impl RecordObservation for Cancellation {
    fn records<T>(&self, report: impl FnOnce(Value, Value) -> T) -> Result<T, Failure> {
        match self.evidence()? {
            CancellationEvidence::Records { before, after } => Ok(report(before, after)),
            CancellationEvidence::Value(_) => {
                Err("scalar evidence requires the scalar observation port".into())
            }
        }
    }
}

pub struct Ordering {
    scenario: &'static str,
    pointer: &'static str,
}
impl Ordering {
    pub fn new(scenario: &'static str, pointer: &'static str) -> Self {
        Self { scenario, pointer }
    }
    /// FIFO execution to a succeeded terminal record, and completion after
    /// a disconnected admission client, commit a genuine trajectory result.
    fn trajectory(&self) -> bool {
        matches!(self.pointer, "order" | "busy_order" | "disconnect")
    }
}
impl Observation for Ordering {
    fn observation(&self) -> Result<Value, Failure> {
        let server = if self.trajectory() {
            ControlledBoot::with_trajectory(self.scenario).launch()?
        } else {
            ControlledBoot::new(self.scenario).launch()?
        };
        if self.pointer == "admitted_sequence" {
            let (status, problem) = server.client.exchange(
                "POST",
                &format!("{}/scenarios/no-such-scenario/jobs", server.projects[0]),
                Some(&json!({})),
            )?;
            if status != 404 {
                return Err(format!("rejected admission {status}: {problem}").into());
            }
        }
        let first = if self.pointer == "disconnect" {
            let record: ServiceRecord = serde_json::from_slice(&std::fs::read(
                server.lease.runtime.path().join("server.json"),
            )?)?;
            let (status, job) = HttpClient::new(record.port).exchange(
                "POST",
                &format!("{}/scenarios/{}/jobs", server.projects[0], server.scenario),
                Some(&json!({})),
            )?;
            if status != 202 {
                return Err(format!("disconnected admission {status}: {job}").into());
            }
            job
        } else {
            server.submit(0)?
        };
        if self.pointer == "admitted_sequence" {
            return Ok(first["admission_sequence"].clone());
        }
        let start = server.visit()?;
        let second = server.submit(1)?;
        let third = server.submit(0)?;
        if self.pointer == "queued" {
            return Ok(server.exchange(1, &second, "GET", "")?.1["state"].clone());
        }
        if self.pointer == "running" {
            return Ok(server.exchange(0, &first, "GET", "")?.1["state"].clone());
        }
        if self.pointer == "project_responsive" {
            let root = tempfile::tempdir_in(server.lease.runtime.path())?;
            return Ok(json!(
                server
                    .client
                    .exchange("POST", "/v1/projects", Some(&json!({"root":root.path()})))?
                    .0
            ));
        }
        if self.pointer == "responsive" {
            return Ok(server.client.exchange("GET", "/v1/health", None)?.1["status"].clone());
        }
        if self.pointer == "isolation" {
            return Ok(json!(server.exchange(0, &second, "GET", "")?.0));
        }
        if self.pointer == "sequence" {
            return Ok(json!([
                first["admission_sequence"],
                second["admission_sequence"],
                third["admission_sequence"]
            ]));
        }
        if self.pointer == "pending_result" {
            // Results are no longer served over HTTP; a pending run's truthful
            // state is exposed by the job record itself.
            return Ok(server.exchange(0, &first, "GET", "")?.1["state"].clone());
        }
        if self.pointer == "busy" {
            return Ok(json!(
                server
                    .client
                    .exchange("POST", "/v1/server/shutdown", Some(&json!({})))?
                    .0
            ));
        }
        if self.pointer == "busy_order" {
            server
                .client
                .exchange("POST", "/v1/server/shutdown", Some(&json!({})))?;
        }
        let mut events = vec![start.event()];
        start.release(Decision::Continue)?;
        let first_completion = server.finish()?;
        events.extend(first_completion.events.iter().cloned());
        first_completion.release(Decision::Continue)?;
        if self.pointer == "disconnect" {
            return Ok(server.terminal(0, &first)?["state"].clone());
        }
        let second_start = server.visit()?;
        events.push(second_start.event());
        second_start.release(Decision::Continue)?;
        let second_completion = server.finish()?;
        events.extend(second_completion.events.iter().cloned());
        second_completion.release(Decision::Continue)?;
        let third_start = server.visit()?;
        events.push(third_start.event());
        third_start.release(Decision::Continue)?;
        let third_completion = server.finish()?;
        events.extend(third_completion.events.iter().cloned());
        third_completion.release(Decision::Continue)?;
        server.terminal(0, &third)?;
        let observed = events
            .iter()
            .map(|event| {
                let admission = [&first, &second, &third]
                    .iter()
                    .find(|job| job["id"] == event.job)
                    .map(|job| job["admission_sequence"].to_string())
                    .unwrap_or_else(|| event.job.clone());
                format!("{admission}:{}:{}", event.phase, event.completed)
            })
            .collect::<Vec<_>>()
            .join(" ");
        if matches!(self.pointer, "order" | "busy_order") {
            let total = first["progress"]["total_points"]
                .as_u64()
                .ok_or("admitted total missing")?;
            return Ok(json!({"events": observed, "total": total}));
        }
        Ok(json!(observed))
    }
}
pub struct FailureQueue {
    scenario: &'static str,
    decision: Decision,
    pointer: &'static str,
}
impl FailureQueue {
    pub fn new(scenario: &'static str, decision: Decision, pointer: &'static str) -> Self {
        Self {
            scenario,
            decision,
            pointer,
        }
    }
}
impl Observation for FailureQueue {
    fn observation(&self) -> Result<Value, Failure> {
        let server = ControlledBoot::new(self.scenario).launch()?;
        let first = server.submit(0)?;
        let start = server.visit()?;
        let second = server.submit(1)?;
        start.release(match self.decision {
            Decision::Panic => Decision::Panic,
            Decision::Runtime => Decision::Runtime,
            _ => Decision::Fail,
        })?;
        if matches!(self.decision, Decision::Runtime) {
            return Ok(json!(server.exit()?));
        }
        let next = server.visit()?;
        if self.pointer == "continues" {
            let observed = [&first, &second]
                .iter()
                .find(|job| job["id"] == next.job)
                .map(|job| job["admission_sequence"].clone())
                .unwrap_or_else(|| json!(next.job));
            return Ok(observed);
        }
        Ok(server
            .terminal(0, &first)?
            .pointer(self.pointer)
            .ok_or("failure pointer missing")?
            .clone())
    }
}

pub trait ErrorContractObservation {
    fn codes<T>(&self, report: impl FnOnce(Vec<Value>, Value) -> T) -> Result<T, Failure>;
}
pub struct PanicContract {
    scenario: &'static str,
}
impl PanicContract {
    pub fn new(scenario: &'static str) -> Self {
        Self { scenario }
    }
}
impl ErrorContractObservation for PanicContract {
    fn codes<T>(&self, report: impl FnOnce(Vec<Value>, Value) -> T) -> Result<T, Failure> {
        let server = ControlledBoot::new(self.scenario).launch()?;
        let job = server.submit(0)?;
        server.visit()?.release(Decision::Panic)?;
        let terminal = server.terminal(0, &job)?;
        let (_, schema) = server.client.exchange("GET", "/v1/openapi.json", None)?;
        let allowed = schema
            .pointer("/components/schemas/JobError/properties/code/enum")
            .and_then(Value::as_array)
            .ok_or("served job error code enum missing")?
            .clone();
        Ok(report(allowed, terminal["error"]["code"].clone()))
    }
}

/// Delivers a real core-generated scenario failure through the controlled
/// evaluation seam and reports one pointer of the reopened terminal record.
pub struct ScenarioContract {
    scenario: &'static str,
    pointer: &'static str,
}
impl ScenarioContract {
    pub fn new(scenario: &'static str, pointer: &'static str) -> Self {
        Self { scenario, pointer }
    }
}
impl Observation for ScenarioContract {
    fn observation(&self) -> Result<Value, Failure> {
        let server = ControlledBoot::new(self.scenario).launch()?;
        let job = server.submit(0)?;
        server.visit()?.release(Decision::Unsupported)?;
        let terminal = server.terminal(0, &job)?;
        Ok(terminal
            .pointer(self.pointer)
            .ok_or("scenario failure pointer missing")?
            .clone())
    }
}

/// Real two-UE job cancelled at the gate immediately before the second UE's
/// evaluation of tick zero. The gate precedes the permission read, so the
/// awaited HTTP cancellation response is recorded before the worker consults
/// cancellation state: the second UE must never be evaluated, the terminal
/// record must be cancelled with zero completed ticks, no result summary may
/// be published, and the partial CSV must be discarded.
pub struct InterUeCancellation {
    pointer: &'static str,
}
impl InterUeCancellation {
    pub fn new(pointer: &'static str) -> Self {
        Self { pointer }
    }
    fn evidence(&self) -> Result<Value, Failure> {
        let server = ControlledBoot::with_trajectory("two-ue").launch()?;
        let first = server.submit(0)?;
        let follower = if self.pointer == "continues_after_cancel" {
            Some(server.submit(1)?)
        } else {
            None
        };
        server.visit()?.release(Decision::Continue)?; // start
        server.visit()?.release(Decision::Continue)?; // tick zero, first UE
        let gate = server.visit()?; // tick zero, second UE: the inter-UE gate
        if gate.completed != 0 || gate.phase != "point" {
            return Err(format!("unexpected inter-UE gate: {:?}", gate.event()).into());
        }
        // The real cancellation request completes before the gate releases,
        // so the permission read below must observe it.
        let (status, _) = server.exchange(0, &first, "POST", "/cancel")?;
        gate.release(Decision::Continue)?;
        server.finish()?.release(Decision::Continue)?;
        let terminal = server.terminal(0, &first)?;
        Ok(match self.pointer {
            "/state" => terminal["state"].clone(),
            "cancel_status" => json!(status),
            "/progress/completed_points" => json!({
                "completed": terminal["progress"]["completed_points"],
                "total": terminal["progress"]["total_points"]
            }),
            "result_status" => json!(server.exchange(0, &first, "GET", "/result")?.0),
            "csv_absent" => json!(!server.artifact_exists(0, &first)?),
            "withheld" => json!({
                "state": terminal["state"],
                "result_status": server.exchange(0, &first, "GET", "/result")?.0
            }),
            "discarded" => json!({
                "state": terminal["state"],
                "csv_absent": !server.artifact_exists(0, &first)?
            }),
            "continues_after_cancel" => {
                let follower = follower.ok_or("follower admission missing")?;
                let next = server.visit()?;
                if next.job != follower["id"] {
                    return Err(format!(
                        "expected the follower to start, observed {:?}",
                        next.event()
                    )
                    .into());
                }
                next.release(Decision::Continue)?;
                server.finish()?.release(Decision::Continue)?;
                server.terminal(1, &follower)?["state"].clone()
            }
            other => terminal.pointer(other).cloned().unwrap_or(Value::Null),
        })
    }
}
impl Observation for InterUeCancellation {
    fn observation(&self) -> Result<Value, Failure> {
        self.evidence()
    }
}

/// Real job held at the final progress checkpoint: every tick is evaluated,
/// but cancellation recorded while the final gate is held must still win, so
/// complete calculations never force successful publication.
pub struct FinalCheckpointCancellation {
    scenario: &'static str,
    pointer: &'static str,
}
impl FinalCheckpointCancellation {
    pub fn new(scenario: &'static str, pointer: &'static str) -> Self {
        Self { scenario, pointer }
    }
    fn evidence(&self) -> Result<Value, Failure> {
        let server = ControlledBoot::with_trajectory_and_final_gate(self.scenario).launch()?;
        let job = server.submit(0)?;
        server.visit()?.release(Decision::Continue)?; // start
        server.visit()?.release(Decision::Continue)?; // first gated point
        let final_gate = loop {
            let visit = server.visit()?;
            if visit.phase == "final" {
                break visit;
            }
            visit.release(Decision::Continue)?;
        };
        let (status, _) = server.exchange(0, &job, "POST", "/cancel")?;
        final_gate.release(Decision::Continue)?;
        server.finish()?.release(Decision::Continue)?;
        let terminal = server.terminal(0, &job)?;
        Ok(match self.pointer {
            "/state" => terminal["state"].clone(),
            "cancel_status" => json!(status),
            "csv_absent" => json!(!server.artifact_exists(0, &job)?),
            other => terminal.pointer(other).cloned().unwrap_or(Value::Null),
        })
    }
}
impl Observation for FinalCheckpointCancellation {
    fn observation(&self) -> Result<Value, Failure> {
        self.evidence()
    }
}
