//! Compatibility `sls` executable entry point over the shared Aestra CLI.

use sls_cli::{CommandLine, Entry, Execution, Invocation};

fn main() {
    let action = CommandLine::new(std::env::args_os().collect::<Vec<_>>())
        .action()
        .unwrap_or_else(|error| error.exit());
    match Entry::from_environment(action).execute() {
        Ok(code) => std::process::exit(i32::from(code)),
        Err(error) => {
            eprintln!("aestra: {error}");
            std::process::exit(1);
        }
    }
}
