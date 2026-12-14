use aestra_server::Failure;
use std::io::Read;
use std::path::PathBuf;
use std::process::{Child, ChildStderr, Command, Stdio};
use std::time::{Duration, Instant};

pub(super) trait ConflictObservation {
    fn outcome(&self) -> Result<PortConflict, Failure>;
}

/// One held loopback port and the stderr of the serve process that failed to bind it.
pub(super) struct PortConflict {
    pub(super) exit: i32,
    pub(super) stderr: String,
    pub(super) port: u16,
}

/// A real `serve` launch against a private runtime whose configured port stays held
/// by this test for the whole observation.
pub(super) struct HeldPort<'a> {
    arguments: &'a [&'a str],
}

impl<'a> HeldPort<'a> {
    pub(super) fn new(arguments: &'a [&'a str]) -> Self {
        Self { arguments }
    }
}

struct ExitCapture {
    child: Child,
    stderr: ChildStderr,
    deadline: Instant,
}

impl ExitCapture {
    fn new(child: Child, stderr: ChildStderr, deadline: Instant) -> Self {
        Self {
            child,
            stderr,
            deadline,
        }
    }

    fn outcome(&mut self) -> Result<(i32, String), Failure> {
        loop {
            if let Some(status) = self.child.try_wait()? {
                let mut text = String::new();
                self.stderr.read_to_string(&mut text)?;
                let code = status.code().ok_or("serve exited by a signal")?;
                return Ok((code, text));
            }
            if Instant::now() >= self.deadline {
                return Err("serve did not exit within five seconds of the port conflict".into());
            }
            std::thread::yield_now();
        }
    }
}

impl Drop for ExitCapture {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl ConflictObservation for HeldPort<'_> {
    fn outcome(&self) -> Result<PortConflict, Failure> {
        use std::os::unix::fs::DirBuilderExt;
        let workspace = tempfile::Builder::new()
            .prefix("aestra port conflict ")
            .tempdir()?;
        let runtime: PathBuf = workspace.path().join("runtime");
        let project = workspace.path().join("project");
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&runtime)?;
        std::fs::create_dir(&project)?;
        let held = std::net::TcpListener::bind("127.0.0.1:0")?;
        let port = held.local_addr()?.port();
        std::fs::write(runtime.join("server.toml"), format!("port = {port}\n"))?;
        let mut child = Command::new(env!("CARGO_BIN_EXE_aestra"))
            .args(self.arguments)
            .env("AESTRA_RUNTIME_DIR", &runtime)
            .env_remove("AESTRA_PORT")
            .current_dir(&project)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()?;
        let stderr = child.stderr.take().ok_or("stderr pipe missing")?;
        let deadline = Instant::now() + Duration::from_secs(5);
        let (exit, text) = ExitCapture::new(child, stderr, deadline).outcome()?;
        Ok(PortConflict {
            exit,
            stderr: text,
            port,
        })
    }
}
