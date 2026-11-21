use super::export_support::{ExportCase, ExportObservation};
use super::support::endpoints::{EndpointCase, EndpointObservation};
use super::support::resources::{Boot, OwnedServer, Readiness};
use super::support::space::{RuntimeSpace, TemporaryStorage};
use serde_json::{Value, json};
use sls_server::{
    EvaluationFailure, EvaluationOutcome, EvaluationProgress, Exchange, Failure, HttpClient,
    HttpService, JobEvaluation, NumericalEvaluation, Service, Streaming,
};
use std::io::{BufRead, Read, Write};
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc;
use std::time::Duration;

struct Scenario {
    changes: Vec<(&'static str, Value)>,
    ticks: Vec<Value>,
}
impl Scenario {
    fn new(change: Option<(&'static str, Value)>) -> Self {
        Self {
            changes: change.into_iter().collect(),
            ticks: Scenario::wire()["ticks"]
                .as_array()
                .expect("wire ticks")
                .clone(),
        }
    }
    fn case(&self) -> EndpointCase {
        let mut wire = Scenario::static_wire();
        for (path, value) in &self.changes {
            if let Some(target) = wire.pointer_mut(path) {
                *target = value.clone();
            } else {
                let (parent, key) = path.rsplit_once('/').expect("fixture pointer");
                wire.pointer_mut(parent).expect("fixture parent")[key] = value.clone();
            }
        }
        EndpointCase::new(wire)
    }
    fn frames(&self) -> Vec<Value> {
        self.ticks.clone()
    }
    fn series(&self) -> Result<Value, Failure> {
        let run = Streamed::launch().expect("launch an owned service");
        let job = run.admit().expect("admit the static scenario");
        job.stream(&self.frames())?;
        job.terminal()?;
        let (_, result) = job.result()?;
        projected(&result)
    }
    fn frame(position: f64) -> Value {
        json!({"ue":{"position_m":[position,0.0,1.5],
            "orientation":{"bearing_deg":180.0,"downtilt_deg":0.0,"slant_deg":0.0}}})
    }
    fn frame_with_height(height: f64) -> Value {
        json!({"ue":{"position_m":[100.0,0.0,height],
            "orientation":{"bearing_deg":180.0,"downtilt_deg":0.0,"slant_deg":0.0}}})
    }
    fn large(count: u32) -> (Vec<Value>, usize) {
        let ticks: Vec<Value> = (0..count)
            .map(|tick| Scenario::frame(100.0 + 0.005 * f64::from(tick)))
            .collect();
        let bytes = ticks
            .iter()
            .map(|tick| serde_json::to_string(tick).expect("serialize tick").len() + 1)
            .sum();
        (ticks, bytes)
    }
    fn wire() -> Value {
        json!({"schema_version":1,"kind":"link.uma-los.timeline","carrier_hz":3.5e9,
            "model":{"id":"uma-los-link-budget"},
            "nodes":{
                "gnb":{"position_m":[0,0,25],
                    "orientation":{"bearing_deg":0,"downtilt_deg":0,"slant_deg":0},
                    "panel":{"rows":4,"columns":4,"horizontal_spacing_wavelengths":0.5,
                        "vertical_spacing_wavelengths":0.5}},
                "ue":{"panel":{"rows":1,"columns":1,"horizontal_spacing_wavelengths":0.5,
                        "vertical_spacing_wavelengths":0.5}}},
            "ticks":[
                {"ue":{"position_m":[100,0,1.5],
                    "orientation":{"bearing_deg":180,"downtilt_deg":0,"slant_deg":0}}},
                {"ue":{"position_m":[100.005,0,1.5],
                    "orientation":{"bearing_deg":180,"downtilt_deg":0,"slant_deg":0}}}]})
    }
    fn static_wire() -> Value {
        let mut wire = Scenario::wire();
        wire.as_object_mut().expect("wire object").remove("ticks");
        wire
    }
    fn frozen_snapshot() -> Value {
        json!({"schema_version":1,"kind":"link.uma-los.timeline",
            "model":{"id":"uma-los-link-budget","revision":"uma-los-timeline-v1"},
            "carrier_hz":3.5e9,"polarization":"matched-single",
            "radio":{"total_conducted_power_dbm":46.0,"channel_bandwidth_hz":20000000.0,
                "subcarrier_spacing_hz":30000.0,"source_temperature_k":290.0,"ue_noise_figure_db":7.0},
            "nodes":{
                "gnb":{"orientation":{"bearing_deg":0.0,"downtilt_deg":0.0,"slant_deg":0.0},
                    "element_parameters":{"horizontal_3db_beamwidth_deg":65.0,"vertical_3db_beamwidth_deg":65.0,
                        "peak_gain_dbi":8.0,"maximum_attenuation_db":30.0,"vertical_sidelobe_attenuation_db":30.0},
                    "position_m":[0.0,0.0,25.0],
                    "panel":{"rows":4,"columns":4,"horizontal_spacing_wavelengths":0.5,"vertical_spacing_wavelengths":0.5}},
                "ue":{"element_parameters":{"horizontal_3db_beamwidth_deg":65.0,"vertical_3db_beamwidth_deg":65.0,
                        "peak_gain_dbi":8.0,"maximum_attenuation_db":30.0,"vertical_sidelobe_attenuation_db":30.0},
                    "panel":{"rows":1,"columns":1,"horizontal_spacing_wavelengths":0.5,"vertical_spacing_wavelengths":0.5}}}})
    }
}

/// The per-tick effective node state of a timeline result envelope.
fn projected(result: &Value) -> Result<Value, Failure> {
    let rows = result["observation"]["rows"]
        .as_array()
        .ok_or("timeline rows")?;
    Ok(json!(
        rows.iter()
            .map(|row| {
                json!({
                    "tick": row["tick"],
                    "t_s": row["t_s"],
                    "gnb_position_m": row["gnb_position_m"],
                    "ue_position_m": row["ue_position_m"],
                    "gnb_orientation": row["gnb_orientation"],
                    "ue_orientation": row["ue_orientation"],
                })
            })
            .collect::<Vec<_>>()
    ))
}

struct NotifiedEvaluation {
    evaluated: mpsc::Sender<String>,
    numerical: NumericalEvaluation<'static>,
}
impl NotifiedEvaluation {
    fn new(evaluated: mpsc::Sender<String>, numerical: NumericalEvaluation<'static>) -> Self {
        Self {
            evaluated,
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
        self.evaluated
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

/// One owned boot of the streaming-capable service.
struct StreamedService {
    client: HttpClient,
    port: u16,
    notify: mpsc::Receiver<String>,
    _server: OwnedServer,
}
impl StreamedService {
    fn launch() -> Result<Rc<Self>, Failure> {
        let runtime = RuntimeSpace::new("sls stream runtime ").directory()?;
        let path = runtime.path().to_owned();
        let (ready, readiness) = mpsc::channel();
        let (evaluated, notify) = mpsc::channel();
        let evaluation = Arc::new(NotifiedEvaluation::new(
            evaluated,
            NumericalEvaluation::bundled(env!("CARGO_PKG_VERSION"))
                .expect("parse the bundled scenarios"),
        ));
        let home = tempfile::tempdir()?;
        let home_path = home.path().to_owned();
        let thread = std::thread::spawn(move || {
            HttpService::with_evaluation(&path, evaluation, &sls_ui::StaticAssets, &home_path)
                .serve(&mut Readiness::new(ready))
        });
        let server = OwnedServer::new(runtime, home, thread, readiness);
        let port = server.record()?.port;
        Ok(Rc::new(Self {
            client: HttpClient::new(port),
            port,
            notify,
            _server: server,
        }))
    }
    fn open(self: &Rc<Self>) -> Result<StreamedProject, Failure> {
        let root = RuntimeSpace::new("sls stream project ").directory()?;
        let (_, opened) =
            self.client
                .exchange("POST", "/v1/projects", Some(&json!({"root":root.path()})))?;
        let id = opened["id"].as_str().ok_or("project ID missing")?;
        Ok(StreamedProject {
            service: Rc::clone(self),
            root,
            path: format!("/v1/projects/{id}/jobs"),
        })
    }
    fn evaluated(&self, id: &str) -> Result<bool, Failure> {
        Ok(self.notify.recv_timeout(Duration::from_millis(20)).ok() == Some(id.to_owned()))
    }
    fn foreign_ticks_evidence(self: &Rc<Self>) -> Result<Value, Failure> {
        let foreign = self.open().expect("open the foreign project");
        let job = foreign
            .admit(&Scenario::static_wire())
            .expect("admit the foreign job");
        let own = self.open().expect("open another project");
        let frames = Scenario::new(None).frames();
        let unknown = TickStream { project: &foreign }
            .send(&uuid::Uuid::new_v4().to_string(), &frames)
            .expect("stream to an unknown job");
        let wrong = TickStream { project: &own }
            .send(&job.id, &frames)
            .expect("stream to another project's job");
        Ok(json!([
            unknown.0,
            unknown.1["code"],
            wrong.0,
            wrong.1["code"]
        ]))
    }
    /// Perform one raw GET, reporting chunked transfer framing and the decoded body.
    fn streamed_get(&self, path: &str) -> Result<(u16, Option<String>, Value), Failure> {
        let agent = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(30)))
            .http_status_as_error(false)
            .build()
            .new_agent();
        let mut response = agent
            .get(&format!("http://127.0.0.1:{}{path}", self.port))
            .call()?;
        let framing = response
            .headers()
            .get("transfer-encoding")
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        Ok((
            response.status().as_u16(),
            framing,
            response.body_mut().read_json()?,
        ))
    }
    /// Perform one raw POST with the supplied extra head lines and already-encoded body.
    fn raw_post(&self, path: &str, head: &str, body: &str) -> Result<(u16, Value), Failure> {
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", self.port))?;
        stream.set_write_timeout(Some(Duration::from_secs(30)))?;
        write!(
            stream,
            "POST {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Type: application/x-ndjson\r\n{head}\r\n{body}",
            self.port
        )?;
        stream.shutdown(std::net::Shutdown::Write)?;
        stream.set_read_timeout(Some(Duration::from_secs(30)))?;
        let mut reader = std::io::BufReader::new(stream);
        let mut head = String::new();
        let mut length = 0usize;
        loop {
            let mut line = String::new();
            reader.read_line(&mut line)?;
            let line = line.trim_end();
            if line.is_empty() {
                break;
            }
            if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                length = value.trim().parse::<usize>()?;
            }
            if head.is_empty() {
                head = line.to_owned();
            }
        }
        let mut body = vec![0u8; length];
        reader.read_exact(&mut body)?;
        let status = head
            .split_whitespace()
            .nth(1)
            .ok_or("response status missing")?
            .parse::<u16>()?;
        Ok((status, serde_json::from_slice(&body)?))
    }
}

/// One project opened against an owned service; the route path is bound at open.
struct StreamedProject {
    service: Rc<StreamedService>,
    root: tempfile::TempDir,
    path: String,
}
impl StreamedProject {
    fn admit(&self, configuration: &Value) -> Result<AdmittedJob<'_>, Failure> {
        let (status, admitted) = self.service.client.exchange(
            "POST",
            &self.path,
            Some(&json!({"configuration":configuration})),
        )?;
        if status != 202 {
            return Err(format!("admission failed ({status}): {admitted}").into());
        }
        let id = admitted["id"].as_str().ok_or("admitted ID missing")?;
        Ok(AdmittedJob {
            project: self,
            id: id.to_owned(),
        })
    }
    fn admission_evidence(&self, configuration: &Value) -> Result<Value, Failure> {
        let (status, job) = self.service.client.exchange(
            "POST",
            &self.path,
            Some(&json!({"configuration":configuration})),
        )?;
        Ok(json!([status, job["configuration"].clone()]))
    }
    fn noncanonical_ticks_status(&self, id: &str) -> Result<u16, Failure> {
        Ok(self
            .service
            .raw_post(
                &format!("{}/{id}/ticks/", self.path),
                "Transfer-Encoding: chunked\r\n",
                "0\r\n\r\n",
            )?
            .0)
    }
    fn ticks_store(&self, id: &str) -> Result<PathBuf, Failure> {
        Ok(self
            .root
            .path()
            .join(".sls/jobs")
            .join(format!("{id}.ticks")))
    }
    fn result_path(&self, id: &str) -> Result<PathBuf, Failure> {
        Ok(self
            .root
            .path()
            .join(".sls/jobs")
            .join(format!("{id}.result")))
    }
    fn result_exists(&self, id: &str) -> Result<bool, Failure> {
        Ok(self.result_path(id)?.try_exists()?)
    }
}
impl Drop for StreamedProject {
    fn drop(&mut self) {
        let Ok(entries) = std::fs::read_dir(self.root.path().join(".sls/jobs")) else {
            return;
        };
        for entry in entries.flatten() {
            let Some(id) = entry
                .path()
                .extension()
                .is_none()
                .then(|| entry.file_name().to_string_lossy().into_owned())
            else {
                continue;
            };
            let _ = self.service.client.exchange(
                "POST",
                &format!("{}/{id}/cancel", self.path),
                Some(&json!({})),
            );
        }
    }
}

/// One admitted job of an owned project.
struct AdmittedJob<'a> {
    project: &'a StreamedProject,
    id: String,
}
impl AdmittedJob<'_> {
    fn path(&self, suffix: &str) -> String {
        format!("{}/{}{suffix}", self.project.path, self.id)
    }
    fn stream(&self, ticks: &[Value]) -> Result<(u16, Value), Failure> {
        self.stream_declaring(u64::try_from(ticks.len())?, ticks)
    }
    fn stream_declaring(&self, declared: u64, ticks: &[Value]) -> Result<(u16, Value), Failure> {
        let mut lines = ticks
            .iter()
            .map(|tick| serde_json::to_string(tick).expect("serialize streamed tick"));
        Ok(self
            .project
            .service
            .client
            .stream(&self.path("/ticks"), declared, &mut lines)?)
    }
    fn raw_ticks(&self, head: &str, body: &str) -> Result<(u16, Value), Failure> {
        self.project
            .service
            .raw_post(&self.path("/ticks"), head, body)
    }
    fn job(&self) -> Result<Value, Failure> {
        Ok(self
            .project
            .service
            .client
            .exchange("GET", &self.path(""), None)?
            .1)
    }
    fn terminal(&self) -> Result<Value, Failure> {
        let deadline = std::time::Instant::now() + Duration::from_secs(30);
        loop {
            let job = self.job()?;
            if !matches!(job["state"].as_str(), Some("queued" | "running")) {
                return Ok(job);
            }
            if std::time::Instant::now() >= deadline {
                return Err(
                    format!("job {} did not reach a terminal state: {job}", self.id).into(),
                );
            }
        }
    }
    fn result(&self) -> Result<(u16, Value), Failure> {
        Ok(self
            .project
            .service
            .client
            .exchange("GET", &self.path("/result"), None)?)
    }
    fn two_phase(&self, ticks: &[Value]) -> Result<Value, Failure> {
        let (streamed, _) = self.stream(ticks)?;
        let terminal = self.terminal()?;
        Ok(json!([202, streamed, terminal["state"].clone()]))
    }
    fn enqueue_evidence(&self) -> Result<Value, Failure> {
        let before = self.project.service.evaluated(&self.id)?;
        let (streamed, _) = self.stream(&Scenario::new(None).frames())?;
        let after = self.project.service.evaluated(&self.id)?;
        let terminal = self.terminal()?;
        Ok(json!([
            202,
            before,
            streamed,
            after,
            terminal["state"].clone()
        ]))
    }
    fn invalid_tick_evidence(&self) -> Result<Value, Failure> {
        let mut frames = Scenario::new(None).frames();
        frames[1]["ue"]["position_m"] = json!([-20000, 0, 1.5]);
        let (status, problem) = self.stream(&frames)?;
        Ok(json!([
            status,
            problem["code"].clone(),
            self.job()?["state"].clone(),
            self.not_evaluated()?,
        ]))
    }
    fn not_evaluated(&self) -> Result<bool, Failure> {
        Ok(!self.project.service.evaluated(&self.id)?)
    }
    fn empty_stream_evidence(&self) -> Result<Value, Failure> {
        let (status, problem) = self.raw_ticks(
            "X-Tick-Count: 1\r\nTransfer-Encoding: chunked\r\n",
            "0\r\n\r\n",
        )?;
        Ok(json!([
            status,
            problem["code"].clone(),
            !self.project.ticks_store(&self.id)?.try_exists()?,
            self.job()?["state"].clone(),
        ]))
    }
    fn missing_declared_evidence(&self) -> Result<Value, Failure> {
        let (status, problem) = self.raw_ticks("Transfer-Encoding: chunked\r\n", "0\r\n\r\n")?;
        Ok(json!([
            status,
            problem["code"].clone(),
            !self.project.ticks_store(&self.id)?.try_exists()?,
        ]))
    }
    fn malformed_line_evidence(&self) -> Result<Value, Failure> {
        let (status, problem) = self.raw_ticks(
            "X-Tick-Count: 1\r\nTransfer-Encoding: chunked\r\n",
            "1\r\n\n\r\n7\r\n{broken\r\n0\r\n\r\n",
        )?;
        Ok(json!([
            status,
            problem["code"].clone(),
            !self.project.ticks_store(&self.id)?.try_exists()?,
            self.job()?["state"].clone(),
        ]))
    }
    fn aborted_content_length_evidence(&self) -> Result<Value, Failure> {
        let frames = Scenario::new(None).frames();
        let first = serde_json::to_string(&frames[0]).expect("serialize tick");
        // Declared above tiny_http's eager-read threshold so the body is streamed lazily.
        let head = format!(
            "X-Tick-Count: 2\r\nContent-Length: {}\r\n",
            first.len() + 2048
        );
        let (status, problem) = self.raw_ticks(&head, &format!("{first}\n"))?;
        Ok(json!([
            status,
            problem["code"].clone(),
            !self.project.ticks_store(&self.id)?.try_exists()?,
            self.job()?["state"].clone(),
        ]))
    }
    fn aborted_chunked_evidence(&self) -> Result<Value, Failure> {
        let frames = Scenario::new(None).frames();
        let first = serde_json::to_string(&frames[0]).expect("serialize tick");
        let chunk = format!("{:x}\r\n{first}\r\n", first.len());
        let (status, problem) =
            self.raw_ticks("X-Tick-Count: 2\r\nTransfer-Encoding: chunked\r\n", &chunk)?;
        Ok(json!([
            status,
            problem["code"].clone(),
            !self.project.ticks_store(&self.id)?.try_exists()?,
            self.job()?["state"].clone(),
        ]))
    }
    fn occupied_store_evidence(&self) -> Result<Value, Failure> {
        std::fs::create_dir(self.project.ticks_store(&self.id)?)?;
        let (status, problem) = self.stream(&Scenario::new(None).frames())?;
        Ok(json!([status, problem["code"].clone()]))
    }
    fn unwritable_store_evidence(&self) -> Result<Value, Failure> {
        use std::os::unix::fs::PermissionsExt;
        self.job()?;
        let directory = self
            .project
            .ticks_store(&self.id)?
            .parent()
            .ok_or("store parent missing")?
            .to_owned();
        std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o555))?;
        let (status, problem) = self.stream(&Scenario::new(None).frames())?;
        std::fs::set_permissions(&directory, std::fs::Permissions::from_mode(0o755))?;
        Ok(json!([status, problem["code"].clone()]))
    }
    fn store_evidence(&self) -> Result<Value, Failure> {
        self.stream(&Scenario::new(None).frames())?;
        self.terminal()?;
        let path = self.project.ticks_store(&self.id)?;
        let exists = path.is_file();
        let store = std::fs::read_to_string(&path)?;
        Ok(json!([exists, store.lines().count()]))
    }
    fn large_stream(&self, ticks: &[Value]) -> Result<(u16, usize), Failure> {
        let (status, _) = self.stream(ticks)?;
        let stored = std::fs::read_to_string(self.project.ticks_store(&self.id)?)?
            .lines()
            .count();
        Ok((status, stored))
    }
}

