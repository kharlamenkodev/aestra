use aestra_server::{
    Exchange, Failure, HttpClient, LocalService, Raw, ServiceLocation, ServiceRecord,
};
use serde_json::Value;
use std::path::Path;

/// Service discovery-and-startup contract for online commands.
pub trait Connect {
    /// Resolve the shared service record, starting the server when absent.
    fn record(&self) -> Result<ServiceRecord, Failure>;
}

/// The shared loopback service reached through per-user runtime discovery.
pub struct OnlineService<'a> {
    runtime: &'a Path,
    executable: &'a Path,
}

impl<'a> OnlineService<'a> {
    /// Bind the runtime location and host executable without contacting them.
    pub fn new(runtime: &'a Path, executable: &'a Path) -> Self {
        Self {
            runtime,
            executable,
        }
    }
}

impl Connect for OnlineService<'_> {
    fn record(&self) -> Result<ServiceRecord, Failure> {
        LocalService::new(self.runtime, self.executable).connect()
    }
}

/// Service identity access contract consumed by the status command.
pub trait ServerInfo {
    /// The served `GET /v1/server` document, verbatim.
    fn info(&self) -> Result<Value, Failure>;
}

/// The service identity of one discovered loopback listener.
pub struct RemoteServer {
    port: u16,
}

impl RemoteServer {
    /// Bind the listener port without contacting it.
    pub fn new(port: u16) -> Self {
        Self { port }
    }
}

impl ServerInfo for RemoteServer {
    fn info(&self) -> Result<Value, Failure> {
        let (status, body) = HttpClient::new(self.port).exchange("GET", "/v1/server", None)?;
        if status != 200 {
            return Err(format!("server info request failed ({status}): {body}").into());
        }
        Ok(body)
    }
}

/// One cataloged scenario: the typed metadata contract plus the verbatim
/// served record, so machine output never loses fields this client does not
/// model.
#[derive(Clone, Debug, PartialEq)]
pub struct Scenario {
    /// Stable catalog slug.
    pub id: String,
    /// Human-readable catalog label.
    pub label: String,
    /// One-sentence catalog description.
    pub description: String,
    /// Catalog tags.
    pub tags: Vec<String>,
    /// Number of evaluated ticks.
    pub tick_count: u64,
    /// Number of user equipment (UE) nodes.
    pub ue_count: u64,
    /// The verbatim served record, including unmodeled fields.
    pub record: Value,
}

/// The metadata fields of one served catalog entry, decoded at the
/// serialization boundary; unmodeled fields stay only in the raw record.
#[derive(serde::Deserialize)]
struct ScenarioMetadata {
    id: String,
    label: String,
    description: String,
    tags: Vec<String>,
    tick_count: u64,
    ue_count: u64,
}

/// Scenario catalog access contract consumed by catalog commands.
pub trait Catalog {
    /// The served scenario catalog in server order.
    fn scenarios(&self) -> Result<Vec<Scenario>, Failure>;
}

/// The scenario catalog of one discovered loopback listener.
pub struct RemoteCatalog {
    port: u16,
}

impl RemoteCatalog {
    /// Bind the listener port without contacting it.
    pub fn new(port: u16) -> Self {
        Self { port }
    }
}

impl Catalog for RemoteCatalog {
    fn scenarios(&self) -> Result<Vec<Scenario>, Failure> {
        let (status, body) = HttpClient::new(self.port).exchange("GET", "/v1/scenarios", None)?;
        if status != 200 {
            return Err(format!("scenario catalog request failed ({status}): {body}").into());
        }
        let items = body
            .as_array()
            .ok_or("scenario catalog response must be a JSON array")?;
        items
            .iter()
            .map(|record| CatalogEntry::new(record).scenario())
            .collect()
    }
}

/// One raw served catalog record bound for decoding.
struct CatalogEntry<'a> {
    record: &'a Value,
}

impl<'a> CatalogEntry<'a> {
    /// Bind the served record without decoding it.
    fn new(record: &'a Value) -> Self {
        Self { record }
    }

    fn scenario(&self) -> Result<Scenario, Failure> {
        let metadata: ScenarioMetadata = serde_json::from_value(self.record.clone())
            .map_err(|cause| CatalogDecodeError { cause })?;
        Ok(Scenario {
            id: metadata.id,
            label: metadata.label,
            description: metadata.description,
            tags: metadata.tags,
            tick_count: metadata.tick_count,
            ue_count: metadata.ue_count,
            record: self.record.clone(),
        })
    }
}

/// Project registration contract consumed by project-scoped online commands.
pub trait Projects {
    /// Idempotently open the project rooted at the path, returning its id.
    fn open(&self, root: &Path) -> Result<String, Failure>;
}

