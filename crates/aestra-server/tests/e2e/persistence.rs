use aestra_server::{
    EvaluationFailure, EvaluationOutcome, EvaluationProgress, Exchange, Failure, HttpClient,
    HttpService, JobEvaluation, NumericalEvaluation, Raw, Service, ServiceRecord,
};
use serde_json::{Value, json};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The evaluation gate's answer to one visit: continue the run, or fail it
/// under the test's control.
enum Release {
    Continue,
    Fail,
}

trait Gate {
    fn visit(&self, job: &Value, completed: u64) -> Result<Release, Failure>;
}
struct EvaluationGate {
    path: PathBuf,
}
impl EvaluationGate {
    fn new(path: PathBuf) -> Self {
        Self { path }
    }
}
impl Gate for EvaluationGate {
    fn visit(&self, job: &Value, completed: u64) -> Result<Release, Failure> {
        let mut stream = UnixStream::connect(&self.path)?;
        stream.set_read_timeout(Some(Duration::from_secs(30)))?;
        stream.set_write_timeout(Some(Duration::from_secs(30)))?;
        writeln!(stream, "{}", json!({"id":job["id"],"completed":completed}))?;
        let mut line = String::new();
        BufReader::new(stream).read_line(&mut line)?;
        match line.as_str() {
            "continue\n" => Ok(Release::Continue),
            "fail\n" => Ok(Release::Fail),
            _ => Err("evaluation gate was not released".into()),
        }
    }
}
struct GatedEvaluation {
    gate: EvaluationGate,
    numerical: NumericalEvaluation<'static>,
}
impl GatedEvaluation {
    fn new(gate: EvaluationGate, numerical: NumericalEvaluation<'static>) -> Self {
        Self { gate, numerical }
    }
}
impl JobEvaluation for GatedEvaluation {
    fn evaluate(
        &self,
        job: &Value,
        directory: &Path,
        progress: &dyn EvaluationProgress,
    ) -> Result<EvaluationOutcome, EvaluationFailure> {
        if let Release::Fail = self
            .gate
            .visit(job, 0)
            .map_err(EvaluationFailure::Runtime)?
        {
            return Err(EvaluationFailure::Existing(
                "controlled evaluator rejection".into(),
            ));
        }
        self.numerical.evaluate(
            job,
            directory,
            &GatedProgress::new(&self.gate, job, progress),
        )
    }
}
/// Progress boundary for the gated history boot. The catalog scenarios
/// carry tens of thousands of frames; only the first two tick boundaries
/// are gated so history checks stay fast, and the remaining frames are
/// forwarded straight to the worker.
struct GatedProgress<'a> {
    gate: &'a EvaluationGate,
    job: &'a Value,
    progress: &'a dyn EvaluationProgress,
}
impl<'a> GatedProgress<'a> {
    fn new(gate: &'a EvaluationGate, job: &'a Value, progress: &'a dyn EvaluationProgress) -> Self {
        Self {
            gate,
            job,
            progress,
        }
    }
}
impl EvaluationProgress for GatedProgress<'_> {
    fn checkpoint(&self, completed: u64) -> Result<bool, Failure> {
        let proceed = self.progress.checkpoint(completed)?;
        if completed < 2 {
            self.gate.visit(self.job, completed)?;
        }
        Ok(proceed)
    }
}
struct ChildHost {
    runtime: Option<PathBuf>,
    gate: Option<PathBuf>,
}
impl ChildHost {
    fn new(runtime: Option<PathBuf>, gate: Option<PathBuf>) -> Self {
        Self { runtime, gate }
    }
}
trait HostLifetime {
    fn finish(&self) -> Result<u16, Failure>;
}
impl HostLifetime for ChildHost {
    fn finish(&self) -> Result<u16, Failure> {
        if let Some(runtime) = &self.runtime {
            use std::os::unix::fs::DirBuilderExt;
            std::fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(runtime)?;
            std::fs::write(runtime.join("server.toml"), "port = 0\n")?;
            let evaluation: Arc<dyn JobEvaluation> = match &self.gate {
                Some(path) => Arc::new(GatedEvaluation::new(
                    EvaluationGate::new(path.clone()),
                    NumericalEvaluation::bundled(env!("CARGO_PKG_VERSION"))
                        .expect("parse the bundled scenarios"),
                )),
                None => Arc::new(
                    NumericalEvaluation::bundled(env!("CARGO_PKG_VERSION"))
                        .expect("parse the bundled scenarios"),
                ),
            };
            let home = tempfile::tempdir()?;
            HttpService::with_evaluation(runtime, evaluation, home.path())
                .serve(&mut std::io::stdout())?;
            return Ok(202);
        }
        let directory = tempfile::tempdir()?;
        let server = ProcessBoot::new(directory.path(), None).launch()?;
        Ok(server
            .client()
            .exchange("POST", "/v1/server/shutdown", Some(&json!({})))?
            .0)
    }
}
#[test]
fn hosts_a_controlled_service_until_explicit_shutdown() {
    assert_eq!(
        ChildHost::new(
            std::env::var_os("AESTRA_RECORD_FIXTURE_RUNTIME").map(PathBuf::from),
            std::env::var_os("AESTRA_RECORD_FIXTURE_GATE").map(PathBuf::from)
        )
        .finish()
        .expect("serve the owned fixture process or exercise its shutdown"),
        202,
        "the owned service fixture must honor explicit shutdown"
    );
}
struct ProcessBoot<'a> {
    runtime: &'a Path,
    gate: Option<&'a Path>,
}
impl<'a> ProcessBoot<'a> {
    fn new(runtime: &'a Path, gate: Option<&'a Path>) -> Self {
        Self { runtime, gate }
    }
    fn launch(&self) -> Result<OwnedBoot, Failure> {
        let mut command = Command::new(std::env::current_exe()?);
        command
            .args([
                "--exact",
                "persistence::hosts_a_controlled_service_until_explicit_shutdown",
                "--nocapture",
                "--format",
                "terse",
            ])
            .env("AESTRA_RECORD_FIXTURE_RUNTIME", self.runtime)
            .env_remove("AESTRA_PORT")
            .env_remove("AESTRA_RECORD_FIXTURE_GATE")
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit());
        if let Some(gate) = self.gate {
            command.env("AESTRA_RECORD_FIXTURE_GATE", gate);
        }
        let child = command.spawn()?;
        let mut owned = OwnedBoot::new(child, None, None);
        let stdout = owned.child.stdout.take().ok_or("readiness pipe missing")?;
        let (sender, receiver) = std::sync::mpsc::sync_channel(1);
        let reader = std::thread::spawn(move || -> Result<(), Failure> {
            for line in BufReader::new(stdout).lines() {
                let line = line?;
                if let Some(start) = line.find("{\"api_major\"") {
                    let record: ServiceRecord = serde_json::from_str(&line[start..])?;
                    let _ = sender.send(record);
                }
            }
            Ok(())
        });
        owned.reader = Some(reader);
        let record = receiver.recv_timeout(Duration::from_secs(30))?;
        owned.record = Some(record);
        Ok(owned)
    }
}
struct OwnedBoot {
    child: Child,
    record: Option<ServiceRecord>,
    reader: Option<std::thread::JoinHandle<Result<(), Failure>>>,
}
impl OwnedBoot {
    fn new(
        child: Child,
        record: Option<ServiceRecord>,
        reader: Option<std::thread::JoinHandle<Result<(), Failure>>>,
    ) -> Self {
        Self {
            child,
            record,
            reader,
        }
    }
    fn client(&self) -> HttpClient {
        HttpClient::new(self.record.as_ref().expect("ready owned boot").port)
    }
    fn stop(mut self, abrupt: bool) -> Result<(), Failure> {
        if abrupt {
            self.child.kill()?;
        } else {
            self.client()
                .exchange("POST", "/v1/server/shutdown", Some(&json!({})))?;
        }
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            if let Some(status) = self.child.try_wait()? {
                if !abrupt && !status.success() {
                    return Err(format!("owned service exited {status}").into());
                }
                break;
            }
            if Instant::now() >= deadline {
                return Err("owned service exit deadline".into());
            }
            std::thread::yield_now();
        }
        if let Some(reader) = self.reader.take() {
            reader.join().map_err(|_| "readiness reader panicked")??;
        }
        Ok(())
    }
}
impl Drop for OwnedBoot {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
    }
}
struct GateVisit {
    stream: UnixStream,
    event: Value,
}
impl GateVisit {
    fn new(stream: UnixStream, event: Value) -> Self {
        Self { stream, event }
    }
    fn release(&self) -> Result<(), Failure> {
        (&self.stream).write_all(b"continue\n")?;
        Ok(())
    }
    fn fail(&self) -> Result<(), Failure> {
        (&self.stream).write_all(b"fail\n")?;
        Ok(())
    }
}
impl Drop for GateVisit {
    fn drop(&mut self) {
        let _ = (&self.stream).write_all(b"continue\n");
    }
}
struct Visits {
    listener: UnixListener,
}
impl Visits {
    fn new(listener: UnixListener) -> Self {
        Self { listener }
    }
    fn next(&self) -> Result<GateVisit, Failure> {
        let mut poll = [rustix::event::PollFd::new(
            &self.listener,
            rustix::event::PollFlags::IN,
        )];
        if rustix::event::poll(
            &mut poll,
            Some(&rustix::event::Timespec {
                tv_sec: 5,
                tv_nsec: 0,
            }),
        )? == 0
        {
            return Err("evaluation visit deadline".into());
        }
        let (stream, _) = self.listener.accept()?;
        stream.set_read_timeout(Some(Duration::from_secs(30)))?;
        let mut line = String::new();
        BufReader::new(&stream).read_line(&mut line)?;
        Ok(GateVisit::new(stream, serde_json::from_str(&line)?))
    }
}
trait PersistenceObservation {
    fn records<T>(&self, report: impl FnOnce(Value, Value) -> T) -> Result<T, Failure>;
}
/// One interrupted run killed at a gated tick boundary and reopened on a
/// new boot. The `corrupt_progress` pointer writes a progress count one
/// above the admitted total so recovery must reject the record.
struct InterruptedRun {
    pointer: &'static str,
    cancellation: bool,
}
impl InterruptedRun {
    fn new(pointer: &'static str, cancellation: bool) -> Self {
        Self {
            pointer,
            cancellation,
        }
    }
}
impl PersistenceObservation for InterruptedRun {
    fn records<T>(&self, report: impl FnOnce(Value, Value) -> T) -> Result<T, Failure> {
        let directory = tempfile::tempdir()?;
        let runtime = directory.path().join("runtime");
        let root = directory.path().join("project");
        std::fs::create_dir(&root)?;
        let gate = directory.path().join("gate");
        let visits = Visits::new(UnixListener::bind(&gate)?);
        let old = ProcessBoot::new(&runtime, Some(&gate)).launch()?;
        let client = old.client();
        let (_, project) = client.exchange("POST", "/v1/projects", Some(&json!({"root":root})))?;
        let base = format!(
            "/v1/projects/{}",
            project["id"].as_str().ok_or("project ID missing")?
        );
        let launch = |client: &HttpClient| -> Result<Value, Failure> {
            Ok(client
                .exchange(
                    "POST",
                    &format!("{base}/scenarios/move-away/jobs"),
                    Some(&json!({})),
                )?
                .1)
        };
        let running = launch(&client)?;
        let start = visits.next()?;
        start.release()?;
        let before_point = visits.next()?;
        before_point.release()?;
        let completed = visits.next()?;
        let queued = launch(&client)?;
        let active = format!(
            "{}/jobs/{}",
            base,
            running["id"].as_str().ok_or("running ID missing")?
        );
        if self.cancellation {
            client.exchange("POST", &format!("{active}/cancel"), Some(&json!({})))?;
        }
        let (_, before) = client.exchange("GET", &active, None)?;
        if completed.event["completed"] != 1 {
            return Err(format!("unexpected evaluation event: {}", completed.event).into());
        }
        old.stop(true)?;
        drop(completed);
        let new = ProcessBoot::new(&runtime, None).launch()?;
        if [
            "storage_failure",
            "storage_preserves_state",
            "storage_retry",
        ]
        .contains(&self.pointer)
        {
            let job_directory = root.join(".aestra/jobs");
            let denied = DeniedWrites::new(&job_directory).apply()?;
            let (status, _) =
                new.client()
                    .exchange("POST", "/v1/projects", Some(&json!({"root":root})))?;
            let preserved: Value = serde_json::from_slice(&std::fs::read(
                job_directory.join(running["id"].as_str().ok_or("running ID missing")?),
            )?)?;
            drop(denied);
            new.stop(false)?;
            if self.pointer == "storage_retry" {
                let retry = ProcessBoot::new(&runtime, None).launch()?;
                retry
                    .client()
                    .exchange("POST", "/v1/projects", Some(&json!({"root":root})))?;
                let (_, recovered) = retry.client().exchange("GET", &active, None)?;
                retry.stop(false)?;
                return Ok(report(
                    json!("server_interrupted"),
                    recovered["error"]["code"].clone(),
                ));
            }
            return if self.pointer == "storage_failure" {
                Ok(report(json!(422), json!(status)))
            } else {
                Ok(report(before["state"].clone(), preserved["state"].clone()))
            };
        }
        if self.pointer == "corrupt_progress" {
            let total = running["progress"]["total_points"]
                .as_u64()
                .ok_or("total points missing")?;
            std::fs::write(
                root.join(".aestra/jobs").join(format!(
                    "{}.progress",
                    running["id"].as_str().ok_or("running ID missing")?
                )),
                (total + 1).to_le_bytes(),
            )?;
            let (_, problem) =
                new.client()
                    .exchange("POST", "/v1/projects", Some(&json!({"root":root})))?;
            new.stop(false)?;
            return Ok(report(
                json!("persisted progress exceeds total"),
                problem["detail"].clone(),
            ));
        }
        let (_, reopened) =
            new.client()
                .exchange("POST", "/v1/projects", Some(&json!({"root":root})))?;
        let (_, after) = new.client().exchange("GET", &active, None)?;
        let queued_path = format!(
            "{}/jobs/{}",
            base,
            queued["id"].as_str().ok_or("queued ID missing")?
        );
        let (_, recovered_queue) = new.client().exchange("GET", &queued_path, None)?;
        let evidence = match self.pointer {
            "identity" => (project, reopened),
            "running_state" => (json!("failed"), after["state"].clone()),
            "queued_state" => (json!("failed"), recovered_queue["state"].clone()),
            "code" => (json!("server_interrupted"), after["error"]["code"].clone()),
            "queued_code" => (
                json!("server_interrupted"),
                recovered_queue["error"]["code"].clone(),
            ),
            "progress" => (before["progress"].clone(), after["progress"].clone()),
            "cancellation" => (
                before["cancellation_requested"].clone(),
                after["cancellation_requested"].clone(),
            ),
            "snapshot" => (
                before["configuration"].clone(),
                after["configuration"].clone(),
            ),
            "result" => (
                json!(404),
                json!(
                    new.client()
                        .exchange("GET", &format!("{active}/result"), None)?
                        .0
                ),
            ),
            "boot" => (
                before["submitted_server_id"].clone(),
                after["submitted_server_id"].clone(),
            ),
            "idempotent" => {
                new.stop(false)?;
                let third = ProcessBoot::new(&runtime, None).launch()?;
                third
                    .client()
                    .exchange("POST", "/v1/projects", Some(&json!({"root":root})))?;
                return Ok(report(
                    after,
                    third.client().exchange("GET", &active, None)?.1,
                ));
            }
            _ => return Err("unknown persistence observation".into()),
        };
        new.stop(false)?;
        Ok(report(evidence.0, evidence.1))
    }
}