/// Streaming tick frames to one project's jobs route.
struct TickStream<'a> {
    project: &'a StreamedProject,
}
impl TickStream<'_> {
    fn send(&self, id: &str, ticks: &[Value]) -> Result<(u16, Value), Failure> {
        let mut lines = ticks
            .iter()
            .map(|tick| serde_json::to_string(tick).expect("serialize streamed tick"));
        Ok(self.project.service.client.stream(
            &format!("{}/{id}/ticks", self.project.path),
            u64::try_from(ticks.len())?,
            &mut lines,
        )?)
    }
}

/// The service/project pair used by most evidence fixtures.
struct Streamed {
    project: StreamedProject,
}
impl Streamed {
    fn launch() -> Result<Self, Failure> {
        Ok(Self {
            project: StreamedService::launch()?.open()?,
        })
    }
    fn admit(&self) -> Result<AdmittedJob<'_>, Failure> {
        self.project.admit(&Scenario::static_wire())
    }
    fn refused_ticks_evidence(&self) -> Result<Value, Failure> {
        let scalar = self.project.admit(&json!({"schema_version":1,
            "kind":"antenna.element.evaluate","model":{"id":"3gpp-element"},
            "direction":{"zenith_deg":90,"azimuth_deg":0}}))?;
        let refused_scalar = scalar.stream(&Scenario::new(None).frames())?;
        let job = self.admit()?;
        job.stream(&Scenario::new(None).frames())?;
        job.terminal()?;
        let refused_completed = job.stream(&Scenario::new(None).frames())?;
        Ok(json!([
            refused_scalar.0,
            refused_scalar.1["code"],
            refused_completed.0,
            refused_completed.1["code"]
        ]))
    }
}