/// The project registry of one discovered loopback listener.
pub struct RemoteProjects {
    port: u16,
}

impl RemoteProjects {
    /// Bind the listener port without contacting it.
    pub fn new(port: u16) -> Self {
        Self { port }
    }
}

impl Projects for RemoteProjects {
    fn open(&self, root: &Path) -> Result<String, Failure> {
        let root = root.to_str().ok_or("project root must be UTF-8")?;
        let (status, body) = HttpClient::new(self.port).exchange(
            "POST",
            "/v1/projects",
            Some(&serde_json::json!({ "root": root })),
        )?;
        if status != 200 && status != 201 {
            return Err(format!("project open request failed ({status}): {body}").into());
        }
        body["id"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| "project open response carries no id".into())
    }
}

/// The lifecycle states of one served job record.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JobState {
    /// Admitted and waiting for the worker.
    Queued,
    /// Under evaluation.
    Running,
    /// Completed successfully.
    Succeeded,
    /// Terminated by an evaluation failure.
    Failed,
    /// Cancelled before completion.
    Cancelled,
}

impl std::fmt::Display for JobState {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        output.write_str(match self {
            JobState::Queued => "queued",
            JobState::Running => "running",
            JobState::Succeeded => "succeeded",
            JobState::Failed => "failed",
            JobState::Cancelled => "cancelled",
        })
    }
}

/// One observed job: the typed lifecycle contract plus the verbatim served
/// record, so machine output never loses fields this client does not model.
#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    /// Immutable job id.
    pub id: String,
    /// Observed lifecycle state.
    pub state: JobState,
    /// Evaluation points completed so far.
    pub completed: u64,
    /// Total evaluation points of the job.
    pub total: u64,
    /// The served failure message when the job carries one.
    pub error: Option<String>,
    /// The served admission timestamp.
    pub created_at: String,
    /// The served evaluation start timestamp when the job has started.
    pub started_at: Option<String>,
    /// The served terminal timestamp when the job has finished.
    pub finished_at: Option<String>,
    /// The served scenario label when the record carries one.
    pub label: Option<String>,
    /// The verbatim served record, including unmodeled fields.
    pub record: Value,
}

/// The lifecycle fields of one served job record, decoded at the
/// serialization boundary; unmodeled fields stay only in the raw record.
#[derive(serde::Deserialize)]
struct JobMetadata {
    id: String,
    state: JobState,
    progress: PointProgress,
    error: Option<JobError>,
    created_at: String,
    started_at: Option<String>,
    finished_at: Option<String>,
    scenario_label: Option<String>,
}

#[derive(serde::Deserialize)]
struct PointProgress {
    completed_points: u64,
    total_points: u64,
}

#[derive(serde::Deserialize)]
struct JobError {
    message: String,
}

/// Job launch and observation contract consumed by run and attach commands.
pub trait Jobs {
    /// Admit and launch the scenario, returning the admitted job.
    fn launch(&self, project: &str, scenario: &str) -> Result<Job, Failure>;
    /// The job's current served record.
    fn job(&self, project: &str, job: &str) -> Result<Job, Failure>;
    /// Every served job of the project in server order, following pagination
    /// and optionally narrowed to one lifecycle state.
    fn list(&self, project: &str, state: Option<&str>) -> Result<Vec<Job>, Failure>;
    /// Cancel the job, returning the served post-cancellation record. A
    /// running job may remain `running` with its cancellation requested; the
    /// returned record is the server's answer, never a fabricated state.
    fn cancel(&self, project: &str, job: &str) -> Result<Job, Failure>;
}

/// The job store of one discovered loopback listener.
pub struct RemoteJobs {
    port: u16,
}

impl RemoteJobs {
    /// Bind the listener port without contacting it.
    pub fn new(port: u16) -> Self {
        Self { port }
    }
}

impl Jobs for RemoteJobs {
    fn launch(&self, project: &str, scenario: &str) -> Result<Job, Failure> {
        let (status, body) = HttpClient::new(self.port).exchange(
            "POST",
            &format!("/v1/projects/{project}/scenarios/{scenario}/jobs"),
            Some(&serde_json::json!({})),
        )?;
        if status != 202 {
            return Err(format!("job launch request failed ({status}): {body}").into());
        }
        JobEntry::new(&body).job()
    }

    fn job(&self, project: &str, job: &str) -> Result<Job, Failure> {
        let (status, bytes) =
            HttpClient::new(self.port).raw(&format!("/v1/projects/{project}/jobs/{job}"))?;
        let body: Value = serde_json::from_slice(&bytes)?;
        if status != 200 {
            return Err(format!("job status request failed ({status}): {body}").into());
        }
        JobEntry::new(&body).job()
    }

