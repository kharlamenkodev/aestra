//! Command-line interface for SLS.
//!
//! The default invocation opens a project monitor through the shared loopback service.

mod browser;
mod monitor;
mod result_csv;
mod submission;
pub use monitor::{Application, Execution, JobTable, ResultTable, Table};

use std::ffi::OsString;

use clap::{Parser, Subcommand};

/// Command-line transport record.
#[derive(Debug, Parser)]
#[command(
    name = "sls",
    version,
    about = "5G NR system-level simulator",
    long_about = "5G NR system-level simulator.\n\nOpen the current project monitor or submit one antenna element with sls run --config sls.toml."
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Submit one configured antenna element; wait for its result by default.
    Run {
        /// TOML configuration file.
        #[arg(long, default_value = "sls.toml")]
        config: std::path::PathBuf,
        /// Return the admitted job identifier immediately.
        #[arg(long)]
        detach: bool,
    },
    /// Open the SLS UI in the default browser.
    Ui,
    /// Control the shared loopback server.
    Server {
        #[command(subcommand)]
        action: ServerAction,
    },
}

#[derive(Debug, Subcommand)]
enum ServerAction {
    /// Stop the shared server explicitly.
    Shutdown,
    #[command(hide = true)]
    Serve,
}

/// Executable operation selected by validated command-line arguments.
#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    /// Submit one TOML configuration through the public API.
    Run {
        /// Configuration path, relative to the invocation directory.
        config: std::path::PathBuf,
        /// Return the job ID without waiting for completion.
        detach: bool,
    },
    /// Open the selected project's monitor.
    Monitor,
    /// Open the SLS UI in the default browser.
    Ui,
    /// Run the service in the foreground (internal startup protocol).
    Serve,
    /// Shut down an existing service without starting one.
    Shutdown,
}

/// Public argument-evaluation contract used by the executable.
pub trait Invocation {
    /// Select an executable action or return clap's information/argument error.
    fn action(&self) -> Result<Action, clap::Error>;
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

impl<I, T> Invocation for CommandLine<I>
where
    I: IntoIterator<Item = T> + Clone,
    T: Into<OsString> + Clone,
{
    fn action(&self) -> Result<Action, clap::Error> {
        Ok(match Cli::try_parse_from(self.arguments.clone())?.command {
            None => Action::Monitor,
            Some(Commands::Ui) => Action::Ui,
            Some(Commands::Run { config, detach }) => Action::Run { config, detach },
            Some(Commands::Server {
                action: ServerAction::Serve,
            }) => Action::Serve,
            Some(Commands::Server {
                action: ServerAction::Shutdown,
            }) => Action::Shutdown,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, CommandLine, Invocation};
    use clap::error::ErrorKind;

    #[test]
    fn selects_the_monitor_on_default_invocation() {
        assert_eq!(
            CommandLine::new(["sls"])
                .action()
                .expect("select the monitor"),
            Action::Monitor,
            "a plain invocation must select interactive execution rather than help",
        );
    }

    #[test]
    fn classifies_explicit_help_as_information() {
        assert_eq!(
            CommandLine::new(["sls", "--help"])
                .action()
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
                .action()
                .expect_err("reject unknown option")
                .kind(),
            ErrorKind::UnknownArgument,
            "unsupported arguments must retain their public error category",
        );
    }
    #[test]
    fn selects_explicit_shutdown_without_selecting_startup() {
        assert_eq!(
            CommandLine::new(["sls", "server", "shutdown"])
                .action()
                .expect("parse shutdown"),
            Action::Shutdown,
            "explicit shutdown must dispatch its discover-only lifecycle operation"
        );
    }
    #[test]
    fn maps_the_ui_subcommand_to_the_ui_action() {
        assert_eq!(
            CommandLine::new(["sls", "ui"]).action().expect("parse ui"),
            Action::Ui,
            "the ui subcommand must select the browser-opening action"
        );
    }

    #[test]
    fn selects_the_foreground_service_for_automatic_startup() {
        assert_eq!(
            CommandLine::new(["sls", "server", "serve"])
                .action()
                .expect("parse service entry"),
            Action::Serve,
            "the startup protocol must select foreground service execution"
        );
    }
    #[test]
    fn classifies_the_version_request_as_information() {
        assert_eq!(
            CommandLine::new(["sls", "--version"])
                .action()
                .expect_err("version stops command dispatch")
                .kind(),
            ErrorKind::DisplayVersion,
            "version information must bypass runtime discovery and execution"
        );
    }
}

mod sweep;

mod propagation;

mod budget;

mod distance;

mod timeline;
