//! Offline `sls project init` execution through the public seam: a tempdir
//! project, no server, and the server-owned identity record on disk.

use sls_cli::{Action, Application, Execution, ExitCode, Headless, StandardError, StandardOutput};
use sls_server::Failure;
use std::path::{Path, PathBuf};

trait Evidence<T> {
    fn observed(&self) -> Result<T, Failure>;
}

struct InitCommand<'a> {
    project: &'a Path,
    runtime: &'a Path,
}
impl<'a> InitCommand<'a> {
    fn new(project: &'a Path, runtime: &'a Path) -> Self {
        Self { project, runtime }
    }
    fn execute(&self) -> Result<ExitCode, Failure> {
        Application::new(
            Action::Init {
                project: Some(self.project.to_owned()),
            },
            self.runtime.to_owned(),
            Some(self.runtime.to_owned()),
            PathBuf::from("unused"),
            Box::new(StandardOutput::new(std::io::stdout())),
            Box::new(StandardError::new(std::io::stderr())),
            Box::new(Headless),
        )
        .execute()
    }
}

struct Project {
    project: tempfile::TempDir,
    runtime: tempfile::TempDir,
}
impl Project {
    fn root(&self) -> Result<PathBuf, Failure> {
        Ok(self.project.path().canonicalize()?)
    }
    fn command(&self) -> InitCommand<'_> {
        InitCommand::new(self.project.path(), self.runtime.path())
    }
}
struct FreshProject;
impl FreshProject {
    fn compose(&self) -> Result<Project, Failure> {
        Ok(Project {
            project: tempfile::tempdir()?,
            runtime: tempfile::tempdir()?,
        })
    }
}
struct SeededProject;
impl SeededProject {
    fn compose(&self) -> Result<Project, Failure> {
        let project = Project {
            project: tempfile::tempdir()?,
            runtime: tempfile::tempdir()?,
        };
        std::fs::create_dir(project.root()?.join(".sls"))?;
        let identity = serde_json::json!({
            "record_version": 1,
            "id": "6a1e4c07-3b95-4d2f-8a61-9c0e7d5b3f28",
            "root": project.root()?,
            "created_at": "2026-01-02T03:04:05Z",
        });
        std::fs::write(
            project.root()?.join(".sls/project.json"),
            serde_json::to_vec(&identity)?,
        )?;
        Ok(project)
    }
}
struct Entries {
    directory: PathBuf,
}
impl Entries {
    fn new(directory: PathBuf) -> Self {
        Self { directory }
    }
    fn sorted(&self) -> Result<Vec<String>, Failure> {
        let mut entries = std::fs::read_dir(&self.directory)?
            .map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned()))
            .collect::<Result<Vec<String>, Failure>>()?;
        entries.sort();
        Ok(entries)
    }
}

struct StoreEntries;
impl Evidence<Vec<String>> for StoreEntries {
    fn observed(&self) -> Result<Vec<String>, Failure> {
        let project = FreshProject.compose()?;
        project.command().execute()?;
        Entries::new(project.root()?.join(".sls")).sorted()
    }
}
struct RuntimeFootprint;
impl Evidence<Vec<String>> for RuntimeFootprint {
    fn observed(&self) -> Result<Vec<String>, Failure> {
        let project = FreshProject.compose()?;
        project.command().execute()?;
        Entries::new(project.runtime.path().to_path_buf()).sorted()
    }
}
struct InitOutcome;
impl Evidence<ExitCode> for InitOutcome {
    fn observed(&self) -> Result<ExitCode, Failure> {
        FreshProject.compose()?.command().execute()
    }
}
struct PreservedIdentity;
impl Evidence<String> for PreservedIdentity {
    fn observed(&self) -> Result<String, Failure> {
        let project = SeededProject.compose()?;
        project.command().execute()?;
        project.command().execute()?;
        let identity: serde_json::Value =
            serde_json::from_slice(&std::fs::read(project.root()?.join(".sls/project.json"))?)?;
        Ok(identity["id"]
            .as_str()
            .ok_or("project ID missing")?
            .to_owned())
    }
}

#[test]
fn creates_the_store_entries_offline() {
    assert_eq!(
        StoreEntries.observed().expect("initialize a fresh project"),
        ["jobs", "project.json"],
        "offline initialization must create the job store and the identity record"
    );
}
#[test]
fn leaves_the_runtime_without_a_server_record() {
    assert_eq!(
        RuntimeFootprint
            .observed()
            .expect("initialize a fresh project"),
        Vec::<String>::new(),
        "offline initialization must never start or register a server"
    );
}
#[test]
fn reports_initialization_success() {
    assert_eq!(
        InitOutcome.observed().expect("initialize a fresh project"),
        ExitCode::Success,
        "a successful initialization must report the success outcome"
    );
}
#[test]
fn preserves_a_seeded_identity_across_repeated_initialization() {
    assert_eq!(
        PreservedIdentity
            .observed()
            .expect("reinitialize a seeded project"),
        "6a1e4c07-3b95-4d2f-8a61-9c0e7d5b3f28",
        "repeated initialization must not replace the existing identity"
    );
}