    fn list(&self, project: &str, state: Option<&str>) -> Result<Vec<Job>, Failure> {
        let mut jobs = Vec::new();
        let mut visited = std::collections::BTreeSet::new();
        let mut cursor: Option<String> = None;
        loop {
            let mut parameters: Vec<String> = Vec::new();
            if let Some(state) = state {
                parameters.push(format!("state={}", QueryValue::new(state).encoded()));
            }
            if let Some(cursor) = &cursor {
                parameters.push(format!("cursor={}", QueryValue::new(cursor).encoded()));
            }
            let mut path = format!("/v1/projects/{project}/jobs");
            if !parameters.is_empty() {
                path = format!("{path}?{}", parameters.join("&"));
            }
            let (status, body) = HttpClient::new(self.port).exchange("GET", &path, None)?;
            if status != 200 {
                return Err(format!("job listing request failed ({status}): {body}").into());
            }
            let page: JobPage =
                serde_json::from_value(body).map_err(|cause| ListingDecodeError { cause })?;
            for record in &page.items {
                jobs.push(JobEntry::new(record).job()?);
            }
            match page.next_cursor {
                None => return Ok(jobs),
                Some(next) => {
                    if !visited.insert(next.clone()) {
                        return Err(format!("job listing repeated cursor {next}").into());
                    }
                    cursor = Some(next);
                }
            }
        }
    }

    fn cancel(&self, project: &str, job: &str) -> Result<Job, Failure> {
        let (status, body) = HttpClient::new(self.port).exchange(
            "POST",
            &format!("/v1/projects/{project}/jobs/{job}/cancel"),
            Some(&serde_json::json!({})),
        )?;
        if status != 200 && status != 202 {
            return Err(format!("job cancellation request failed ({status}): {body}").into());
        }
        JobEntry::new(&body).job()
    }
}

/// The served pagination envelope of one job listing page.
#[derive(serde::Deserialize)]
struct JobPage {
    items: Vec<Value>,
    next_cursor: Option<String>,
}

/// One query parameter value bound for percent-encoding at the request
/// boundary.
struct QueryValue<'a> {
    raw: &'a str,
}

impl<'a> QueryValue<'a> {
    /// Bind the raw parameter value without encoding it.
    fn new(raw: &'a str) -> Self {
        Self { raw }
    }

    fn encoded(&self) -> String {
        let mut encoded = String::new();
        for byte in self.raw.bytes() {
            match byte {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                    encoded.push(char::from(byte));
                }
                _ => encoded.push_str(&format!("%{byte:02X}")),
            }
        }
        encoded
    }
}

/// One raw served job record bound for decoding.
struct JobEntry<'a> {
    record: &'a Value,
}

impl<'a> JobEntry<'a> {
    /// Bind the served record without decoding it.
    fn new(record: &'a Value) -> Self {
        Self { record }
    }

    fn job(&self) -> Result<Job, Failure> {
        let metadata: JobMetadata = serde_json::from_value(self.record.clone())
            .map_err(|cause| JobDecodeError { cause })?;
        Ok(Job {
            id: metadata.id,
            state: metadata.state,
            completed: metadata.progress.completed_points,
            total: metadata.progress.total_points,
            error: metadata.error.map(|error| error.message),
            created_at: metadata.created_at,
            started_at: metadata.started_at,
            finished_at: metadata.finished_at,
            label: metadata.scenario_label,
            record: self.record.clone(),
        })
    }
}

/// A malformed job record: the decode cause is preserved without
/// discarding the served document.
#[derive(Debug)]
struct JobDecodeError {
    cause: serde_json::Error,
}
impl std::fmt::Display for JobDecodeError {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(output, "job record is malformed: {}", self.cause)
    }
}
impl std::error::Error for JobDecodeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.cause)
    }
}

/// A malformed job listing page: the decode cause is preserved without
/// discarding the served document.
#[derive(Debug)]
struct ListingDecodeError {
    cause: serde_json::Error,
}
impl std::fmt::Display for ListingDecodeError {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(output, "job listing page is malformed: {}", self.cause)
    }
}
impl std::error::Error for ListingDecodeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.cause)
    }
}

/// A malformed catalog entry: the decode cause is preserved without
/// discarding the served document.
#[derive(Debug)]
struct CatalogDecodeError {
    cause: serde_json::Error,
}
impl std::fmt::Display for CatalogDecodeError {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            output,
            "scenario catalog entry is malformed: {}",
            self.cause
        )
    }
}
impl std::error::Error for CatalogDecodeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.cause)
    }
}
