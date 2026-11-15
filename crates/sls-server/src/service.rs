use crate::discovery::{RuntimeDirectory, RuntimeStorage};
use crate::executor::{Queue, Worker, WorkerLifetime, WorkerSession};
use crate::jobs::{
    ActiveJobs, AdmissionError, JobActivity, JobLifecycle, JobRecords, JobState, Jobs,
};
use crate::{Directory, Failure, LocalRecord, ProjectDirectory, Publish, ServiceRecord};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use time::{OffsetDateTime, format_description::well_known::Rfc3339};
use tiny_http::{Header, Request, Response};
use uuid::Uuid;

/// Foreground service lifetime behavior.
pub trait Service {
    /// Listen on an ephemeral loopback port, publish readiness, and serve until explicit shutdown.
    fn serve(&self, readiness: &mut dyn Write) -> Result<(), Failure>;
}

/// A service bound to a private runtime directory.
pub struct HttpService<'a> {
    directory: &'a Path,
    evaluation: Arc<dyn crate::JobEvaluation>,
}

impl<'a> HttpService<'a> {
    /// Bind runtime storage without creating it or opening sockets.
    pub fn new(directory: &'a Path) -> Self {
        Self::with_evaluation(
            directory,
            Arc::new(crate::NumericalEvaluation::new(env!("CARGO_PKG_VERSION"))),
        )
    }
    /// Bind an owned evaluation collaborator; it uses the same worker and public API.
    pub fn with_evaluation(directory: &'a Path, evaluation: Arc<dyn crate::JobEvaluation>) -> Self {
        Self {
            directory,
            evaluation,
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
        let socket = std::net::TcpListener::bind("127.0.0.1:0")?;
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
        let worker = Worker::new(&projects.join("jobs"), Arc::clone(&self.evaluation)).launch()?;
        readiness.write_all(&serialized)?;
        readiness.write_all(b"\n")?;
        readiness.flush()?;
        let routes = Routes::new(&record, &projects, &worker);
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
        let _ = std::fs::remove_dir_all(&self.projects);
    }
}

trait ProjectStore {
    fn open(&self, root: &Path) -> Result<(u16, Value), Failure>;
    fn project(&self, id: &str) -> Result<Value, Failure>;
}

struct Projects<'a> {
    directory: &'a Path,
}

impl<'a> Projects<'a> {
    fn new(directory: &'a Path) -> Self {
        Self { directory }
    }
}

impl ProjectStore for Projects<'_> {
    fn open(&self, root: &Path) -> Result<(u16, Value), Failure> {
        let canonical = ProjectDirectory::new(root).canonical()?;
        let root = canonical.to_str().ok_or("project root must be UTF-8")?;
        for entry in std::fs::read_dir(self.directory)? {
            let entry = entry?;
            if entry
                .path()
                .extension()
                .is_some_and(|extension| extension == "pending")
            {
                continue;
            }
            if !entry.file_type()?.is_file() {
                continue;
            }
            let value: Value = serde_json::from_slice(&std::fs::read(entry.path())?)?;
            if value["root"] == root {
                return Ok((200, value));
            }
        }
        let id = Uuid::new_v4();
        let project =
            json!({"id":id,"root":root,"created_at":OffsetDateTime::now_utc().format(&Rfc3339)?});
        LocalRecord::new(
            &self.directory.join(id.to_string()),
            &serde_json::to_vec(&project)?,
        )
        .publish()?;
        Ok((201, project))
    }

    fn project(&self, id: &str) -> Result<Value, Failure> {
        let id = Uuid::parse_str(id)?;
        Ok(serde_json::from_slice(&std::fs::read(
            self.directory.join(id.to_string()),
        )?)?)
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct OpenProject {
    root: String,
}

trait Routing {
    fn reply(&self, request: &mut Request) -> Reply;
}

struct Routes<'a> {
    record: &'a ServiceRecord,
    projects: &'a Path,
    worker: &'a WorkerSession,
}

