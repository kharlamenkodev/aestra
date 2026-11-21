use serde_json::Value;
use sls_server::{Exchange, Failure};
use std::time::Duration;

pub(crate) struct TerminalJob<'a> {
    client: &'a dyn Exchange,
    path: &'a str,
}
impl<'a> TerminalJob<'a> {
    pub(crate) fn new(client: &'a dyn Exchange, path: &'a str) -> Self {
        Self { client, path }
    }
}
pub(crate) trait TerminalObservation {
    fn terminal(&self) -> Result<Value, Failure>;
}
impl TerminalObservation for TerminalJob<'_> {
    fn terminal(&self) -> Result<Value, Failure> {
        let deadline = std::time::Instant::now() + Duration::from_secs(30);
        loop {
            let (status, job) = self.client.exchange("GET", self.path, None)?;
            if status != 200 {
                return Err(format!("job status {status}: {job}").into());
            }
            if job["state"] != "queued" && job["state"] != "running" {
                return Ok(job);
            }
            if std::time::Instant::now() >= deadline {
                return Err(format!("terminal deadline: {job}").into());
            }
        }
    }
}
