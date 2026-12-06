//! SLS executable entry point.

use sls_cli::{Application, CommandLine, Execution, Invocation, StandardError, StandardOutput};
use sls_server::{RuntimeLocation, UserRuntime};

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
        Application::new(
            action,
            runtime,
            home,
            std::env::current_exe()?,
            Box::new(StandardOutput::new(std::io::stdout())),
            Box::new(StandardError::new(std::io::stderr())),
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