#[test]
fn admits_a_scenario_in_two_phases() {
    let run = Streamed::launch().expect("launch an owned service");
    let job = run.admit().expect("admit the static scenario");
    assert_eq!(
        job.two_phase(&Scenario::new(None).frames())
            .expect("submit a scenario through both admission phases"),
        json!([202, 202, "succeeded"]),
        "a static admission followed by streamed ticks must run to completion"
    );
}

#[test]
fn streams_many_ticks_without_a_request_size_cap() {
    let (ticks, bytes) = Scenario::large(620);
    let run = Streamed::launch().expect("launch an owned service");
    let job = run.admit().expect("admit the static scenario");
    let observed = job.large_stream(&ticks).expect("stream a large scenario");
    assert_eq!(
        (bytes > 65536, observed.0, observed.1),
        (true, 202, 620),
        "a large streamed scenario must be accepted and stored without a request-size cap"
    );
}

#[test]
fn enqueues_only_after_ticks_complete() {
    let run = Streamed::launch().expect("launch an owned service");
    let job = run.admit().expect("admit the static scenario");
    assert_eq!(
        job.enqueue_evidence()
            .expect("observe enqueue timing around the tick stream"),
        json!([202, false, 202, true, "succeeded"]),
        "phase one must record without enqueueing; the job may run only after the stream completes"
    );
}

#[test]
fn rejects_an_invalid_tick_during_streaming_without_enqueueing() {
    let run = Streamed::launch().expect("launch an owned service");
    let job = run.admit().expect("admit the static scenario");
    assert_eq!(
        job.invalid_tick_evidence()
            .expect("reject an invalid tick without enqueueing the job"),
        json!([422, "invalid_configuration", "queued", true]),
        "an invalid tick must fail the stream, leave the job queued and never reach the worker"
    );
}

#[test]
fn rejects_ticks_for_a_non_timeline_or_completed_job() {
    let run = Streamed::launch().expect("launch an owned service");
    assert_eq!(
        run.refused_ticks_evidence()
            .expect("reject tick streams for jobs that are not awaiting ticks"),
        json!([409, "ticks_refused", 409, "ticks_refused"]),
        "tick streams must be refused for non-timeline jobs and jobs whose ticks already completed"
    );
}

