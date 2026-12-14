//! Process-boundary checks of the offline `aestra project init` announcements:
//! the real executable reports a fresh initialization and, on a repeated run,
//! reports the existing project without replacing its identity.

use std::error::Error;
use std::process::Command;

type Failure = Box<dyn Error>;

trait Evidence<T> {
    fn observed(&self) -> Result<T, Failure>;
}

struct Announcement {
    runs: u8,
}
impl Announcement {
    fn new(runs: u8) -> Self {
        Self { runs }
    }
    fn initialize(&self, project: &std::path::Path) -> Result<std::process::Output, Failure> {
        Ok(Command::new(env!("CARGO_BIN_EXE_aestra"))
            .args(["project", "init"])
            .current_dir(project)
            .output()?)
    }
}
impl Evidence<(Option<i32>, String)> for Announcement {
    fn observed(&self) -> Result<(Option<i32>, String), Failure> {
        let project = tempfile::Builder::new()
            .prefix("aestra e2e init ")
            .tempdir()?;
        let mut outcome = self.initialize(project.path())?;
        for _ in 1..self.runs {
            outcome = self.initialize(project.path())?;
        }
        let line = String::from_utf8(outcome.stdout)?.trim().to_owned();
        let root = project.path().canonicalize()?.display().to_string();
        let announcement = line
            .strip_suffix(&root)
            .ok_or_else(|| format!("unexpected announcement: {line}"))?
            .trim_end()
            .to_owned();
        Ok((outcome.status.code(), announcement))
    }
}

#[test]
fn announces_a_fresh_project_initialization() {
    assert_eq!(
        Announcement::new(1)
            .observed()
            .expect("initialize a project"),
        (Some(0), "Initialized empty project in".to_owned()),
        "a fresh initialization must succeed and announce the created project"
    );
}

#[test]
fn announces_the_existing_project_on_a_repeated_initialization() {
    assert_eq!(
        Announcement::new(2).observed().expect("initialize twice"),
        (Some(0), "Reinitialized existing project in".to_owned()),
        "a repeated initialization must succeed and report the existing project"
    );
}
