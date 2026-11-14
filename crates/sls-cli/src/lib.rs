//! Command-line interface for SLS.
//!
//! Only help and version information are available in the initial scaffold.
//! Server discovery, job submission, and the TUI will be added independently.

use clap::Parser;

/// Initial command-line surface, before simulation commands are introduced.
#[derive(Debug, Parser)]
#[command(
    name = "sls",
    version,
    about = "5G NR system-level simulator",
    long_about = "5G NR system-level simulator.\n\nDevelopment scaffold: simulation commands and the TUI are not implemented yet."
)]
pub struct Cli {}

#[cfg(test)]
mod tests {
    use super::Cli;
    use clap::CommandFactory;

    #[test]
    fn command_definition_is_consistent() {
        Cli::command().debug_assert();
    }
}
