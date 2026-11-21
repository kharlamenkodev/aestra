use serde_json::{Value, json};
use sls_server::{Exchange, Failure, HttpClient, ServiceRecord};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

pub trait RestartObservation {
    fn gain_line(&self) -> Result<String, Failure>;
}
pub struct ReopenedMonitor<'a> {
    executable: &'a Path,
}
impl<'a> ReopenedMonitor<'a> {
    pub fn new(executable: &'a Path) -> Self {
        Self { executable }
    }
}
impl RestartObservation for ReopenedMonitor<'_> {
    fn gain_line(&self) -> Result<String, Failure> {
        let directory = tempfile::tempdir()?;
        let root = directory.path().join("project");
        let runtime = directory.path().join("runtime");
        std::fs::create_dir(&root)?;
        use std::os::unix::fs::DirBuilderExt;
        std::fs::DirBuilder::new().mode(0o700).create(&runtime)?;
        std::fs::write(runtime.join("server.toml"), "port = 0\n")?;
        let process = LaunchCommand::new(self.executable, &runtime, &root);
        let mut first = process.launch(&["server", "serve"])?;
        let record: ServiceRecord = serde_json::from_str(&first.line()?)?;
        let client = HttpClient::new(record.port);
        let mut monitor = process.launch(&[])?;
        monitor.frame()?;
        std::fs::write(
            root.join("sls.toml"),
            "schema_version=1\nkind='antenna.element.evaluate'\n[model]\nid='3gpp-element'\n[direction]\nzenith_deg=122.5\nazimuth_deg=32.5\n",
        )?;
        let mut run = process.launch(&["run", "--config", "sls.toml"])?;
        run.finish()?;
        let mut output = String::new();
        while let Ok(line) = run.output.as_ref().ok_or("run output missing")?.try_recv() {
            output.push_str(&line?);
        }
        let original: Value = serde_json::from_str(&output)?;
        monitor.send(b"q\n")?;
        monitor.finish()?;
        client.exchange("POST", "/v1/server/shutdown", Some(&json!({})))?;
        first.finish()?;
        std::fs::remove_file(root.join("sls.toml"))?;
        let mut second = process.launch(&["server", "serve"])?;
        let next: ServiceRecord = serde_json::from_str(&second.line()?)?;
        let next_client = HttpClient::new(next.port);
        let (_, project) =
            next_client.exchange("POST", "/v1/projects", Some(&json!({"root":root})))?;
        let path = format!(
            "/v1/projects/{}/jobs/{}/result",
            project["id"].as_str().ok_or("project ID missing")?,
            original["job_id"].as_str().ok_or("job ID missing")?
        );
        let (status, retained) = next_client.exchange("GET", &path, None)?;
        if status != 200 {
            return Err(format!("historical result {status}: {retained}").into());
        }
        let mut reopened = process.launch(&[])?;
        let frame = reopened.frame()?;
        reopened.send(b"q\n")?;
        reopened.finish()?;
        next_client.exchange("POST", "/v1/server/shutdown", Some(&json!({})))?;
        second.finish()?;
        frame
            .lines()
            .find_map(|line| {
                line.split_once("gain ")
                    .map(|(_, gain)| format!("gain {gain}"))
            })
            .ok_or_else(|| format!("historical result line absent: {frame}").into())
    }
}
struct LaunchCommand<'a> {
    executable: &'a Path,
    runtime: &'a Path,
    root: &'a Path,
}
impl<'a> LaunchCommand<'a> {
    fn new(executable: &'a Path, runtime: &'a Path, root: &'a Path) -> Self {
        Self {
            executable,
            runtime,
            root,
        }
    }
    fn launch(&self, arguments: &[&str]) -> Result<CommandLease, Failure> {
        let child = Command::new(self.executable)
            .args(arguments)
            .env("SLS_RUNTIME_DIR", self.runtime)
            .env_remove("SLS_PORT")
            .current_dir(self.root)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()?;
        let mut owned = CommandLease::new(child, None, None);
        let stdout = owned.child.stdout.take().ok_or("child stdout missing")?;
        let (sender, receiver) = mpsc::channel();
        owned.output = Some(receiver);
        owned.reader = Some(std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                if sender.send(line).is_err() {
                    break;
                }
            }
        }));
        Ok(owned)
    }
}
struct CommandLease {
    child: Child,
    output: Option<Receiver<std::io::Result<String>>>,
    reader: Option<JoinHandle<()>>,
}
impl CommandLease {
    fn new(
        child: Child,
        output: Option<Receiver<std::io::Result<String>>>,
        reader: Option<JoinHandle<()>>,
    ) -> Self {
        Self {
            child,
            output,
            reader,
        }
    }
    fn line(&self) -> Result<String, Failure> {
        Ok(self
            .output
            .as_ref()
            .ok_or("output not attached")?
            .recv_timeout(Duration::from_secs(30))??)
    }
    fn frame(&self) -> Result<String, Failure> {
        let deadline = Instant::now() + Duration::from_secs(1);
        let mut frame = String::new();
        loop {
            let line = self.line()?;
            frame.push_str(&line);
            frame.push('\n');
            if line.starts_with("Server remains running") {
                return Ok(frame);
            }
            if Instant::now() >= deadline {
                return Err(format!("monitor frame deadline: {frame}").into());
            }
        }
    }
    fn send(&mut self, input: &[u8]) -> Result<(), Failure> {
        self.child
            .stdin
            .as_mut()
            .ok_or("stdin missing")?
            .write_all(input)?;
        Ok(())
    }
    fn finish(&mut self) -> Result<(), Failure> {
        let deadline = Instant::now() + Duration::from_secs(1);
        loop {
            if let Some(status) = self.child.try_wait()? {
                if !status.success() {
                    return Err(format!("owned command exited {status}").into());
                }
                if let Some(reader) = self.reader.take() {
                    reader.join().map_err(|_| "output reader panicked")?;
                }
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err("owned command exit deadline".into());
            }
            std::thread::yield_now();
        }
    }
}
impl Drop for CommandLease {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
    }
}
