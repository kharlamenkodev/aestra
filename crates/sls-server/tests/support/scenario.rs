//! Owned-service fixtures for the atomic scenario launch route: a boot
//! object starts one owned service, each owned project launches scenario
//! jobs by catalog ID, each admitted job observes its own terminal state,
//! cancellation and CSV artifact, and the artifact decodes the job-owned
//! result. Every fixture owns its resources until the last read; protocol
//! failures stay diagnostic by carrying the status and the problem body.

use serde_json::{Value, json};
use sls_server::{Failure, HttpService, Service};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use super::resources::{Boot, OwnedServer, Readiness};
use super::space::{RuntimeSpace, TemporaryStorage};

/// Bounded interval between job-state polls: event-based waiting without a
/// busy spin.
const POLL_INTERVAL: Duration = Duration::from_millis(50);

/// One loopback HTTP collaborator with a generous budget: polls must
/// survive a busy worker evaluating another launch of the same committed
/// scenario. Every exchange returns the status and the decoded body, so
/// protocol failures stay diagnostic.
#[derive(Clone)]
pub(crate) struct ScenarioHttp {
    port: u16,
    agent: ureq::Agent,
}

impl ScenarioHttp {
    pub(crate) fn new(port: u16) -> Self {
        Self {
            port,
            agent: ureq::Agent::config_builder()
                .proxy(None)
                .max_redirects(0)
                .timeout_global(Some(Duration::from_secs(60)))
                .http_status_as_error(false)
                .build()
                .new_agent(),
        }
    }

    pub(crate) fn exchange(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
    ) -> Result<(u16, Value), Failure> {
        let url = format!("http://127.0.0.1:{}{path}", self.port);
        let mut response = match method {
            "GET" => self.agent.get(url).call()?,
            "POST" => self
                .agent
                .post(url)
                .send_json(body.ok_or("POST body missing")?)?,
            _ => return Err(format!("unsupported method {method}").into()),
        };
        Ok((response.status().as_u16(), response.body_mut().read_json()?))
    }
}

/// Binds the naming prefix of the owned runtime storage; starting the
/// service is explicit behavior.
pub(crate) struct ServiceBoot {
    prefix: &'static str,
}

impl ServiceBoot {
    pub(crate) fn new(prefix: &'static str) -> Self {
        Self { prefix }
    }

    /// Create the owned runtime and project storage, spawn the service, and
    /// wait for readiness.
    pub(crate) fn start(self) -> Result<RunningService, Failure> {
        let runtime = RuntimeSpace::new(self.prefix).directory()?;
        let path = runtime.path().to_owned();
        let (ready, readiness) = std::sync::mpsc::channel();
        let home = tempfile::tempdir()?;
        let home_path = home.path().to_owned();
        let thread = std::thread::spawn(move || {
            HttpService::new(&path, &sls_ui::StaticAssets, &home_path)
                .serve(&mut Readiness::new(ready))
        });
        let server = OwnedServer::new(runtime, home, thread, readiness);
        let port = server.record()?.port;
        Ok(RunningService {
            _server: server,
            http: ScenarioHttp::new(port),
            roots: Vec::new(),
        })
    }
}

/// One started owned service holding its opened project roots until every
/// launched job has reached a terminal state.
pub(crate) struct RunningService {
    _server: OwnedServer,
    http: ScenarioHttp,
    roots: Vec<Rc<tempfile::TempDir>>,
}

impl RunningService {
    /// Open one more owned project on this service; the project owns its
    /// root while this service retains it for ordered teardown.
    pub(crate) fn open_project(&mut self) -> Result<OwnedProject, Failure> {
        let root = Rc::new(RuntimeSpace::new("sls scenario project ").directory()?);
        let (status, opened) =
            self.http
                .exchange("POST", "/v1/projects", Some(&json!({"root":root.path()})))?;
        if status != 200 && status != 201 {
            return Err(format!("project opening {status}: {opened}").into());
        }
        let id = opened["id"]
            .as_str()
            .ok_or("project ID missing")?
            .to_owned();
        self.roots.push(Rc::clone(&root));
        Ok(OwnedProject {
            id,
            http: self.http.clone(),
            root,
        })
    }
}

impl Drop for RunningService {
    fn drop(&mut self) {
        for root in &self.roots {
            let jobs = root.path().join(".sls/jobs");
            let Ok(entries) = std::fs::read_dir(&jobs) else {
                continue;
            };
            for entry in entries.flatten() {
                if entry.path().extension().is_some() {
                    continue;
                }
                let Ok(bytes) = std::fs::read(entry.path()) else {
                    continue;
                };
                let Ok(job) = serde_json::from_slice::<Value>(&bytes) else {
                    continue;
                };
                let (Some(project), Some(id)) = (job["project_id"].as_str(), job["id"].as_str())
                else {
                    continue;
                };
                if matches!(job["state"].as_str(), Some("queued" | "running")) {
                    let _ = self.http.exchange(
                        "POST",
                        &format!("/v1/projects/{project}/jobs/{id}/cancel"),
                        Some(&json!({})),
                    );
                }
            }
        }
        let deadline = Instant::now() + Duration::from_secs(60);
        'awaiting: loop {
            for root in &self.roots {
                let jobs = root.path().join(".sls/jobs");
                let Ok(entries) = std::fs::read_dir(&jobs) else {
                    continue;
                };
                for entry in entries.flatten() {
                    if entry.path().extension().is_some() {
                        continue;
                    }
                    if let Ok(bytes) = std::fs::read(entry.path())
                        && let Ok(job) = serde_json::from_slice::<Value>(&bytes)
                        && matches!(job["state"].as_str(), Some("queued" | "running"))
                    {
                        if Instant::now() >= deadline {
                            eprintln!("scenario service teardown: terminal deadline for {job}");
                            break 'awaiting;
                        }
                        std::thread::sleep(POLL_INTERVAL);
                        continue 'awaiting;
                    }
                }
            }
            break;
        }
    }
}

