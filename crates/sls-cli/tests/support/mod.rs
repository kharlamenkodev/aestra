mod cancellation;
pub use cancellation::MonitorCancellation;
mod distance;
use distance::DistanceWorkflow;
mod budget;
use budget::BudgetWorkflow;
mod propagation;
use propagation::LosWorkflow;
mod sweeps;
use sweeps::SweepWorkflow;
mod arrays;
use arrays::ArrayWorkflow;
mod endpoints;
use endpoints::EndpointWorkflow;
mod timeline;
use scenario::EvaluationWorkflow;
use sls_server::{Exchange, Failure, HttpClient, ServiceRecord};
use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;
use timeline::TimelineWorkflow;

mod scenario;

pub trait Observation {
    fn observe(&self) -> Result<serde_json::Value, Failure>;
}

pub struct Workflow<'a> {
    scenario: &'a str,
}

impl<'a> Workflow<'a> {
    pub fn new(scenario: &'a str) -> Self {
        Self { scenario }
    }
}

impl Observation for Workflow<'_> {
    fn observe(&self) -> Result<serde_json::Value, Failure> {
        if self.scenario == "cancel" || self.scenario == "cancel-view" {
            return MonitorCancellation::new(self.scenario == "cancel-view").observe();
        }
        let mut space = tempfile::Builder::new();
        space.prefix("sls owned workflow ");
        let directory = match std::env::var_os("SLS_TEST_RUNTIME_ROOT") {
            Some(root) => space.tempdir_in(root)?,
            None => space.tempdir()?,
        };
        let runtime = directory.path().join("runtime");
        let _runtime_cleanup = RuntimeCleanup::new(&runtime);
        let project = directory.path().join("first project");
        let second = directory.path().join("second project");
        std::fs::create_dir(&project)?;
        std::fs::create_dir(&second)?;
        if self.scenario == "invalid" || self.scenario == "stale" {
            use std::os::unix::fs::DirBuilderExt;
            std::fs::DirBuilder::new().mode(0o700).create(&runtime)?;
            let bytes = if self.scenario == "invalid" {
                b"{".to_vec()
            } else {
                let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
                let port = listener.local_addr()?.port();
                drop(listener);
                serde_json::to_vec(
                    &serde_json::json!({"api_major":1,"port":port,"server_id":uuid::Uuid::new_v4()}),
                )?
            };
            std::fs::write(runtime.join("server.json"), bytes)?;
        }
        if self.scenario == "browser-ui" {
            let stub = directory.path().join("browser stub");
            std::fs::create_dir(&stub)?;
            let opener = if cfg!(target_os = "macos") {
                "open"
            } else {
                "xdg-open"
            };
            use std::os::unix::fs::OpenOptionsExt;
            std::fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o755)
                .open(stub.join(opener))?
                .write_all(b"#!/bin/sh\nprintf '%s\\n' \"$1\"\n")?;
            let process = Process::with_path(&runtime, &project, &["ui"], &stub).launch()?;
            let deadline = std::time::Instant::now() + Duration::from_secs(10);
            let mut printed = None;
            let opened = loop {
                match process.output.recv_timeout(Duration::from_secs(30)) {
                    Ok(Ok(line)) if line.starts_with("SLS UI: ") => printed = Some(line),
                    Ok(Ok(line)) if line.starts_with("http://localhost:") => break line,
                    Ok(Ok(_)) => {}
                    Ok(Err(error)) => return Err(error.into()),
                    Err(_) => {
                        if std::time::Instant::now() >= deadline {
                            return Err("the browser stub never echoed the URL".into());
                        }
                    }
                }
            };
            let exit = process.exit()?;
            let record: ServiceRecord =
                serde_json::from_slice(&std::fs::read(runtime.join("server.json"))?)?;
            return Ok(serde_json::json!({
                "exit": exit,
                "printed": printed.ok_or("the SLS UI line missing")?,
                "opened": opened,
                "port": record.port
            }));
        }
        let startup_gate = if self.scenario == "concurrent" {
            use std::os::unix::fs::DirBuilderExt;
            std::fs::DirBuilder::new().mode(0o700).create(&runtime)?;
            let lock = std::fs::OpenOptions::new()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .open(runtime.join("startup.lock"))?;
            lock.lock()?;
            Some(lock)
        } else {
            None
        };
        let first = Process::with_terminal(&runtime, &project, &[], self.scenario == "terminal")
            .launch()?;
        let concurrent = if self.scenario == "concurrent" {
            Some(Process::new(&runtime, &second, &[]).launch()?)
        } else {
            None
        };
        drop(startup_gate);
        if self.scenario == "invalid" {
            return Ok(
                serde_json::json!({"exit":first.exit()?,"record":std::fs::read_to_string(runtime.join("server.json"))?,"started":runtime.join("server.log").exists()}),
            );
        }
        let view = first.view()?;
        let record: ServiceRecord =
            serde_json::from_slice(&std::fs::read(runtime.join("server.json"))?)?;
        let client = HttpClient::new(record.port);
        #[cfg(target_os = "linux")]
        let _service_cleanup = {
            let raw = i32::try_from(record.pid.ok_or("spawned service PID missing")?)?;
            let pid = rustix::process::Pid::from_raw(raw).ok_or("spawned service PID invalid")?;
            if record.pid == Some(std::process::id()) || record.pid == Some(first.pid) {
                return Err("service must be a distinct child process".into());
            }
            let handle = rustix::process::pidfd_open(pid, rustix::process::PidfdFlags::empty())?;
            if client.exchange("GET", "/v1/health", None)?.1["server_id"]
                != record.server_id.to_string()
            {
                return Err("boot changed while acquiring owned service handle".into());
            }
            ServiceCleanup::new(&record, handle)
        };

        if self.scenario.starts_with("distance-") {
            return DistanceWorkflow::new(&runtime, &project, &client, &first, self.scenario)
                .observe();
        }
        if self.scenario.starts_with("budget-") {
            return BudgetWorkflow::new(&runtime, &project, &client, &first, self.scenario)
                .observe();
        }
        if self.scenario.starts_with("los-") {
            return LosWorkflow::new(&runtime, &project, &client, &first, self.scenario).observe();
        }
        if self.scenario.starts_with("sweep-") {
            return SweepWorkflow::new(&runtime, &project, &client, &first, self.scenario)
                .observe();
        }
        if self.scenario.starts_with("array-") {
            return ArrayWorkflow::new(&runtime, &project, &client, &first, self.scenario)
                .observe();
        }
        if self.scenario.starts_with("endpoints-") {
            return EndpointWorkflow::new(&runtime, &project, &client, &first, self.scenario)
                .observe();
        }
        if self.scenario.starts_with("timeline-") {
            return TimelineWorkflow::new(&runtime, &project, &first).observe();
        }
        if self.scenario.starts_with("evaluation-") {
            // The peak-RSS memory observation reads procfs and is compiled in
            // only on Linux; other platforms run the same workflow without it.
            #[cfg(target_os = "linux")]
            return EvaluationWorkflow::new(
                &runtime,
                &project,
                &client,
                record.port,
                record.pid,
                self.scenario == "evaluation-export",
            )
            .observe();
            #[cfg(not(target_os = "linux"))]
            return EvaluationWorkflow::new(
                &runtime,
                &project,
                &client,
                record.port,
                self.scenario == "evaluation-export",
            )
            .observe();
        }
        if self.scenario.starts_with("element-") {
            return ElementWorkflow::new(&runtime, &project, &client, &first, self.scenario)
                .observe();
        }
        match self.scenario {
            "ready" | "stale" => {
                let health = client.exchange("GET", "/v1/health", None)?;
                Ok(
                    serde_json::json!({"ready":health.0 == 200,"empty":view.contains("No jobs"),"root":view.contains(project.to_str().ok_or("UTF-8 project")?)}),
                )
            }
            "interrupt" => {
                let raw = i32::try_from(first.pid)?;
                let pid = rustix::process::Pid::from_raw(raw).ok_or("monitor process ID")?;
                rustix::process::kill_process_group(pid, rustix::process::Signal::INT)?;
                let exit = first.exit.recv_timeout(Duration::from_secs(30))??;
                Ok(
                    serde_json::json!({"monitor_interrupted":!exit.success(),"server_ready":client.exchange("GET","/v1/health",None)?.0 == 200}),
                )
            }
            "terminal" => {
                first.close()?;
                Ok(serde_json::json!(view.contains("\x1b[2J\x1b[H")))
            }
            "input-error" => {
                (&first.stdin).write_all(&[0xff, b'\n'])?;
                Ok(serde_json::json!(first.exit()?))
            }
            "invalid-live" => {
                std::fs::write(runtime.join("server.json"), "{")?;
                let other = Process::new(&runtime, &project, &[]).launch()?;
                Ok(
                    serde_json::json!({"exit":other.exit()?,"same_boot":client.exchange("GET","/v1/health",None)?.1["server_id"] == record.server_id.to_string()}),
                )
            }
            "open-failure" => {
                let file = directory.path().join("a file");
                std::fs::write(&file, "not a project")?;
                let (status, _) = client.exchange(
                    "POST",
                    "/v1/projects",
                    Some(&serde_json::json!({"root":file})),
                )?;
                Ok(serde_json::json!(status))
            }
            "refresh-failure" => {
                client.exchange("POST", "/v1/server/shutdown", Some(&serde_json::json!({})))?;
                (&first.stdin).write_all(b"r\n")?;
                Ok(serde_json::json!(first.exit()?))
            }
            "close" => {
                first.close()?;
                Ok(
                    serde_json::json!({"expected":record.server_id,"actual":client.exchange("GET", "/v1/health", None)?.1["server_id"]}),
                )
            }
            "shutdown" => {
                let shutdown =
                    Process::new(&runtime, &project, &["server", "shutdown"]).launch()?;
                let code = shutdown.exit()?;
                let lease = std::fs::OpenOptions::new()
                    .read(true)
                    .write(true)
                    .open(runtime.join("service.lock"))?;
                let (sender, receiver) = mpsc::sync_channel(1);
                std::thread::spawn(move || {
                    let _ = sender.send(lease.lock());
                });
                receiver.recv_timeout(Duration::from_secs(30))??;
                Ok(serde_json::json!(code))
            }
            "reuse" | "concurrent" => {
                let other = match concurrent {
                    Some(process) => process,
                    None => Process::new(&runtime, &project, &[]).launch()?,
                };
                let other_view = other.view()?;
                let other_record: ServiceRecord =
                    serde_json::from_slice(&std::fs::read(runtime.join("server.json"))?)?;
                if self.scenario == "reuse" {
                    Ok(
                        serde_json::json!({"same_boot":record == other_record,"same_project":view == other_view}),
                    )
                } else {
                    Ok(
                        serde_json::json!({"same_boot":record == other_record,"different_project":view != other_view,"selected_root":other_view.contains(second.to_str().ok_or("UTF-8 project")?)}),
                    )
                }
            }
            "external" => {
                let (_, opened) = client.exchange(
                    "POST",
                    "/v1/projects",
                    Some(&serde_json::json!({"root":project})),
                )?;
                let id = opened["id"].as_str().ok_or("project ID")?;
                Ok(
                    serde_json::json!({"same_project":view.contains(id),"jobs":client.exchange("GET",&format!("/v1/projects/{id}/jobs"),None)?.1}),
                )
            }
            _ => Err("unknown workflow".into()),
        }
    }
}