#[test]
fn fails_a_running_record_after_abrupt_boot_exit() {
    InterruptedRun::new("running_state", false)
        .records(|expected, observed| {
            assert_eq!(observed, expected, "recovery contract: running_state")
        })
        .expect("observe an owned process crash and project recovery");
}

#[test]
fn fails_a_queued_record_without_resuming_it() {
    InterruptedRun::new("queued_state", false)
        .records(|expected, observed| {
            assert_eq!(observed, expected, "recovery contract: queued_state")
        })
        .expect("observe an owned process crash and project recovery");
}

#[test]
fn records_the_interrupted_cause_for_running_work() {
    InterruptedRun::new("code", false)
        .records(|expected, observed| assert_eq!(observed, expected, "recovery contract: code"))
        .expect("observe an owned process crash and project recovery");
}

#[test]
fn records_the_interrupted_cause_for_queued_work() {
    InterruptedRun::new("queued_code", false)
        .records(|expected, observed| {
            assert_eq!(observed, expected, "recovery contract: queued_code")
        })
        .expect("observe an owned process crash and project recovery");
}

#[test]
fn preserves_the_original_progress_during_recovery() {
    InterruptedRun::new("progress", false)
        .records(|expected, observed| assert_eq!(observed, expected, "recovery contract: progress"))
        .expect("observe an owned process crash and project recovery");
}