#[test]
fn rejects_an_empty_tick_stream_without_enqueueing() {
    let run = Streamed::launch().expect("launch an owned service");
    let job = run.admit().expect("admit the static scenario");
    assert_eq!(
        job.empty_stream_evidence()
            .expect("reject an empty tick stream"),
        json!([422, "invalid_configuration", true, "queued"]),
        "an empty stream must be rejected, its store discarded and the job never enqueued"
    );
}

#[test]
fn rejects_a_malformed_tick_line_without_enqueueing() {
    let run = Streamed::launch().expect("launch an owned service");
    let job = run.admit().expect("admit the static scenario");
    assert_eq!(
        job.malformed_line_evidence()
            .expect("reject a malformed tick line"),
        json!([422, "invalid_configuration", true, "queued"]),
        "a malformed tick line must fail the stream, discard the store and leave the job queued"
    );
}

#[test]
fn discards_the_partial_store_when_the_content_length_stream_is_aborted() {
    let run = Streamed::launch().expect("launch an owned service");
    let job = run.admit().expect("admit the static scenario");
    assert_eq!(
        job.aborted_content_length_evidence()
            .expect("discard the partial store after a short content-length body"),
        json!([422, "invalid_configuration", true, "queued"]),
        "a content-length body that ends early must be rejected and never enqueue the job"
    );
}

#[test]
fn discards_the_partial_store_when_the_chunked_stream_is_aborted() {
    let run = Streamed::launch().expect("launch an owned service");
    let job = run.admit().expect("admit the static scenario");
    assert_eq!(
        job.aborted_chunked_evidence()
            .expect("discard the partial store after an unterminated chunked body"),
        json!([422, "invalid_configuration", true, "queued"]),
        "a chunked body that ends without its declared ticks must be rejected and never enqueue"
    );
}

#[test]
fn rejects_a_ticks_stream_without_a_declared_tick_count() {
    let run = Streamed::launch().expect("launch an owned service");
    let job = run.admit().expect("admit the static scenario");
    assert_eq!(
        job.missing_declared_evidence()
            .expect("refuse a stream without a declared tick count"),
        json!([400, "invalid_tick_count", true]),
        "a tick stream without an X-Tick-Count header must be rejected before any store exists"
    );
}

#[test]
fn bounds_a_noncanonical_ticks_path_with_the_json_contract() {
    let run = Streamed::launch().expect("launch an owned service");
    let job = run.admit().expect("admit the static scenario");
    let status = run
        .project
        .noncanonical_ticks_status(&job.id)
        .expect("apply the JSON body contract to a noncanonical ticks path");
    assert_eq!(
        status, 415,
        "a noncanonical path ending in /ticks must not bypass the JSON body boundary"
    );
}

#[test]
fn rejects_a_ticks_stream_when_the_store_cannot_be_published() {
    let run = Streamed::launch().expect("launch an owned service");
    let job = run.admit().expect("admit the static scenario");
    assert_eq!(
        job.occupied_store_evidence()
            .expect("reject a stream when the store path is occupied"),
        json!([500, "job_storage_error"]),
        "a store path that cannot be published must fail the stream with job_storage_error"
    );
}

#[test]
fn rejects_a_ticks_stream_when_the_store_cannot_be_created() {
    let run = Streamed::launch().expect("launch an owned service");
    let job = run.admit().expect("admit the static scenario");
    assert_eq!(
        job.unwritable_store_evidence()
            .expect("reject a stream when the job store is unwritable"),
        json!([500, "job_storage_error"]),
        "an unwritable job store must fail the stream with job_storage_error"
    );
}

#[test]
fn rejects_ticks_for_an_unknown_or_wrong_project_job() {
    let service = StreamedService::launch().expect("launch an owned service");
    assert_eq!(
        service
            .foreign_ticks_evidence()
            .expect("reject ticks for jobs outside the selected project"),
        json!([404, "job_not_found", 404, "job_not_found"]),
        "tick streams must 404 for unknown jobs and jobs of another project"
    );
}

#[test]
fn admits_a_valid_timeline_scenario_with_the_frozen_snapshot() {
    let run = Streamed::launch().expect("launch an owned service");
    assert_eq!(
        run.project
            .admission_evidence(&Scenario::static_wire())
            .expect("admit a static timeline scenario"),
        json!([202, Scenario::frozen_snapshot()]),
        "a valid static timeline scenario must be admitted with its frozen resolved snapshot"
    );
}

#[test]
fn rejects_an_invalid_timeline_scenario_with_422() {
    let (status, problem) = Scenario::new(Some(("/nodes/relay", json!({}))))
        .case()
        .admission()
        .expect("observe timeline rejection");
    assert_eq!(
        (status, problem["code"].clone()),
        (422, json!("invalid_configuration")),
        "an unknown node must fail admission before queueing with invalid_configuration"
    );
}

#[test]
fn rejects_inline_ticks_at_admission_with_422() {
    let (status, problem) = EndpointCase::new(Scenario::wire())
        .admission()
        .expect("observe inline tick rejection");
    assert_eq!(
        (status, problem["code"].clone()),
        (422, json!("invalid_configuration")),
        "inline tick sequences must be rejected so scenarios stream into job storage"
    );
}

#[test]
fn runs_a_tiny_timeline_to_completion() {
    let run = Streamed::launch().expect("launch an owned service");
    let job = run.admit().expect("admit the static scenario");
    assert_eq!(
        job.two_phase(&Scenario::new(None).frames())
            .expect("run a tiny timeline to completion"),
        json!([202, 202, "succeeded"]),
        "a tiny streamed timeline must run to completion"
    );
}

#[test]
fn stores_ticks_in_the_job_owned_store() {
    let run = Streamed::launch().expect("launch an owned service");
    let job = run.admit().expect("admit the static scenario");
    assert_eq!(
        job.store_evidence()
            .expect("observe the job-owned tick store"),
        json!([true, 2]),
        "completed streamed ticks must remain in the job-owned .ticks store"
    );
}

fn expected_series() -> Value {
    json!([
        {"tick":0,"t_s":0.0,"gnb_position_m":[0.0,0.0,25.0],"ue_position_m":[100.0,0.0,1.5],
         "gnb_orientation":{"bearing_deg":0.0,"downtilt_deg":0.0,"slant_deg":0.0},
         "ue_orientation":{"bearing_deg":180.0,"downtilt_deg":0.0,"slant_deg":0.0}},
        {"tick":1,"t_s":0.0005,"gnb_position_m":[0.0,0.0,25.0],"ue_position_m":[100.005,0.0,1.5],
         "gnb_orientation":{"bearing_deg":0.0,"downtilt_deg":0.0,"slant_deg":0.0},
         "ue_orientation":{"bearing_deg":180.0,"downtilt_deg":0.0,"slant_deg":0.0}}])
}

#[test]
fn returns_the_full_time_series_from_result() {
    assert_eq!(
        Scenario::new(None)
            .series()
            .expect("read the completed timeline series"),
        expected_series(),
        "result must contain the full ordered time series with the effective node state per tick"
    );
}

struct StreamedResult;
impl StreamedResult {
    fn evidence() -> Result<Value, Failure> {
        let run = Streamed::launch()?;
        let job = run.admit()?;
        job.stream(&Scenario::new(None).frames())?;
        job.terminal()?;
        let (status, framing, result) = run.project.service.streamed_get(&job.path("/result"))?;
        Ok(json!([status, framing, projected(&result)?]))
    }
}

#[test]
fn returns_the_streamed_time_series_from_result() {
    assert_eq!(
        StreamedResult::evidence().expect("read the streamed timeline series"),
        json!([200, "chunked", expected_series()]),
        "the timeline result must stream chunked from the result store with the full ordered series"
    );
}

