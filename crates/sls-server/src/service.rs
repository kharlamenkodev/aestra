use crate::archive::{ProjectStore, Projects};
use crate::discovery::{BootCleanup, BootDirectory, RuntimeDirectory, RuntimeStorage};
use crate::executor::{Queue, Worker, WorkerLifetime, WorkerSession};
use crate::export::{
    ConfigurationHash, Csv, CsvEncoding, Exporting, Fingerprinting, Manifest, Rendering, Selecting,
    StreamedRowBytes, StreamingRows, TimelineTable,
};
use crate::fs::{DirectoryListing, LocalLister};
use crate::jobs::{
    AdmissionError, JobLifecycle, JobReadError, JobRecords, JobState, Jobs, TickAdmission,
    TickCompletionError,
};
use crate::port::{PortPolicy, PortResolution};
use crate::record_schema::ObservationSchemas;
use crate::scenario::{ParsedScenarios, ScenarioCatalog, ScenarioMetadata};
use crate::tick_store::{StreamedTicks, TickRejection, TickStore};
use crate::workload::FrameContract;
use crate::{Failure, ServiceRecord};
use serde::Deserialize;
use serde_json::{Value, json};
use sls_ui::AssetSource;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tiny_http::{Header, Request, Response};
use uuid::Uuid;

/// Foreground service lifetime behavior.
pub trait Service {
    /// Listen on the resolved loopback port, publish readiness, and serve until explicit shutdown.
    fn serve(&self, readiness: &mut dyn Write) -> Result<(), Failure>;
}

/// A service bound to a private runtime directory.
pub struct HttpService<'a> {
    directory: &'a Path,
    web: &'a dyn AssetSource,
    home: &'a Path,
    evaluation: Option<Arc<dyn crate::JobEvaluation>>,
    version: &'static str,
    env: Option<std::ffi::OsString>,
}

impl<'a> HttpService<'a> {
    /// Bind runtime storage without creating it or opening sockets. `serve`
    /// parses the bundled scenario catalog once and shares the parsed set
    /// between the routing layer and the worker's numerical evaluation.
    pub fn new(directory: &'a Path, web: &'a dyn AssetSource, home: &'a Path) -> Self {
        Self::binding(directory, None, web, home, None, env!("CARGO_PKG_VERSION"))
    }
    /// Bind an owned evaluation collaborator; it uses the same worker and public API.
    pub fn with_evaluation(
        directory: &'a Path,
        evaluation: Arc<dyn crate::JobEvaluation>,
        web: &'a dyn AssetSource,
        home: &'a Path,
    ) -> Self {
        Self::binding(directory, None, web, home, Some(evaluation), "")
    }
    /// Bind an environment-supplied port override without reading the environment;
    /// the value is consulted only when `serve` resolves the port.
    pub fn with_port(
        directory: &'a Path,
        env: Option<std::ffi::OsString>,
        web: &'a dyn AssetSource,
        home: &'a Path,
    ) -> Self {
        Self::binding(directory, env, web, home, None, env!("CARGO_PKG_VERSION"))
    }

    fn binding(
        directory: &'a Path,
        env: Option<std::ffi::OsString>,
        web: &'a dyn AssetSource,
        home: &'a Path,
        evaluation: Option<Arc<dyn crate::JobEvaluation>>,
        version: &'static str,
    ) -> Self {
        Self {
            directory,
            web,
            home,
            evaluation,
            version,
            env,
        }
    }
}

impl Service for HttpService<'_> {
    fn serve(&self, readiness: &mut dyn Write) -> Result<(), Failure> {
        let runtime = RuntimeDirectory::new(self.directory);
        runtime.prepare()?;
        let lease = runtime.lock("service.lock")?;
        lease.try_lock()?;
        runtime.reclaim()?;
        let port =
            PortPolicy::new(self.env.as_deref(), &self.directory.join("server.toml")).port()?;
        let socket =
            std::net::TcpListener::bind(("127.0.0.1", port)).map_err(|error| -> Failure {
                format!(
                    "cannot bind 127.0.0.1:{port}: {error}; change the port in {} or SLS_PORT",
                    self.directory.join("server.toml").display()
                )
                .into()
            })?;
        rustix::net::sockopt::set_tcp_nodelay(&socket, true)?;
        let listener = tiny_http::Server::from_listener(socket, None)?;
        let record = ServiceRecord {
            api_major: 1,
            pid: Some(std::process::id()),
            server_id: Uuid::new_v4(),
            port: listener
                .server_addr()
                .to_ip()
                .ok_or("listener must be TCP")?
                .port(),
        };
        let projects = self
            .directory
            .join(format!("projects-{}", record.server_id));
        std::fs::create_dir(&projects)?;
        let record_path = self.directory.join("server.json");
        let _publication = Publication::new(record_path.clone(), projects.clone());
        let serialized = serde_json::to_vec(&record)?;
        let pending = self.directory.join("server.pending");
        std::fs::write(&pending, &serialized)?;
        std::fs::rename(pending, &record_path)?;
        let schema = Arc::new(serde_json::from_str(include_str!(
            "../../../docs/api/persisted-observations-v1.json"
        ))?);
        let mut leases = Vec::new();
        let scenarios = ScenarioCatalog::bundled().parse()?;
        let evaluation = match &self.evaluation {
            Some(evaluation) => Arc::clone(evaluation),
            None => Arc::new(crate::NumericalEvaluation::with_scenarios(
                self.version,
                Arc::clone(&scenarios),
            )),
        };
        let worker = Worker::new(evaluation, Arc::clone(&schema)).launch()?;
        let context = RouteContext {
            schema: &schema,
            web: self.web,
            home: self.home,
            scenarios: &scenarios,
        };
        readiness.write_all(&serialized)?;
        readiness.write_all(b"\n")?;
        readiness.flush()?;
        let mut routes = Routes::new(&record, &projects, &worker, &mut leases, &context);
        loop {
            worker.healthy()?;
            let Some(mut request) = listener.recv_timeout(std::time::Duration::from_millis(10))?
            else {
                continue;
            };
            let reply = routes.reply(&mut request);
            let shutdown = reply.shutdown;
            let delivery = reply.send(request);
            match delivery? {
                Delivery::Accepted => {}
                Delivery::PeerClosed(error) => eprintln!("HTTP response peer closed: {error}"),
                Delivery::BodyFault(error) => {
                    eprintln!("HTTP response body aborted: {error}")
                }
            }
            if shutdown {
                break;
            }
        }
        Ok(())
    }
}