pub(super) struct Process<'a> {
    runtime: &'a Path,
    project: &'a Path,
    arguments: &'a [&'a str],
    terminal: bool,
    prepend_path: Option<PathBuf>,
}

impl<'a> Process<'a> {
    pub(super) fn new(runtime: &'a Path, project: &'a Path, arguments: &'a [&'a str]) -> Self {
        Self::with_terminal(runtime, project, arguments, false)
    }

    fn with_path(
        runtime: &'a Path,
        project: &'a Path,
        arguments: &'a [&'a str],
        prepend_path: &'a Path,
    ) -> Self {
        Self {
            prepend_path: Some(prepend_path.to_path_buf()),
            ..Self::new(runtime, project, arguments)
        }
    }

    fn with_terminal(
        runtime: &'a Path,
        project: &'a Path,
        arguments: &'a [&'a str],
        terminal: bool,
    ) -> Self {
        Self {
            runtime,
            project,
            arguments,
            terminal,
            prepend_path: None,
        }
    }
}

pub(super) trait Launch {
    fn launch(&self) -> Result<OwnedProcess, Failure>;
}

impl Launch for Process<'_> {
    fn launch(&self) -> Result<OwnedProcess, Failure> {
        use std::os::unix::ffi::OsStrExt;
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(self.runtime)?;
        std::fs::write(self.runtime.join("server.toml"), "port = 0\n")?;
        let terminal = if self.terminal {
            let master = rustix::pty::openpt(
                rustix::pty::OpenptFlags::RDWR | rustix::pty::OpenptFlags::NOCTTY,
            )?;
            rustix::pty::grantpt(&master)?;
            rustix::pty::unlockpt(&master)?;
            let name = rustix::pty::ptsname(&master, Vec::new())?;
            let slave = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(std::ffi::OsStr::from_bytes(name.to_bytes()))?;
            Some((std::fs::File::from(master), slave))
        } else {
            None
        };
        let stdout = match &terminal {
            Some((_, slave)) => Stdio::from(slave.try_clone()?),
            None => Stdio::piped(),
        };
        let mut command = Command::new(env!("CARGO_BIN_EXE_sls"));
        command
            .args(self.arguments)
            .env("SLS_RUNTIME_DIR", self.runtime)
            .env_remove("SLS_PORT")
            .current_dir(self.project)
            .stdin(Stdio::piped())
            .stdout(stdout)
            .stderr(Stdio::inherit())
            .process_group(0);
        if let Some(directory) = &self.prepend_path {
            let existing = std::env::var_os("PATH").unwrap_or_default();
            let mut paths = vec![directory.clone()];
            paths.extend(std::env::split_paths(&existing));
            command.env("PATH", std::env::join_paths(paths)?);
        }
        let mut child = command.spawn()?;
        let stdout: Box<dyn std::io::Read + Send> = match terminal {
            Some((master, _)) => Box::new(master),
            None => Box::new(child.stdout.take().ok_or("stdout pipe")?),
        };
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        let stdin = child.stdin.take().ok_or("stdin pipe")?;
        let pid = child.id();
        let (exit_sender, exit_receiver) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let _ = exit_sender.send(child.wait());
        });
        Ok(OwnedProcess::new(pid, stdin, receiver, exit_receiver))
    }
}