fn failure_evidence(frames: Vec<Value>) -> Result<Value, Failure> {
    let run = Streamed::launch()?;
    let job = run.admit()?;
    job.stream(&frames)?;
    let terminal = job.terminal()?;
    let (status, problem) = job.result()?;
    Ok(json!([
        terminal["state"].clone(),
        terminal["error"]["code"].clone(),
        terminal["result"].is_null(),
        status,
        problem["code"].clone(),
        !run.project.result_exists(&job.id)?,
    ]))
}

fn expected_zero_distance_failure() -> Value {
    json!([
        json!("failed"),
        json!("invalid_link_budget_input"),
        true,
        json!(409),
        json!("result_not_available"),
        true,
    ])
}

#[test]
fn classifies_zero_distance_ticks_as_invalid_link_budget_input() {
    let frames = vec![Scenario::frame(0.0), Scenario::frame(0.0)];
    assert_eq!(
        failure_evidence(frames).expect("observe the failed timeline"),
        expected_zero_distance_failure(),
        "a zero-distance tick must fail as an invalid budget input with no result anywhere"
    );
}

fn expected_height_failure() -> Value {
    json!([
        json!("failed"),
        json!("unsupported_link_budget_input"),
        true,
        json!(409),
        json!("result_not_available"),
        true,
    ])
}

#[test]
fn classifies_out_of_domain_heights_as_unsupported_link_budget_input() {
    let frames = vec![
        Scenario::frame_with_height(13.5),
        Scenario::frame_with_height(13.5),
    ];
    assert_eq!(
        failure_evidence(frames).expect("observe the failed timeline"),
        expected_height_failure(),
        "an out-of-domain UT height must fail as an unsupported budget input with no result"
    );
}

struct BoundaryVisit {
    permit: mpsc::Sender<()>,
}
impl BoundaryVisit {
    fn new(permit: mpsc::Sender<()>) -> Self {
        Self { permit }
    }
}
struct BoundaryEvaluation {
    visits: mpsc::Sender<BoundaryVisit>,
    numerical: NumericalEvaluation<'static>,
}
impl BoundaryEvaluation {
    fn new(visits: mpsc::Sender<BoundaryVisit>, numerical: NumericalEvaluation<'static>) -> Self {
        Self { visits, numerical }
    }
}
impl JobEvaluation for BoundaryEvaluation {
    fn evaluate(
        &self,
        job: &Value,
        directory: &std::path::Path,
        progress: &dyn EvaluationProgress,
    ) -> Result<EvaluationOutcome, EvaluationFailure> {
        self.numerical
            .evaluate(job, directory, &GatedBoundary::new(progress, &self.visits))
    }
}
struct GatedBoundary<'a> {
    progress: &'a dyn EvaluationProgress,
    visits: &'a mpsc::Sender<BoundaryVisit>,
}
impl<'a> GatedBoundary<'a> {
    fn new(progress: &'a dyn EvaluationProgress, visits: &'a mpsc::Sender<BoundaryVisit>) -> Self {
        Self { progress, visits }
    }
}
impl EvaluationProgress for GatedBoundary<'_> {
    fn checkpoint(&self, completed: u64) -> Result<bool, Failure> {
        let proceed = self.progress.checkpoint(completed)?;
        let (permit, gate) = std::sync::mpsc::channel();
        self.visits.send(BoundaryVisit::new(permit))?;
        gate.recv_timeout(Duration::from_secs(30))?;
        Ok(proceed)
    }
}
struct GatedTimeline {
    configuration: Value,
}
impl GatedTimeline {
    fn new(configuration: Value) -> Self {
        Self { configuration }
    }
    fn launch(&self) -> Result<BoundRun, Failure> {
        let runtime = RuntimeSpace::new("sls timeline runtime ").directory()?;
        let project = RuntimeSpace::new("sls timeline project ").directory()?;
        let path = runtime.path().to_owned();
        let (ready, readiness) = std::sync::mpsc::channel();
        let (sender, visits) = std::sync::mpsc::channel();
        let evaluation = Arc::new(BoundaryEvaluation::new(
            sender,
            NumericalEvaluation::bundled(env!("CARGO_PKG_VERSION"))
                .expect("parse the bundled scenarios"),
        ));
        let home = tempfile::tempdir()?;
        let home_path = home.path().to_owned();
        let thread = std::thread::spawn(move || {
            HttpService::with_evaluation(&path, evaluation, &sls_ui::StaticAssets, &home_path)
                .serve(&mut Readiness::new(ready))
        });
        let server = OwnedServer::new(runtime, home, thread, readiness);
        let client = HttpClient::new(server.record()?.port);
        let (_, opened) = client.exchange(
            "POST",
            "/v1/projects",
            Some(&json!({"root":project.path()})),
        )?;
        let project_id = opened["id"].as_str().ok_or("project ID missing")?;
        let path = format!("/v1/projects/{project_id}/jobs");
        let (status, admitted) = client.exchange(
            "POST",
            &path,
            Some(&json!({"configuration":self.configuration})),
        )?;
        if status != 202 {
            return Err(format!("timeline admission failed ({status}): {admitted}").into());
        }
        let id = admitted["id"].as_str().ok_or("admitted ID missing")?;
        let frames = Scenario::new(None).frames();
        let mut lines = frames
            .iter()
            .map(|tick| serde_json::to_string(tick).expect("serialize streamed tick"));
        let (status, streamed) = client.stream(&format!("{path}/{id}/ticks"), 2, &mut lines)?;
        if status != 202 {
            return Err(format!("tick streaming failed ({status}): {streamed}").into());
        }
        Ok(BoundRun {
            client,
            _server: server,
            _project: project,
            path,
            admitted,
            visits,
        })
    }
    fn cancelled_evidence(&self) -> Result<Value, Failure> {
        let run = self.launch()?;
        let first = run.visit()?;
        run.release(&first)?;
        let second = run.visit()?;
        run.cancel()?;
        run.release(&second)?;
        let third = run.visit()?;
        run.release(&third)?;
        run.terminal()?;
        let (status, problem) = run.result_exchange()?;
        let id = run.admitted["id"].as_str().ok_or("admitted ID missing")?;
        let store = run
            ._project
            .path()
            .join(".sls/jobs")
            .join(format!("{id}.result"));
        Ok(json!([
            status,
            problem["code"].clone(),
            !store.try_exists()?
        ]))
    }
    fn completed_run(&self) -> Result<BoundRun, Failure> {
        let run = self.launch()?;
        run.gated_progress(3)?;
        run.terminal()?;
        Ok(run)
    }
}
struct BoundRun {
    client: HttpClient,
    _server: OwnedServer,
    _project: tempfile::TempDir,
    path: String,
    admitted: Value,
    visits: std::sync::mpsc::Receiver<BoundaryVisit>,
}
impl BoundRun {
    fn visit(&self) -> Result<BoundaryVisit, Failure> {
        Ok(self.visits.recv_timeout(Duration::from_secs(30))?)
    }
    fn release(&self, visit: &BoundaryVisit) -> Result<(), Failure> {
        visit.permit.send(())?;
        Ok(())
    }
    fn gated_progress(&self, count: usize) -> Result<Vec<(u64, u64)>, Failure> {
        let mut progress = Vec::with_capacity(count);
        for _ in 0..count {
            let visit = self.visit()?;
            let job = self.job_snapshot()?;
            progress.push((
                job["progress"]["completed_points"]
                    .as_u64()
                    .ok_or("completed_points missing")?,
                job["progress"]["total_points"]
                    .as_u64()
                    .ok_or("total_points missing")?,
            ));
            self.release(&visit)?;
        }
        Ok(progress)
    }
    fn job_snapshot(&self) -> Result<Value, Failure> {
        let id = self.admitted["id"].as_str().ok_or("admitted ID missing")?;
        Ok(self
            .client
            .exchange("GET", &format!("{}/{id}", self.path), None)?
            .1)
    }
    fn short_summary_result(&self) -> Result<(u16, Value), Failure> {
        let id = self.admitted["id"].as_str().ok_or("admitted ID missing")?;
        let record_path = self._project.path().join(".sls/jobs").join(id);
        let mut record: Value = serde_json::from_slice(&std::fs::read(&record_path)?)?;
        record["result"]["rows"] = json!(1);
        std::fs::write(&record_path, serde_json::to_vec(&record)?)?;
        Ok(self
            .client
            .exchange("GET", &format!("{}/{id}/result", self.path), None)?)
    }
    fn missing_store_result(&self) -> Result<(u16, Value), Failure> {
        let id = self.admitted["id"].as_str().ok_or("admitted ID missing")?;
        std::fs::remove_file(
            self._project
                .path()
                .join(".sls/jobs")
                .join(format!("{id}.result")),
        )?;
        self.result_exchange()
    }
    fn cancel(&self) -> Result<u16, Failure> {
        let id = self.admitted["id"].as_str().ok_or("admitted ID missing")?;
        Ok(self
            .client
            .exchange(
                "POST",
                &format!("{}/{id}/cancel", self.path),
                Some(&json!({})),
            )?
            .0)
    }
    fn terminal(&self) -> Result<Value, Failure> {
        let id = self.admitted["id"].as_str().ok_or("admitted ID missing")?;
        let deadline = std::time::Instant::now() + Duration::from_secs(30);
        loop {
            let (status, job) =
                self.client
                    .exchange("GET", &format!("{}/{id}", self.path), None)?;
            if status != 200 {
                return Err(format!("timeline inspection failed ({status}): {job}").into());
            }
            if !matches!(job["state"].as_str(), Some("queued" | "running")) {
                return Ok(job);
            }
            if std::time::Instant::now() >= deadline {
                return Err(format!("timeline did not reach a terminal state: {job}").into());
            }
        }
    }
    fn result_exchange(&self) -> Result<(u16, Value), Failure> {
        let id = self.admitted["id"].as_str().ok_or("admitted ID missing")?;
        Ok(self
            .client
            .exchange("GET", &format!("{}/{id}/result", self.path), None)?)
    }
}
impl Drop for BoundRun {
    fn drop(&mut self) {
        for visit in self.visits.try_iter() {
            let _ = visit.permit.send(());
        }
    }
}