struct Publication {
    record: PathBuf,
    projects: PathBuf,
}

impl Publication {
    fn new(record: PathBuf, projects: PathBuf) -> Self {
        Self { record, projects }
    }
}

impl Drop for Publication {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.record);
        if let Err(cause) = BootDirectory::new(&self.projects).reclaim() {
            eprintln!("boot index cleanup: {cause}");
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OpenProject {
    root: String,
}

trait Routing {
    fn reply(&mut self, request: &mut Request) -> Reply;
}

struct Routes<'a> {
    record: &'a ServiceRecord,
    projects: &'a Path,
    worker: &'a WorkerSession,
    leases: &'a mut Vec<std::fs::File>,
    context: &'a RouteContext<'a>,
}

/// Immutable routing dependencies shared by all requests.
struct RouteContext<'a> {
    schema: &'a ObservationSchemas,
    web: &'a dyn AssetSource,
    home: &'a Path,
    scenarios: &'a ParsedScenarios,
}

impl<'a> Routes<'a> {
    fn new(
        record: &'a ServiceRecord,
        projects: &'a Path,
        worker: &'a WorkerSession,
        leases: &'a mut Vec<std::fs::File>,
        context: &'a RouteContext<'a>,
    ) -> Self {
        Self {
            record,
            projects,
            worker,
            leases,
            context,
        }
    }
}

struct JsonBody<'a> {
    request: &'a mut Request,
}
impl<'a> JsonBody<'a> {
    fn new(request: &'a mut Request) -> Self {
        Self { request }
    }
}
trait JsonInput {
    fn json(&mut self) -> Result<Value, Reply>;
}
impl JsonInput for JsonBody<'_> {
    fn json(&mut self) -> Result<Value, Reply> {
        let content_type = self
            .request
            .headers()
            .iter()
            .find(|header| header.field.equiv("Content-Type"))
            .map(|header| header.value.as_str().split(';').next().unwrap_or("").trim());
        if content_type != Some("application/json") {
            return Err(Problem::new(415, "json_required", "Use application/json").reply());
        }
        if self.request.body_length().is_none_or(|size| size > 65536) {
            return Err(Problem::new(
                413,
                "request_too_large",
                "A Content-Length of at most 65536 is required",
            )
            .reply());
        }
        let mut body = Vec::new();
        self.request
            .as_reader()
            .take(65537)
            .read_to_end(&mut body)
            .map_err(|error| Problem::new(400, "invalid_json", &error.to_string()).reply())?;
        serde_json::from_slice(&body)
            .map_err(|error| Problem::new(400, "invalid_json", &error.to_string()).reply())
    }
}

struct EmptyJobs<'a> {
    query: &'a str,
}
impl<'a> EmptyJobs<'a> {
    fn new(query: &'a str) -> Self {
        Self { query }
    }
}
trait JobListing {
    fn reply(&self) -> Reply;
}
impl JobListing for EmptyJobs<'_> {
    fn reply(&self) -> Reply {
        for item in self.query.split('&').filter(|item| !item.is_empty()) {
            let Some((key, value)) = item.split_once('=') else {
                return Problem::new(400, "invalid_query", "Expected key=value").reply();
            };
            let valid = match key {
                "limit" => value
                    .parse::<u16>()
                    .is_ok_and(|value| (1..=1000).contains(&value)),
                "state" => {
                    ["queued", "running", "succeeded", "failed", "cancelled"].contains(&value)
                }
                "cursor" => !value.is_empty(),
                _ => false,
            };
            if !valid {
                return Problem::new(400, "invalid_query", "Invalid job-list parameter").reply();
            }
        }
        Reply::new(200, json!({"items":[],"next_cursor":null}), false)
    }
}

enum ExportFormat {
    Json,
    Csv,
}
struct ExportQuery<'a> {
    query: &'a str,
}
impl<'a> ExportQuery<'a> {
    fn new(query: &'a str) -> Self {
        Self { query }
    }
    fn format(&self) -> Result<ExportFormat, Reply> {
        let mut format = ExportFormat::Json;
        for item in self.query.split('&').filter(|item| !item.is_empty()) {
            let Some((key, value)) = item.split_once('=') else {
                continue;
            };
            if key != "format" {
                continue;
            }
            format = match value {
                "" | "json" => ExportFormat::Json,
                "csv" => ExportFormat::Csv,
                _ => {
                    return Err(Problem::new(
                        400,
                        "invalid_query",
                        "Export format must be json or csv",
                    )
                    .reply());
                }
            };
        }
        Ok(format)
    }
}

struct ListingQuery<'a> {
    query: &'a str,
}
impl<'a> ListingQuery<'a> {
    fn new(query: &'a str) -> Self {
        Self { query }
    }
    /// The percent-decoded `path` value; absent or empty selects the home directory.
    fn path(&self) -> String {
        for item in self.query.split('&').filter(|item| !item.is_empty()) {
            let Some((key, value)) = item.split_once('=') else {
                continue;
            };
            if key == "path" {
                return percent_decode(value);
            }
        }
        String::new()
    }
}

fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index] == b'%'
            && index + 2 < bytes.len()
            && let (Some(high), Some(low)) =
                (hex_digit(bytes[index + 1]), hex_digit(bytes[index + 2]))
        {
            decoded.push(high * 16 + low);
            index += 3;
            continue;
        }
        decoded.push(bytes[index]);
        index += 1;
    }
    String::from_utf8_lossy(&decoded).into_owned()
}

fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

