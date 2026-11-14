//! SLS executable entry point.

use clap::{CommandFactory, Parser};
use sls_cli::Cli;

fn main() -> std::io::Result<()> {
    let _ = Cli::parse();
    Cli::command().print_long_help()?;
    println!();
    Ok(())
}