#[test]
fn reports_progress_per_tick() {
    let run = GatedTimeline::new(Scenario::static_wire())
        .launch()
        .expect("launch a gated timeline");
    assert_eq!(
        run.gated_progress(3).expect("per-tick progress snapshots"),
        vec![(0, 2), (1, 2), (2, 2)],
        "each published checkpoint must read back as completed_ticks/total_points through the public job route"
    );
}

/// One completed timeline whose job-owned result store has been damaged.
struct DamagedStore<'a> {
    run: &'a BoundRun,
    damage: fn(&std::path::Path),
}
impl<'a> DamagedStore<'a> {
    fn truncated(run: &'a BoundRun) -> Self {
        Self {
            run,
            damage: truncate_store,
        }
    }
    fn reordered_ticks(run: &'a BoundRun) -> Self {
        Self {
            run,
            damage: reorder_store_ticks,
        }
    }
    fn unflattenable_row(run: &'a BoundRun) -> Self {
        Self {
            run,
            damage: break_store_row_position,
        }
    }
    fn schema_invalid_row(run: &'a BoundRun) -> Self {
        Self {
            run,
            damage: remove_store_row_convention,
        }
    }
    fn rejection(&self) -> Result<(u16, Value), Failure> {
        let id = self.run.admitted["id"]
            .as_str()
            .ok_or("admitted ID missing")?;
        let store = self
            .run
            ._project
            .path()
            .join(".sls/jobs")
            .join(format!("{id}.result"));
        (self.damage)(&store);
        Ok(self
            .run
            .client
            .exchange("GET", &format!("{}/{id}/result", self.run.path), None)?)
    }
}

fn truncate_store(store: &std::path::Path) {
    let content = std::fs::read_to_string(store).expect("read result store");
    let first = content.lines().next().expect("first store row");
    std::fs::write(store, format!("{first}\n")).expect("shorten result store");
}

fn reorder_store_ticks(store: &std::path::Path) {
    let content = std::fs::read_to_string(store).expect("read result store");
    let mut lines = content.lines().map(str::to_owned).collect::<Vec<_>>();
    lines[1] = lines[1].replacen("\"tick\":1", "\"tick\":0", 1);
    std::fs::write(store, format!("{}\n", lines.join("\n"))).expect("rewrite store");
}

/// Rewrite the first store row with the supplied mutation.
fn damage_first_row(store: &std::path::Path, damage: impl FnOnce(&mut Value)) {
    let content = std::fs::read_to_string(store).expect("read result store");
    let mut lines = content.lines().map(str::to_owned).collect::<Vec<_>>();
    let mut row: Value = serde_json::from_str(&lines[0]).expect("parse first store row");
    damage(&mut row);
    lines[0] = serde_json::to_string(&row).expect("serialize damaged row");
    std::fs::write(store, format!("{}\n", lines.join("\n"))).expect("rewrite store");
}

fn break_store_row_position(store: &std::path::Path) {
    damage_first_row(store, |row| row["gnb_position_m"] = json!([0.0, 0.0]));
}

fn remove_store_row_convention(store: &std::path::Path) {
    damage_first_row(store, |row| {
        row.as_object_mut()
            .expect("row object")
            .remove("bandwidth_convention");
    });
}

#[test]
fn rejects_a_persisted_timeline_with_a_missing_row() {
    let run = GatedTimeline::new(Scenario::static_wire())
        .completed_run()
        .expect("complete a timeline");
    let (status, problem) = DamagedStore::truncated(&run)
        .rejection()
        .expect("reject the damaged store");
    assert_eq!(
        (status, problem["code"].clone()),
        (500, json!("invalid_run_record")),
        "a persisted timeline whose store has fewer rows than the summary must be rejected"
    );
}

#[test]
fn rejects_a_persisted_timeline_with_an_out_of_order_tick() {
    let run = GatedTimeline::new(Scenario::static_wire())
        .completed_run()
        .expect("complete a timeline");
    let (status, problem) = DamagedStore::reordered_ticks(&run)
        .rejection()
        .expect("reject the damaged store");
    assert_eq!(
        (status, problem["code"].clone()),
        (500, json!("invalid_run_record")),
        "a persisted timeline whose store ticks do not match their indices must be rejected"
    );
}

#[test]
fn rejects_a_succeeded_record_whose_summary_differs_from_its_snapshot() {
    let run = GatedTimeline::new(Scenario::static_wire())
        .completed_run()
        .expect("complete a timeline");
    let (status, problem) = run
        .short_summary_result()
        .expect("reject the inconsistent summary");
    assert_eq!(
        (
            status,
            problem["code"].clone(),
            problem["cause"]["message"].clone()
        ),
        (
            500,
            json!("invalid_run_record"),
            json!("invalid run record: persisted result row count differs from snapshot")
        ),
        "a persisted timeline whose summary row count differs from tick_count must be rejected"
    );
}

#[test]
fn rejects_a_succeeded_record_with_an_unflattenable_store_row() {
    let run = GatedTimeline::new(Scenario::static_wire())
        .completed_run()
        .expect("complete a timeline");
    let (status, problem) = DamagedStore::unflattenable_row(&run)
        .rejection()
        .expect("reject the unflattenable row");
    assert_eq!(
        (status, problem["code"].clone()),
        (500, json!("invalid_run_record")),
        "a stored row that cannot be flattened must be rejected by record validation, not mid-export"
    );
}

#[test]
fn rejects_a_succeeded_record_with_a_schema_invalid_store_row() {
    let run = GatedTimeline::new(Scenario::static_wire())
        .completed_run()
        .expect("complete a timeline");
    let (status, problem) = DamagedStore::schema_invalid_row(&run)
        .rejection()
        .expect("reject the schema-invalid row");
    assert_eq!(
        (status, problem["code"].clone()),
        (500, json!("invalid_run_record")),
        "a stored row that violates the persisted TimelineRow contract must be rejected"
    );
}