#[test]
fn preserves_uncommitted_cancellation_during_recovery() {
    InterruptedRun::new("cancellation", true)
        .records(|expected, observed| {
            assert_eq!(observed, expected, "recovery contract: cancellation")
        })
        .expect("observe an owned process crash and project recovery");
}

#[test]
fn preserves_the_submitting_boot_during_recovery() {
    InterruptedRun::new("boot", false)
        .records(|expected, observed| assert_eq!(observed, expected, "recovery contract: boot"))
        .expect("observe an owned process crash and project recovery");
}

#[test]
fn preserves_the_resolved_snapshot_during_recovery() {
    InterruptedRun::new("snapshot", false)
        .records(|expected, observed| assert_eq!(observed, expected, "recovery contract: snapshot"))
        .expect("observe an owned process crash and project recovery");
}

#[test]
fn withholds_results_for_interrupted_work() {
    InterruptedRun::new("result", false)
        .records(|expected, observed| assert_eq!(observed, expected, "recovery contract: result"))
        .expect("observe an owned process crash and project recovery");
}

#[test]
fn retains_the_project_identity_across_crash_recovery() {
    InterruptedRun::new("identity", false)
        .records(|expected, observed| assert_eq!(observed, expected, "recovery contract: identity"))
        .expect("observe an owned process crash and project recovery");
}

#[test]
fn leaves_recovery_unchanged_on_a_third_boot() {
    InterruptedRun::new("idempotent", false)
        .records(|expected, observed| {
            assert_eq!(observed, expected, "recovery contract: idempotent")
        })
        .expect("observe an owned process crash and project recovery");
}

