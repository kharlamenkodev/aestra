use super::session::HttpSession;
use super::space::{RuntimeSpace, TemporaryStorage};
use super::{Boot, OwnedServer, Readiness};
#[path = "terminal.rs"]
pub(super) mod terminal;
use serde_json::{Value, json};
use sls_server::{
    EvaluationFailure, EvaluationOutcome, EvaluationProgress, Exchange, Failure, HttpService,
    JobEvaluation, NumericalEvaluation, Service,
};
use std::sync::Arc;
use std::sync::mpsc;
use terminal::{TerminalJob, TerminalObservation};

pub trait EndpointObservation {
    fn admission(&self) -> Result<(u16, Value), Failure>;
    fn terminal(&self) -> Result<Value, Failure>;
    fn result(&self) -> Result<Value, Failure>;
    fn replay<T>(
        &self,
        field: &str,
        report: impl FnOnce(&Value, &Value) -> T,
    ) -> Result<T, Failure>;
}
pub struct EndpointCase {
    configuration: Value,
}
impl EndpointCase {
    pub fn new(configuration: Value) -> Self {
        Self { configuration }
    }
    fn submission(&self) -> Result<SubmittedJob, Failure> {
        let runtime = RuntimeSpace::new("sls endpoint runtime ").directory()?;
        let project = RuntimeSpace::new("sls endpoint project ").directory()?;
        let path = runtime.path().to_owned();
        let (sender, receiver) = mpsc::channel();
        let (complete, completion) = mpsc::channel();
        let evaluation = Arc::new(NotifiedEvaluation::new(
            complete,
            NumericalEvaluation::bundled(env!("CARGO_PKG_VERSION"))
                .expect("parse the bundled scenarios"),
        ));
        let home = tempfile::tempdir()?;
        let home_path = home.path().to_owned();
        let thread = std::thread::spawn(move || {
            HttpService::with_evaluation(&path, evaluation, &sls_ui::StaticAssets, &home_path)
                .serve(&mut Readiness::new(sender))
        });
        let server = OwnedServer::new(runtime, home, thread, receiver);
        let agent = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .timeout_global(Some(std::time::Duration::from_secs(30)))
            .http_status_as_error(false)
            .build()
            .new_agent();
        let client = HttpSession::new(server.record()?.port, agent);
        let (_, opened) = client.exchange(
            "POST",
            "/v1/projects",
            Some(&json!({"root":project.path()})),
        )?;
        let id = opened["id"].as_str().ok_or("project ID missing")?;
        let path = format!("/v1/projects/{id}/jobs");
        let admission = client.exchange(
            "POST",
            &path,
            Some(&json!({"configuration":self.configuration})),
        )?;
        Ok(SubmittedJob::new(
            server,
            project,
            client,
            path,
            admission,
            Completion::new(completion),
        ))
    }
}
impl EndpointObservation for EndpointCase {
    fn admission(&self) -> Result<(u16, Value), Failure> {
        Ok(self.submission()?.admission)
    }
    fn terminal(&self) -> Result<Value, Failure> {
        self.submission()?.terminal()
    }
    fn result(&self) -> Result<Value, Failure> {
        self.submission()?.result()
    }
    fn replay<T>(
        &self,
        field: &str,
        report: impl FnOnce(&Value, &Value) -> T,
    ) -> Result<T, Failure> {
        let submitted = self.submission()?;
        let terminal = submitted.terminal()?;
        let (_, first) = &submitted.admission;
        let (before, after) = match field {
            "snapshot" => (&first["configuration"], terminal["configuration"].clone()),
            "provenance" => (&first["provenance"], terminal["provenance"].clone()),
            field => {
                let property = match field {
                    "replayed_configuration" => "configuration",
                    "replayed_provenance" => "provenance",
                    "replayed_result" => "result",
                    _ => return Err(format!("unknown replay contract {field}").into()),
                };
                let (_, second) = submitted.client.exchange(
                    "POST",
                    &submitted.path,
                    Some(&json!({"configuration":first["configuration"]})),
                )?;
                let id = second["id"].as_str().ok_or("replayed ID missing")?;
                submitted.completion.wait_for(id)?;
                let repeated =
                    TerminalJob::new(&submitted.client, &format!("{}/{id}", submitted.path))
                        .terminal()?;
                (&terminal[property], repeated[property].clone())
            }
        };
        Ok(report(before, &after))
    }
}
struct SubmittedJob {
    client: HttpSession,
    _server: OwnedServer,
    _project: tempfile::TempDir,
    path: String,
    admission: (u16, Value),
    completion: Completion,
}
impl SubmittedJob {
    fn new(
        server: OwnedServer,
        project: tempfile::TempDir,
        client: HttpSession,
        path: String,
        admission: (u16, Value),
        completion: Completion,
    ) -> Self {
        Self {
            client,
            _server: server,
            _project: project,
            path,
            admission,
            completion,
        }
    }
    fn terminal(&self) -> Result<Value, Failure> {
        let id = self.admission.1["id"]
            .as_str()
            .ok_or("admitted ID missing")?;
        self.completion.wait_for(id)?;
        TerminalJob::new(&self.client, &format!("{}/{id}", self.path)).terminal()
    }
    /// The completed observation of this job, composed from the immutable job
    /// record: results are no longer served over HTTP, so the record itself is
    /// the only public result surface.
    fn result(&self) -> Result<Value, Failure> {
        let id = self.admission.1["id"]
            .as_str()
            .ok_or("admitted ID missing")?;
        self.completion.wait_for(id)?;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        loop {
            let (status, job) =
                self.client
                    .exchange("GET", &format!("{}/{id}", self.path), None)?;
            if status != 200 {
                return Err(format!("job record response {status}: {job}").into());
            }
            match job["state"].as_str() {
                Some("succeeded") => {
                    return Ok(json!({
                        "job_id": job["id"],
                        "configuration": job["configuration"],
                        "provenance": job["provenance"],
                        "observation": job["result"],
                    }));
                }
                Some("queued") | Some("running") => {
                    if std::time::Instant::now() >= deadline {
                        return Err(format!("job did not reach a terminal state: {job}").into());
                    }
                }
                Some(state) => {
                    return Err(format!("job has no successful result in state {state}").into());
                }
                None => return Err("job record state missing".into()),
            }
        }
    }
}

