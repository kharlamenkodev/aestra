//! Installed CLI/server lifecycle without graphical components.
use super::commands::Capture;
use super::support::{Observation, Process, RuntimeCleanup, ServiceCleanup};
use aestra_server::{Exchange, Failure, HttpClient, ServiceRecord};
use serde_json::{Value, json};
use std::path::Path;

struct InstalledBoot<'a> {
    executable: &'a Path,
}
impl<'a> InstalledBoot<'a> {
    fn new(executable: &'a Path) -> Self {
        Self { executable }
    }
}
impl Observation for InstalledBoot<'_> {
    fn observe(&self) -> Result<Value, Failure> {
        let space = tempfile::tempdir()?;
        let executable = space.path().join("aestra");
        std::fs::copy(self.executable, &executable)?;
        let runtime = space.path().join("runtime");
        let project = space.path().join("project");
        std::fs::create_dir(&project)?;
        let _runtime_cleanup = RuntimeCleanup::new(&runtime);
        Process::with_executable(&runtime, &project, &["scenario", "ls"], &executable).succeed()?;
        let record: ServiceRecord =
            serde_json::from_slice(&std::fs::read(runtime.join("server.json"))?)?;
        let _service_cleanup = ServiceCleanup::acquire(&record)?;
        let (health, _) = HttpClient::new(record.port).exchange("GET", "/v1/health", None)?;
        let stopped =
            Process::with_executable(&runtime, &project, &["server", "shutdown"], &executable)
                .succeed()?;
        Ok(json!({"health": health, "shutdown": stopped.status.code()}))
    }
}

#[test]
fn serves_a_verified_boot_from_an_installed_executable() {
    assert_eq!(
        InstalledBoot::new(Path::new(env!("CARGO_BIN_EXE_aestra")))
            .observe()
            .expect("observe installed boot")["health"],
        json!(200),
        "an executable copied outside the checkout must start a healthy API-only server",
    );
}

#[test]
fn stops_an_installed_executables_server_cleanly() {
    assert_eq!(
        InstalledBoot::new(Path::new(env!("CARGO_BIN_EXE_aestra")))
            .observe()
            .expect("stop installed boot")["shutdown"],
        json!(0),
        "the installed executable must stop its owned service without any graphical companion",
    );
}
