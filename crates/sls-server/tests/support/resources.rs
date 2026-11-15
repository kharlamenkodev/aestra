use serde_json::json;
use sls_server::{Exchange, Failure, HttpClient, ServiceRecord};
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
    thread: Option<JoinHandle<Result<(), Failure>>>,
    readiness: Receiver<Vec<u8>>,
}

impl OwnedServer {
    pub(crate) fn new(
        directory: tempfile::TempDir,
        thread: JoinHandle<Result<(), Failure>>,
        readiness: Receiver<Vec<u8>>,
    ) -> Self {
        Self {
            directory,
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
            &self.readiness.recv_timeout(Duration::from_millis(50))?,
        )?)
    }
}

impl Drop for OwnedServer {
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
