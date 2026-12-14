use super::support::{Launch, Observation, Process, ProcessResult, RuntimeCleanup};
use aestra_server::{Failure, ServiceRecord};
pub struct StoppedService<'a> {
    scenario: &'a str,
}
impl<'a> StoppedService<'a> {
    pub fn new(scenario: &'a str) -> Self {
        Self { scenario }
    }
}
impl Observation for StoppedService<'_> {
    fn observe(&self) -> Result<serde_json::Value, Failure> {
        let directory = tempfile::tempdir()?;
        let runtime = directory.path().join("runtime");
        let _cleanup = RuntimeCleanup::new(&runtime);
        if self.scenario == "stale" {
            use std::os::unix::fs::DirBuilderExt;
            std::fs::DirBuilder::new().mode(0o700).create(&runtime)?;
            let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
            let record = ServiceRecord {
                api_major: 1,
                pid: None,
                port: listener.local_addr()?.port(),
                server_id: uuid::Uuid::new_v4(),
            };
            drop(listener);
            std::fs::write(runtime.join("server.json"), serde_json::to_vec(&record)?)?;
        }
        let process = Process::new(&runtime, directory.path(), &["server", "shutdown"]).launch()?;
        Ok(
            serde_json::json!({"exit":process.exit()?,"started":runtime.join("server.log").exists()}),
        )
    }
}
