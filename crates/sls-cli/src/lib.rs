//! Command-line interface for SLS.
//!
//! Only help and version information are available in the initial scaffold.
//! Server discovery, job submission, and the TUI will be added independently.

use std::ffi::OsString;

use clap::{CommandFactory, Parser};

/// Initial command-line surface, before simulation commands are introduced.
#[derive(Debug, Parser)]
#[command(
    name = "sls",
    version,
    about = "5G NR system-level simulator",
    long_about = "5G NR system-level simulator.\n\nDevelopment scaffold: simulation commands and the TUI are not implemented yet."
)]
pub struct Cli {}

/// Text response to a CLI invocation, preserving clap's information and error categories.
pub trait Response {
    /// Return default scaffold help, or clap's explicit help, version, or argument error.
    fn text(&self) -> Result<String, clap::Error>;
}

/// An invocation whose supplied arguments are evaluated only when a response is requested.
pub struct CommandLine<I> {
    arguments: I,
}

impl<I> CommandLine<I> {
    /// Bind arguments, including the executable name, without parsing them.
    pub fn new(arguments: I) -> Self {
        Self { arguments }
    }
}

impl<I, T> Response for CommandLine<I>
where
    I: IntoIterator<Item = T> + Clone,
    T: Into<OsString> + Clone,
{
    fn text(&self) -> Result<String, clap::Error> {
        Cli::try_parse_from(self.arguments.clone())?;
        Ok(format!("{}\n", Cli::command().render_long_help()))
    }
}

#[cfg(test)]
mod tests {
    use super::{CommandLine, Response};
    use clap::error::ErrorKind;

    #[test]
    fn explains_the_scaffold_on_default_invocation() {
        assert_eq!(
            CommandLine::new(["sls"])
                .text()
                .expect("render default help"),
            include_str!("../tests/fixtures/default-help.txt"),
            "the default response must retain complete long help and its final blank line",
        );
    }

    #[test]
    fn classifies_explicit_help_as_information() {
        assert_eq!(
            CommandLine::new(["sls", "--help"])
                .text()
                .expect_err("help is an information response")
                .kind(),
            ErrorKind::DisplayHelp,
            "explicit help must remain successful clap information",
        );
    }

    #[test]
    fn rejects_unsupported_arguments() {
        assert_eq!(
            CommandLine::new(["sls", "--unknown-option"])
                .text()
                .expect_err("reject unknown option")
                .kind(),
            ErrorKind::UnknownArgument,
            "unsupported arguments must retain their public error category",
        );
    }
}
