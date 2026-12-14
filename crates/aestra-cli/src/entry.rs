use crate::{Action, Application, Execution, ExitCode, StandardError, StandardOutput};
use aestra_server::{Failure, RuntimeLocation, UserRuntime};
use std::path::PathBuf;

/// One executable launch bound to its parsed action and environment inputs,
/// shared by the primary `aestra` binary and its compatibility `sls` spelling.
/// Process exit mapping stays at the binary entry points.
pub struct Entry {
    action: Action,
    runtime_override: Option<PathBuf>,
    home: Option<PathBuf>,
}

impl Entry {
    /// Bind the parsed action and environment inputs without resolving paths.
    pub fn new(action: Action, runtime_override: Option<PathBuf>, home: Option<PathBuf>) -> Self {
        Self {
            action,
            runtime_override,
            home,
        }
    }
}

impl Execution for Entry {
    fn execute(&self) -> Result<ExitCode, Failure> {
        let runtime =
            UserRuntime::new(self.runtime_override.clone(), self.home.clone()).directory()?;
        let executable = std::env::current_exe()?;
        Application::new(
            self.action.clone(),
            runtime,
            self.home.clone(),
            executable,
            Box::new(StandardOutput::new(std::io::stdout())),
            Box::new(StandardError::new(std::io::stderr())),
        )
        .execute()
    }
}
