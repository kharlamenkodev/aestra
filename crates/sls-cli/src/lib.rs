//! Command-line interface for Aestra.
//!
//! The default invocation shows help; online commands use the shared loopback service.

mod application;
mod attach;
mod client;
mod desktop;
mod entry;
mod output;
mod project;
mod readiness;

pub use application::{Application, Execution, ExitCode};
pub use attach::{Attachment, Polling};
pub use client::{
    Catalog, Connect, Job, JobState, Jobs, OnlineService, Projects, RemoteCatalog, RemoteJobs,
    RemoteProjects, RemoteServer, Scenario, ServerInfo,
};
#[cfg(target_os = "macos")]
pub use desktop::MacosSession;
pub use desktop::{Companion, CompanionLaunch, Desktop, Eligibility, Headless, Launch};
pub use entry::Entry;
pub use output::{Render, Report, StandardError, StandardOutput, Table};
pub use project::{NearestProject, ProjectSelection, Resolution};

use std::ffi::OsString;
use std::path::PathBuf;

use clap::{CommandFactory, Parser, Subcommand};
use sls_server::PlotFormat;
use uuid::Uuid;

/// Command-line transport record.
#[derive(Debug, Parser)]
#[command(
    name = "aestra",
    bin_name = "aestra",
    version,
    about = "5G NR system-level simulator",
    long_about = "5G NR system-level simulator.\n\nControl simulation Jobs through the command line.\nThe legacy `sls` command remains available as a compatibility alias."
)]
struct Cli {
    /// Absolute project root overriding discovery from the working directory.
    #[arg(long, global = true)]
    project: Option<PathBuf>,
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Control the shared loopback server.
    Server {
        #[command(subcommand)]
        action: ServerAction,
    },
    /// Manage the project store.
    Project {
        #[command(subcommand)]
        action: ProjectAction,
    },
    /// Inspect the scenario catalog.
    Scenario {
        #[command(subcommand)]
        action: ScenarioAction,
    },
    /// Admit and launch a scenario job.
    Run {
        /// Catalog slug id of the scenario to launch.
        scenario: String,
        /// Print the job id and return without waiting for the terminal state.
        #[arg(long)]
        detach: bool,
        /// Print only the bare job id.
        #[arg(short, long)]
        quiet: bool,
        /// Print the raw job JSON instead of the human summary.
        #[arg(long, conflicts_with = "quiet")]
        json: bool,
    },
    /// List the project's jobs.
    Ps {
        /// Narrow the listing to one lifecycle state.
        #[arg(long)]
        state: Option<String>,
        /// Print only the bare job ids.
        #[arg(short, long)]
        quiet: bool,
        /// Print the raw jobs JSON instead of a table.
        #[arg(long, conflicts_with = "quiet")]
        json: bool,
    },
    /// Show one job's full detail.
    Inspect {
        /// Immutable id of the job to inspect.
        job: String,
        /// Print the raw job JSON instead of the human detail.
        #[arg(long)]
        json: bool,
    },
    /// Cancel a queued or running job.
    Stop {
        /// Immutable id of the job to cancel.
        job: String,
    },
    /// Block until a job reaches a terminal state.
    Wait {
        /// Immutable id of the job to wait on.
        job: String,
        /// Render live progress on the diagnostics stream.
        #[arg(long)]
        progress: bool,
        /// Print the raw terminal job JSON instead of the human summary.
        #[arg(long)]
        json: bool,
    },
    /// Plot a job's Result as a static image, offline.
    Plot {
        /// Immutable id of the job owning the Result.
        job: String,
        /// Vega-Lite JSON spec referencing the Result's field keys.
        spec: PathBuf,
        /// Static image format to render.
        #[arg(long, value_enum)]
        format: ImageFormat,
        /// Destination path of the rendered image.
        #[arg(long)]
        output: PathBuf,
    },
}

#[derive(Debug, Subcommand)]
enum ProjectAction {
    /// Create the project store in the selected directory, offline.
    Init,
}

#[derive(Debug, Subcommand)]
enum ScenarioAction {
    /// List the scenario catalog.
    Ls {
        /// Print the raw catalog JSON instead of a table.
        #[arg(long)]
        json: bool,
    },
}