/// One terminal record history reopened across a real service restart.
/// Succeeded and cancelled histories run a catalog job to completion; the
/// failed state is produced by the controlled gate's `fail` answer at the
/// start boundary, because a scenario launch cannot carry invalid inputs.
struct TerminalHistory {
    state: &'static str,
    field: &'static str,
}
impl TerminalHistory {
    fn new(state: &'static str, field: &'static str) -> Self {
        Self { state, field }
    }
}
impl PersistenceObservation for TerminalHistory {
    fn records<T>(&self, report: impl FnOnce(Value, Value) -> T) -> Result<T, Failure> {
        let directory = tempfile::tempdir()?;
        let runtime = directory.path().join("runtime");
        let root = directory.path().join("project");
        std::fs::create_dir(&root)?;
        let gate = directory.path().join("gate");
        let visits = Visits::new(UnixListener::bind(&gate)?);
        let first = ProcessBoot::new(&runtime, Some(&gate)).launch()?;
        let (_, project) =
            first
                .client()
                .exchange("POST", "/v1/projects", Some(&json!({"root":root})))?;
        let base = format!(
            "/v1/projects/{}",
            project["id"].as_str().ok_or("project ID missing")?
        );
        let (_, running) = first.client().exchange(
            "POST",
            &format!("{base}/scenarios/move-away/jobs"),
            Some(&json!({})),
        )?;
        let start = visits.next()?;
        let job = if self.state == "cancelled" {
            let (_, queued) = first.client().exchange(
                "POST",
                &format!("{base}/scenarios/move-away/jobs"),
                Some(&json!({})),
            )?;
            first.client().exchange(
                "POST",
                &format!(
                    "{}/jobs/{}/cancel",
                    base,
                    queued["id"].as_str().ok_or("queued ID missing")?
                ),
                Some(&json!({})),
            )?;
            queued
        } else {
            running.clone()
        };
        if self.state == "failed" {
            start.fail()?;
        } else {
            start.release()?;
            visits.next()?.release()?;
            visits.next()?.release()?;
        }
        let running_path = format!(
            "{}/jobs/{}",
            base,
            running["id"].as_str().ok_or("running ID missing")?
        );
        TerminalRead::new(&first.client(), &running_path).record()?;
        let job_path = format!(
            "{}/jobs/{}",
            base,
            job["id"].as_str().ok_or("job ID missing")?
        );
        // Results are no longer served over HTTP: the immutable job record is
        // the only public result surface, and the retired result route is a 404.
        let (before, before_status) = (
            first.client().exchange("GET", &job_path, None)?.1,
            if self.field == "result" {
                first
                    .client()
                    .exchange("GET", &format!("{job_path}/result"), None)?
                    .0
            } else {
                200
            },
        );
        std::fs::write(
            root.join("scenario.toml"),
            "edited and no longer parseable = [",
        )?;
        first.stop(false)?;
        let second = ProcessBoot::new(&runtime, None).launch()?;
        second
            .client()
            .exchange("POST", "/v1/projects", Some(&json!({"root":root})))?;
        let (after, after_status) = (
            second.client().exchange("GET", &job_path, None)?.1,
            if self.field == "result" {
                second
                    .client()
                    .exchange("GET", &format!("{job_path}/result"), None)?
                    .0
            } else {
                200
            },
        );
        second.stop(false)?;
        Ok(report(
            json!({"record": before, "retired_route": before_status}),
            json!({"record": after, "retired_route": after_status}),
        ))
    }
}
struct TerminalRead<'a> {
    client: &'a HttpClient,
    path: &'a str,
}
/// A thorough job read with a generous terminal budget: a catalog scenario
/// runs tens of thousands of ticks, so reaching a terminal state can take
/// minutes in an unoptimized test build.
impl<'a> TerminalRead<'a> {
    fn new(client: &'a HttpClient, path: &'a str) -> Self {
        Self { client, path }
    }
    fn record(&self) -> Result<Value, Failure> {
        let deadline = Instant::now() + Duration::from_secs(240);
        loop {
            let (status, bytes) = self.client.raw(self.path)?;
            let job: Value = serde_json::from_slice(&bytes)?;
            if status != 200 {
                return Err(format!("job read {status}: {job}").into());
            }
            if job["state"] != "queued" && job["state"] != "running" {
                return Ok(job);
            }
            if Instant::now() >= deadline {
                return Err(format!("terminal deadline: {job}").into());
            }
            std::thread::yield_now();
        }
    }
}
#[test]
fn preserves_complete_terminal_records_after_toml_edits_and_restart() {
    TerminalHistory::new("succeeded", "record")
        .records(|expected, observed| {
            assert_eq!(
                observed, expected,
                "completed historical metadata, inputs, result and provenance must be immutable"
            )
        })
        .expect("restart a real process over an owned project store");
}
#[test]
fn preserves_completed_result_retrieval_without_reading_the_original_toml() {
    TerminalHistory::new("succeeded", "result")
        .records(|expected, observed| {
            assert_eq!(
                observed, expected,
                "HTTP results must survive a new boot and invalid current TOML"
            )
        })
        .expect("retrieve a completed historical result");
}
#[test]
fn preserves_failed_records_across_service_restart() {
    TerminalHistory::new("failed", "record")
        .records(|expected, observed| {
            assert_eq!(
                observed, expected,
                "a committed numerical failure must remain immutable"
            )
        })
        .expect("reopen a failed historical run");
}
#[test]
fn preserves_cancelled_records_across_service_restart() {
    TerminalHistory::new("cancelled", "record")
        .records(|expected, observed| {
            assert_eq!(
                observed, expected,
                "a committed cancellation must remain immutable"
            )
        })
        .expect("reopen a cancelled historical run");
}