impl Routes<'_> {
    /// Serve the embedded entry page at the web root, or one asset by exact path.
    fn serve_web(&self, path: &str) -> Reply {
        let asset = if path == "/" || path.is_empty() {
            self.context.web.entry()
        } else {
            match self.context.web.asset(path) {
                Some(asset) => asset,
                None => return Problem::new(404, "route_not_found", "Unknown asset").reply(),
            }
        };
        Reply::attachment(asset.bytes.to_vec(), asset.content_type, Vec::new())
    }

    fn stream_ticks(
        &self,
        project: &str,
        id: &str,
        directory: &Path,
        request: &mut Request,
    ) -> Reply {
        let jobs = Jobs::new(directory, self.context.schema);
        let job = match jobs.job(project, id) {
            Ok(job) => job,
            Err(error) => return StoredProblem::new(error).reply(),
        };
        if job["configuration"]["kind"] != "link.uma-los.timeline" {
            return Problem::new(
                409,
                "ticks_refused",
                "Only timeline scenarios accept streamed ticks",
            )
            .reply();
        }
        if job["state"] != "queued" || job["configuration"].get("tick_count").is_some() {
            return Problem::new(409, "ticks_refused", "Job is not awaiting streamed ticks")
                .reply();
        }
        let declared = match request
            .headers()
            .iter()
            .find(|header| header.field.equiv("X-Tick-Count"))
            .map(|header| header.value.as_str().parse::<u64>())
        {
            Some(Ok(count)) if count >= 1 => count,
            _ => {
                return Problem::new(
                    400,
                    "invalid_tick_count",
                    "An X-Tick-Count header declaring at least one tick is required",
                )
                .reply();
            }
        };
        let contract = FrameContract::new(&job["configuration"]["nodes"]);
        let pending = directory.join(format!("{}.pending", Uuid::new_v4()));
        let streamed = StreamedTicks::new(pending.clone(), contract, declared);
        let mut reader = std::io::BufReader::new(request.as_reader());
        let count = match streamed.accept(&mut reader) {
            Ok(count) => count,
            Err(TickRejection::Invalid(cause)) => {
                return FailureProblem::new(422, "invalid_configuration", cause.as_ref()).reply();
            }
            Err(TickRejection::Storage(cause)) => {
                return FailureProblem::new(500, "job_storage_error", cause.as_ref()).reply();
            }
        };
        match JobState::new(directory, self.context.schema)
            .admit_ticks(project, id, count, &pending)
        {
            Ok(job) => {
                let _ = TickStore::new(&pending).discard();
                match self.worker.enqueue(directory.to_owned(), id.to_owned()) {
                    Ok(()) => Reply::new(202, job, false),
                    Err(error) => {
                        Problem::new(500, "worker_unavailable", &error.to_string()).reply()
                    }
                }
            }
            Err(TickCompletionError::NotAwaiting) => {
                let _ = TickStore::new(&pending).discard();
                Problem::new(409, "ticks_refused", "Job is not awaiting streamed ticks").reply()
            }
            Err(TickCompletionError::Storage(cause)) => {
                let _ = TickStore::new(&pending).discard();
                FailureProblem::new(500, "job_storage_error", cause.as_ref()).reply()
            }
        }
    }
}

/// One succeeded timeline result served as a streamed observation envelope.
struct StreamedTimelineResult<'a> {
    directory: &'a Path,
    job: &'a Value,
}
impl<'a> StreamedTimelineResult<'a> {
    fn new(directory: &'a Path, job: &'a Value) -> Self {
        Self { directory, job }
    }
    fn reply(&self) -> Reply {
        let Some(job_id) = self.job["id"].as_str() else {
            return Reply::invalid_run_record("Successful job has no identifier".into());
        };
        let table = TimelineTable::new(self.directory.join(format!("{job_id}.result")));
        let rows = match table.json_elements() {
            Ok(rows) => rows,
            Err(cause) => return Reply::invalid_run_record(cause),
        };
        let (prefix, suffix) = match ObservationEnvelope::new(job_id, self.job).framing() {
            Ok(framing) => framing,
            Err(cause) => return Reply::invalid_run_record(cause),
        };
        Reply::streamed(
            "application/json",
            Vec::new(),
            StreamedBody::new(prefix, rows, b",", suffix),
        )
    }
}

