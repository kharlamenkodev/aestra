//! Command-line interface for SLS.
//!
//! The default invocation opens a project monitor through the shared loopback service.

mod browser;
mod monitor;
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
    /// Export one completed job as JSON or CSV.
    Export {
        /// Completed job UUID.
        job_id: String,
        /// Export representation.
        #[arg(long, value_enum, default_value = "json")]
        format: ExportFormat,
        /// Directory receiving the export files; defaults to the current project directory.
        #[arg(long)]
        output: Option<std::path::PathBuf>,
    },
    /// Open the SLS UI in the default browser.
    Ui,
    /// Control the shared loopback server.
    Server {
        #[command(subcommand)]
        action: ServerAction,
    },
}

/// A selected JSON or CSV export representation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum ExportFormat {
    /// The `{manifest, rows}` JSON document.
    Json,
    /// The RFC 4180 table with a unit-bearing header.
    Csv,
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
    /// Export one completed job through the public API.
    Export {
        /// Completed job UUID.
        job_id: String,
        /// Selected export representation.
        format: ExportFormat,
        /// Optional output directory.
        output: Option<std::path::PathBuf>,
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
            Some(Commands::Export {
                job_id,
                format,
                output,
            }) => Action::Export {
                job_id,
                format,
                output,
            },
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
    use super::{Action, CommandLine, ExportFormat, Invocation};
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
    struct ExportInvocation {
        arguments: Vec<&'static str>,
    }
    impl ExportInvocation {
        fn new(arguments: &[&'static str]) -> Self {
            Self {
                arguments: arguments.to_vec(),
            }
        }
        fn json() -> Self {
            Self::new(&["sls", "export", "9c384ad3-17f8-42a3-ab88-31c15d9249c2"])
        }
        fn csv() -> Self {
            Self::new(&[
                "sls",
                "export",
                "9c384ad3-17f8-42a3-ab88-31c15d9249c2",
                "--format",
                "csv",
                "--output",
                "/tmp/exports",
            ])
        }
        fn action(&self) -> Action {
            CommandLine::new(self.arguments.clone())
                .action()
                .expect("select an export")
        }
    }

    #[test]
    fn selects_a_json_export_by_default() {
        let invocation = ExportInvocation::json();
        assert_eq!(
            invocation.action(),
            Action::Export {
                job_id: "9c384ad3-17f8-42a3-ab88-31c15d9249c2".to_owned(),
                format: ExportFormat::Json,
                output: None,
            },
            "the export command must default to the JSON representation"
        );
    }

    #[test]
    fn selects_an_explicit_csv_export_directory() {
        let invocation = ExportInvocation::csv();
        assert_eq!(
            invocation.action(),
            Action::Export {
                job_id: "9c384ad3-17f8-42a3-ab88-31c15d9249c2".to_owned(),
                format: ExportFormat::Csv,
                output: Some("/tmp/exports".into()),
            },
            "the export command must accept an explicit representation and directory"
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

mod export;