impl<'a> Routes<'a> {
    fn new(record: &'a ServiceRecord, projects: &'a Path, worker: &'a WorkerSession) -> Self {
        Self {
            record,
            projects,
            worker,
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

impl Routing for Routes<'_> {
    fn reply(&self, request: &mut Request) -> Reply {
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
        let body = if method == "POST" {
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
                "features":{"job_submission":true,"cancellation":true,"durable_jobs":false,"exports":false},
                "supported_workloads":[{"kind":"link.uma-los.evaluate","schema_versions":[1]},{"kind":"antenna.element.evaluate","schema_versions":[1]},{"kind":"antenna.endpoints.evaluate","schema_versions":[1]},{"kind":"antenna.array.evaluate","schema_versions":[1]},{"kind":"antenna.array.sweep","schema_versions":[1]},{"kind":"propagation.uma-los.evaluate","schema_versions":[1]},{"kind":"link.uma-los.sweep","schema_versions":[1]}],"model_revisions":[{"model_id":"uma-los-link-budget","revision":"uma-los-budget-v1"},{"model_id":"3gpp-element","revision":"tr38901-19.1.0-v1"},{"model_id":"3gpp-element","revision":"tr38901-19.1.0-orientation-v1"},{"model_id":"3gpp-array","revision":"tr38901-19.1.0-array-v1"},{"model_id":"3gpp-uma-los","revision":"tr38901-19.1.0-uma-los-v1"},{"model_id":"uma-los-link-budget","revision":"uma-los-distance-v1"}]}),
                false,
            ),
            ("GET", "/v1/openapi.json") => match serde_json::from_str(include_str!(
                "../../../docs/api/implemented-openapi.json"
            )) {
                Ok(contract) => Reply::new(200, contract, false),
                Err(error) => Problem::new(500, "internal_error", &error.to_string()).reply(),
            },
            ("POST", "/v1/server/shutdown") => {
                if body != Some(json!({})) {
                    return Problem::new(400, "invalid_action", "Expected an empty object").reply();
                }
                let busy = match ActiveJobs::new(&self.projects.join("jobs")).busy() {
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
                match Projects::new(self.projects).open(Path::new(&input.root)) {
                    Ok((status, project)) => Reply::new(status, project, false),
                    Err(error) => {
                        Problem::new(422, "invalid_project_root", &error.to_string()).reply()
                    }
                }
            }
            _ => {
                let parts: Vec<_> = path.split('/').collect();
                if parts.len() >= 4 && parts[1..3] == ["v1", "projects"] {
                    let canonical_project = method == "GET" && parts.len() == 4;
                    let canonical_jobs = parts.get(4) == Some(&"jobs")
                        && parts.last().is_some_and(|part| !part.is_empty())
                        && (((method == "GET" || method == "POST") && parts.len() == 5)
                            || (parts.len() == 6
                                && method == "GET"
                                && Uuid::parse_str(parts[5]).is_ok())
                            || (parts.len() == 7
                                && Uuid::parse_str(parts[5]).is_ok()
                                && ((method == "POST" && parts[6] == "cancel")
                                    || (method == "GET"
                                        && ["manifest", "result", "export"].contains(&parts[6])))));
                    if !canonical_project && !canonical_jobs {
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
                    if parts.get(4) == Some(&"jobs")
                        && parts.last().is_some_and(|part| !part.is_empty())
                    {
                        if method == "GET" && parts.len() == 5 {
                            let validation = EmptyJobs::new(query).reply();
                            if validation.status != 200 {
                                return validation;
                            }
                            return match Jobs::new(&self.projects.join("jobs")).all(project_id) {
                                Ok(items) => JobPage::new(items, query).reply(),
                                Err(error) => {
                                    Problem::new(500, "job_storage_error", &error.to_string())
                                        .reply()
                                }
                            };
                        }
                        let directory = self.projects.join("jobs");
                        let jobs = Jobs::new(&directory);
                        if method == "POST" && parts.len() == 5 {
                            return match jobs.submit(
                                project_id,
                                self.record.server_id,
                                body.unwrap_or(Value::Null),
                            ) {
                                Ok(job) => {
                                    let delivery = job["id"]
                                        .as_str()
                                        .ok_or("admitted ID missing")
                                        .map_err(Failure::from)
                                        .and_then(|id| self.worker.enqueue(id.to_owned()));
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
                                Err(AdmissionError::Storage(error)) => {
                                    Problem::new(500, "job_storage_error", &error.to_string())
                                        .reply()
                                }
                                Err(error) => {
                                    Problem::new(422, "invalid_configuration", &error.to_string())
                                        .reply()
                                }
                            };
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
                                return Problem::new(404, "job_not_found", &error.to_string())
                                    .reply();
                            }
                            return match JobState::new(&directory).cancel(project_id, parts[5]) {
                                Ok((status, job)) => Reply::new(status, job, false),
                                Err(error) => {
                                    Problem::new(500, "job_storage_error", &error.to_string())
                                        .reply()
                                }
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
                                    let mut reply = Problem::new(
                                        409,
                                        "result_not_available",
                                        "Job has no successful result",
                                    )
                                    .reply();
                                    reply.body["job_state"] = job["state"].clone();
                                    reply
                                }
                                Err(error) => {
                                    Problem::new(404, "job_not_found", &error.to_string()).reply()
                                }
                            };
                        }
                        return Problem::new(
                            501,
                            "feature_not_available",
                            "Job operations are not implemented",
                        )
                        .reply();
                    }
                }
                Problem::new(404, "route_not_found", "Unknown API route").reply()
            }
        }
    }
}

struct Reply {
    status: u16,
    body: Value,
    shutdown: bool,
}

impl Reply {
    fn new(status: u16, body: Value, shutdown: bool) -> Self {
        Self {
            status,
            body,
            shutdown,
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
}
trait ProblemReply {
    fn reply(&self) -> Reply;
}
impl ProblemReply for Problem<'_> {
    fn reply(&self) -> Reply {
        Reply::new(
            self.status,
            json!({"type":"about:blank","title":self.code,"status":self.status,"code":self.code,"detail":self.detail}),
            false,
        )
    }
}

enum Delivery {
    Accepted,
    PeerClosed(std::io::Error),
}
trait SendReply {
    fn send(self, request: Request) -> Result<Delivery, Failure>;
}

impl SendReply for Reply {
    fn send(self, request: Request) -> Result<Delivery, Failure> {
        let id = Uuid::new_v4().to_string();
        let mut body = self.body;
        let content_type = if self.status >= 400 {
            body["request_id"] = json!(id);
            "application/problem+json"
        } else {
            "application/json"
        };
        let mut response = Response::from_data(serde_json::to_vec(&body)?)
            .with_status_code(self.status)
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
        match request.respond(response) {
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
            Err(error) => Err(error.into()),
        }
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
