use aestra_server::{Exchange, Failure, HttpClient, ServiceRecord};
use serde_json::json;
use std::io::Write;
use std::sync::mpsc::{Receiver, Sender};
use std::thread::JoinHandle;
use std::time::Duration;

pub(crate) struct Readiness {
    sender: Sender<Vec<u8>>,
}

impl Readiness {
    pub(crate) fn new(sender: Sender<Vec<u8>>) -> Self {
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

pub(crate) struct OwnedServer {
    directory: tempfile::TempDir,
    _home: tempfile::TempDir,
    thread: Option<JoinHandle<Result<(), Failure>>>,
    readiness: Receiver<Vec<u8>>,
}

impl OwnedServer {
    pub(crate) fn new(
        directory: tempfile::TempDir,
        home: tempfile::TempDir,
        thread: JoinHandle<Result<(), Failure>>,
        readiness: Receiver<Vec<u8>>,
    ) -> Self {
        Self {
            directory,
            _home: home,
            thread: Some(thread),
            readiness,
        }
    }
}

pub(crate) trait Boot {
    fn record(&self) -> Result<ServiceRecord, Failure>;
}

impl Boot for OwnedServer {
    fn record(&self) -> Result<ServiceRecord, Failure> {
        Ok(serde_json::from_slice(
            &self.readiness.recv_timeout(Duration::from_secs(30))?,
        )?)
    }
}

impl Drop for OwnedServer {
    fn drop(&mut self) {
        if let Ok(bytes) = std::fs::read(self.directory.path().join("server.json"))
            && let Ok(record) = serde_json::from_slice::<ServiceRecord>(&bytes)
        {
            let registrations = self
                .directory
                .path()
                .join(format!("projects-{}", record.server_id));
            if let Ok(entries) = std::fs::read_dir(registrations) {
                for entry in entries.flatten() {
                    if entry.path().extension().is_some() {
                        continue;
                    }
                    if let Ok(bytes) = std::fs::read(entry.path())
                        && let Ok(project) = serde_json::from_slice::<serde_json::Value>(&bytes)
                        && let Some(root) = project["root"].as_str()
                    {
                        let obstruction = std::path::Path::new(root).join(".aestra/jobs");
                        if obstruction.is_file()
                            && let Err(cause) = std::fs::remove_file(&obstruction)
                        {
                            eprintln!("owned storage obstruction cleanup: {cause}");
                        }
                    }
                }
            }
            let deadline = std::time::Instant::now() + Duration::from_secs(30);
            while let Ok((409, _)) = HttpClient::new(record.port).exchange(
                "POST",
                "/v1/server/shutdown",
                Some(&json!({})),
            ) {
                if std::time::Instant::now() >= deadline {
                    panic!("owned service did not become idle for teardown");
                }
                std::thread::yield_now();
            }
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
