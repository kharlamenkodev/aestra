//! SLS executable entry point.

use sls_cli::{Application, CommandLine, Execution, Invocation};
use sls_server::{RuntimeLocation, UserRuntime};

fn main() {
    let action = CommandLine::new(std::env::args_os().collect::<Vec<_>>())
        .action()
        .unwrap_or_else(|error| error.exit());
    let result = (|| {
        let runtime = UserRuntime::new(
            std::env::var_os("SLS_RUNTIME_DIR").map(Into::into),
            std::env::var_os("HOME").map(Into::into),
        )
        .directory()?;
        Application::new(
            action,
            runtime,
            std::env::current_exe()?,
            std::env::current_dir()?,
        )
        .execute()
    })();
    if let Err(error) = result {
        eprintln!("sls: {error}");
        std::process::exit(1);
    }
}