/// One opened owned project, addressed by its bound project ID.
pub(crate) struct OwnedProject {
    id: String,
    http: ScenarioHttp,
    root: Rc<tempfile::TempDir>,
}

impl OwnedProject {
    /// Admit one catalog scenario, returning the admitted job; a non-202
    /// response fails with its status and problem body.
    pub(crate) fn launch(&self, scenario: &str) -> Result<AdmittedJob, Failure> {
        let (status, admitted) = self.http.exchange(
            "POST",
            &format!("/v1/projects/{}/scenarios/{scenario}/jobs", self.id),
            Some(&json!({})),
        )?;
        if status != 202 {
            return Err(format!("scenario launch {status}: {admitted}").into());
        }
        let id = admitted["id"].as_str().ok_or("admitted job ID missing")?;
        Ok(AdmittedJob {
            project: self.id.clone(),
            http: self.http.clone(),
            id: id.to_owned(),
            jobs: self.root.path().join(".sls/jobs"),
        })
    }

    /// This project's job page; a non-200 response fails with its status
    /// and problem body.
    pub(crate) fn list(&self) -> Result<Value, Failure> {
        let (status, page) =
            self.http
                .exchange("GET", &format!("/v1/projects/{}/jobs", self.id), None)?;
        if status != 200 {
            return Err(format!("job listing {status}: {page}").into());
        }
        Ok(page)
    }

    /// One job record through this project's route, with the status kept
    /// for isolation checks that expect a structured 404.
    pub(crate) fn job(&self, id: &str) -> Result<(u16, Value), Failure> {
        self.http
            .exchange("GET", &format!("/v1/projects/{}/jobs/{id}", self.id), None)
    }

    /// Reopen this project, as a returning client does after a restart; the
    /// status and body are returned so the caller can observe the reuse.
    pub(crate) fn reopen(&self) -> Result<(u16, Value), Failure> {
        self.http.exchange(
            "POST",
            "/v1/projects",
            Some(&json!({"root":self.root.path()})),
        )
    }
}

/// One launch request with an arbitrary scenario ID and body, for the
/// negative launch-shape contracts; the status and body stay diagnostic.
pub(crate) struct LaunchAttempt {
    http: ScenarioHttp,
    project: String,
    scenario: String,
    body: Value,
}

impl LaunchAttempt {
    pub(crate) fn new(project: &OwnedProject, scenario: &str, body: Value) -> Self {
        Self {
            http: project.http.clone(),
            project: project.id.clone(),
            scenario: scenario.to_owned(),
            body,
        }
    }

    pub(crate) fn observed(&self) -> Result<(u16, Value), Failure> {
        self.http.exchange(
            "POST",
            &format!(
                "/v1/projects/{}/scenarios/{}/jobs",
                self.project, self.scenario
            ),
            Some(&self.body),
        )
    }
}

/// One admitted scenario job, addressed by the UUID returned at launch.
pub(crate) struct AdmittedJob {
    project: String,
    http: ScenarioHttp,
    id: String,
    jobs: PathBuf,
}

impl AdmittedJob {
    /// The UUID returned by the launch admission.
    pub(crate) fn identity(&self) -> &str {
        &self.id
    }

    /// Request this job's cooperative cancellation.
    pub(crate) fn cancel(&self) -> Result<(u16, Value), Failure> {
        self.http.exchange(
            "POST",
            &format!("/v1/projects/{}/jobs/{}/cancel", self.project, self.id),
            Some(&json!({})),
        )
    }

    /// Poll this job to its terminal state with a generous busy-worker
    /// budget; every non-terminal observation must be a 200 record with an
    /// explicit state, otherwise the status and body fail diagnostically.
    pub(crate) fn terminal(&self) -> Result<Value, Failure> {
        let deadline = Instant::now() + Duration::from_secs(180);
        loop {
            let (status, job) = self.http.exchange(
                "GET",
                &format!("/v1/projects/{}/jobs/{}", self.project, self.id),
                None,
            )?;
            if status != 200 {
                return Err(format!("job inspection {status}: {job}").into());
            }
            match job["state"].as_str() {
                Some("queued" | "running") => {}
                Some("succeeded" | "failed" | "cancelled") => return Ok(job),
                other => {
                    return Err(format!(
                        "unexpected job state {other:?} in inspection record: {job}"
                    )
                    .into());
                }
            }
            if Instant::now() >= deadline {
                return Err(format!("terminal deadline: {job}").into());
            }
            std::thread::sleep(POLL_INTERVAL);
        }
    }