pub(super) struct OwnedProcess {
    pid: u32,
    stdin: ChildStdin,
    output: Receiver<std::io::Result<String>>,
    exit: Receiver<std::io::Result<ExitStatus>>,
}

impl OwnedProcess {
    fn new(
        pid: u32,
        stdin: ChildStdin,
        output: Receiver<std::io::Result<String>>,
        exit: Receiver<std::io::Result<ExitStatus>>,
    ) -> Self {
        Self {
            pid,
            stdin,
            output,
            exit,
        }
    }
}

pub(super) trait ProcessResult {
    fn view(&self) -> Result<String, Failure>;
    fn close(&self) -> Result<(), Failure>;
    fn exit(&self) -> Result<i32, Failure>;
}

impl ProcessResult for OwnedProcess {
    fn view(&self) -> Result<String, Failure> {
        let mut view = String::new();
        loop {
            let line = self.output.recv_timeout(Duration::from_secs(30))??;
            view.push_str(&line);
            view.push('\n');
            if line.starts_with("Server remains running") {
                return Ok(view);
            }
        }
    }

    fn close(&self) -> Result<(), Failure> {
        (&self.stdin).write_all(b"q\n")?;
        if self.exit()? != 0 {
            return Err("monitor exited unsuccessfully".into());
        }
        Ok(())
    }

