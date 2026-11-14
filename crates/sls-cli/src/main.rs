//! SLS executable entry point.

use std::io::Write;

use sls_cli::{CommandLine, Response};

fn main() -> std::io::Result<()> {
    match CommandLine::new(std::env::args_os().collect::<Vec<_>>()).text() {
        Ok(text) => std::io::stdout().write_all(text.as_bytes()),
        Err(error) => error.exit(),
    }
}