/// Command-line spelling of the static image formats.
#[derive(Clone, Copy, Debug, clap::ValueEnum)]
enum ImageFormat {
    /// A raster PNG image.
    Png,
    /// A vector SVG image.
    Svg,
}
impl From<ImageFormat> for PlotFormat {
    fn from(format: ImageFormat) -> Self {
        match format {
            ImageFormat::Png => Self::Png,
            ImageFormat::Svg => Self::Svg,
        }
    }
}

#[derive(Debug, Subcommand)]
enum ServerAction {
    /// Report whether a server is running, without starting one.
    Status {
        /// Print the raw server JSON instead of the human summary.
        #[arg(long)]
        json: bool,
    },
    /// Stop the shared server explicitly.
    Shutdown,
    #[command(hide = true)]
    Serve,
    #[command(hide = true)]
    Tray {
        /// Expected boot identity of the already-running server.
        server: Uuid,
    },
}

/// Executable operation selected by validated command-line arguments.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    /// Run the service in the foreground (internal startup protocol).
    Serve,
    /// Present the expected running server boot in the macOS menu bar
    /// (internal companion protocol).
    Tray {
        /// Expected boot identity of the already-running server.
        server: Uuid,
    },
    /// Shut down an existing service without starting one.
    Shutdown,
    /// Report whether a service is running, discovering only and never
    /// starting one.
    ServerStatus {
        /// Print the raw server JSON instead of the human summary.
        json: bool,
    },
    /// Create the project store and identity record, offline.
    Init {
        /// Explicit project root overriding the current directory.
        project: Option<PathBuf>,
    },
    /// List the scenario catalog from the shared server.
    ScenarioList {
        /// Print the raw catalog JSON instead of a table.
        json: bool,
    },
    /// Admit and launch a scenario job on the shared server.
    Run {
        /// Catalog slug id of the scenario to launch.
        scenario: String,
        /// Explicit project root overriding discovery from the working directory.
        project: Option<PathBuf>,
        /// Print the job id and return without waiting for the terminal state.
        detach: bool,
        /// Print only the bare job id.
        quiet: bool,
        /// Print the raw job JSON instead of the human summary.
        json: bool,
    },
    /// List the project's jobs from the shared server.
    Ps {
        /// Explicit project root overriding discovery from the working directory.
        project: Option<PathBuf>,
        /// Narrow the listing to one lifecycle state.
        state: Option<String>,
        /// Print only the bare job ids.
        quiet: bool,
        /// Print the raw jobs JSON instead of a table.
        json: bool,
    },
    /// Show one job's full detail from the shared server.
    Inspect {
        /// Immutable id of the job to inspect.
        job: String,
        /// Explicit project root overriding discovery from the working directory.
        project: Option<PathBuf>,
        /// Print the raw job JSON instead of the human detail.
        json: bool,
    },
    /// Cancel one job on the shared server.
    Stop {
        /// Immutable id of the job to cancel.
        job: String,
        /// Explicit project root overriding discovery from the working directory.
        project: Option<PathBuf>,
    },
    /// Block until one job on the shared server reaches a terminal state.
    Wait {
        /// Immutable id of the job to wait on.
        job: String,
        /// Explicit project root overriding discovery from the working directory.
        project: Option<PathBuf>,
        /// Render live progress on the diagnostics stream.
        progress: bool,
        /// Print the raw terminal job JSON instead of the human summary.
        json: bool,
    },
    /// Render one job's Result as a static image, offline.
    Plot {
        /// Immutable id of the job owning the Result.
        job: String,
        /// Vega-Lite JSON spec referencing the Result's field keys.
        spec: PathBuf,
        /// Explicit project root overriding discovery from the working directory.
        project: Option<PathBuf>,
        /// Static image format to render.
        format: PlotFormat,
        /// Destination path of the rendered image.
        output: PathBuf,
    },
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
        let cli = Cli::try_parse_from(self.arguments.clone())?;
        Ok(match cli.command {
            None => {
                return Err(clap::Error::raw(
                    clap::error::ErrorKind::DisplayHelp,
                    Cli::command().render_long_help().to_string(),
                ));
            }
            Some(Commands::Server {
                action: ServerAction::Serve,
            }) => Action::Serve,
            Some(Commands::Server {
                action: ServerAction::Tray { server },
            }) => Action::Tray { server },
            Some(Commands::Server {
                action: ServerAction::Shutdown,
            }) => Action::Shutdown,
            Some(Commands::Server {
                action: ServerAction::Status { json },
            }) => Action::ServerStatus { json },
            Some(Commands::Project {
                action: ProjectAction::Init,
            }) => Action::Init {
                project: cli.project,
            },
            Some(Commands::Scenario {
                action: ScenarioAction::Ls { json },
            }) => Action::ScenarioList { json },
            Some(Commands::Run {
                scenario,
                detach,
                quiet,
                json,
            }) => Action::Run {
                scenario,
                project: cli.project,
                detach,
                quiet,
                json,
            },
            Some(Commands::Ps { state, quiet, json }) => Action::Ps {
                project: cli.project,
                state,
                quiet,
                json,
            },
            Some(Commands::Inspect { job, json }) => Action::Inspect {
                job,
                project: cli.project,
                json,
            },
            Some(Commands::Stop { job }) => Action::Stop {
                job,
                project: cli.project,
            },
            Some(Commands::Wait {
                job,
                progress,
                json,
            }) => Action::Wait {
                job,
                project: cli.project,
                progress,
                json,
            },
            Some(Commands::Plot {
                job,
                spec,
                format,
                output,
            }) => Action::Plot {
                job,
                spec,
                project: cli.project,
                format: format.into(),
                output,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, CommandLine, Invocation};
    use clap::error::ErrorKind;

    #[test]
    fn displays_help_on_default_invocation() {
        assert_eq!(
            CommandLine::new(["sls"])
                .action()
                .expect_err("default help is information")
                .kind(),
            ErrorKind::DisplayHelp,
            "a plain invocation must show help before acquiring runtime resources",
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
    fn selects_a_discover_only_server_status() {
        assert_eq!(
            CommandLine::new(["sls", "server", "status"])
                .action()
                .expect("parse server status"),
            Action::ServerStatus { json: false },
            "server status must select the human-readable discover-only probe"
        );
    }

    #[test]
    fn captures_the_status_json_flag() {
        assert_eq!(
            CommandLine::new(["sls", "server", "status", "--json"])
                .action()
                .expect("parse server status with JSON output"),
            Action::ServerStatus { json: true },
            "the json flag must switch the status report to the raw record"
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
    fn rejects_the_removed_ui_subcommand() {
        assert_eq!(
            CommandLine::new(["sls", "ui"])
                .action()
                .expect_err("ui was removed")
                .kind(),
            ErrorKind::InvalidSubcommand,
            "the removed ui command must be rejected rather than starting a service"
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
    fn selects_the_hidden_tray_companion() {
        assert_eq!(
            CommandLine::new([
                "sls",
                "server",
                "tray",
                "1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e",
            ])
            .action()
            .expect("parse the tray companion entry"),
            Action::Tray {
                server: uuid::Uuid::parse_str("1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e")
                    .expect("parse the expected boot identity"),
            },
            "the companion protocol must bind the expected server boot identity"
        );
    }

    #[test]
    fn rejects_a_tray_companion_without_a_server_identity() {
        assert_eq!(
            CommandLine::new(["sls", "server", "tray"])
                .action()
                .expect_err("reject a tray companion without a boot identity")
                .kind(),
            ErrorKind::MissingRequiredArgument,
            "the companion must require the expected server boot identity"
        );
    }

    #[test]
    fn rejects_a_malformed_tray_server_identity() {
        assert_eq!(
            CommandLine::new(["sls", "server", "tray", "not-a-boot-uuid"])
                .action()
                .expect_err("reject a malformed boot identity")
                .kind(),
            ErrorKind::ValueValidation,
            "the expected boot identity must be a typed UUID"
        );
    }

    #[test]
    fn keeps_the_tray_companion_out_of_the_public_server_help() {
        assert!(
            !CommandLine::new(["sls", "server", "--help"])
                .action()
                .expect_err("help stops parsing")
                .to_string()
                .contains("tray"),
            "the internal companion protocol must stay out of the public help"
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
    #[test]
    fn selects_the_offline_project_initialization() {
        assert_eq!(
            CommandLine::new(["sls", "project", "init"])
                .action()
                .expect("parse project init"),
            Action::Init { project: None },
            "project init must select offline initialization of the current directory",
        );
    }

    #[test]
    fn binds_the_project_override_to_initialization() {
        assert_eq!(
            CommandLine::new(["sls", "project", "init", "--project", "/srv/project"])
                .action()
                .expect("parse project init with an override"),
            Action::Init {
                project: Some(std::path::PathBuf::from("/srv/project")),
            },
            "the global project flag must reach the initialization action",
        );
    }

    #[test]
    fn accepts_the_global_project_flag_before_the_subcommand() {
        assert_eq!(
            CommandLine::new([
                "sls",
                "--project",
                "runs",
                "plot",
                "1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e",
                "plot.vl.json",
                "--format",
                "png",
                "--output",
                "snr.png",
            ])
            .action()
            .expect("parse a plot with a leading project flag"),
            Action::Plot {
                job: "1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e".to_owned(),
                spec: std::path::PathBuf::from("plot.vl.json"),
                project: Some(std::path::PathBuf::from("runs")),
                format: sls_server::PlotFormat::Png,
                output: std::path::PathBuf::from("snr.png"),
            },
            "the global project flag must remain accepted ahead of the plot subcommand",
        );
    }

    #[test]
    fn selects_the_offline_plot_operation() {
        assert_eq!(
            CommandLine::new([
                "sls",
                "plot",
                "1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e",
                "plot.vl.json",
                "--project",
                "runs",
                "--format",
                "svg",
                "--output",
                "snr.svg",
            ])
            .action()
            .expect("parse the plot command"),
            Action::Plot {
                job: "1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e".to_owned(),
                spec: std::path::PathBuf::from("plot.vl.json"),
                project: Some(std::path::PathBuf::from("runs")),
                format: sls_server::PlotFormat::Svg,
                output: std::path::PathBuf::from("snr.svg"),
            },
            "the global project flag must stay accepted after the plot arguments",
        );
    }

    #[test]
    fn leaves_the_plot_project_unresolved_without_a_flag() {
        assert_eq!(
            CommandLine::new([
                "sls",
                "plot",
                "1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e",
                "plot.vl.json",
                "--format",
                "png",
                "--output",
                "snr.png",
            ])
            .action()
            .expect("parse the plot command"),
            Action::Plot {
                job: "1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e".to_owned(),
                spec: std::path::PathBuf::from("plot.vl.json"),
                project: None,
                format: sls_server::PlotFormat::Png,
                output: std::path::PathBuf::from("snr.png"),
            },
            "a flag-less plot must defer the project to execution-time discovery",
        );
    }

    #[test]
    fn rejects_an_unknown_plot_format() {
        assert_eq!(
            CommandLine::new([
                "sls",
                "plot",
                "1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e",
                "plot.vl.json",
                "--format",
                "gif",
                "--output",
                "snr.gif",
            ])
            .action()
            .expect_err("reject an unsupported image format")
            .kind(),
            ErrorKind::InvalidValue,
            "only the static PNG and SVG formats must be accepted",
        );
    }

    #[test]
    fn selects_the_scenario_catalog_listing() {
        assert_eq!(
            CommandLine::new(["sls", "scenario", "ls"])
                .action()
                .expect("parse scenario ls"),
            Action::ScenarioList { json: false },
            "scenario ls must select the catalog listing as a table",
        );
    }

    #[test]
    fn captures_the_catalog_json_flag() {
        assert_eq!(
            CommandLine::new(["sls", "scenario", "ls", "--json"])
                .action()
                .expect("parse scenario ls with JSON output"),
            Action::ScenarioList { json: true },
            "the json flag must switch the catalog listing to raw JSON",
        );
    }

    #[test]
    fn accepts_the_global_project_flag_ahead_of_scenario_ls() {
        assert_eq!(
            CommandLine::new(["sls", "--project", "runs", "scenario", "ls"])
                .action()
                .expect("parse scenario ls with a project override"),
            Action::ScenarioList { json: false },
            "the global project flag must stay accepted on a project-free command",
        );
    }

    #[test]
    fn rejects_a_quiet_flag_on_scenario_ls() {
        assert_eq!(
            CommandLine::new(["sls", "scenario", "ls", "-q"])
                .action()
                .expect_err("reject the quiet flag")
                .kind(),
            ErrorKind::UnknownArgument,
            "scenario ls must not offer the bare-identifier flag",
        );
    }

    #[test]
    fn selects_an_attached_run_by_default() {
        assert_eq!(
            CommandLine::new(["sls", "run", "two-ue"])
                .action()
                .expect("parse run"),
            Action::Run {
                scenario: "two-ue".to_owned(),
                project: None,
                detach: false,
                quiet: false,
                json: false,
            },
            "run must attach by default and resolve the project by discovery",
        );
    }

    #[test]
    fn selects_a_detached_run() {
        assert_eq!(
            CommandLine::new(["sls", "run", "two-ue", "--detach"])
                .action()
                .expect("parse a detached run"),
            Action::Run {
                scenario: "two-ue".to_owned(),
                project: None,
                detach: true,
                quiet: false,
                json: false,
            },
            "the detach flag must select the return-immediately behavior",
        );
    }

    #[test]
    fn selects_a_quiet_run() {
        assert_eq!(
            CommandLine::new(["sls", "run", "two-ue", "-q"])
                .action()
                .expect("parse a quiet run"),
            Action::Run {
                scenario: "two-ue".to_owned(),
                project: None,
                detach: false,
                quiet: true,
                json: false,
            },
            "the quiet flag must select bare-identifier output",
        );
    }

    #[test]
    fn selects_a_json_run() {
        assert_eq!(
            CommandLine::new(["sls", "run", "two-ue", "--json"])
                .action()
                .expect("parse a JSON run"),
            Action::Run {
                scenario: "two-ue".to_owned(),
                project: None,
                detach: false,
                quiet: false,
                json: true,
            },
            "the json flag must select the raw structured output",
        );
    }

    #[test]
    fn rejects_combined_quiet_and_json_run_flags() {
        assert_eq!(
            CommandLine::new(["sls", "run", "two-ue", "-q", "--json"])
                .action()
                .expect_err("reject conflicting output flags")
                .kind(),
            ErrorKind::ArgumentConflict,
            "quiet and json output must stay mutually exclusive",
        );
    }

    #[test]
    fn binds_the_project_override_to_the_run() {
        assert_eq!(
            CommandLine::new(["sls", "--project", "runs", "run", "two-ue"])
                .action()
                .expect("parse a run with a project override"),
            Action::Run {
                scenario: "two-ue".to_owned(),
                project: Some(std::path::PathBuf::from("runs")),
                detach: false,
                quiet: false,
                json: false,
            },
            "the global project flag must reach the run action",
        );
    }

    #[test]
    fn selects_the_job_listing_with_defaults() {
        assert_eq!(
            CommandLine::new(["sls", "ps"]).action().expect("parse ps"),
            Action::Ps {
                project: None,
                state: None,
                quiet: false,
                json: false,
            },
            "ps must list every state as a table and resolve the project by discovery",
        );
    }

    #[test]
    fn binds_the_state_filter_to_the_job_listing() {
        assert_eq!(
            CommandLine::new(["sls", "ps", "--state", "running"])
                .action()
                .expect("parse ps with a state filter"),
            Action::Ps {
                project: None,
                state: Some("running".to_owned()),
                quiet: false,
                json: false,
            },
            "the state flag must narrow the job listing",
        );
    }

    #[test]
    fn selects_a_quiet_job_listing() {
        assert_eq!(
            CommandLine::new(["sls", "ps", "-q"])
                .action()
                .expect("parse a quiet ps"),
            Action::Ps {
                project: None,
                state: None,
                quiet: true,
                json: false,
            },
            "the quiet flag must select bare-identifier output",
        );
    }

    #[test]
    fn selects_a_json_job_listing() {
        assert_eq!(
            CommandLine::new(["sls", "ps", "--json"])
                .action()
                .expect("parse a JSON ps"),
            Action::Ps {
                project: None,
                state: None,
                quiet: false,
                json: true,
            },
            "the json flag must select the raw structured output",
        );
    }

    #[test]
    fn rejects_combined_quiet_and_json_listing_flags() {
        assert_eq!(
            CommandLine::new(["sls", "ps", "-q", "--json"])
                .action()
                .expect_err("reject conflicting output flags")
                .kind(),
            ErrorKind::ArgumentConflict,
            "quiet and json output must stay mutually exclusive",
        );
    }

    #[test]
    fn binds_the_project_override_to_the_job_listing() {
        assert_eq!(
            CommandLine::new(["sls", "--project", "runs", "ps"])
                .action()
                .expect("parse ps with a project override"),
            Action::Ps {
                project: Some(std::path::PathBuf::from("runs")),
                state: None,
                quiet: false,
                json: false,
            },
            "the global project flag must reach the job listing action",
        );
    }

    #[test]
    fn selects_a_job_inspection() {
        assert_eq!(
            CommandLine::new(["sls", "inspect", "1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e"])
                .action()
                .expect("parse inspect"),
            Action::Inspect {
                job: "1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e".to_owned(),
                project: None,
                json: false,
            },
            "inspect must show the human detail and resolve the project by discovery",
        );
    }

    #[test]
    fn captures_the_inspection_json_flag() {
        assert_eq!(
            CommandLine::new([
                "sls",
                "inspect",
                "1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e",
                "--json",
            ])
            .action()
            .expect("parse inspect with JSON output"),
            Action::Inspect {
                job: "1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e".to_owned(),
                project: None,
                json: true,
            },
            "the json flag must switch the inspection to the raw record",
        );
    }

    #[test]
    fn selects_a_job_stop() {
        assert_eq!(
            CommandLine::new(["sls", "stop", "1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e"])
                .action()
                .expect("parse stop"),
            Action::Stop {
                job: "1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e".to_owned(),
                project: None,
            },
            "stop must select the cancellation and resolve the project by discovery",
        );
    }

    #[test]
    fn binds_the_project_override_to_the_stop() {
        assert_eq!(
            CommandLine::new([
                "sls",
                "--project",
                "runs",
                "stop",
                "1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e",
            ])
            .action()
            .expect("parse stop with a project override"),
            Action::Stop {
                job: "1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e".to_owned(),
                project: Some(std::path::PathBuf::from("runs")),
            },
            "the global project flag must reach the stop action",
        );
    }

    #[test]
    fn selects_a_wait_without_progress_by_default() {
        assert_eq!(
            CommandLine::new(["sls", "wait", "1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e"])
                .action()
                .expect("parse wait"),
            Action::Wait {
                job: "1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e".to_owned(),
                project: None,
                progress: false,
                json: false,
            },
            "wait must stay silent by default and resolve the project by discovery",
        );
    }

    #[test]
    fn binds_the_progress_and_json_flags_to_the_wait() {
        assert_eq!(
            CommandLine::new([
                "sls",
                "wait",
                "1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e",
                "--progress",
                "--json",
            ])
            .action()
            .expect("parse wait with progress and JSON output"),
            Action::Wait {
                job: "1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e".to_owned(),
                project: None,
                progress: true,
                json: true,
            },
            "the progress and json flags must reach the wait action together",
        );
    }

    #[test]
    fn binds_the_project_override_to_the_wait() {
        assert_eq!(
            CommandLine::new([
                "sls",
                "--project",
                "runs",
                "wait",
                "1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e",
            ])
            .action()
            .expect("parse wait with a project override"),
            Action::Wait {
                job: "1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e".to_owned(),
                project: Some(std::path::PathBuf::from("runs")),
                progress: false,
                json: false,
            },
            "the global project flag must reach the wait action",
        );
    }

    #[test]
    fn rejects_a_quiet_flag_on_wait() {
        assert_eq!(
            CommandLine::new(["sls", "wait", "1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e", "-q"])
                .action()
                .expect_err("reject the quiet flag")
                .kind(),
            ErrorKind::UnknownArgument,
            "wait must not offer the bare-identifier flag",
        );
    }

    #[test]
    fn rejects_a_wait_without_a_job() {
        assert_eq!(
            CommandLine::new(["sls", "wait"])
                .action()
                .expect_err("reject a job-less wait")
                .kind(),
            ErrorKind::MissingRequiredArgument,
            "wait must require the job id",
        );
    }

    #[test]
    fn rejects_an_inspection_without_a_job() {
        assert_eq!(
            CommandLine::new(["sls", "inspect"])
                .action()
                .expect_err("reject a job-less inspection")
                .kind(),
            ErrorKind::MissingRequiredArgument,
            "inspect must require the job id",
        );
    }

    #[test]
    fn rejects_a_run_without_a_scenario() {
        assert_eq!(
            CommandLine::new(["sls", "run"])
                .action()
                .expect_err("reject a scenario-less run")
                .kind(),
            ErrorKind::MissingRequiredArgument,
            "run must require the scenario slug id",
        );
    }
}