    fn exit(&self) -> Result<i32, Failure> {
        Ok(self
            .exit
            .recv_timeout(Duration::from_secs(30))??
            .code()
            .ok_or("process was signalled")?)
    }
}

impl Drop for OwnedProcess {
    fn drop(&mut self) {
        if let Ok(raw) = i32::try_from(self.pid)
            && let Some(pid) = rustix::process::Pid::from_raw(raw)
        {
            let _ = rustix::process::kill_process_group(pid, rustix::process::Signal::KILL);
        }
        let _ = self.exit.recv_timeout(Duration::from_secs(30));
    }
}

#[cfg(target_os = "linux")]
struct ServiceCleanup<'a> {
    record: &'a ServiceRecord,
    handle: rustix::fd::OwnedFd,
}
#[cfg(target_os = "linux")]
impl<'a> ServiceCleanup<'a> {
    fn new(record: &'a ServiceRecord, handle: rustix::fd::OwnedFd) -> Self {
        Self { record, handle }
    }
}
#[cfg(target_os = "linux")]
impl Drop for ServiceCleanup<'_> {
    fn drop(&mut self) {
        let _ = HttpClient::new(self.record.port).exchange(
            "POST",
            "/v1/server/shutdown",
            Some(&serde_json::json!({})),
        );
        let mut descriptors = [rustix::event::PollFd::new(
            &self.handle,
            rustix::event::PollFlags::IN,
        )];
        let deadline = rustix::event::Timespec {
            tv_sec: 1,
            tv_nsec: 0,
        };
        if !matches!(
            rustix::event::poll(&mut descriptors, Some(&deadline)),
            Ok(1)
        ) {
            let _ = rustix::process::pidfd_send_signal(&self.handle, rustix::process::Signal::KILL);
            let _ = rustix::event::poll(&mut descriptors, Some(&deadline));
        }
    }
}