struct NotifiedEvaluation {
    complete: mpsc::Sender<String>,
    numerical: NumericalEvaluation<'static>,
}
impl NotifiedEvaluation {
    fn new(complete: mpsc::Sender<String>, numerical: NumericalEvaluation<'static>) -> Self {
        Self {
            complete,
            numerical,
        }
    }
}
impl JobEvaluation for NotifiedEvaluation {
    fn evaluate(
        &self,
        job: &Value,
        directory: &std::path::Path,
        progress: &dyn EvaluationProgress,
    ) -> Result<EvaluationOutcome, EvaluationFailure> {
        let outcome = self.numerical.evaluate(job, directory, progress);
        self.complete
            .send(
                job["id"]
                    .as_str()
                    .ok_or_else(|| EvaluationFailure::Runtime("job ID missing".into()))?
                    .to_owned(),
            )
            .map_err(|cause| EvaluationFailure::Runtime(cause.into()))?;
        outcome
    }
}
struct Completion {
    receiver: mpsc::Receiver<String>,
}
impl Completion {
    fn new(receiver: mpsc::Receiver<String>) -> Self {
        Self { receiver }
    }
    fn wait_for(&self, id: &str) -> Result<(), Failure> {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        loop {
            if self
                .receiver
                .recv_timeout(deadline.saturating_duration_since(std::time::Instant::now()))?
                == id
            {
                return Ok(());
            }
        }
    }
}
