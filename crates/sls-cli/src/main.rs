//! SLS executable entry point.

use sls_cli::{Application, CommandLine, Desktop, Execution, Invocation};
use sls_cli::{StandardError, StandardOutput};
use sls_server::{RuntimeLocation, UserRuntime};
use std::path::Path;

#[cfg(target_os = "macos")]
fn desktop(runtime: &Path, executable: &Path) -> Box<dyn Desktop> {
    Box::new(sls_cli::Companion::new(
        sls_cli::MacosSession,
        sls_cli::CompanionLaunch::new(runtime.to_owned(), executable.to_owned()),
        Box::new(StandardError::new(std::io::stderr())),
    ))
}

#[cfg(not(target_os = "macos"))]
fn desktop(_runtime: &Path, _executable: &Path) -> Box<dyn Desktop> {
    Box::new(sls_cli::Headless)
}

fn main() {
    let action = CommandLine::new(std::env::args_os().collect::<Vec<_>>())
        .action()
        .unwrap_or_else(|error| error.exit());
    let result = (|| {
        let home: Option<std::path::PathBuf> = std::env::var_os("HOME").map(Into::into);
        let runtime = UserRuntime::new(
            std::env::var_os("SLS_RUNTIME_DIR").map(Into::into),
            home.clone(),
        )
        .directory()?;
        let executable = std::env::current_exe()?;
        Application::new(
            action,
            runtime.clone(),
            home,
            executable.clone(),
            Box::new(StandardOutput::new(std::io::stdout())),
            Box::new(StandardError::new(std::io::stderr())),
            desktop(&runtime, &executable),
        )
        .execute()
    })();
    match result {
        Ok(code) => std::process::exit(i32::from(code)),
        Err(error) => {
            eprintln!("sls: {error}");
            std::process::exit(1);
        }
    }
}