pub(super) struct RuntimeCleanup<'a> {
    directory: &'a Path,
}
impl<'a> RuntimeCleanup<'a> {
    pub(super) fn new(directory: &'a Path) -> Self {
        Self { directory }
    }
}
impl Drop for RuntimeCleanup<'_> {
    fn drop(&mut self) {
        if let Ok(bytes) = std::fs::read(self.directory.join("server.json"))
            && let Ok(record) = serde_json::from_slice::<ServiceRecord>(&bytes)
            && let Ok((200, health)) =
                HttpClient::new(record.port).exchange("GET", "/v1/health", None)
            && health["server_id"] == record.server_id.to_string()
        {
            let _ = HttpClient::new(record.port).exchange(
                "POST",
                "/v1/server/shutdown",
                Some(&serde_json::json!({})),
            );
        }
    }
}

struct ElementWorkflow<'a> {
    runtime: &'a Path,
    project: &'a Path,
    client: &'a HttpClient,
    monitor: &'a OwnedProcess,
    scenario: &'a str,
}
impl<'a> ElementWorkflow<'a> {
    fn new(
        runtime: &'a Path,
        project: &'a Path,
        client: &'a HttpClient,
        monitor: &'a OwnedProcess,
        scenario: &'a str,
    ) -> Self {
        Self {
            runtime,
            project,
            client,
            monitor,
            scenario,
        }
    }
}
impl Observation for ElementWorkflow<'_> {
    fn observe(&self) -> Result<serde_json::Value, Failure> {
        let configuration = "schema_version = 1\nkind = \"antenna.element.evaluate\"\n[model]\nid = \"3gpp-element\"\n[direction]\nzenith_deg = 122.5\nazimuth_deg = 32.5\n";
        let text = match self.scenario {
            "element-malformed" => "invalid = [",
            "element-rejected" => &configuration.replace("3gpp-element", "unsupported"),
            "element-failed" => &configuration.replace("122.5", "-1"),
            "element-nan" => &configuration.replace("122.5", "nan"),
            _ => configuration,
        };
        if self.scenario != "element-missing" {
            std::fs::write(self.project.join("sls.toml"), text)?;
        }
        let args: &[&str] = if self.scenario == "element-detach" {
            &["run", "--config", "sls.toml", "--detach"]
        } else {
            &["run", "--config", "sls.toml"]
        };
        let process = Process::new(self.runtime, self.project, args).launch()?;
        let code = process.exit()?;
        if self.scenario == "element-failed" {
            (&self.monitor.stdin).write_all(b"r\n")?;
            let view = self.monitor.view()?;
            self.monitor.close()?;
            return Ok(
                serde_json::json!({"exit":code,"failure":view.contains("invalid_element_input")}),
            );
        }
        if matches!(
            self.scenario,
            "element-malformed"
                | "element-rejected"
                | "element-failed"
                | "element-nan"
                | "element-missing"
        ) {
            return Ok(serde_json::json!(code));
        }
        let mut output = String::new();
        while let Ok(line) = process.output.recv_timeout(Duration::from_secs(30)) {
            output.push_str(&line?);
        }
        let (_, project) = self.client.exchange(
            "POST",
            "/v1/projects",
            Some(&serde_json::json!({"root":self.project})),
        )?;
        let id = project["id"].as_str().ok_or("project ID missing")?;
        let (_, jobs) = self
            .client
            .exchange("GET", &format!("/v1/projects/{id}/jobs"), None)?;
        let job = &jobs["items"][0];
        let job_id = job["id"].as_str().ok_or("job ID missing")?;
        if self.scenario == "element-result-export-smoke" {
            let output = self.project.join("exports");
            let destination = output.to_str().ok_or("UTF-8 export directory")?;
            let args = ["export", job_id, "--format", "csv", "--output", destination];
            let export = Process::new(self.runtime, self.project, &args).launch()?;
            let code = export.exit()?;
            let read = |name: &str| -> Result<Vec<u8>, Failure> {
                let path = output.join(format!("{job_id}.{name}"));
                std::fs::read(&path).map_err(|error| {
                    format!("read {} after export {code}: {error}", path.display()).into()
                })
            };
            let csv = String::from_utf8(read("csv")?)?;
            let manifest: serde_json::Value = serde_json::from_slice(&read("manifest.json")?)?;
            (&self.monitor.stdin).write_all(b"r\n")?;
            let view = self.monitor.view()?;
            self.monitor.close()?;
            return Ok(serde_json::json!({
                "exit":code,
                "view":view,
                "csv":csv,
                "manifest":manifest
            }));
        }
        if self.scenario == "element-result-export" {
            let command = format!("e {job_id}\n");
            (&self.monitor.stdin).write_all(command.as_bytes())?;
            let view = self.monitor.view()?;
            self.monitor.close()?;
            let read = |name: &str| -> Result<Vec<u8>, Failure> {
                let path = self.project.join(format!("{job_id}.{name}"));
                std::fs::read(&path)
                    .map_err(|error| format!("read {}: {error}", path.display()).into())
            };
            let csv = String::from_utf8(read("csv")?)?;
            let json: serde_json::Value = serde_json::from_slice(&read("json")?)?;
            let manifest: serde_json::Value = serde_json::from_slice(&read("manifest.json")?)?;
            return Ok(serde_json::json!({
                "exit":code,
                "view":view,
                "csv":csv,
                "json":json,
                "manifest":manifest
            }));
        }
        if self.scenario == "element-detach" {
            let deadline = std::time::Instant::now() + Duration::from_secs(10);
            let state = loop {
                let (_, jobs) =
                    self.client
                        .exchange("GET", &format!("/v1/projects/{id}/jobs"), None)?;
                let state = jobs["items"][0]["state"]
                    .as_str()
                    .ok_or("job state missing")?;
                if matches!(state, "succeeded" | "failed" | "cancelled") {
                    break state.to_owned();
                }
                if std::time::Instant::now() >= deadline {
                    return Err(format!(
                        "job {job_id} stayed in state {state} for over 10 seconds"
                    )
                    .into());
                }
                std::thread::yield_now();
            };
            return Ok(
                serde_json::json!({"exit":code,"identifier":output == job_id,"state":state}),
            );
        }
        let result: serde_json::Value = serde_json::from_str(&output)?;
        let (_, external) = self.client.exchange(
            "GET",
            &format!("/v1/projects/{id}/jobs/{job_id}/result"),
            None,
        )?;
        if self.scenario == "element-equivalence" {
            return Ok(serde_json::json!(result == external));
        }
        Err("unknown element scenario".into())
    }
}