/// One timeline whose result-store path is occupied by a directory, so terminal
/// publication and the store discard both observe a storage fault.
fn occupied_result_evidence() -> Result<Value, Failure> {
    let run = Streamed::launch()?;
    let job = run.admit()?;
    std::fs::create_dir(run.project.result_path(&job.id)?)?;
    let terminal = {
        job.stream(&Scenario::new(None).frames())?;
        job.terminal()?
    };
    let next = run.admit()?;
    let second = next.two_phase(&Scenario::new(None).frames())?;
    Ok(json!([
        terminal["state"].clone(),
        terminal["error"]["code"].clone(),
        second[2].clone(),
    ]))
}

#[test]
fn publishes_the_failed_record_and_keeps_the_worker_when_the_store_cannot_be_discarded() {
    assert_eq!(
        occupied_result_evidence().expect("finish a timeline whose store cannot be discarded"),
        json!(["failed", "worker_evaluation_failed", "succeeded"]),
        "a discard fault after terminal publication must not strand the job or the worker"
    );
}

fn missing_store_listing_evidence() -> Result<Value, Failure> {
    let run = Streamed::launch()?;
    let job = run.admit()?;
    job.stream(&Scenario::new(None).frames())?;
    job.terminal()?;
    std::fs::remove_file(run.project.result_path(&job.id)?)?;
    let (status, problem) = run
        .project
        .service
        .client
        .exchange("GET", &run.project.path, None)?;
    Ok(json!([status, problem["code"].clone()]))
}

#[test]
fn rejects_a_listing_when_a_timeline_result_store_is_missing() {
    assert_eq!(
        missing_store_listing_evidence().expect("reject the listing"),
        json!([500, "job_storage_error"]),
        "a job listing must reject a succeeded timeline whose result store is missing"
    );
}

/// One timeline left running with a partial result store when its service dies,
/// then recovered by a fresh boot of the same project.
fn interrupted_store_evidence() -> Result<Value, Failure> {
    let runtime = RuntimeSpace::new("sls interrupt runtime ").directory()?;
    let project = RuntimeSpace::new("sls interrupt project ").directory()?;
    let path = runtime.path().to_owned();
    let (ready, readiness) = std::sync::mpsc::channel();
    let (sender, visits) = std::sync::mpsc::channel();
    let evaluation = Arc::new(BoundaryEvaluation::new(
        sender,
        NumericalEvaluation::bundled(env!("CARGO_PKG_VERSION"))
            .expect("parse the bundled scenarios"),
    ));
    let home = tempfile::tempdir()?;
    let home_path = home.path().to_owned();
    let thread = std::thread::spawn(move || {
        HttpService::with_evaluation(&path, evaluation, &sls_ui::StaticAssets, &home_path)
            .serve(&mut Readiness::new(ready))
    });
    let server = OwnedServer::new(runtime, home, thread, readiness);
    let client = HttpClient::new(server.record()?.port);
    let (_, opened) = client.exchange(
        "POST",
        "/v1/projects",
        Some(&json!({"root":project.path()})),
    )?;
    let project_id = opened["id"].as_str().ok_or("project ID missing")?;
    let path = format!("/v1/projects/{project_id}/jobs");
    let (status, admitted) = client.exchange(
        "POST",
        &path,
        Some(&json!({"configuration":Scenario::static_wire()})),
    )?;
    if status != 202 {
        return Err(format!("timeline admission failed ({status}): {admitted}").into());
    }
    let id = admitted["id"]
        .as_str()
        .ok_or("admitted ID missing")?
        .to_owned();
    let frames = Scenario::new(None).frames();
    let mut lines = frames
        .iter()
        .map(|tick| serde_json::to_string(tick).expect("serialize streamed tick"));
    let (streamed, _) = client.stream(&format!("{path}/{id}/ticks"), 2, &mut lines)?;
    if streamed != 202 {
        return Err(format!("tick streaming failed ({streamed})").into());
    }
    let first = visits.recv_timeout(Duration::from_secs(30))?;
    first.permit.send(())?;
    let _held = visits.recv_timeout(Duration::from_secs(30))?;
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    loop {
        match client.exchange("GET", "/v1/health", None) {
            Err(_) => break,
            Ok(_) if std::time::Instant::now() >= deadline => {
                return Err("the interrupted service did not stop".into());
            }
            Ok(_) => std::thread::yield_now(),
        }
    }
    drop(server);
    let runtime_b = RuntimeSpace::new("sls recovery runtime ").directory()?;
    let path_b = runtime_b.path().to_owned();
    let home_b = tempfile::tempdir()?;
    let home_b_path = home_b.path().to_owned();
    let (ready_b, readiness_b) = std::sync::mpsc::channel();
    let thread_b = std::thread::spawn(move || {
        HttpService::new(&path_b, &sls_ui::StaticAssets, &home_b_path)
            .serve(&mut Readiness::new(ready_b))
    });
    let server_b = OwnedServer::new(runtime_b, home_b, thread_b, readiness_b);
    let client_b = HttpClient::new(server_b.record()?.port);
    let (reopened, _) = client_b.exchange(
        "POST",
        "/v1/projects",
        Some(&json!({"root":project.path()})),
    )?;
    if reopened != 200 && reopened != 201 {
        return Err(format!("project reopen failed ({reopened})").into());
    }
    let (_, recovered) = client_b.exchange("GET", &format!("{path}/{id}"), None)?;
    let store_exists = project
        .path()
        .join(".sls/jobs")
        .join(format!("{id}.result"))
        .try_exists()?;
    Ok(json!([
        recovered["state"].clone(),
        recovered["error"]["code"].clone(),
        !store_exists,
    ]))
}

#[test]
fn discards_the_partial_result_store_when_recovery_interrupts_a_timeline() {
    assert_eq!(
        interrupted_store_evidence().expect("recover the interrupted timeline"),
        json!(["failed", "server_interrupted", true]),
        "an interrupted timeline must be failed by recovery and its partial result store discarded"
    );
}

#[test]
fn fails_a_succeeded_record_with_a_missing_result_store() {
    let run = GatedTimeline::new(Scenario::static_wire())
        .completed_run()
        .expect("complete a timeline");
    let (status, problem) = run
        .missing_store_result()
        .expect("reject the record without its result store");
    assert_eq!(
        (status, problem["code"].clone()),
        (500, json!("invalid_run_record")),
        "a succeeded timeline record whose result store is missing must be an error"
    );
}

struct TimelineManifest;
impl TimelineManifest {
    fn evidence(&self) -> Result<Value, Failure> {
        let job =
            ExportCase::new(Scenario::static_wire()).streamed_job(&Scenario::new(None).frames())?;
        let (status, manifest) = job.manifest_response()?;
        Ok(json!([
            status,
            manifest["row_count"],
            manifest["schema_version"]
        ]))
    }
}

#[test]
fn serves_the_timeline_manifest_from_the_result_summary() {
    assert_eq!(
        TimelineManifest
            .evidence()
            .expect("read the timeline manifest"),
        json!([200, 2, 1]),
        "the timeline manifest must carry the summary row count and the schema version"
    );
}

struct TimelineExportFormat;
impl TimelineExportFormat {
    fn evidence(&self) -> Result<Value, Failure> {
        let job =
            ExportCase::new(Scenario::static_wire()).streamed_job(&Scenario::new(None).frames())?;
        let rejected = job.export("?format=xml")?;
        Ok(json!([rejected.status, rejected.value()?["code"]]))
    }
}

#[test]
fn rejects_an_unknown_timeline_export_format_before_streaming() {
    assert_eq!(
        TimelineExportFormat
            .evidence()
            .expect("reject the unknown export format"),
        json!([400, "invalid_query"]),
        "an unsupported timeline export format must fail with invalid_query"
    );
}

#[test]
fn returns_409_for_a_cancelled_timeline() {
    assert_eq!(
        GatedTimeline::new(Scenario::static_wire())
            .cancelled_evidence()
            .expect("cancel a timeline at a tick boundary"),
        json!([409, "result_not_available", true]),
        "a timeline cancelled at a tick boundary must not expose a partial result or store"
    );
}