struct DamagedArchive {
    pointer: &'static str,
    replacement: Value,
    read_after_open: bool,
}
impl DamagedArchive {
    fn new(pointer: &'static str, replacement: Value, read_after_open: bool) -> Self {
        Self {
            pointer,
            replacement,
            read_after_open,
        }
    }
    fn problem(&self) -> Result<Value, Failure> {
        let directory = tempfile::tempdir()?;
        let root = directory.path().join("project");
        std::fs::create_dir(&root)?;
        let runtime = directory.path().join("runtime");
        let first = ProcessBoot::new(&runtime, None).launch()?;
        let (_, project) =
            first
                .client()
                .exchange("POST", "/v1/projects", Some(&json!({"root":root})))?;
        let mut record: Value =
            serde_json::from_str(include_str!("../fixtures/persisted-element.json"))?;
        record["project_id"] = project["id"].clone();
        let path = root
            .join(".aestra/jobs")
            .join(record["id"].as_str().ok_or("fixture ID missing")?);
        std::fs::write(&path, serde_json::to_vec(&record)?)?;
        first.stop(false)?;
        let second = ProcessBoot::new(&runtime, None).launch()?;
        if self.read_after_open {
            second
                .client()
                .exchange("POST", "/v1/projects", Some(&json!({"root":root})))?;
        }
        let original_bytes = std::fs::read(&path)?;
        if self.pointer == "truncated" {
            std::fs::write(&path, "{\"record_version\":1,")?;
        } else if self.pointer == "current_boot" {
            record["submitted_server_id"] =
                second.client().exchange("GET", "/v1/server", None)?.1["server_id"].clone();
            record["state"] = json!("queued");
            record["progress"]["completed_points"] = json!(0);
            for name in ["started_at", "finished_at", "result"] {
                record
                    .as_object_mut()
                    .ok_or("fixture object missing")?
                    .remove(name);
            }
            std::fs::write(&path, serde_json::to_vec(&record)?)?;
        } else if self.pointer == "unknown_file" {
            std::fs::write(root.join(".aestra/jobs/unknown.bin"), "unrecognized record")?;
        } else if self.pointer == "foreign" {
            record["project_id"] = json!(uuid::Uuid::new_v4());
            std::fs::write(&path, serde_json::to_vec(&record)?)?;
        } else {
            *record
                .pointer_mut(self.pointer)
                .ok_or("damage pointer missing")? = self.replacement.clone();
            std::fs::write(&path, serde_json::to_vec(&record)?)?;
        }
        let (_, problem) = if self.read_after_open {
            second.client().exchange(
                "GET",
                &format!(
                    "/v1/projects/{}/jobs/{}",
                    project["id"].as_str().ok_or("project ID missing")?,
                    record["id"].as_str().ok_or("job ID missing")?
                ),
                None,
            )?
        } else {
            second
                .client()
                .exchange("POST", "/v1/projects", Some(&json!({"root":root})))?
        };
        std::fs::write(&path, original_bytes)?;
        if self.pointer == "unknown_file" {
            std::fs::remove_file(root.join(".aestra/jobs/unknown.bin"))?;
        }
        second.stop(false)?;
        Ok(problem)
    }
}
#[test]
fn rejects_unsupported_record_versions_when_opening_a_project() {
    assert_eq!(
        DamagedArchive::new("/record_version", json!(99), false)
            .problem()
            .expect("open incompatible owned archive")["code"],
        json!("invalid_project_root"),
        "unsupported historical records must fail project opening without migration"
    );
}
#[test]
fn rejects_a_missing_historical_result_with_a_structured_error() {
    assert_eq!(
        DamagedArchive::new("/result", Value::Null, true)
            .problem()
            .expect("read corrupt owned archive")["code"],
        json!("invalid_run_record"),
        "a missing successful result must not become null or be recalculated"
    );
}
#[test]
fn rejects_corrupt_historical_result_shapes() {
    assert_eq!(
        DamagedArchive::new("/result/gain_dbi", json!("corrupt"), true)
            .problem()
            .expect("read malformed owned result")["status"],
        json!(500),
        "corrupt scientific fields must fail rather than form plausible results"
    );
}
#[test]
fn retains_the_cause_of_a_truncated_persisted_record() {
    assert_eq!(
        DamagedArchive::new("truncated", Value::Null, true)
            .problem()
            .expect("read truncated owned record")["cause"]["message"]
            .as_str()
            .map(|message| message.starts_with("invalid run record: EOF")),
        Some(true),
        "the structured error must preserve the original parser cause"
    );
}
#[test]
fn rejects_foreign_project_records_during_recovery() {
    assert_eq!(
        DamagedArchive::new("foreign", Value::Null, false)
            .problem()
            .expect("open a store containing a foreign job")["detail"],
        json!("project store contains a foreign job record"),
        "recovery must reject misplaced records instead of mixing projects"
    );
}
struct ProjectIdentity {
    operation: &'static str,
}
impl ProjectIdentity {
    fn new(operation: &'static str) -> Self {
        Self { operation }
    }
    fn records<T>(&self, report: impl FnOnce(Value, Value) -> T) -> Result<T, Failure> {
        let directory = tempfile::tempdir()?;
        let root = directory.path().join("project");
        std::fs::create_dir(&root)?;
        let runtime = directory.path().join("runtime");
        let first = ProcessBoot::new(&runtime, None).launch()?;
        let (_, original) =
            first
                .client()
                .exchange("POST", "/v1/projects", Some(&json!({"root":root})))?;
        if self.operation == "locked" {
            let second =
                ProcessBoot::new(&directory.path().join("other-runtime"), None).launch()?;
            let (status, _) =
                second
                    .client()
                    .exchange("POST", "/v1/projects", Some(&json!({"root":root})))?;
            second.stop(false)?;
            return Ok(report(json!(422), json!(status)));
        }
        first.stop(false)?;
        let selected = match self.operation {
            "alias" => {
                let alias = directory.path().join("alias");
                std::os::unix::fs::symlink(&root, &alias)?;
                alias
            }
            "moved" => {
                let moved = directory.path().join("moved");
                std::fs::rename(&root, &moved)?;
                moved
            }
            "metadata_version" => {
                let mut changed = original.clone();
                changed["record_version"] = json!(99);
                std::fs::write(
                    root.join(".aestra/project.json"),
                    serde_json::to_vec(&changed)?,
                )?;
                root.clone()
            }
            "metadata_json" => {
                std::fs::write(root.join(".aestra/project.json"), "{")?;
                root.clone()
            }
            "scoped_cleanup" => {
                let retained =
                    runtime.join("projects-9cc445d9-985f-4f66-bcbc-82211cc130c9/.aestra");
                std::fs::create_dir_all(&retained)?;
                std::fs::write(retained.join("evidence"), "retain durable evidence")?;
                root.clone()
            }
            _ => root.clone(),
        };
        let second = ProcessBoot::new(&runtime, None).launch()?;
        let (status, after) =
            second
                .client()
                .exchange("POST", "/v1/projects", Some(&json!({"root":selected})))?;
        let observed = if self.operation == "scoped_cleanup" {
            Value::String(std::fs::read_to_string(runtime.join(
                "projects-9cc445d9-985f-4f66-bcbc-82211cc130c9/.aestra/evidence",
            ))?)
        } else if ["moved", "metadata_version", "metadata_json"].contains(&self.operation) {
            json!(status)
        } else {
            after
        };
        second.stop(false)?;
        let before = if self.operation == "scoped_cleanup" {
            json!("retain durable evidence")
        } else if ["moved", "metadata_version", "metadata_json"].contains(&self.operation) {
            json!(422)
        } else {
            original
        };
        Ok(report(before, observed))
    }
}

#[test]
fn shares_historical_identity_through_a_canonical_alias() {
    ProjectIdentity::new("alias")
        .records(|expected, observed| {
            assert_eq!(observed, expected, "project store contract: alias")
        })
        .expect("exercise owned project identities across service processes");
}

