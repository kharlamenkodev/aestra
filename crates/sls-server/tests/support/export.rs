use crate::support::resources::{Boot, OwnedServer, Readiness};
use crate::support::space::{RuntimeSpace, TemporaryStorage};
use serde_json::{Value, json};
use sls_server::{
    EvaluationFailure, EvaluationOutcome, EvaluationProgress, Exchange, Failure, HttpFailure,
    HttpService, JobEvaluation, NumericalEvaluation, Service, Streaming,
};
use std::sync::Arc;
use std::sync::mpsc;
use std::time::{Duration, Instant};

pub(crate) struct RawResponse {
    pub(crate) status: u16,
    pub(crate) body: Vec<u8>,
    pub(crate) content_type: String,
    pub(crate) content_disposition: Option<String>,
    pub(crate) link: Option<String>,
    pub(crate) cache_control: Option<String>,
    pub(crate) request_id: Option<String>,
    pub(crate) transfer_encoding: Option<String>,
}

impl RawResponse {
    pub(crate) fn value(&self) -> Result<Value, Failure> {
        Ok(serde_json::from_slice(&self.body)?)
    }
    pub(crate) fn text(&self) -> Result<&str, Failure> {
        Ok(std::str::from_utf8(&self.body)?)
    }
    pub(crate) fn headers(&self) -> Value {
        json!({
            "content_type":self.content_type,
            "content_disposition":self.content_disposition,
            "link":self.link,
            "cache_control":self.cache_control,
            "request_id":self.request_id
        })
    }
    pub(crate) fn cell(&self, row: usize, key: &str) -> Result<Value, Failure> {
        let rows = self.csv_rows()?;
        rows.as_array()
            .and_then(|rows| rows.get(row))
            .and_then(|row| row.get(key))
            .cloned()
            .ok_or_else(|| format!("CSV column {key} missing").into())
    }
    pub(crate) fn csv_header(&self) -> Result<Value, Failure> {
        let records = CsvTable::new(self.text()?).records()?;
        let header = records.first().ok_or("CSV header missing")?;
        Ok(Value::Array(
            header.iter().cloned().map(Value::String).collect(),
        ))
    }
    pub(crate) fn csv_rows(&self) -> Result<Value, Failure> {
        let records = CsvTable::new(self.text()?).records()?;
        let header = records.first().ok_or("CSV header missing")?;
        let mut rows = Vec::new();
        for record in records.iter().skip(1) {
            if record.len() != header.len() {
                return Err("CSV row width differs from its header".into());
            }
            let mut row = serde_json::Map::new();
            for (name, field) in header.iter().zip(record) {
                let key = name.split_once(" [").map_or(name.as_str(), |(key, _)| key);
                let value = if let Ok(value) = field.parse::<f64>() {
                    json!(value)
                } else {
                    json!(field)
                };
                row.insert(key.to_owned(), value);
            }
            rows.push(Value::Object(row));
        }
        Ok(Value::Array(rows))
    }
}

pub(crate) fn normalized_numbers(value: &Value) -> Value {
    match value {
        Value::Number(number) => number.as_f64().map_or(Value::Null, |value| json!(value)),
        Value::Array(values) => Value::Array(values.iter().map(normalized_numbers).collect()),
        Value::Object(values) => Value::Object(
            values
                .iter()
                .map(|(key, value)| (key.clone(), normalized_numbers(value)))
                .collect(),
        ),
        other => other.clone(),
    }
}