fn expected_timeline_columns() -> Value {
    json!([
        "tick [1]",
        "t_s [s]",
        "gnb_position_m_x [m]",
        "gnb_position_m_y [m]",
        "gnb_position_m_z [m]",
        "ue_position_m_x [m]",
        "ue_position_m_y [m]",
        "ue_position_m_z [m]",
        "gnb_orientation_bearing_deg [deg]",
        "gnb_orientation_downtilt_deg [deg]",
        "gnb_orientation_slant_deg [deg]",
        "ue_orientation_bearing_deg [deg]",
        "ue_orientation_downtilt_deg [deg]",
        "ue_orientation_slant_deg [deg]",
        "gnb_element_gain_dbi [dBi]",
        "gnb_array_power_gain_linear [1]",
        "gnb_total_gain_dbi [dBi]",
        "ue_element_gain_dbi [dBi]",
        "ue_array_power_gain_linear [1]",
        "ue_total_gain_dbi [dBi]",
        "propagation_path_loss_db [dB]",
        "propagation_horizontal_distance_m [m]",
        "propagation_spatial_distance_m [m]",
        "propagation_breakpoint_m [m]",
        "propagation_branch",
        "received_signal_w [W]",
        "received_signal_dbm [dBm]",
        "noise_w [W]",
        "noise_dbm [dBm]",
        "snr_db [dB]",
        "signal_integration_bandwidth_hz [Hz]",
        "noise_equivalent_bandwidth_hz [Hz]"
    ])
}

struct ExportedTimeline;
impl ExportedTimeline {
    fn observation(&self) -> Result<Value, Failure> {
        let job =
            ExportCase::new(Scenario::static_wire()).streamed_job(&Scenario::new(None).frames())?;
        let csv = job.export("?format=csv")?;
        let json = job.export("")?.value()?;
        let rows = csv.csv_rows()?;
        let cells = |row: usize| -> Result<Value, Failure> {
            let row = rows.get(row).ok_or("CSV row missing")?;
            Ok(json!({
                "tick": row["tick"],
                "t_s": row["t_s"],
                "gnb_position_m_x": row["gnb_position_m_x"],
                "gnb_position_m_y": row["gnb_position_m_y"],
                "gnb_position_m_z": row["gnb_position_m_z"],
                "ue_position_m_x": row["ue_position_m_x"],
                "ue_position_m_y": row["ue_position_m_y"],
                "ue_position_m_z": row["ue_position_m_z"],
                "gnb_orientation_bearing_deg": row["gnb_orientation_bearing_deg"],
                "gnb_orientation_downtilt_deg": row["gnb_orientation_downtilt_deg"],
                "gnb_orientation_slant_deg": row["gnb_orientation_slant_deg"],
                "ue_orientation_bearing_deg": row["ue_orientation_bearing_deg"],
                "ue_orientation_downtilt_deg": row["ue_orientation_downtilt_deg"],
                "ue_orientation_slant_deg": row["ue_orientation_slant_deg"],
                "gnb_total_gain_dbi": row["gnb_total_gain_dbi"],
                "propagation_path_loss_db": row["propagation_path_loss_db"],
                "snr_db": row["snr_db"],
            }))
        };
        Ok(json!({
            "header": csv.csv_header()?,
            "agree": super::export_support::normalized_numbers(&json["rows"]) == super::export_support::normalized_numbers(&rows),
            "first": cells(0)?,
            "second": cells(1)?,
        }))
    }
}

fn expected_export() -> Value {
    json!({
        "header": expected_timeline_columns(),
        "agree": true,
        "first": {
            "tick": 0.0,
            "t_s": 0.0,
            "gnb_position_m_x": 0.0,
            "gnb_position_m_y": 0.0,
            "gnb_position_m_z": 25.0,
            "ue_position_m_x": 100.0,
            "ue_position_m_y": 0.0,
            "ue_position_m_z": 1.5,
            "gnb_orientation_bearing_deg": 0.0,
            "gnb_orientation_downtilt_deg": 0.0,
            "gnb_orientation_slant_deg": 0.0,
            "ue_orientation_bearing_deg": 180.0,
            "ue_orientation_downtilt_deg": 0.0,
            "ue_orientation_slant_deg": 0.0,
            "gnb_total_gain_dbi": 19.54447437074251,
            "propagation_path_loss_db": 83.13815667685238,
            "snr_db": 83.87447947566167,
        },
        "second": {
            "tick": 1.0,
            "t_s": 0.0005,
            "gnb_position_m_x": 0.0,
            "gnb_position_m_y": 0.0,
            "gnb_position_m_z": 25.0,
            "ue_position_m_x": 100.005,
            "ue_position_m_y": 0.0,
            "ue_position_m_z": 1.5,
            "gnb_orientation_bearing_deg": 0.0,
            "gnb_orientation_downtilt_deg": 0.0,
            "gnb_orientation_slant_deg": 0.0,
            "ue_orientation_bearing_deg": 180.0,
            "ue_orientation_downtilt_deg": 0.0,
            "ue_orientation_slant_deg": 0.0,
            "gnb_total_gain_dbi": 19.544522294387733,
            "propagation_path_loss_db": 83.13860938905819,
            "snr_db": 83.87412261074631,
        },
    })
}

#[test]
fn exports_the_timeline_as_json_and_csv() {
    assert_eq!(
        ExportedTimeline
            .observation()
            .expect("export the timeline both ways"),
        expected_export(),
        "JSON and CSV must expose the same two-row timeline with the contracted columns and values"
    );
}

struct LargeExportedTimeline;
impl LargeExportedTimeline {
    fn evidence(&self) -> Result<Value, Failure> {
        let (ticks, bytes) = Scenario::large(2000);
        let job = ExportCase::new(Scenario::static_wire()).streamed_job(&ticks)?;
        let exported = job.export("")?;
        let rows = exported.value()?["rows"]
            .as_array()
            .ok_or("export rows")?
            .len();
        Ok(json!([
            bytes > 65536,
            exported.status,
            exported.transfer_encoding,
            rows
        ]))
    }
}

#[test]
fn exports_a_large_timeline_through_the_chunked_path() {
    assert_eq!(
        LargeExportedTimeline
            .evidence()
            .expect("export a large streamed timeline"),
        json!([true, 200, "chunked", 2000]),
        "a large timeline must export row by row through the chunked streaming path"
    );
}

/// One completed timeline as observed through the project job listing.
struct ListedTimeline;
impl ListedTimeline {
    fn evidence() -> Result<Value, Failure> {
        let run = Streamed::launch()?;
        let job = run.admit()?;
        job.stream(&Scenario::new(None).frames())?;
        job.terminal()?;
        let (status, listed) =
            run.project
                .service
                .client
                .exchange("GET", &run.project.path, None)?;
        Ok(json!([status, listed["items"][0]["result"].clone()]))
    }
}

#[test]
fn lists_a_succeeded_timeline_with_its_row_count_summary() {
    assert_eq!(
        ListedTimeline::evidence().expect("list the succeeded timeline"),
        json!([200, {"rows": 2}]),
        "the job listing must carry the persisted row count summary without streaming the store"
    );
}

/// One large completed timeline exported both ways, normalized for comparison.
struct RowAgreement {
    json: Value,
    csv: Value,
}
impl RowAgreement {
    fn observed() -> Result<Self, Failure> {
        let (ticks, _) = Scenario::large(300);
        let job = ExportCase::new(Scenario::static_wire()).streamed_job(&ticks)?;
        let csv = job.export("?format=csv").and_then(|csv| csv.csv_rows())?;
        let json = job.export("")?.value()?;
        Ok(Self {
            json: super::export_support::normalized_numbers(&json["rows"]),
            csv: super::export_support::normalized_numbers(&csv),
        })
    }
}

#[test]
fn keeps_json_and_csv_export_row_for_row_equal() {
    let agreement = RowAgreement::observed().expect("export both representations of one run");
    assert_eq!(
        agreement.json, agreement.csv,
        "every streamed row must agree between the JSON and CSV exports"
    );
}
