//! The breaking storage/environment transition never falls back to or migrates legacy inputs.
use super::support::Observation;
use aestra_server::Failure;
use serde_json::{Value, json};
use std::path::Path;
use std::process::Command;

enum Selection {
    Home,
    Override,
}

struct RuntimeInputs<'a> {
    executable: &'a Path,
    selection: Selection,
}
impl<'a> RuntimeInputs<'a> {
    fn new(executable: &'a Path, selection: Selection) -> Self {
        Self {
            executable,
            selection,
        }
    }
}
impl Observation for RuntimeInputs<'_> {
    fn observe(&self) -> Result<Value, Failure> {
        let space = tempfile::tempdir()?;
        let home = space.path().join("home");
        let legacy = space.path().join("legacy-runtime");
        std::fs::create_dir(&home)?;
        std::fs::create_dir(&legacy)?;
        let marker = legacy.join("server.json");
        std::fs::write(&marker, "legacy runtime must remain untouched")?;
        let mut command = Command::new(self.executable);
        command
            .args(["server", "status", "--json"])
            .env("HOME", &home)
            .env("SLS_RUNTIME_DIR", &legacy)
            .env("SLS_PORT", "not-a-port")
            .env_remove("AESTRA_RUNTIME_DIR")
            .env_remove("AESTRA_PORT")
            .current_dir(space.path());
        if matches!(self.selection, Selection::Override) {
            let default = home.join(".local/state/aestra");
            std::fs::create_dir_all(&default)?;
            std::fs::write(
                default.join("server.json"),
                "unselected default must not be read",
            )?;
            command.env("AESTRA_RUNTIME_DIR", space.path().join("selected-runtime"));
        }
        let reply = command.output()?;
        let body: Value = serde_json::from_slice(&reply.stdout)?;
        Ok(json!({
            "exit": reply.status.code(),
            "state": body["state"],
            "legacy": std::fs::read_to_string(marker)?,
        }))
    }
}

struct LegacyProject<'a> {
    executable: &'a Path,
    arguments: &'a [&'a str],
}
impl<'a> LegacyProject<'a> {
    fn new(executable: &'a Path, arguments: &'a [&'a str]) -> Self {
        Self {
            executable,
            arguments,
        }
    }
    fn reply(&self, arguments: &[&str], project: &Path) -> Result<std::process::Output, Failure> {
        Ok(Command::new(self.executable)
            .args(arguments)
            .current_dir(project)
            .env("AESTRA_RUNTIME_DIR", project.join("runtime"))
            .env("AESTRA_PORT", "0")
            .output()?)
    }
}
impl Observation for LegacyProject<'_> {
    fn observe(&self) -> Result<Value, Failure> {
        let project = tempfile::tempdir()?;
        let legacy = project.path().join(".sls/jobs");
        std::fs::create_dir_all(&legacy)?;
        std::fs::write(legacy.join("old.csv"), "historical result bytes")?;
        let reply = self.reply(self.arguments, project.path())?;
        Ok(json!({
            "exit": reply.status.code(),
            "new_identity": project.path().join(".aestra/project.json").is_file(),
            "legacy_result": std::fs::read_to_string(legacy.join("old.csv"))?,
            "copied_result": project.path().join(".aestra/jobs/old.csv").exists(),
        }))
    }
}

#[test]
fn ignores_legacy_runtime_environment_variables() {
    assert_eq!(
        RuntimeInputs::new(Path::new(env!("CARGO_BIN_EXE_aestra")), Selection::Home)
            .observe()
            .expect("query discover-only status with legacy inputs"),
        json!({"exit":0,"state":"stopped","legacy":"legacy runtime must remain untouched"}),
        "legacy environment variables must neither select nor alter the old runtime",
    );
}

#[test]
fn initializes_a_new_project_without_migrating_legacy_results() {
    assert_eq!(
        LegacyProject::new(
            Path::new(env!("CARGO_BIN_EXE_aestra")),
            &["project", "init"]
        )
        .observe()
        .expect("initialize alongside a legacy Project"),
        json!({"exit":0,"new_identity":true,"legacy_result":"historical result bytes","copied_result":false}),
        "explicit initialization must preserve old files without copying them",
    );
}

#[test]
fn rejects_a_legacy_only_project_without_migrating_it() {
    assert_eq!(
        LegacyProject::new(
            Path::new(env!("CARGO_BIN_EXE_aestra")),
            &["ps", "--project", "."]
        )
        .observe()
        .expect("reject legacy-only selection"),
        json!({"exit":1,"new_identity":false,"legacy_result":"historical result bytes","copied_result":false}),
        "explicit selection of a legacy-only Project must fail without initializing or migrating it",
    );
}

#[test]
fn prefers_the_aestra_override_over_legacy_and_home_inputs() {
    assert_eq!(
        RuntimeInputs::new(Path::new(env!("CARGO_BIN_EXE_aestra")), Selection::Override)
            .observe()
            .expect("select the explicit Aestra runtime"),
        json!({"exit":0,"state":"stopped","legacy":"legacy runtime must remain untouched"}),
        "an Aestra override must win without reading malformed legacy or home-default discovery records",
    );
}