#[test]
fn rejects_moved_project_roots_without_migrating_data() {
    ProjectIdentity::new("moved")
        .records(|expected, observed| {
            assert_eq!(observed, expected, "project store contract: moved")
        })
        .expect("exercise owned project identities across service processes");
}

#[test]
fn rejects_unknown_project_metadata_versions() {
    ProjectIdentity::new("metadata_version")
        .records(|expected, observed| {
            assert_eq!(
                observed, expected,
                "project store contract: metadata_version"
            )
        })
        .expect("exercise owned project identities across service processes");
}

#[test]
fn rejects_malformed_project_metadata() {
    ProjectIdentity::new("metadata_json")
        .records(|expected, observed| {
            assert_eq!(observed, expected, "project store contract: metadata_json")
        })
        .expect("exercise owned project identities across service processes");
}

#[test]
fn excludes_a_competing_boot_from_a_live_project_store() {
    ProjectIdentity::new("locked")
        .records(|expected, observed| {
            assert_eq!(observed, expected, "project store contract: locked")
        })
        .expect("exercise owned project identities across service processes");
}

#[test]
fn preserves_nested_project_data_during_stale_boot_cleanup() {
    ProjectIdentity::new("scoped_cleanup")
        .records(|expected, observed| {
            assert_eq!(observed, expected, "project store contract: scoped_cleanup")
        })
        .expect("exercise owned project identities across service processes");
}

struct IsolatedHistory {
    foreign: bool,
}
impl IsolatedHistory {
    fn new(foreign: bool) -> Self {
        Self { foreign }
    }
    fn records<T>(&self, report: impl FnOnce(Value, Value) -> T) -> Result<T, Failure> {
        let directory = tempfile::tempdir()?;
        let runtime = directory.path().join("runtime");
        let first_root = directory.path().join("first");
        let second_root = directory.path().join("second");
        std::fs::create_dir(&first_root)?;
        std::fs::create_dir(&second_root)?;
        let first = ProcessBoot::new(&runtime, None).launch()?;
        let mut originals = Vec::new();
        for root in [&first_root, &second_root] {
            let (_, project) =
                first
                    .client()
                    .exchange("POST", "/v1/projects", Some(&json!({"root":root})))?;
            let base = format!(
                "/v1/projects/{}",
                project["id"].as_str().ok_or("project ID missing")?
            );
            let (_, job) = first.client().exchange(
                "POST",
                &format!("{base}/scenarios/move-away/jobs"),
                Some(&json!({})),
            )?;
            let job_path = format!(
                "{}/jobs/{}",
                base,
                job["id"].as_str().ok_or("job ID missing")?
            );
            originals.push(TerminalRead::new(&first.client(), &job_path).record()?);
        }
        first.stop(false)?;
        let second = ProcessBoot::new(&runtime, None).launch()?;
        for root in [&second_root, &first_root] {
            second
                .client()
                .exchange("POST", "/v1/projects", Some(&json!({"root":root})))?;
        }
        if self.foreign {
            let (status, _) = second.client().exchange(
                "GET",
                &format!(
                    "/v1/projects/{}/jobs/{}",
                    originals[0]["project_id"]
                        .as_str()
                        .ok_or("project ID missing")?,
                    originals[1]["id"].as_str().ok_or("foreign ID missing")?
                ),
                None,
            )?;
            second.stop(false)?;
            return Ok(report(json!(404), json!(status)));
        }
        let mut reopened = Vec::new();
        for record in &originals {
            reopened.push(
                second
                    .client()
                    .exchange(
                        "GET",
                        &format!(
                            "/v1/projects/{}/jobs/{}",
                            record["project_id"].as_str().ok_or("project ID missing")?,
                            record["id"].as_str().ok_or("job ID missing")?
                        ),
                        None,
                    )?
                    .1,
            );
        }
        second.stop(false)?;
        Ok(report(json!(originals), json!(reopened)))
    }
}
#[test]
fn preserves_each_projects_distinct_results_when_reopened_in_reverse_order() {
    IsolatedHistory::new(false)
        .records(|expected, observed| {
            assert_eq!(
                observed, expected,
                "reopening projects on a shared new boot must never substitute historical records"
            )
        })
        .expect("restart a shared service over two owned project stores");
}
#[test]
fn rejects_a_historical_job_through_another_projects_route() {
    IsolatedHistory::new(true)
        .records(|expected, observed| {
            assert_eq!(
                observed, expected,
                "historical UUIDs must remain scoped to their original project"
            )
        })
        .expect("query foreign historical work after shared service restart");
}
#[test]
fn marks_uncommitted_cancellation_as_interrupted_failure_after_a_crash() {
    InterruptedRun::new("code", true)
        .records(|expected, observed| {
            assert_eq!(
                observed, expected,
                "recovery must not pretend a recorded request reached a worker terminal commit"
            )
        })
        .expect("kill an owned service with cancellation requested");
}

struct DeniedWrites<'a> {
    path: &'a Path,
}
impl<'a> DeniedWrites<'a> {
    fn new(path: &'a Path) -> Self {
        Self { path }
    }
    fn apply(&self) -> Result<PermissionsLease, Failure> {
        use std::os::unix::fs::PermissionsExt;
        let original = std::fs::metadata(self.path)?.permissions();
        let lease = PermissionsLease::new(self.path.to_owned(), original);
        std::fs::set_permissions(self.path, std::fs::Permissions::from_mode(0o500))?;
        Ok(lease)
    }
}
struct PermissionsLease {
    path: PathBuf,
    original: std::fs::Permissions,
}
impl PermissionsLease {
    fn new(path: PathBuf, original: std::fs::Permissions) -> Self {
        Self { path, original }
    }
}
impl Drop for PermissionsLease {
    fn drop(&mut self) {
        let _ = std::fs::set_permissions(&self.path, self.original.clone());
    }
}

#[test]
fn fails_project_opening_when_recovery_cannot_publish_terminal_metadata() {
    InterruptedRun::new("storage_failure", false)
        .records(|expected, observed| {
            assert_eq!(
                observed, expected,
                "read-only project storage must fail recovery publication visibly"
            )
        })
        .expect("recover a real interrupted record with denied directory writes");
}
#[test]
fn preserves_the_original_record_when_recovery_publication_fails() {
    InterruptedRun::new("storage_preserves_state", true)
        .records(|expected, observed| {
            assert_eq!(
                observed, expected,
                "failed recovery must not fabricate terminal status or erase its original record"
            )
        })
        .expect("inspect original bytes after a real permission-denied recovery");
}