struct CsvTable<'a> {
    text: &'a str,
}
impl<'a> CsvTable<'a> {
    fn new(text: &'a str) -> Self {
        Self { text }
    }
    fn records(&self) -> Result<Vec<Vec<String>>, Failure> {
        let mut records = Vec::new();
        let mut record = Vec::new();
        let mut field = String::new();
        let mut characters = self.text.chars().peekable();
        let mut quoted = false;
        while let Some(character) = characters.next() {
            if quoted {
                if character == '"' {
                    if characters.peek() == Some(&'"') {
                        characters.next();
                        field.push('"');
                    } else {
                        quoted = false;
                    }
                } else {
                    field.push(character);
                }
                continue;
            }
            match character {
                '"' => quoted = true,
                ',' => record.push(std::mem::take(&mut field)),
                '\r' => {
                    if characters.peek() == Some(&'\n') {
                        characters.next();
                    }
                    record.push(std::mem::take(&mut field));
                    records.push(std::mem::take(&mut record));
                }
                '\n' => {
                    record.push(std::mem::take(&mut field));
                    records.push(std::mem::take(&mut record));
                }
                other => field.push(other),
            }
        }
        if !field.is_empty() || !record.is_empty() {
            record.push(field);
            records.push(record);
        }
        Ok(records)
    }
}

struct ExportSession {
    port: u16,
    agent: ureq::Agent,
}
impl ExportSession {
    fn new(port: u16, agent: ureq::Agent) -> Self {
        Self { port, agent }
    }
    fn raw(&self, path: &str) -> Result<RawResponse, Failure> {
        let url = format!("http://127.0.0.1:{}{path}", self.port);
        let mut response = self.agent.get(url).call()?;
        let header = |name: &str| {
            response
                .headers()
                .get(name)
                .and_then(|value| value.to_str().ok())
                .map(str::to_owned)
        };
        let status = response.status().as_u16();
        let content_type = header("Content-Type").ok_or("Content-Type missing")?;
        let content_disposition = header("Content-Disposition");
        let link = header("Link");
        let cache_control = header("Cache-Control");
        let request_id = header("X-Request-Id");
        let transfer_encoding = header("Transfer-Encoding");
        let body = response.body_mut().read_to_vec()?;
        Ok(RawResponse {
            status,
            body,
            content_type,
            content_disposition,
            link,
            cache_control,
            request_id,
            transfer_encoding,
        })
    }
}
impl Exchange for ExportSession {
    fn exchange(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
    ) -> Result<(u16, Value), HttpFailure> {
        let url = format!("http://127.0.0.1:{}{path}", self.port);
        let mut response = match method {
            "GET" => self.agent.get(url).call().map_err(HttpFailure::Transport)?,
            "POST" => self
                .agent
                .post(url)
                .send_json(body.ok_or(HttpFailure::MissingBody)?)
                .map_err(HttpFailure::Transport)?,
            _ => return Err(HttpFailure::UnsupportedMethod),
        };
        Ok((
            response.status().as_u16(),
            response
                .body_mut()
                .read_json()
                .map_err(HttpFailure::Transport)?,
        ))
    }
}

pub(crate) trait ExportObservation {
    fn manifest(&self) -> Result<Value, Failure>;
    fn export(&self, query: &str) -> Result<RawResponse, Failure>;
    fn result(&self) -> Result<Value, Failure>;
}

pub(crate) trait MissingObservation {
    fn manifest(&self) -> Result<(u16, Value), Failure>;
}