/// The fixed JSON bytes around a streamed timeline observation envelope.
struct ObservationEnvelope<'a> {
    job_id: &'a str,
    job: &'a Value,
}
impl<'a> ObservationEnvelope<'a> {
    fn new(job_id: &'a str, job: &'a Value) -> Self {
        Self { job_id, job }
    }
    fn framing(&self) -> Result<(Vec<u8>, Vec<u8>), Failure> {
        let mut prefix = Vec::new();
        prefix.extend_from_slice(br#"{"configuration":"#);
        serde_json::to_writer(&mut prefix, &self.job["configuration"])?;
        prefix.extend_from_slice(br#","job_id":"#);
        serde_json::to_writer(&mut prefix, &json!(self.job_id))?;
        prefix.extend_from_slice(br#","observation":{"rows":["#);
        let mut suffix = Vec::new();
        suffix.extend_from_slice(br#"]},"provenance":"#);
        serde_json::to_writer(&mut suffix, &self.job["provenance"])?;
        suffix.extend_from_slice(b"}");
        Ok((prefix, suffix))
    }
}

/// One succeeded timeline's manifest, JSON export or CSV export served from the
/// job-owned result store, one row at a time.
struct StreamedTimelineExport<'a> {
    part: &'a str,
    project_id: &'a str,
    job_id: &'a str,
    directory: &'a Path,
    job: &'a Value,
    query: &'a str,
}
impl<'a> StreamedTimelineExport<'a> {
    fn new(
        part: &'a str,
        project_id: &'a str,
        job_id: &'a str,
        directory: &'a Path,
        job: &'a Value,
        query: &'a str,
    ) -> Self {
        Self {
            part,
            project_id,
            job_id,
            directory,
            job,
            query,
        }
    }
    fn reply(&self) -> Reply {
        let Some(count) = self.job["result"]["rows"].as_u64() else {
            return Reply::invalid_run_record(
                "Successful timeline has no row count summary".into(),
            );
        };
        let Ok(count) = usize::try_from(count) else {
            return Reply::invalid_run_record(
                "timeline row count exceeds addressable memory".into(),
            );
        };
        let table = TimelineTable::new(self.directory.join(format!("{}.result", self.job_id)));
        let columns = table.columns();
        let hash = match ConfigurationHash::new(&self.job["configuration"]).sha256() {
            Ok(hash) => hash,
            Err(cause) => return Reply::invalid_run_record(cause),
        };
        let manifest = match Manifest::new(
            self.job_id,
            &hash,
            count,
            columns.clone(),
            &self.job["configuration"],
            &self.job["provenance"],
        )
        .render()
        {
            Ok(manifest) => manifest,
            Err(cause) => return Reply::invalid_run_record(cause),
        };
        if self.part == "manifest" {
            return Reply::new(200, manifest, false);
        }
        let format = match ExportQuery::new(self.query).format() {
            Ok(format) => format,
            Err(reply) => return reply,
        };
        match format {
            ExportFormat::Json => {
                let rows = match table.json_records() {
                    Ok(rows) => rows,
                    Err(cause) => return Reply::invalid_run_record(cause),
                };
                let mut prefix = Vec::new();
                prefix.extend_from_slice(br#"{"manifest":"#);
                if let Err(cause) = serde_json::to_writer(&mut prefix, &manifest) {
                    return Reply::invalid_run_record(cause.into());
                }
                prefix.extend_from_slice(br#","rows":["#);
                Reply::streamed(
                    "application/json",
                    Vec::new(),
                    StreamedBody::new(prefix, rows, b",", b"]}".to_vec()),
                )
            }
            ExportFormat::Csv => {
                let csv = Csv::new(columns);
                let header = CsvEncoding::header(&csv);
                let rows = match table.csv_records() {
                    Ok(rows) => rows,
                    Err(cause) => return Reply::invalid_run_record(cause),
                };
                Reply::streamed(
                    "text/csv",
                    vec![
                        (
                            "Content-Disposition",
                            format!("attachment; filename=\"{}.csv\"", self.job_id),
                        ),
                        (
                            "Link",
                            format!(
                                "</v1/projects/{}/jobs/{}/manifest>; rel=\"describedby\"",
                                self.project_id, self.job_id
                            ),
                        ),
                    ],
                    StreamedBody::new(header, rows, b"", Vec::new()),
                )
            }
        }
    }
}

impl Routing for Routes<'_> {
    fn reply(&mut self, request: &mut Request) -> Reply {
        let host = request
            .headers()
            .iter()
            .find(|header| header.field.equiv("Host"))
            .map(|header| header.value.as_str());
        let address = format!("127.0.0.1:{}", self.record.port);
        let hostname = format!("localhost:{}", self.record.port);
        if host != Some(address.as_str()) && host != Some(hostname.as_str()) {
            return Problem::new(400, "invalid_host", "Host must name this loopback listener")
                .reply();
        }
        let url = request.url().to_owned();
        let (path, query) = url.split_once('?').unwrap_or((&url, ""));
        let method = request.method().as_str().to_owned();
        let url_parts: Vec<&str> = path.split('/').collect();
        let streamed_ticks = method == "POST"
            && url_parts.len() == 7
            && url_parts[1] == "v1"
            && url_parts[2] == "projects"
            && Uuid::parse_str(url_parts[3]).is_ok()
            && url_parts[4] == "jobs"
            && Uuid::parse_str(url_parts[5]).is_ok()
            && url_parts[6] == "ticks";
        let body = if method == "POST" && !streamed_ticks {
            match JsonBody::new(request).json() {
                Ok(body) => Some(body),
                Err(reply) => return reply,
            }
        } else {
            None
        };
        match (method.as_str(), path) {
            ("GET", "/v1/health") => Reply::new(
                200,
                json!({"status":"ready","server_id":self.record.server_id}),
                false,
            ),
            ("GET", "/v1/server") => Reply::new(
                200,
                json!({"server_id":self.record.server_id,
                "server_version":env!("CARGO_PKG_VERSION"),"api_major":1,"state":"ready",
                "features":{"job_submission":true,"cancellation":true,"durable_jobs":true,"exports":true},
                "supported_workloads":[{"kind":"link.uma-los.evaluate","schema_versions":[1]},{"kind":"antenna.element.evaluate","schema_versions":[1]},{"kind":"antenna.endpoints.evaluate","schema_versions":[1]},{"kind":"antenna.array.evaluate","schema_versions":[1]},{"kind":"antenna.array.sweep","schema_versions":[1]},{"kind":"propagation.uma-los.evaluate","schema_versions":[1]},{"kind":"link.uma-los.sweep","schema_versions":[1]},{"kind":"link.uma-los.timeline","schema_versions":[1]}],"model_revisions":[{"model_id":"uma-los-link-budget","revision":"uma-los-budget-v1"},{"model_id":"3gpp-element","revision":"tr38901-19.1.0-v1"},{"model_id":"3gpp-element","revision":"tr38901-19.1.0-orientation-v1"},{"model_id":"3gpp-array","revision":"tr38901-19.1.0-array-v1"},{"model_id":"3gpp-uma-los","revision":"tr38901-19.1.0-uma-los-v1"},{"model_id":"uma-los-link-budget","revision":"uma-los-distance-v1"},{"model_id":"uma-los-link-budget","revision":"uma-los-timeline-v1"}]}),
                false,
            ),
            ("GET", "/v1/openapi.json") => match serde_json::from_str(include_str!(
                "../../../docs/api/implemented-openapi.json"
            )) {
                Ok(contract) => Reply::new(200, contract, false),
                Err(error) => Problem::new(500, "internal_error", &error.to_string()).reply(),
            },
            ("GET", "/v1/scenarios") => {
                let items: Vec<ScenarioMetadata> = self.context.scenarios.list();
                match serde_json::to_value(items) {
                    Ok(body) => Reply::new(200, body, false),
                    Err(error) => Problem::new(500, "internal_error", &error.to_string()).reply(),
                }
            }
            ("GET", "/v1/fs") => {
                let requested = ListingQuery::new(query).path();
                match LocalLister::new(self.context.home).listing(&requested) {
                    Ok(listing) => match serde_json::to_value(&listing) {
                        Ok(body) => Reply::new(200, body, false),
                        Err(error) => {
                            Problem::new(500, "internal_error", &format!("{error}")).reply()
                        }
                    },
                    Err(error) => Problem::new(422, "invalid_path", &format!("{error}")).reply(),
                }
            }
            ("POST", "/v1/server/shutdown") => {
                if body != Some(json!({})) {
                    return Problem::new(400, "invalid_action", "Expected an empty object").reply();
                }
                let busy = match Projects::new(self.projects).busy() {
                    Ok(busy) => busy,
                    Err(error) => {
                        return Problem::new(500, "job_storage_error", &error.to_string()).reply();
                    }
                };
                if busy {
                    return Problem::new(
                        409,
                        "server_busy",
                        "Cancel or wait for queued/running work before shutdown",
                    )
                    .reply();
                }
                Reply::new(
                    202,
                    json!({"server_id":self.record.server_id,"state":"draining"}),
                    true,
                )
            }
            ("POST", "/v1/projects") => {
                let input = match serde_json::from_value::<OpenProject>(body.unwrap_or(Value::Null))
                {
                    Ok(input) => input,
                    Err(error) => {
                        return Problem::new(400, "invalid_request", &error.to_string()).reply();
                    }
                };
                match Projects::new(self.projects).open(
                    Path::new(&input.root),
                    self.record.server_id,
                    self.context.schema,
                ) {
                    Ok((status, project, lease)) => {
                        if let Some(lease) = lease {
                            self.leases.push(lease);
                        }
                        Reply::new(status, project, false)
                    }
                    Err(error) => {
                        FailureProblem::new(422, "invalid_project_root", error.as_ref()).reply()
                    }
                }
            }
            _ => {
                let parts: Vec<_> = path.split('/').collect();
                if parts.len() >= 4 && parts[1..3] == ["v1", "projects"] {
                    let canonical_project = method == "GET" && parts.len() == 4;
                    let scenario_launch = method == "POST"
                        && parts.len() == 7
                        && parts[4] == "scenarios"
                        && parts[6] == "jobs";
                    let canonical_jobs = parts.get(4) == Some(&"jobs")
                        && parts.last().is_some_and(|part| !part.is_empty())
                        && (((method == "GET" || method == "POST") && parts.len() == 5)
                            || (parts.len() == 6
                                && method == "GET"
                                && Uuid::parse_str(parts[5]).is_ok())
                            || (parts.len() == 7
                                && Uuid::parse_str(parts[5]).is_ok()
                                && ((method == "POST"
                                    && ["cancel", "ticks"].contains(&parts[6]))
                                    || (method == "GET"
                                        && ["manifest", "result", "export"].contains(&parts[6])))));
                    if !canonical_project && !canonical_jobs && !scenario_launch {
                        return Problem::new(404, "route_not_found", "Unknown API route").reply();
                    }
                    let project = match Projects::new(self.projects).project(parts[3]) {
                        Ok(project) => project,
                        Err(error) => {
                            return Problem::new(404, "project_not_found", &error.to_string())
                                .reply();
                        }
                    };
                    let Some(project_id) = project["id"].as_str() else {
                        return Problem::new(
                            500,
                            "project_storage_error",
                            "Project record has no ID",
                        )
                        .reply();
                    };
                    if method == "GET" && parts.len() == 4 {
                        return Reply::new(200, project, false);
                    }
                    let Some(root) = project["root"].as_str() else {
                        return Problem::new(
                            500,
                            "project_storage_error",
                            "Project record has no root",
                        )
                        .reply();
                    };
                    let directory = Path::new(root).join(".sls/jobs");
                    if scenario_launch {
                        if body != Some(json!({})) {
                            return Problem::new(400, "invalid_action", "Expected an empty object")
                                .reply();
                        }
                        let scenario_id = parts[5];
                        let Some(scenario) = self.context.scenarios.definition(scenario_id) else {
                            return Problem::new(404, "scenario_not_found", "Unknown scenario")
                                .reply();
                        };
                        let admitted = Jobs::new(&directory, self.context.schema).submit_scenario(
                            project_id,
                            self.record.server_id,
                            scenario.admission(),
                            &Projects::new(self.projects),
                        );
                        return match admitted {
                            Ok(job) => {
                                let delivery = job["id"]
                                    .as_str()
                                    .ok_or("admitted ID missing")
                                    .map_err(Failure::from)
                                    .and_then(|id| {
                                        self.worker.enqueue(directory.clone(), id.to_owned())
                                    });
                                match delivery {
                                    Ok(()) => Reply::new(202, job, false),
                                    Err(error) => {
                                        Problem::new(500, "worker_unavailable", &error.to_string())
                                            .reply()
                                    }
                                }
                            }
                            Err(error) => {
                                FailureProblem::new(500, "job_storage_error", error.as_ref())
                                    .reply()
                            }
                        };
                    }
                    if parts.get(4) == Some(&"jobs")
                        && parts.last().is_some_and(|part| !part.is_empty())
                    {
                        if method == "GET" && parts.len() == 5 {
                            let validation = EmptyJobs::new(query).reply();
                            if validation.status != 200 {
                                return validation;
                            }
                            return match Jobs::new(&directory, self.context.schema).all(project_id)
                            {
                                Ok(items) => JobPage::new(items, query).reply(),
                                Err(error) => {
                                    Problem::new(500, "job_storage_error", &error.to_string())
                                        .reply()
                                }
                            };
                        }
                        let jobs = Jobs::new(&directory, self.context.schema);
                        if method == "POST" && parts.len() == 5 {
                            return match jobs.submit(
                                project_id,
                                self.record.server_id,
                                body.unwrap_or(Value::Null),
                                &Projects::new(self.projects),
                            ) {
                                Ok(job) => {
                                    if job["configuration"]["kind"] == "link.uma-los.timeline" {
                                        return Reply::new(202, job, false);
                                    }
                                    let delivery = job["id"]
                                        .as_str()
                                        .ok_or("admitted ID missing")
                                        .map_err(Failure::from)
                                        .and_then(|id| {
                                            self.worker.enqueue(directory.clone(), id.to_owned())
                                        });
                                    match delivery {
                                        Ok(()) => Reply::new(202, job, false),
                                        Err(error) => Problem::new(
                                            500,
                                            "worker_unavailable",
                                            &error.to_string(),
                                        )
                                        .reply(),
                                    }
                                }
                                Err(error @ AdmissionError::Storage(_)) => {
                                    FailureProblem::new(500, "job_storage_error", &error).reply()
                                }
                                Err(error) => {
                                    FailureProblem::new(422, "invalid_configuration", &error)
                                        .reply()
                                }
                            };
                        }
                        if method == "POST" && parts.len() == 7 && parts[6] == "ticks" {
                            return self.stream_ticks(project_id, parts[5], &directory, request);
                        }
                        if method == "POST" && parts.len() == 7 && parts[6] == "cancel" {
                            if body != Some(json!({})) {
                                return Problem::new(
                                    400,
                                    "invalid_action",
                                    "Expected an empty object",
                                )
                                .reply();
                            }
                            if let Err(error) = jobs.job(project_id, parts[5]) {
                                return StoredProblem::new(error).reply();
                            }
                            return match JobState::new(&directory, self.context.schema)
                                .cancel(project_id, parts[5])
                            {
                                Ok((status, job)) => Reply::new(status, job, false),
                                Err(error) => {
                                    Problem::new(500, "job_storage_error", &error.to_string())
                                        .reply()
                                }
                            };
                        }
                        if method == "GET"
                            && parts.len() == 7
                            && ["manifest", "export"].contains(&parts[6])
                        {
                            let job = match jobs.job(project_id, parts[5]) {
                                Ok(job) => job,
                                Err(error) => return StoredProblem::new(error).reply(),
                            };
                            if job["state"] != "succeeded" {
                                let problem = Problem::new(
                                    409,
                                    "result_not_available",
                                    "Job has no successful result",
                                );
                                return Reply::new(
                                    409,
                                    problem.document_with("job_state", job["state"].clone()),
                                    false,
                                );
                            }
                            let Some(job_id) = job["id"].as_str() else {
                                return Reply::invalid_run_record(
                                    "Successful job has no identifier".into(),
                                );
                            };
                            let Some(configuration) = job.get("configuration") else {
                                return Reply::invalid_run_record(
                                    "Successful job has no configuration".into(),
                                );
                            };
                            let Some(result) = job.get("result") else {
                                return Reply::invalid_run_record(
                                    "Successful job has no result".into(),
                                );
                            };
                            if job["configuration"]["kind"] == "link.uma-los.timeline" {
                                return StreamedTimelineExport::new(
                                    parts[6], project_id, job_id, &directory, &job, query,
                                )
                                .reply();
                            }
                            let selected =
                                match crate::export::Flattened::new(configuration, result)
                                    .selection()
                                {
                                    Ok(selected) => selected,
                                    Err(error) => return Reply::invalid_run_record(error),
                                };
                            let export = crate::export::Export::new(
                                job_id,
                                configuration,
                                &job["provenance"],
                                selected.as_ref(),
                            );
                            if parts[6] == "manifest" {
                                return match export.manifest() {
                                    Ok(manifest) => Reply::new(200, manifest, false),
                                    Err(error) => Reply::invalid_run_record(error),
                                };
                            }
                            let format = match ExportQuery::new(query).format() {
                                Ok(format) => format,
                                Err(reply) => return reply,
                            };
                            return match format {
                                ExportFormat::Json => match export.json() {
                                    Ok(document) => Reply::new(200, document, false),
                                    Err(error) => FailureProblem::new(
                                        500,
                                        "invalid_run_record",
                                        error.as_ref(),
                                    )
                                    .reply(),
                                },
                                ExportFormat::Csv => match export.csv() {
                                    Ok(bytes) => Reply::attachment(
                                        bytes,
                                        "text/csv",
                                        vec![
                                            (
                                                "Content-Disposition",
                                                format!("attachment; filename=\"{job_id}.csv\""),
                                            ),
                                            (
                                                "Link",
                                                format!(
                                                    "</v1/projects/{project_id}/jobs/{job_id}/manifest>; rel=\"describedby\""
                                                ),
                                            ),
                                        ],
                                    ),
                                    Err(error) => FailureProblem::new(
                                        500,
                                        "invalid_run_record",
                                        error.as_ref(),
                                    )
                                    .reply(),
                                },
                            };
                        }
                        if method == "GET"
                            && (parts.len() == 6 || (parts.len() == 7 && parts[6] == "result"))
                        {
                            return match jobs.job(project_id, parts[5]) {
                                Ok(job) if parts.len() == 6 => Reply::new(200, job, false),
                                Ok(Value::Object(job))
                                    if job.get("state").and_then(Value::as_str)
                                        == Some("succeeded") =>
                                {
                                    if job["configuration"]["kind"] == "link.uma-los.timeline" {
                                        let job = Value::Object(job);
                                        return StreamedTimelineResult::new(&directory, &job)
                                            .reply();
                                    }
                                    Reply::new(
                                        200,
                                        Value::Object(
                                            job.into_iter()
                                                .filter_map(|(name, value)| match name.as_str() {
                                                    "id" => Some(("job_id".to_owned(), value)),
                                                    "result" => {
                                                        Some(("observation".to_owned(), value))
                                                    }
                                                    "configuration" | "provenance" => {
                                                        Some((name, value))
                                                    }
                                                    _ => None,
                                                })
                                                .collect(),
                                        ),
                                        false,
                                    )
                                }
                                Ok(job) => {
                                    let problem = Problem::new(
                                        409,
                                        "result_not_available",
                                        "Job has no successful result",
                                    );
                                    Reply::new(
                                        409,
                                        problem.document_with("job_state", job["state"].clone()),
                                        false,
                                    )
                                }
                                Err(error) => StoredProblem::new(error).reply(),
                            };
                        }
                    }
                }
                if method == "GET" && path != "/v1" && !path.starts_with("/v1/") {
                    return self.serve_web(path);
                }
                Problem::new(404, "route_not_found", "Unknown API route").reply()
            }
        }
    }
}

/// The payload carried by one reply: buffered JSON, a buffered attachment, or a
/// body assembled incrementally from the job-owned result store.
enum Payload {
    Json(Value),
    Attachment(Attachment),
    Stream(Box<StreamedReply>),
}
struct Reply {
    status: u16,
    shutdown: bool,
    payload: Payload,
}
struct Attachment {
    bytes: Vec<u8>,
    content_type: &'static str,
    headers: Vec<(&'static str, String)>,
}
struct StreamedReply {
    content_type: &'static str,
    headers: Vec<(&'static str, String)>,
    body: StreamedBody,
}

impl Reply {
    fn new(status: u16, body: Value, shutdown: bool) -> Self {
        Self {
            status,
            shutdown,
            payload: Payload::Json(body),
        }
    }
    fn attachment(
        bytes: Vec<u8>,
        content_type: &'static str,
        headers: Vec<(&'static str, String)>,
    ) -> Self {
        Self {
            status: 200,
            shutdown: false,
            payload: Payload::Attachment(Attachment {
                bytes,
                content_type,
                headers,
            }),
        }
    }
    /// A response whose body is assembled incrementally from one row at a time.
    fn streamed(
        content_type: &'static str,
        headers: Vec<(&'static str, String)>,
        body: StreamedBody,
    ) -> Self {
        Self {
            status: 200,
            shutdown: false,
            payload: Payload::Stream(Box::new(StreamedReply {
                content_type,
                headers,
                body,
            })),
        }
    }
    /// The structured 500 for a succeeded record whose stored data cannot be served.
    fn invalid_run_record(cause: Failure) -> Self {
        FailureProblem::new(500, "invalid_run_record", cause.as_ref()).reply()
    }
}

/// An HTTP body assembled lazily from prefix bytes, one row at a time and suffix
/// bytes, so a large table is never buffered as one value.
struct StreamedBody {
    pending: std::io::Cursor<Vec<u8>>,
    rows: StreamedRowBytes,
    separator: &'static [u8],
    suffix: std::io::Cursor<Vec<u8>>,
    started: bool,
    drained: bool,
}

impl StreamedBody {
    /// Bind the body parts without reading any row.
    fn new(
        prefix: Vec<u8>,
        rows: StreamedRowBytes,
        separator: &'static [u8],
        suffix: Vec<u8>,
    ) -> Self {
        Self {
            pending: std::io::Cursor::new(prefix),
            rows,
            separator,
            suffix: std::io::Cursor::new(suffix),
            started: false,
            drained: false,
        }
    }
}

impl std::io::Read for StreamedBody {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        loop {
            let position =
                usize::try_from(self.pending.position()).map_err(std::io::Error::other)?;
            let remaining = self.pending.get_ref().len() - position;
            if remaining > 0 {
                let count = remaining.min(buffer.len());
                buffer[..count]
                    .copy_from_slice(&self.pending.get_ref()[position..position + count]);
                self.pending
                    .set_position(u64::try_from(position + count).map_err(std::io::Error::other)?);
                return Ok(count);
            }
            if self.drained {
                return Ok(0);
            }
            match self.rows.next() {
                Some(Ok(row)) => {
                    let mut pending = Vec::with_capacity(row.len() + self.separator.len());
                    if self.started {
                        pending.extend_from_slice(self.separator);
                    }
                    self.started = true;
                    pending.extend_from_slice(&row);
                    self.pending = std::io::Cursor::new(pending);
                }
                Some(Err(cause)) => {
                    self.drained = true;
                    return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, cause));
                }
                None => {
                    self.drained = true;
                    self.pending =
                        std::mem::replace(&mut self.suffix, std::io::Cursor::new(Vec::new()));
                }
            }
        }
    }
}

struct Problem<'a> {
    status: u16,
    code: &'a str,
    detail: &'a str,
}
impl<'a> Problem<'a> {
    fn new(status: u16, code: &'a str, detail: &'a str) -> Self {
        Self {
            status,
            code,
            detail,
        }
    }
    /// The problem document for this reply.
    fn document(&self) -> Value {
        json!({"type":"about:blank","title":self.code,"status":self.status,"code":self.code,"detail":self.detail})
    }
    /// The problem document extended with one additional field.
    fn document_with(&self, name: &str, value: Value) -> Value {
        let mut document = self.document();
        document[name] = value;
        document
    }
}
trait ProblemReply {
    fn reply(&self) -> Reply;
}
impl ProblemReply for Problem<'_> {
    fn reply(&self) -> Reply {
        Reply::new(self.status, self.document(), false)
    }
}

#[derive(Debug)]
enum Delivery {
    Accepted,
    PeerClosed(std::io::Error),
    /// A streamed body faulted mid-response; the connection is dropped and the
    /// service keeps running.
    BodyFault(std::io::Error),
}
impl Delivery {
    /// Classify one response delivery outcome.
    fn of(outcome: std::io::Result<()>) -> Result<Self, Failure> {
        match outcome {
            Ok(()) => Ok(Delivery::Accepted),
            Err(error)
                if matches!(
                    error.kind(),
                    std::io::ErrorKind::BrokenPipe
                        | std::io::ErrorKind::ConnectionAborted
                        | std::io::ErrorKind::ConnectionRefused
                        | std::io::ErrorKind::ConnectionReset
                        | std::io::ErrorKind::NotConnected
                        | std::io::ErrorKind::WriteZero
                ) =>
            {
                Ok(Delivery::PeerClosed(error))
            }
            // StreamedBody surfaces a failed result-store row as InvalidData carrying
            // the cause; that fault is connection-local and must not end the service.
            Err(error) if error.kind() == std::io::ErrorKind::InvalidData => {
                Ok(Delivery::BodyFault(error))
            }
            Err(error) => Err(error.into()),
        }
    }
}
trait SendReply {
    fn send(self, request: Request) -> Result<Delivery, Failure>;
}

/// One normalized response body: the payload reader, its media type, extra headers
/// and an optional known length (absent for a chunked streamed body).
type ResponseBody<'a> = (
    Box<dyn std::io::Read + Send>,
    &'a str,
    Vec<(&'static str, String)>,
    Option<usize>,
);

impl SendReply for Reply {
    fn send(self, request: Request) -> Result<Delivery, Failure> {
        let id = Uuid::new_v4().to_string();
        let (reader, content_type, extra, length): ResponseBody<'_> = match self.payload {
            Payload::Json(mut body) => {
                let content_type = if self.status >= 400 {
                    body["request_id"] = json!(id);
                    "application/problem+json"
                } else {
                    "application/json"
                };
                let bytes = serde_json::to_vec(&body)?;
                let length = bytes.len();
                (
                    Box::new(std::io::Cursor::new(bytes)),
                    content_type,
                    Vec::new(),
                    Some(length),
                )
            }
            Payload::Attachment(attachment) => {
                let length = attachment.bytes.len();
                (
                    Box::new(std::io::Cursor::new(attachment.bytes)),
                    attachment.content_type,
                    attachment.headers,
                    Some(length),
                )
            }
            Payload::Stream(streamed) => (
                Box::new(streamed.body),
                streamed.content_type,
                streamed.headers,
                None,
            ),
        };
        // Buffered payloads advertise their exact Content-Length; only unknown-length
        // streamed bodies use chunked transfer framing.
        let mut response = Response::new(
            tiny_http::StatusCode(self.status),
            Vec::new(),
            reader,
            length,
            None,
        )
        .with_chunked_threshold(usize::MAX);
        for (name, value) in [
            ("Content-Type", content_type),
            ("Cache-Control", "no-store"),
            ("X-Request-Id", &id),
        ] {
            response.add_header(
                Header::from_bytes(name, value).map_err(|_| "invalid response header")?,
            );
        }
        for (name, value) in extra {
            response.add_header(
                Header::from_bytes(name, value).map_err(|_| "invalid response header")?,
            );
        }
        Delivery::of(request.respond(response))
    }
}

struct JobPage<'a> {
    items: Vec<Value>,
    query: &'a str,
}
impl<'a> JobPage<'a> {
    fn new(items: Vec<Value>, query: &'a str) -> Self {
        Self { items, query }
    }
}
impl JobListing for JobPage<'_> {
    fn reply(&self) -> Reply {
        let parameters: Vec<_> = self
            .query
            .split('&')
            .filter_map(|item| item.split_once('='))
            .collect();
        let limit = parameters
            .iter()
            .find(|(key, _)| *key == "limit")
            .and_then(|(_, value)| value.parse::<usize>().ok())
            .unwrap_or(100);
        let cursor = parameters
            .iter()
            .find(|(key, _)| *key == "cursor")
            .map(|(_, value)| *value);
        let start = match cursor {
            Some(cursor) => match self.items.iter().position(|job| job["id"] == cursor) {
                Some(index) => index + 1,
                None => {
                    return Problem::new(400, "invalid_cursor", "Unknown project job cursor")
                        .reply();
                }
            },
            None => 0,
        };
        let states: Vec<_> = parameters
            .iter()
            .filter(|(key, _)| *key == "state")
            .map(|(_, value)| *value)
            .collect();
        let matching: Vec<_> = self
            .items
            .iter()
            .skip(start)
            .filter(|job| states.is_empty() || states.iter().any(|state| job["state"] == *state))
            .collect();
        let items: Vec<_> = matching.iter().take(limit).copied().collect();
        let next = if matching.len() > limit {
            items.last().map(|job| job["id"].clone())
        } else {
            None
        };
        Reply::new(200, json!({"items":items,"next_cursor":next}), false)
    }
}