#[test]
fn recovers_unfinished_work_after_a_failed_publication_is_repaired() {
    InterruptedRun::new("storage_retry", true)
        .records(|expected, observed| {
            assert_eq!(
                observed, expected,
                "failed recovery must be retryable without resuming computation"
            )
        })
        .expect("repair owned directory permissions and reopen in another process");
}

/// One ingredient-record job persisted before the scenario-only admission:
/// seeded from the frozen fixture, it must survive a restart byte-for-byte
/// inside the immutable job record.
struct PersistedDistance;
impl PersistedDistance {
    fn records<T>(report: impl FnOnce(Value, Value) -> T) -> Result<T, Failure> {
        let directory = tempfile::tempdir()?;
        let root = directory.path().join("project");
        std::fs::create_dir(&root)?;
        let runtime = directory.path().join("runtime");
        let first = ProcessBoot::new(&runtime, None).launch()?;
        let (_, project) =
            first
                .client()
                .exchange("POST", "/v1/projects", Some(&json!({"root":root})))?;
        let mut record: Value =
            serde_json::from_str(include_str!("../fixtures/persisted-distance.json"))?;
        record["project_id"] = project["id"].clone();
        std::fs::create_dir_all(root.join(".aestra/jobs"))?;
        let path = root
            .join(".aestra/jobs")
            .join(record["id"].as_str().ok_or("fixture ID missing")?);
        std::fs::write(&path, serde_json::to_vec(&record)?)?;
        let job_path = format!(
            "/v1/projects/{}/jobs/{}",
            project["id"].as_str().ok_or("project ID missing")?,
            record["id"].as_str().ok_or("job ID missing")?
        );
        // The complete distance result survives restart inside the immutable job record.
        let (status, before) = first.client().exchange("GET", &job_path, None)?;
        if status != 200 {
            return Err(format!("full distance result {status}: {before}").into());
        }
        first.stop(false)?;
        std::fs::write(
            root.join("scenario.toml"),
            "source replaced after completion",
        )?;
        let second = ProcessBoot::new(&runtime, None).launch()?;
        second
            .client()
            .exchange("POST", "/v1/projects", Some(&json!({"root":root})))?;
        let (status, after) = second.client().exchange("GET", &job_path, None)?;
        if status != 200 {
            return Err(format!("reopened distance result {status}: {after}").into());
        }
        second.stop(false)?;
        Ok(report(before, after))
    }
}
#[test]
fn reopens_every_row_of_a_full_distance_sweep_from_a_normal_project_filesystem() {
    PersistedDistance::records(|expected, observed| {
        assert_eq!(
            observed, expected,
            "all 194 rows, inputs, IDs and provenance must survive restart without recomputation"
        )
    })
    .expect("restart real service processes over the normal temporary project filesystem");
}

/// One queued legacy timeline job, recorded before scenario identities existed,
/// holding no scenario ID; a job-owned `.ticks` artifact from the retired
/// streaming path lies beside it. Reopening the project must fail the
/// interrupted job under the established recovery rule and tolerate the
/// orphaned tick artifact when listing.
struct InterruptedLegacyTimeline;
impl InterruptedLegacyTimeline {
    fn records<T>(report: impl FnOnce(Value, Value) -> Result<T, Failure>) -> Result<T, Failure> {
        let directory = tempfile::tempdir()?;
        let root = directory.path().join("project");
        std::fs::create_dir(&root)?;
        let runtime = directory.path().join("runtime");
        let first = ProcessBoot::new(&runtime, None).launch()?;
        let (_, project) =
            first
                .client()
                .exchange("POST", "/v1/projects", Some(&json!({"root":root})))?;
        let mut record: Value =
            serde_json::from_str(include_str!("../fixtures/persisted-timeline.json"))?;
        record["project_id"] = project["id"].clone();
        let jobs = root.join(".aestra/jobs");
        std::fs::create_dir_all(&jobs)?;
        let id = record["id"]
            .as_str()
            .ok_or("fixture ID missing")?
            .to_owned();
        std::fs::write(jobs.join(&id), serde_json::to_vec(&record)?)?;
        // The orphaned tick artifact of the retired streaming path: a real
        // store, no longer opened by anyone, must remain list-tolerable.
        std::fs::write(
            jobs.join(format!("{id}.ticks")),
            "{\"ue\":{\"position_m\":[100.0,0.0,1.5],\"orientation\":{\"bearing_deg\":0.0,\"downtilt_deg\":0.0,\"slant_deg\":0.0}}}\n",
        )?;
        first.stop(true)?;
        let second = ProcessBoot::new(&runtime, None).launch()?;
        let (status, _) =
            second
                .client()
                .exchange("POST", "/v1/projects", Some(&json!({"root":root})))?;
        if status != 200 && status != 201 {
            return Err(format!("project reopening {status}").into());
        }
        let base = format!(
            "/v1/projects/{}",
            project["id"].as_str().ok_or("project ID missing")?
        );
        let (status, page) = second
            .client()
            .exchange("GET", &format!("{base}/jobs"), None)?;
        if status != 200 {
            return Err(format!("job listing {status}: {page}").into());
        }
        let (status, job) = second
            .client()
            .exchange("GET", &format!("{base}/jobs/{id}"), None)?;
        if status != 200 {
            return Err(format!("recovered job read {status}").into());
        }
        second.stop(false)?;
        report(page, job)
    }
}

#[test]
fn fails_an_interrupted_legacy_timeline_and_tolerates_its_tick_artifact() {
    InterruptedLegacyTimeline::records(|page, job| {
        assert_eq!(
            json!({
                "state": job["state"],
                "code": job["error"]["code"],
                "listed": page["items"].as_array().map(Vec::len),
            }),
            json!({
                "state": "failed",
                "code": "server_interrupted",
                "listed": 1,
            }),
            "the interrupted queued timeline must be recovered as failed under the \
             established interruption outcome, and the orphaned tick artifact must \
             not break the job listing"
        );
        Ok(())
    })
    .expect("restart real service processes over the legacy timeline record");
}