pub(crate) struct ExportCase {
    configuration: Value,
}
impl ExportCase {
    pub(crate) fn new(configuration: Value) -> Self {
        Self { configuration }
    }
    pub(crate) fn job(&self) -> Result<ExportJob, Failure> {
        let launched = TestService::new("sls export runtime ", "sls export project ").launch()?;
        let (_, opened) = launched.client.exchange(
            "POST",
            "/v1/projects",
            Some(&json!({"root":launched.project.path()})),
        )?;
        let project_id = opened["id"].as_str().ok_or("project ID missing")?;
        let path = format!("/v1/projects/{project_id}/jobs");
        let (status, admitted) = launched.client.exchange(
            "POST",
            &path,
            Some(&json!({"configuration":self.configuration})),
        )?;
        if status != 202 {
            return Err(format!("job admission failed ({status}): {admitted}").into());
        }
        let id = admitted["id"].as_str().ok_or("admitted ID missing")?;
        Self::await_job(launched, &opened, &path, id)
    }
    pub(crate) fn streamed_job(&self, ticks: &[Value]) -> Result<ExportJob, Failure> {
        let launched = TestService::new("sls export runtime ", "sls export project ").launch()?;
        let (_, opened) = launched.client.exchange(
            "POST",
            "/v1/projects",
            Some(&json!({"root":launched.project.path()})),
        )?;
        let project_id = opened["id"].as_str().ok_or("project ID missing")?;
        let path = format!("/v1/projects/{project_id}/jobs");
        let (status, admitted) = launched.client.exchange(
            "POST",
            &path,
            Some(&json!({"configuration":self.configuration})),
        )?;
        if status != 202 {
            return Err(format!("job admission failed ({status}): {admitted}").into());
        }
        let id = admitted["id"].as_str().ok_or("admitted ID missing")?;
        let mut lines = ticks
            .iter()
            .map(|tick| serde_json::to_string(tick).expect("serialize fixture tick"));
        let declared = u64::try_from(ticks.len())?;
        let (status, completed) = sls_server::HttpClient::new(launched.client.port).stream(
            &format!("{path}/{id}/ticks"),
            declared,
            &mut lines,
        )?;
        if status != 202 {
            return Err(format!("tick streaming failed ({status}): {completed}").into());
        }
        Self::await_job(launched, &opened, &path, id)
    }
    fn await_job(
        launched: LaunchedService,
        opened: &Value,
        path: &str,
        id: &str,
    ) -> Result<ExportJob, Failure> {
        launched.completion.wait_for(id)?;
        // Bounded readiness matching the deep integration-suite classification:
        // large streamed timelines evaluate for longer than one second.
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let (status, job) = launched
                .client
                .exchange("GET", &format!("{path}/{id}"), None)?;
            let terminal = status == 200
                && ["succeeded", "failed", "cancelled"]
                    .contains(&job["state"].as_str().unwrap_or(""));
            if terminal {
                break;
            }
            if Instant::now() >= deadline {
                return Err(format!("job {id} did not reach a terminal state: {job}").into());
            }
        }
        Ok(ExportJob {
            client: launched.client,
            _server: launched.server,
            _project: launched.project,
            project_id: opened["id"]
                .as_str()
                .ok_or("project ID missing")?
                .to_owned(),
            root: opened["root"]
                .as_str()
                .ok_or("project root missing")?
                .to_owned(),
            path: format!("{path}/{id}"),
        })
    }
    pub(crate) fn missing(&self) -> Result<MissingExport, Failure> {
        let launched = TestService::new("sls export runtime ", "sls export project ").launch()?;
        let (_, opened) = launched.client.exchange(
            "POST",
            "/v1/projects",
            Some(&json!({"root":launched.project.path()})),
        )?;
        let project_id = opened["id"].as_str().ok_or("project ID missing")?;
        Ok(MissingExport {
            client: launched.client,
            project_id: project_id.to_owned(),
            _server: launched.server,
            _project: launched.project,
        })
    }
    pub(crate) fn cancelled(&self) -> Result<ExportJob, Failure> {
        let launched =
            TestService::new("sls export runtime ", "sls export project ").launch_gated()?;
        let (_, opened) = launched.client.exchange(
            "POST",
            "/v1/projects",
            Some(&json!({"root":launched.project.path()})),
        )?;
        let project_id = opened["id"].as_str().ok_or("project ID missing")?;
        let path = format!("/v1/projects/{project_id}/jobs");
        let (status, admitted) = launched.client.exchange(
            "POST",
            &path,
            Some(&json!({"configuration":self.configuration})),
        )?;
        if status != 202 {
            return Err(format!("job admission failed ({status}): {admitted}").into());
        }
        launched.started.recv_timeout(Duration::from_secs(30))?;
        let id = admitted["id"].as_str().ok_or("admitted ID missing")?;
        let (status, cancelled) =
            launched
                .client
                .exchange("POST", &format!("{path}/{id}/cancel"), Some(&json!({})))?;
        if status != 202 {
            return Err(format!("cancellation failed ({status}): {cancelled}").into());
        }
        launched.release.send(())?;
        let deadline = Instant::now() + Duration::from_secs(30);
        loop {
            let (status, job) = launched
                .client
                .exchange("GET", &format!("{path}/{id}"), None)?;
            if status == 200 && job["state"] == "cancelled" {
                break;
            }
            if Instant::now() >= deadline {
                return Err(format!("job {id} did not become cancelled: {job}").into());
            }
        }
        Ok(ExportJob {
            client: launched.client,
            _server: launched.server,
            _project: launched.project,
            project_id: project_id.to_owned(),
            root: opened["root"]
                .as_str()
                .ok_or("project root missing")?
                .to_owned(),
            path: format!("{path}/{id}"),
        })
    }
    pub(crate) fn cross_project(&self) -> Result<CrossProjectExport, Failure> {
        let job = self.job()?;
        let other = RuntimeSpace::new("sls export other project ").directory()?;
        let (_, opened) =
            job.client
                .exchange("POST", "/v1/projects", Some(&json!({"root":other.path()})))?;
        let other_project_id = opened["id"].as_str().ok_or("other project ID missing")?;
        let ExportJob {
            client,
            _server,
            _project,
            path,
            ..
        } = job;
        Ok(CrossProjectExport {
            client,
            other_project_id: other_project_id.to_owned(),
            path,
            _server,
            _project,
            _other: other,
        })
    }
}

