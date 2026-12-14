//! Shared command-capture and isolated dual-executable fixtures.

use crate::support::Process;
use aestra_server::{Failure, ServiceRecord};
use std::path::{Path, PathBuf};
use std::process::Output;

/// Synchronous capture contract for short-lived invocations of a `Process`.
pub trait Capture {
    fn capture(&self) -> Result<Output, Failure>;
    fn succeed(&self) -> Result<Output, Failure>;
}

impl Capture for Process<'_> {
    fn capture(&self) -> Result<Output, Failure> {
        Ok(self.command()?.output()?)
    }

    fn succeed(&self) -> Result<Output, Failure> {
        let output = self.capture()?;
        if !output.status.success() {
            return Err(format!(
                "command failed: {}",
                String::from_utf8_lossy(&output.stderr)
            )
            .into());
        }
        Ok(output)
    }
}

/// The two installed executable spellings backed by the same CLI.
#[derive(Clone, Copy)]
pub enum CommandName {
    Aestra,
    Sls,
}

impl CommandName {
    pub fn built(self) -> &'static str {
        match self {
            Self::Aestra => env!("CARGO_BIN_EXE_aestra"),
            Self::Sls => env!("CARGO_BIN_EXE_sls"),
        }
    }

    fn file_name(self) -> &'static str {
        match self {
            Self::Aestra => "aestra",
            Self::Sls => "sls",
        }
    }
}

/// Both built executables copied into an isolated install root outside the checkout.
pub struct InstalledCommands {
    root: tempfile::TempDir,
}

impl InstalledCommands {
    pub fn acquire() -> Result<Self, Failure> {
        let root = tempfile::Builder::new()
            .prefix("aestra installed commands ")
            .tempdir()?;
        for name in [CommandName::Aestra, CommandName::Sls] {
            std::fs::copy(name.built(), root.path().join(name.file_name()))?;
        }
        Ok(Self { root })
    }
}

pub trait Installed {
    fn executable(&self, name: CommandName) -> PathBuf;
}

impl Installed for InstalledCommands {
    fn executable(&self, name: CommandName) -> PathBuf {
        self.root.path().join(name.file_name())
    }
}

/// One isolated runtime and Project directory outside the source checkout.
pub struct Workspace {
    _directory: tempfile::TempDir,
    runtime: PathBuf,
    project: PathBuf,
}

impl Workspace {
    pub fn acquire() -> Result<Self, Failure> {
        use std::os::unix::fs::DirBuilderExt;
        let directory = tempfile::Builder::new()
            .prefix("aestra e2e workspace ")
            .tempdir()?;
        let runtime = directory.path().join("runtime");
        std::fs::DirBuilder::new().mode(0o700).create(&runtime)?;
        let project = directory.path().join("project");
        std::fs::create_dir(&project)?;
        Ok(Self {
            _directory: directory,
            runtime,
            project,
        })
    }
}

pub trait OwnedWorkspace {
    fn runtime(&self) -> &Path;
    fn project(&self) -> &Path;
    fn boot(&self) -> Result<ServiceRecord, Failure>;
    fn process<'a>(&'a self, executable: &'a Path, arguments: &'a [&'a str]) -> Process<'a>;
    fn plots_png(&self, executable: &Path, job: &str) -> Result<bool, Failure>;
}

impl OwnedWorkspace for Workspace {
    fn runtime(&self) -> &Path {
        &self.runtime
    }

    fn project(&self) -> &Path {
        &self.project
    }

    fn boot(&self) -> Result<ServiceRecord, Failure> {
        Ok(serde_json::from_slice(&std::fs::read(
            self.runtime.join("server.json"),
        )?)?)
    }

    fn process<'a>(&'a self, executable: &'a Path, arguments: &'a [&'a str]) -> Process<'a> {
        Process::with_executable(&self.runtime, &self.project, arguments, executable)
    }

    fn plots_png(&self, executable: &Path, job: &str) -> Result<bool, Failure> {
        let spec = self.project.join("plot.vl.json");
        let output = self.project.join("plot.png");
        std::fs::write(
            &spec,
            r#"{"data":{"url":"result.csv"},"mark":"line","encoding":{"x":{"field":"propagation_horizontal_distance_m","type":"quantitative"},"y":{"field":"snr_db","type":"quantitative"}}}"#,
        )?;
        let rendered = Process::with_executable(
            &self.runtime,
            &self.project,
            &[
                "plot",
                job,
                spec.to_str().ok_or("spec path must be UTF-8")?,
                "--format",
                "png",
                "--output",
                output.to_str().ok_or("output path must be UTF-8")?,
            ],
            executable,
        )
        .succeed()?;
        Ok(rendered.status.success()
            && std::fs::read(output)?.first_chunk::<8>() == Some(b"\x89PNG\r\n\x1a\n"))
    }
}
