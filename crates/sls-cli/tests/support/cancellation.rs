use super::Observation;
use serde_json::{Value, json};
use sls_server::{
    EvaluationFailure, EvaluationOutcome, EvaluationProgress, Exchange, Failure, HttpClient,
    HttpService, JobEvaluation, NumericalEvaluation, Service, ServiceRecord,
};
use std::io::{BufRead, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

pub struct MonitorCancellation {
    table: bool,
}
impl MonitorCancellation {
    pub fn new(table: bool) -> Self {
        Self { table }
    }
}
impl Observation for MonitorCancellation {
    fn observe(&self) -> Result<Value, Failure> {
        let runtime = tempfile::tempdir()?;
        let project = tempfile::tempdir()?;
        std::fs::write(runtime.path().join("server.toml"), "port = 0\n")?;
        let path = runtime.path().to_owned();
        let (ready, readiness) = mpsc::channel();
        let (entered, entry) = mpsc::sync_channel(1);
        let evaluation = Arc::new(GatedEvaluation::new(
            entered,
            NumericalEvaluation::bundled(env!("CARGO_PKG_VERSION"))
                .expect("parse the bundled scenarios"),
        ));
        let thread = std::thread::spawn(move || {
            let home = tempfile::tempdir()?;
            HttpService::with_evaluation(&path, evaluation, &sls_ui::StaticAssets, home.path())
                .serve(&mut Readiness::new(ready))
        });
        let _service = OwnedService::new(runtime, thread);
        let record: ServiceRecord =
            serde_json::from_slice(&readiness.recv_timeout(Duration::from_secs(30))?)?;
        let client = HttpClient::new(record.port);
        let (_, opened) = client.exchange(
            "POST",
            "/v1/projects",
            Some(&json!({"root":project.path()})),
        )?;
        let collection = format!(
            "/v1/projects/{}/jobs",
            opened["id"].as_str().ok_or("project ID missing")?
        );
        let (status, job) = client.exchange("POST", &collection, Some(&json!({"configuration":{"kind":"antenna.element.evaluate","schema_version":1,"model":{"id":"3gpp-element"},"direction":{"zenith_deg":122.5,"azimuth_deg":32.5}}})))?;
        if status != 202 {
            return Err(format!("admission {status}: {job}").into());
        }
        let blocked = entry.recv_timeout(Duration::from_secs(30))?;
        let id = job["id"].as_str().ok_or("job ID missing")?;
        let mut monitor =
            MonitorCommand::new(_service.directory.path(), project.path()).launch()?;
        monitor.view()?;
        (&monitor.input).write_all(format!("c {id}\n").as_bytes())?;
        let route = format!("{collection}/{id}");
        let deadline = Instant::now() + Duration::from_secs(1);
        loop {
            let (_, observed) = client.exchange("GET", &route, None)?;
            if observed["cancellation_requested"] == true {
                break;
            }
            if Instant::now() >= deadline {
                return Err(format!("TUI failed to request cancellation: {observed}").into());
            }
        }
        blocked.send(())?;
        let terminal = loop {
            let (_, observed) = client.exchange("GET", &route, None)?;
            if observed["state"] == "cancelled" {
                break observed;
            }
            if Instant::now() >= deadline {
                return Err(format!("cancellation did not finish: {observed}").into());
            }
        };
        (&monitor.input).write_all(b"r\n")?;
        loop {
            let view = monitor.view()?;
            if let Some(row) = view
                .lines()
                .find(|row| row.starts_with(&format!("{id}  cancelled")))
            {
                let outcome = if self.table {
                    json!(row.split_once("  ").ok_or("job row separator missing")?.1)
                } else {
                    terminal["state"].clone()
                };
                monitor.close()?;
                return Ok(outcome);
            }
            if Instant::now() >= deadline {
                return Err(format!("cancelled job absent from monitor: {view}").into());
            }
            (&monitor.input).write_all(b"r\n")?;
        }
    }
}
struct GatedEvaluation {
    entered: mpsc::SyncSender<mpsc::Sender<()>>,
    numerical: NumericalEvaluation<'static>,
}
impl GatedEvaluation {
    fn new(
        entered: mpsc::SyncSender<mpsc::Sender<()>>,
        numerical: NumericalEvaluation<'static>,
    ) -> Self {
        Self { entered, numerical }
    }
}
impl JobEvaluation for GatedEvaluation {
    fn evaluate(
        &self,
        job: &Value,
        directory: &std::path::Path,
        progress: &dyn EvaluationProgress,
    ) -> Result<EvaluationOutcome, EvaluationFailure> {
        let (release, receiver) = mpsc::channel();
        self.entered
            .send(release)
            .map_err(|cause| EvaluationFailure::Runtime(cause.into()))?;
        receiver
            .recv_timeout(Duration::from_secs(30))
            .map_err(|cause| EvaluationFailure::Runtime(cause.into()))?;
        self.numerical.evaluate(job, directory, progress)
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
struct OwnedService {
    directory: tempfile::TempDir,
    thread: Option<std::thread::JoinHandle<Result<(), Failure>>>,
}
impl OwnedService {
    fn new(
        directory: tempfile::TempDir,
        thread: std::thread::JoinHandle<Result<(), Failure>>,
    ) -> Self {
        Self {
            directory,
            thread: Some(thread),
        }
    }
}
impl Drop for OwnedService {
    fn drop(&mut self) {
        if let Ok(bytes) = std::fs::read(self.directory.path().join("server.json"))
            && let Ok(record) = serde_json::from_slice::<ServiceRecord>(&bytes)
        {
            let _ = HttpClient::new(record.port).exchange(
                "POST",
                "/v1/server/shutdown",
                Some(&json!({})),
            );
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
struct MonitorCommand<'a> {
    runtime: &'a std::path::Path,
    project: &'a std::path::Path,
}
impl<'a> MonitorCommand<'a> {
    fn new(runtime: &'a std::path::Path, project: &'a std::path::Path) -> Self {
        Self { runtime, project }
    }
    fn launch(&self) -> Result<OwnedMonitor, Failure> {
        let child = Command::new(env!("CARGO_BIN_EXE_sls"))
            .env("SLS_RUNTIME_DIR", self.runtime)
            .env_remove("SLS_PORT")
            .current_dir(self.project)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()?;
        let mut lease = ChildLease::new(child);
        let input = lease.child.stdin.take().ok_or("stdin pipe missing")?;
        let stdout = lease.child.stdout.take().ok_or("stdout pipe missing")?;
        let (sender, output) = mpsc::channel();
        let reader = std::thread::spawn(move || {
            for line in std::io::BufReader::new(stdout).lines() {
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(OwnedMonitor::new(lease, input, output, reader))
    }
}
struct ChildLease {
    child: Child,
}
impl ChildLease {
    fn new(child: Child) -> Self {
        Self { child }
    }
}
impl Drop for ChildLease {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
struct OwnedMonitor {
    lease: ChildLease,
    input: ChildStdin,
    output: mpsc::Receiver<std::io::Result<String>>,
    reader: Option<std::thread::JoinHandle<()>>,
}
impl OwnedMonitor {
    fn new(
        lease: ChildLease,
        input: ChildStdin,
        output: mpsc::Receiver<std::io::Result<String>>,
        reader: std::thread::JoinHandle<()>,
    ) -> Self {
        Self {
            lease,
            input,
            output,
            reader: Some(reader),
        }
    }
    fn view(&self) -> Result<String, Failure> {
        let deadline = Instant::now() + Duration::from_secs(1);
        let mut view = String::new();
        loop {
            let line = self
                .output
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))??;
            view.push_str(&line);
            view.push('\n');
            if line.starts_with("Server remains running") {
                return Ok(view);
            }
        }
    }
    fn close(&mut self) -> Result<(), Failure> {
        (&self.input).write_all(b"q\n")?;
        let deadline = Instant::now() + Duration::from_secs(1);
        loop {
            if let Some(status) = self.lease.child.try_wait()? {
                if !status.success() {
                    return Err(format!("monitor exit: {status}").into());
                }
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err("monitor exit deadline".into());
            }
            std::thread::yield_now();
        }
    }
}
impl Drop for OwnedMonitor {
    fn drop(&mut self) {
        let _ = self.lease.child.kill();
        let _ = self.lease.child.wait();
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
    }
}