struct StoredProblem {
    error: JobReadError,
}
impl StoredProblem {
    fn new(error: JobReadError) -> Self {
        Self { error }
    }
}
impl ProblemReply for StoredProblem {
    fn reply(&self) -> Reply {
        match &self.error {
            JobReadError::Missing => FailureProblem::new(404, "job_not_found", &self.error).reply(),
            JobReadError::Invalid(cause) => {
                let problem = FailureProblem::new(500, "invalid_run_record", &self.error);
                Reply::new(
                    500,
                    problem.document_with("cause", json!({"message":cause.to_string()})),
                    false,
                )
            }
        }
    }
}

struct FailureProblem<'a> {
    status: u16,
    code: &'a str,
    cause: &'a (dyn std::error::Error + 'static),
}
impl<'a> FailureProblem<'a> {
    fn new(status: u16, code: &'a str, cause: &'a (dyn std::error::Error + 'static)) -> Self {
        Self {
            status,
            code,
            cause,
        }
    }
    /// The problem document retaining the full cause chain.
    fn document(&self) -> Value {
        let mut document = Problem::new(self.status, self.code, &self.cause.to_string()).document();
        let mut causes = Vec::new();
        let mut next = Some(self.cause);
        while let Some(cause) = next {
            causes.push(json!({"message":cause.to_string()}));
            next = cause.source();
        }
        document["causes"] = json!(causes);
        document
    }
    /// The problem document extended with one additional field.
    fn document_with(&self, name: &str, value: Value) -> Value {
        let mut document = self.document();
        document[name] = value;
        document
    }
}
impl ProblemReply for FailureProblem<'_> {
    fn reply(&self) -> Reply {
        Reply::new(self.status, self.document(), false)
    }
}

#[cfg(test)]
#[path = "service_tests.rs"]
mod tests;
