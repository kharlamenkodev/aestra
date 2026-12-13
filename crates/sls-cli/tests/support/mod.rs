mod scenario;
use scenario::EvaluationWorkflow;
use sls_server::{Exchange, Failure, HttpClient, ServiceRecord};
use std::io::{BufRead, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

pub trait Observation {
    fn observe(&self) -> Result<serde_json::Value, Failure>;
}

pub struct Workflow<'a> {
    pub scenario: &'a str,
    pub scenario_id: &'a str,
}

impl<'a> Workflow<'a> {
    pub fn new(scenario: &'a str) -> Self {
        Self {
            scenario,
            scenario_id: "move-away",
        }
    }
}

impl Observation for Workflow<'_> {
    fn observe(&self) -> Result<serde_json::Value, Failure> {
        let mut space = tempfile::Builder::new();
        space.prefix("sls owned workflow ");
        let directory = match std::env::var_os("SLS_TEST_RUNTIME_ROOT") {
            Some(root) => space.tempdir_in(root)?,
            None => space.tempdir()?,
        };
        let runtime = directory.path().join("runtime");
        let _runtime_cleanup = RuntimeCleanup::new(&runtime);
        let project = directory.path().join("project");
        std::fs::create_dir(&project)?;
        let (first, opened) = StartedService::new(directory.path(), &runtime, &project).start()?;
        let record: ServiceRecord =
            serde_json::from_slice(&std::fs::read(runtime.join("server.json"))?)?;
        let client = HttpClient::new(record.port);
        if record.pid == Some(first.pid) {
            return Err("service must be a distinct child process".into());
        }
        let _service_cleanup = ServiceCleanup::acquire(&record)?;
        if self.scenario == "browser-ui" {
            let exit = first.exit()?;
            return Ok(serde_json::json!({
                "exit": exit,
                "printed": opened
                    .printed
                    .ok_or("the Aestra UI line missing")?,
                "opened": opened.url.ok_or("the browser stub never echoed the URL")?,
                "port": record.port
            }));
        }
        if self.scenario == "shutdown" {
            first.exit()?;
            let shutdown = Process::new(&runtime, &project, &["server", "shutdown"]).launch()?;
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
            return Ok(serde_json::json!(code));
        }
        if self.scenario.starts_with("evaluation-") {
            first.exit()?;
            // The peak-RSS memory observation reads procfs and is compiled in
            // only on Linux; other platforms run the same workflow without it.
            #[cfg(target_os = "linux")]
            return EvaluationWorkflow::new(
                &project,
                &client,
                record.pid,
                self.scenario_id,
                self.scenario.ends_with("-csv"),
            )
            .observe();
            #[cfg(not(target_os = "linux"))]
            return EvaluationWorkflow::new(
                &project,
                &client,
                self.scenario_id,
                self.scenario.ends_with("-csv"),
            )
            .observe();
        }
        Err("unknown workflow".into())
    }
}

struct BrowserLines {
    printed: Option<String>,
    url: Option<String>,
}

/// One `aestra ui` launch through a stubbed browser that starts the shared service.
struct StartedService<'a> {
    workspace: &'a Path,
    runtime: &'a Path,
    project: &'a Path,
}

impl<'a> StartedService<'a> {
    fn new(workspace: &'a Path, runtime: &'a Path, project: &'a Path) -> Self {
        Self {
            workspace,
            runtime,
            project,
        }
    }

    fn start(&self) -> Result<(OwnedProcess, BrowserLines), Failure> {
        let stub = self.workspace.join("browser stub");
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
        let process = Process::with_path(
            self.runtime,
            self.project,
            &["ui"],
            &stub,
            Path::new(env!("CARGO_BIN_EXE_sls")),
        )
        .launch()?;
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        let mut lines = BrowserLines {
            printed: None,
            url: None,
        };
        while lines.url.is_none() {
            match process.output.recv_timeout(Duration::from_secs(30)) {
                Ok(Ok(line)) if line.starts_with("Aestra UI: ") => lines.printed = Some(line),
                Ok(Ok(line)) if line.starts_with("http://localhost:") => lines.url = Some(line),
                Ok(Ok(_)) => {}
                Ok(Err(error)) => return Err(error.into()),
                Err(_) => {
                    if std::time::Instant::now() >= deadline {
                        return Err("the browser stub never echoed the URL".into());
                    }
                }
            }
        }
        Ok((process, lines))
    }
}

pub struct Process<'a> {
    runtime: &'a Path,
    project: &'a Path,
    arguments: &'a [&'a str],
    executable: &'a Path,
    prepend_path: Option<PathBuf>,
}