    /// This job's CSV result artifact, bound by path and decoded on demand.
    pub(crate) fn csv(&self) -> CsvArtifact {
        CsvArtifact::new(self.jobs.join(format!("{}.csv", self.id)))
    }
}

/// Waits for one job to be running past a selected progress boundary, so a
/// cancellation deterministically exercises the running contract; if the
/// job becomes terminal first, the observed record fails the wait.
pub(crate) struct BoundaryObservation {
    http: ScenarioHttp,
    job: String,
    project: String,
    minimum: u64,
}

impl BoundaryObservation {
    pub(crate) fn new(job: &AdmittedJob, minimum: u64) -> Self {
        Self {
            http: job.http.clone(),
            job: job.id.clone(),
            project: job.project.clone(),
            minimum,
        }
    }

    pub(crate) fn observed(&self) -> Result<Value, Failure> {
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            let (status, job) = self.http.exchange(
                "GET",
                &format!("/v1/projects/{}/jobs/{}", self.project, self.job),
                None,
            )?;
            if status != 200 {
                return Err(format!("job inspection {status}: {job}").into());
            }
            let (state, completed, total) = (
                job["state"].as_str(),
                job["progress"]["completed_points"].as_u64(),
                job["progress"]["total_points"].as_u64(),
            );
            match state {
                Some("running") => {
                    if let (Some(completed), Some(total)) = (completed, total)
                        && completed >= self.minimum
                        && completed < total
                    {
                        return Ok(job);
                    }
                }
                Some("queued") => {}
                Some("succeeded" | "failed" | "cancelled") => {
                    return Err(format!("job became terminal before the boundary: {job}").into());
                }
                other => {
                    return Err(format!(
                        "unexpected job state {other:?} in inspection record: {job}"
                    )
                    .into());
                }
            }
            if Instant::now() >= deadline {
                return Err(format!("running boundary deadline: {job}").into());
            }
            std::thread::sleep(POLL_INTERVAL);
        }
    }
}

/// The job-owned CSV result artifact, bound by path and decoded as an
/// explicit observation record.
pub(crate) struct CsvArtifact {
    path: PathBuf,
}

impl CsvArtifact {
    pub(crate) fn new(path: PathBuf) -> Self {
        Self { path }
    }

    /// Decode the artifact with its metadata section, unit-bearing header
    /// and one record per tick.
    pub(crate) fn observed(&self) -> Result<Csv, Failure> {
        Csv::read(&self.path)
    }

    /// Whether one sibling store (`.ticks`, `.result`) exists beside this
    /// artifact; scenario-launched jobs must leave none.
    pub(crate) fn sidecar(&self, extension: &str) -> Result<bool, Failure> {
        Ok(self.path.with_extension(extension).try_exists()?)
    }
}

/// One decoded job-owned CSV observation: metadata entries, unit-bearing
/// header, and one object per tick keyed by column name.
pub(crate) struct Csv {
    metadata: Vec<String>,
    header: Vec<String>,
    rows: Vec<Value>,
}

impl Csv {
    fn read(path: &Path) -> Result<Self, Failure> {
        let text = std::fs::read_to_string(path)?;
        let mut metadata = Vec::new();
        let mut lines = text.split("\r\n").filter(|line| !line.is_empty());
        let header_line = loop {
            let line = lines.next().ok_or("CSV result header missing")?;
            if let Some(entry) = line.strip_prefix("# ") {
                metadata.push(entry.to_owned());
            } else {
                break line;
            }
        };
        let header = header_line
            .split(',')
            .map(|name| name.to_owned())
            .collect::<Vec<_>>();
        let mut rows = Vec::new();
        for line in lines {
            let record = line.split(',').collect::<Vec<_>>();
            if record.len() != header.len() {
                return Err("CSV row width differs from its header".into());
            }
            rows.push(Value::Object(
                header
                    .iter()
                    .zip(record)
                    .map(|(name, field)| {
                        let key = name
                            .split_once(" [")
                            .map_or(name.as_str(), |(key, _)| key)
                            .to_owned();
                        let value = field
                            .parse::<f64>()
                            .map_or_else(|_| json!(field), |number| json!(number));
                        (key, value)
                    })
                    .collect(),
            ));
        }
        Ok(Self {
            metadata,
            header,
            rows,
        })
    }

    pub(crate) fn header(&self) -> &[String] {
        &self.header
    }

    pub(crate) fn rows(&self) -> &[Value] {
        &self.rows
    }

    /// The metadata value of one key, decoded as JSON.
    pub(crate) fn metadata(&self, key: &str) -> Result<Value, Failure> {
        let entry = self
            .metadata
            .iter()
            .find(|entry| entry.starts_with(&format!("{key}: ")))
            .ok_or("CSV metadata key missing")?;
        Ok(serde_json::from_str(
            entry.trim_start_matches(&format!("{key}: ")),
        )?)
    }
}