pub(crate) struct ExportJob {
    client: ExportSession,
    _server: OwnedServer,
    _project: tempfile::TempDir,
    project_id: String,
    root: String,
    path: String,
}
impl ExportJob {
    pub(crate) fn project_id(&self) -> &str {
        &self.project_id
    }
    pub(crate) fn tamper_array_phase_width(&self) -> Result<(), Failure> {
        let id = self.path.rsplit('/').next().ok_or("job ID missing")?;
        let file = std::path::Path::new(&self.root).join(".sls/jobs").join(id);
        let mut record: Value = serde_json::from_slice(&std::fs::read(&file)?)?;
        record["result"]["direct_path_phases_rad"] = json!([[0.0, 0.0]]);
        std::fs::write(&file, serde_json::to_vec(&record)?)?;
        Ok(())
    }
}
impl ExportJob {
    pub(crate) fn manifest_response(&self) -> Result<(u16, Value), Failure> {
        Ok(self
            .client
            .exchange("GET", &format!("{}/manifest", self.path), None)?)
    }
}
impl ExportObservation for ExportJob {
    fn manifest(&self) -> Result<Value, Failure> {
        let (status, manifest) = self.manifest_response()?;
        if status != 200 {
            return Err(format!("manifest failed ({status}): {manifest}").into());
        }
        Ok(manifest)
    }
    fn export(&self, query: &str) -> Result<RawResponse, Failure> {
        self.client.raw(&format!("{}/export{query}", self.path))
    }
    fn result(&self) -> Result<Value, Failure> {
        let (status, result) =
            self.client
                .exchange("GET", &format!("{}/result", self.path), None)?;
        if status != 200 {
            return Err(format!("result failed ({status}): {result}").into());
        }
        Ok(result)
    }
}

pub(crate) struct CrossProjectExport {
    client: ExportSession,
    other_project_id: String,
    path: String,
    _server: OwnedServer,
    _project: tempfile::TempDir,
    _other: tempfile::TempDir,
}
pub(crate) trait CrossProjectObservation {
    fn manifest(&self) -> Result<(u16, Value), Failure>;
}
impl CrossProjectObservation for CrossProjectExport {
    fn manifest(&self) -> Result<(u16, Value), Failure> {
        let id = self.path.rsplit('/').next().ok_or("job ID missing")?;
        Ok(self.client.exchange(
            "GET",
            &format!("/v1/projects/{}/jobs/{id}/manifest", self.other_project_id),
            None,
        )?)
    }
}