impl<'a> Process<'a> {
    pub(super) fn new(runtime: &'a Path, project: &'a Path, arguments: &'a [&'a str]) -> Self {
        Self::with_executable(
            runtime,
            project,
            arguments,
            Path::new(env!("CARGO_BIN_EXE_sls")),
        )
    }

    pub(super) fn with_path(
        runtime: &'a Path,
        project: &'a Path,
        arguments: &'a [&'a str],
        prepend_path: &'a Path,
        executable: &'a Path,
    ) -> Self {
        Self {
            prepend_path: Some(prepend_path.to_path_buf()),
            ..Self::with_executable(runtime, project, arguments, executable)
        }
    }

    pub fn with_executable(
        runtime: &'a Path,
        project: &'a Path,
        arguments: &'a [&'a str],
        executable: &'a Path,
    ) -> Self {
        Self {
            runtime,
            project,
            arguments,
            executable,
            prepend_path: None,
        }
    }

    pub fn command(&self) -> Result<Command, Failure> {
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(self.runtime)?;
        std::fs::write(self.runtime.join("server.toml"), "port = 0\n")?;
        let mut command = Command::new(self.executable);
        command
            .args(self.arguments)
            .env("SLS_RUNTIME_DIR", self.runtime)
            .env_remove("SLS_PORT")
            .current_dir(self.project)
            .process_group(0);
        if let Some(directory) = &self.prepend_path {
            let existing = std::env::var_os("PATH").unwrap_or_default();
            let mut paths = vec![directory.clone()];
            paths.extend(std::env::split_paths(&existing));
            command.env("PATH", std::env::join_paths(paths)?);
        }
        Ok(command)
    }
}

pub(super) trait Launch {
    fn launch(&self) -> Result<OwnedProcess, Failure>;
}

impl Launch for Process<'_> {
    fn launch(&self) -> Result<OwnedProcess, Failure> {
        let mut child = self
            .command()?
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()?;
        let stdout = child.stdout.take().ok_or("stdout pipe")?;
        let (sender, receiver) = mpsc::channel();
        std::thread::spawn(move || {
            for line in std::io::BufReader::new(stdout).lines() {
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        let pid = child.id();
        let (exit_sender, exit_receiver) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let _ = exit_sender.send(child.wait());
        });
        Ok(OwnedProcess::new(pid, receiver, exit_receiver))
    }
}

pub(super) struct OwnedProcess {
    pid: u32,
    output: Receiver<std::io::Result<String>>,
    exit: Receiver<std::io::Result<ExitStatus>>,
}

impl OwnedProcess {
    fn new(
        pid: u32,
        output: Receiver<std::io::Result<String>>,
        exit: Receiver<std::io::Result<ExitStatus>>,
    ) -> Self {
        Self { pid, output, exit }
    }
}

pub(super) trait ProcessResult {
    fn exit(&self) -> Result<i32, Failure>;
    fn exit_within(&self, bound: Duration) -> Result<i32, Failure>;
}

impl ProcessResult for OwnedProcess {
    fn exit(&self) -> Result<i32, Failure> {
        self.exit_within(Duration::from_secs(30))
    }

    fn exit_within(&self, bound: Duration) -> Result<i32, Failure> {
        Ok(self
            .exit
            .recv_timeout(bound)??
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

/// Owned cleanup of one verified server boot: requests graceful shutdown and,
/// on Linux, force-kills through the bound pidfd if the boot stays alive.
pub struct ServiceCleanup<'a> {
    record: &'a ServiceRecord,
    #[cfg(target_os = "linux")]
    handle: rustix::fd::OwnedFd,
}

impl<'a> ServiceCleanup<'a> {
    pub fn acquire(record: &'a ServiceRecord) -> Result<Self, Failure> {
        if HttpClient::new(record.port)
            .exchange("GET", "/v1/health", None)?
            .1["server_id"]
            != record.server_id.to_string()
        {
            return Err("boot changed while acquiring owned service handle".into());
        }
        #[cfg(target_os = "linux")]
        {
            let raw = i32::try_from(record.pid.ok_or("spawned service PID missing")?)?;
            let pid = rustix::process::Pid::from_raw(raw).ok_or("spawned service PID invalid")?;
            let handle = rustix::process::pidfd_open(pid, rustix::process::PidfdFlags::empty())?;
            Ok(Self { record, handle })
        }
        #[cfg(not(target_os = "linux"))]
        Ok(Self { record })
    }
}

impl Drop for ServiceCleanup<'_> {
    fn drop(&mut self) {
        let _ = HttpClient::new(self.record.port).exchange(
            "POST",
            "/v1/server/shutdown",
            Some(&serde_json::json!({})),
        );
        #[cfg(target_os = "linux")]
        {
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
                let _ =
                    rustix::process::pidfd_send_signal(&self.handle, rustix::process::Signal::KILL);
                let _ = rustix::event::poll(&mut descriptors, Some(&deadline));
            }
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