/// One launched catalog scenario whose CSV result must survive a restart
/// byte-for-byte: the writer's `finish` fsync is what makes it durable.
struct RetainedCsv<'a> {
    scenario: &'a str,
}
impl<'a> RetainedCsv<'a> {
    fn new(scenario: &'a str) -> Self {
        Self { scenario }
    }
}
trait CsvObservation {
    fn observed(&self) -> Result<Value, Failure>;
}
impl CsvObservation for RetainedCsv<'_> {
    fn observed(&self) -> Result<Value, Failure> {
        let directory = tempfile::tempdir()?;
        let root = directory.path().join("project");
        std::fs::create_dir(&root)?;
        let runtime = directory.path().join("runtime");
        let first = ProcessBoot::new(&runtime, None).launch()?;
        let (_, project) =
            first
                .client()
                .exchange("POST", "/v1/projects", Some(&json!({"root":root})))?;
        let base = format!(
            "/v1/projects/{}",
            project["id"].as_str().ok_or("project ID missing")?
        );
        let (_, admitted) = first.client().exchange(
            "POST",
            &format!("{base}/scenarios/{}/jobs", self.scenario),
            Some(&json!({})),
        )?;
        let id = admitted["id"]
            .as_str()
            .ok_or("admitted ID missing")?
            .to_owned();
        let job_path = format!("{base}/jobs/{id}");
        TerminalRead::new(&first.client(), &job_path).record()?;
        let csv_path = root.join(".aestra/jobs").join(format!("{id}.csv"));
        let before = std::fs::read(&csv_path)?;
        first.stop(false)?;
        let second = ProcessBoot::new(&runtime, None).launch()?;
        second
            .client()
            .exchange("POST", "/v1/projects", Some(&json!({"root":root})))?;
        // The thorough Job read still validates the complete CSV against its summary.
        let (status, bytes) = second.client().raw(&job_path)?;
        let job: Value = serde_json::from_slice(&bytes)?;
        if status != 200 {
            return Err(format!("reopened Job read {status}: {job}").into());
        }
        let after = std::fs::read(&csv_path)?;
        second.stop(false)?;
        let differences: Vec<Value> = (0..before.len().max(after.len()))
            .filter(|offset| before.get(*offset) != after.get(*offset))
            .take(8)
            .map(|offset| {
                json!({
                    "offset":offset, "expected":before.get(offset), "observed":after.get(offset)
                })
            })
            .collect();
        Ok(json!({"state":job["state"], "byte_differences":differences}))
    }
}

#[test]
fn retains_a_completed_timeline_csv_byte_identical_across_restart() {
    assert_eq!(
        RetainedCsv::new("perpendicular-crossing")
            .observed()
            .expect("restart a real service over a completed timeline Project"),
        json!({"state":"succeeded", "byte_differences":[]}),
        "the completed Job's entire CSV must remain byte-identical after a server restart",
    );
}

#[test]
fn rejects_unregistered_work_claiming_the_current_boot() {
    assert_eq!(
        DamagedArchive::new("current_boot", Value::Null, false)
            .problem()
            .expect("open impossible boot metadata")["detail"],
        json!("unregistered project contains a job from this boot"),
        "historical boot identities must not create queued work that cannot execute"
    );
}
#[test]
fn rejects_unknown_job_store_files_without_deleting_them() {
    assert_eq!(
        DamagedArchive::new("unknown_file", Value::Null, false)
            .problem()
            .expect("open unknown owned fixture record")["detail"],
        json!("unknown file in project job store"),
        "unknown store entries must fail visibly rather than become plausible jobs"
    );
}
#[test]
fn rejects_a_job_record_whose_uuid_differs_from_its_filename() {
    assert_eq!(
        DamagedArchive::new("/id", json!("b4cb2612-b19b-4d8a-87b5-b3d74bbf93f2"), false)
            .problem()
            .expect("open mismatched historical ID")["detail"],
        json!("job record ID differs from filename"),
        "a record cannot substitute another historical UUID"
    );
}
#[test]
fn conceals_foreign_records_even_when_they_occupy_a_local_job_path() {
    assert_eq!(
        DamagedArchive::new("foreign", Value::Null, true)
            .problem()
            .expect("read misplaced historical record")["code"],
        json!("job_not_found"),
        "a foreign project identifier must never leak through a selected project's job route"
    );
}
#[test]
fn rejects_a_corrupt_persisted_progress_count_during_recovery() {
    InterruptedRun::new("corrupt_progress", false)
        .records(|expected, observed| {
            assert_eq!(
                observed, expected,
                "progress corruption must not produce a plausible recovered job"
            )
        })
        .expect("recover a real interrupted record with a corrupt count sidecar");
}

struct MissingIdentity<'a> {
    record: &'a [u8],
}
impl<'a> MissingIdentity<'a> {
    fn new(record: &'a [u8]) -> Self {
        Self { record }
    }
    fn observed<T>(&self, report: impl FnOnce(u16, Option<Value>) -> T) -> Result<T, Failure> {
        let directory = tempfile::tempdir()?;
        let root = directory.path().join("project");
        std::fs::create_dir(&root)?;
        let runtime = directory.path().join("runtime");
        let first = ProcessBoot::new(&runtime, None).launch()?;
        let (_, project) =
            first
                .client()
                .exchange("POST", "/v1/projects", Some(&json!({"root":root})))?;
        let mut record: Value = serde_json::from_slice(self.record)?;
        record["project_id"] = project["id"].clone();
        std::fs::write(
            root.join(".aestra/jobs")
                .join(record["id"].as_str().ok_or("fixture ID missing")?),
            serde_json::to_vec(&record)?,
        )?;
        first.stop(false)?;
        std::fs::remove_file(root.join(".aestra/project.json"))?;
        let second = ProcessBoot::new(&runtime, None).launch()?;
        let (status, _) =
            second
                .client()
                .exchange("POST", "/v1/projects", Some(&json!({"root":root})))?;
        let metadata = match std::fs::read(root.join(".aestra/project.json")) {
            Ok(bytes) => Some(serde_json::from_slice(&bytes)?),
            Err(cause) if cause.kind() == std::io::ErrorKind::NotFound => None,
            Err(cause) => return Err(cause.into()),
        };
        second.stop(false)?;
        Ok(report(status, metadata))
    }
}
#[test]
fn rejects_missing_project_identity_when_run_history_exists() {
    MissingIdentity::new(include_bytes!("../fixtures/persisted-element.json"))
        .observed(|status, _| {
            assert_eq!(
                status, 422,
                "existing run history without identity must fail opening usefully"
            )
        })
        .expect("reopen a normal owned project after identity-file loss");
}
#[test]
fn preserves_identity_loss_evidence_without_assigning_a_replacement_uuid() {
    MissingIdentity::new(include_bytes!("../fixtures/persisted-element.json"))
        .observed(|_, metadata| {
            assert_eq!(
                metadata, None,
                "failed recovery must not overwrite historical identity with a fresh UUID"
            )
        })
        .expect("inspect identity-file absence after failed project activation");
}