pub(crate) struct MissingExport {
    client: ExportSession,
    project_id: String,
    _server: OwnedServer,
    _project: tempfile::TempDir,
}
impl MissingObservation for MissingExport {
    fn manifest(&self) -> Result<(u16, Value), Failure> {
        let id = uuid::Uuid::new_v4();
        let (status, problem) = self.client.exchange(
            "GET",
            &format!("/v1/projects/{}/jobs/{id}/manifest", self.project_id),
            None,
        )?;
        Ok((status, problem))
    }
}

struct TestService {
    runtime_prefix: &'static str,
    project_prefix: &'static str,
}
impl TestService {
    fn new(runtime_prefix: &'static str, project_prefix: &'static str) -> Self {
        Self {
            runtime_prefix,
            project_prefix,
        }
    }
    fn launch(&self) -> Result<LaunchedService, Failure> {
        let runtime = RuntimeSpace::new(self.runtime_prefix).directory()?;
        let project = RuntimeSpace::new(self.project_prefix).directory()?;
        let path = runtime.path().to_owned();
        let (sender, receiver) = mpsc::channel();
        let (completion_sender, completion) = mpsc::channel();
        let evaluation = Arc::new(NotifiedEvaluation::new(
            completion_sender,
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
        // The deep integration-suite budget: exporting a large streamed timeline
        // evaluates and transfers for longer than one second.
        let agent = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(10)))
            .http_status_as_error(false)
            .build()
            .new_agent();
        let client = ExportSession::new(server.record()?.port, agent);
        Ok(LaunchedService {
            server,
            project,
            client,
            completion: Completion::new(completion),
        })
    }
    fn launch_gated(&self) -> Result<GatedService, Failure> {
        let runtime = RuntimeSpace::new(self.runtime_prefix).directory()?;
        let project = RuntimeSpace::new(self.project_prefix).directory()?;
        let path = runtime.path().to_owned();
        let (sender, receiver) = mpsc::channel();
        let (started_sender, started) = mpsc::channel();
        let (release, release_receiver) = mpsc::channel();
        let evaluation = Arc::new(GatedEvaluation::new(
            started_sender,
            release_receiver,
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
        // The deep integration-suite budget: exporting a large streamed timeline
        // evaluates and transfers for longer than one second.
        let agent = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(10)))
            .http_status_as_error(false)
            .build()
            .new_agent();
        let client = ExportSession::new(server.record()?.port, agent);
        Ok(GatedService {
            server,
            project,
            client,
            started,
            release,
        })
    }
}

struct GatedService {
    server: OwnedServer,
    project: tempfile::TempDir,
    client: ExportSession,
    started: mpsc::Receiver<()>,
    release: mpsc::Sender<()>,
}

struct GatedEvaluation {
    started: mpsc::Sender<()>,
    release: std::sync::Mutex<mpsc::Receiver<()>>,
    numerical: NumericalEvaluation<'static>,
}
impl GatedEvaluation {
    fn new(
        started: mpsc::Sender<()>,
        release: mpsc::Receiver<()>,
        numerical: NumericalEvaluation<'static>,
    ) -> Self {
        Self {
            started,
            release: std::sync::Mutex::new(release),
            numerical,
        }
    }
}
impl JobEvaluation for GatedEvaluation {
    fn evaluate(
        &self,
        job: &Value,
        directory: &std::path::Path,
        progress: &dyn EvaluationProgress,
    ) -> Result<EvaluationOutcome, EvaluationFailure> {
        self.started
            .send(())
            .map_err(|cause| EvaluationFailure::Runtime(cause.into()))?;
        let release = self
            .release
            .lock()
            .map_err(|cause| EvaluationFailure::Runtime(cause.to_string().into()))?;
        release
            .recv_timeout(Duration::from_secs(30))
            .map_err(|cause| EvaluationFailure::Runtime(cause.into()))?;
        self.numerical.evaluate(job, directory, progress)
    }
}

struct LaunchedService {
    server: OwnedServer,
    project: tempfile::TempDir,
    client: ExportSession,
    completion: Completion,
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
        // Bounded readiness matching the deep integration-suite classification:
        // large streamed timelines evaluate for longer than one second.
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if self
                .receiver
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))?
                == id
            {
                return Ok(());
            }
        }
    }
}
