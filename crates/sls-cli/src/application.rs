use crate::Action;
use crate::attach::{Attachment, Polling};
use crate::browser::{BrowserOpening, SystemBrowser};
use crate::client::{
    Catalog, Connect, Job, JobState, Jobs, OnlineService, Projects, RemoteCatalog, RemoteJobs,
    RemoteProjects, RemoteServer, ServerInfo,
};
use crate::desktop::Desktop;
use crate::output::{Render, Report, Silent, Table};
use crate::project::{ProjectSelection, Resolution};
use serde_json::Value;
use sls_server::{
    Directory, Discovery, Exchange, Failure, HttpClient, HttpService, Initialization, Initialize,
    LocalService, OfflinePlot, Plot, ProjectDirectory, ProjectInitialization, Registration,
    ServiceLocation,
};
use std::path::PathBuf;
use std::time::Duration;

#[cfg(target_os = "macos")]
use sls_tray::Run;

/// The pause between job status polls while a command is attached.
const POLL_INTERVAL: Duration = Duration::from_secs(1);

/// Process outcome of a successfully executed command.
///
/// Operational errors stay on the [`Failure`] path and exit 1; this outcome
/// distinguishes a successful command (0) from a job that ran to a failed (2)
/// or cancelled (3) terminal state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExitCode {
    /// The command completed successfully.
    Success,
    /// The observed job reached a failed terminal state.
    Failed,
    /// The observed job reached a cancelled terminal state.
    Cancelled,
}

impl From<ExitCode> for i32 {
    fn from(code: ExitCode) -> Self {
        match code {
            ExitCode::Success => 0,
            ExitCode::Failed => 2,
            ExitCode::Cancelled => 3,
        }
    }
}

/// Executable behavior after argument parsing.
pub trait Execution {
    /// Run the browser surface, an explicit server lifecycle operation, a
    /// discover-only server status report, the internal menu bar companion,
    /// an offline project
    /// initialization, a scenario catalog listing, a scenario job launch, a
    /// project job listing, a single-job inspection, a job cancellation, a
    /// wait on an existing job, or an offline plot, reporting the process
    /// outcome on success.
    fn execute(&self) -> Result<ExitCode, Failure>;
}

/// A command bound to the user's selected project and service location.
pub struct Application {
    action: Action,
    runtime: PathBuf,
    home: Option<PathBuf>,
    executable: PathBuf,
    output: Box<dyn Report>,
    diagnostics: Box<dyn Report>,
    desktop: Box<dyn Desktop>,
}

impl Application {
    /// Bind parsed arguments, selected paths, the output boundaries, and the
    /// desktop attachment without starting resources.
    pub fn new(
        action: Action,
        runtime: PathBuf,
        home: Option<PathBuf>,
        executable: PathBuf,
        output: Box<dyn Report>,
        diagnostics: Box<dyn Report>,
        desktop: Box<dyn Desktop>,
    ) -> Self {
        Self {
            action,
            runtime,
            home,
            executable,
            output,
            diagnostics,
            desktop,
        }
    }
}

impl Execution for Application {
    fn execute(&self) -> Result<ExitCode, Failure> {
        let location = LocalService::new(&self.runtime, &self.executable);
        match &self.action {
            Action::Serve => {
                let service = HttpService::with_port(
                    &self.runtime,
                    std::env::var_os("SLS_PORT"),
                    &sls_ui::StaticAssets,
                    self.home
                        .as_deref()
                        .ok_or("HOME must be set to serve the file listing")?,
                );
                self.desktop
                    .serve(&service, &mut std::io::stdout())
                    .map(|()| ExitCode::Success)
            }
            Action::Tray { server } => {
                #[cfg(target_os = "macos")]
                {
                    sls_tray::Companion::new(self.runtime.clone(), *server)
                        .run()
                        .map(|()| ExitCode::Success)
                }
                #[cfg(not(target_os = "macos"))]
                {
                    let _ = server;
                    Err("the tray companion runs only on macOS".into())
                }
            }
            Action::Shutdown => {
                let record = location.current()?;
                let (status, body) = HttpClient::new(record.port).exchange(
                    "POST",
                    "/v1/server/shutdown",
                    Some(&serde_json::json!({})),
                )?;
                if status != 202 {
                    return Err(format!("shutdown failed ({status}): {body}").into());
                }
                self.output
                    .report(&format!("Server {} shutting down", record.server_id))?;
                Ok(ExitCode::Success)
            }
            Action::ServerStatus { json } => {
                let discovered = Discovery::new(&self.runtime.join("server.json")).live_record()?;
                let text = match discovered {
                    None if *json => serde_json::to_string_pretty(&serde_json::json!({
                        "state": "stopped"
                    }))?,
                    None => "stopped".to_owned(),
                    Some(record) => {
                        let info = RemoteServer::new(record.port).info()?;
                        if *json {
                            serde_json::to_string_pretty(&info)?
                        } else {
                            let version = info["server_version"]
                                .as_str()
                                .ok_or("server info carries no version")?;
                            format!(
                                "running   server_id: {}   port: {}   version: {version}",
                                record.server_id, record.port,
                            )
                        }
                    }
                };
                self.output.report(&text)?;
                Ok(ExitCode::Success)
            }
            Action::Ui => {
                let record = location.connect()?;
                let url = format!("http://localhost:{}", record.port);
                self.output.report(&format!("Aestra UI: {url}"))?;
                SystemBrowser::new().open(&url).map(|()| ExitCode::Success)
            }
            Action::Init { project } => {
                let selected = match project {
                    Some(root) => root.clone(),
                    None => std::env::current_dir()?,
                };
                let root = ProjectDirectory::new(&selected).canonical()?;
                let announcement = match ProjectInitialization::new(&root).initialize()? {
                    Initialization::Created => "Initialized empty project in",
                    Initialization::Existing => "Reinitialized existing project in",
                };
                self.output
                    .report(&format!("{announcement} {}", root.display()))?;
                Ok(ExitCode::Success)
            }
            Action::ScenarioList { json } => {
                let record = OnlineService::new(&self.runtime, &self.executable).record()?;
                let scenarios = RemoteCatalog::new(record.port).scenarios()?;
                let text = if *json {
                    serde_json::to_string_pretty(&Value::Array(
                        scenarios
                            .iter()
                            .map(|scenario| scenario.record.clone())
                            .collect(),
                    ))?
                } else {
                    Table::new(
                        vec!["ID", "LABEL", "TICKS", "UES", "DESCRIPTION", "TAGS"],
                        scenarios
                            .iter()
                            .map(|scenario| {
                                vec![
                                    scenario.id.clone(),
                                    scenario.label.clone(),
                                    scenario.tick_count.to_string(),
                                    scenario.ue_count.to_string(),
                                    scenario.description.clone(),
                                    scenario.tags.join(", "),
                                ]
                            })
                            .collect(),
                    )
                    .text()?
                };
                self.output.report(&text)?;
                Ok(ExitCode::Success)
            }
            Action::Run {
                scenario,
                project,
                detach,
                quiet,
                json,
            } => {
                let start = std::env::current_dir()?;
                let root = ProjectSelection::new(project.as_deref(), &start).root()?;
                let record = OnlineService::new(&self.runtime, &self.executable).record()?;
                let project_id = RemoteProjects::new(record.port).open(&root)?;
                let jobs = RemoteJobs::new(record.port);
                let admitted = jobs.launch(&project_id, scenario)?;
                if *detach {
                    if *json {
                        self.output
                            .report(&serde_json::to_string_pretty(&admitted.record)?)?;
                    } else {
                        self.output.report(&admitted.id)?;
                    }
                    return Ok(ExitCode::Success);
                }
                if !*json {
                    self.output.report(&admitted.id)?;
                }
                let terminal = Polling::new(
                    &jobs,
                    &project_id,
                    &admitted.id,
                    self.diagnostics.as_ref(),
                    POLL_INTERVAL,
                )
                .terminal()?;
                let (code, summary) = Terminal::new(&terminal).settled()?;
                if *json {
                    self.output
                        .report(&serde_json::to_string_pretty(&terminal.record)?)?;
                } else if !*quiet {
                    self.output.report(&summary)?;
                }
                Ok(code)
            }
            Action::Wait {
                job,
                project,
                progress,
                json,
            } => {
                let start = std::env::current_dir()?;
                let root = ProjectSelection::new(project.as_deref(), &start).root()?;
                let record = OnlineService::new(&self.runtime, &self.executable).record()?;
                let project_id = RemoteProjects::new(record.port).open(&root)?;
                let jobs = RemoteJobs::new(record.port);
                let reports: &dyn Report = if *progress {
                    self.diagnostics.as_ref()
                } else {
                    &Silent
                };
                let terminal =
                    Polling::new(&jobs, &project_id, job, reports, POLL_INTERVAL).terminal()?;
                let (code, summary) = Terminal::new(&terminal).settled()?;
                if *json {
                    self.output
                        .report(&serde_json::to_string_pretty(&terminal.record)?)?;
                } else {
                    self.output.report(&summary)?;
                }
                Ok(code)
            }
            Action::Ps {
                project,
                state,
                quiet,
                json,
            } => {
                let start = std::env::current_dir()?;
                let root = ProjectSelection::new(project.as_deref(), &start).root()?;
                let record = OnlineService::new(&self.runtime, &self.executable).record()?;
                let project_id = RemoteProjects::new(record.port).open(&root)?;
                let jobs = RemoteJobs::new(record.port).list(&project_id, state.as_deref())?;
                if *json {
                    self.output
                        .report(&serde_json::to_string_pretty(&Value::Array(
                            jobs.iter().map(|job| job.record.clone()).collect(),
                        ))?)?;
                } else if *quiet {
                    if !jobs.is_empty() {
                        self.output.report(
                            &jobs
                                .iter()
                                .map(|job| job.id.as_str())
                                .collect::<Vec<_>>()
                                .join("\n"),
                        )?;
                    }
                } else {
                    self.output.report(
                        &Table::new(
                            vec!["ID", "STATE", "PROGRESS", "SCENARIO", "CREATED"],
                            jobs.iter()
                                .map(|job| {
                                    vec![
                                        job.id.clone(),
                                        job.state.to_string(),
                                        format!("{}/{}", job.completed, job.total),
                                        job.label.clone().unwrap_or_else(|| "-".to_owned()),
                                        job.created_at.clone(),
                                    ]
                                })
                                .collect(),
                        )
                        .text()?,
                    )?;
                }
                Ok(ExitCode::Success)
            }
            Action::Inspect { job, project, json } => {
                let start = std::env::current_dir()?;
                let root = ProjectSelection::new(project.as_deref(), &start).root()?;
                let record = OnlineService::new(&self.runtime, &self.executable).record()?;
                let project_id = RemoteProjects::new(record.port).open(&root)?;
                let observed = RemoteJobs::new(record.port).job(&project_id, job)?;
                if *json {
                    self.output
                        .report(&serde_json::to_string_pretty(&observed.record)?)?;
                } else {
                    self.output.report(&Inspection::new(&observed).text()?)?;
                }
                Ok(ExitCode::Success)
            }
            Action::Stop { job, project } => {
                let start = std::env::current_dir()?;
                let root = ProjectSelection::new(project.as_deref(), &start).root()?;
                let record = OnlineService::new(&self.runtime, &self.executable).record()?;
                let project_id = RemoteProjects::new(record.port).open(&root)?;
                let stopped = RemoteJobs::new(record.port).cancel(&project_id, job)?;
                self.output
                    .report(&format!("job {} {}", stopped.id, stopped.state))?;
                Ok(ExitCode::Success)
            }
            Action::Plot {
                job,
                spec,
                project,
                format,
                output,
            } => {
                let start = std::env::current_dir()?;
                let root = ProjectSelection::new(project.as_deref(), &start).root()?;
                OfflinePlot::new(&root, job, spec, *format, output)
                    .render()
                    .map(|()| ExitCode::Success)
            }
        }
    }
}

/// One terminal job observation bound for its process outcome and human
/// summary, shared by an attached `run` and a `wait`.
struct Terminal<'a> {
    job: &'a Job,
}

impl<'a> Terminal<'a> {
    /// Bind the observed terminal job without interpreting it.
    fn new(job: &'a Job) -> Self {
        Self { job }
    }

    fn settled(&self) -> Result<(ExitCode, String), Failure> {
        match self.job.state {
            JobState::Succeeded => {
                Ok((ExitCode::Success, format!("job {} succeeded", self.job.id)))
            }
            JobState::Failed => Ok((
                ExitCode::Failed,
                match &self.job.error {
                    Some(error) => format!("job {} failed: {error}", self.job.id),
                    None => format!("job {} failed", self.job.id),
                },
            )),
            JobState::Cancelled => Ok((
                ExitCode::Cancelled,
                format!("job {} cancelled", self.job.id),
            )),
            JobState::Queued | JobState::Running => {
                Err("attached job ended without a terminal state".into())
            }
        }
    }
}

/// One served job's full detail bound for human-readable rendering: the
/// lifecycle fields, the verbatim resolved configuration and provenance, and
/// the served failure message when the job carries one.
struct Inspection<'a> {
    job: &'a Job,
}

impl<'a> Inspection<'a> {
    /// Bind the observed job without rendering it.
    fn new(job: &'a Job) -> Self {
        Self { job }
    }

    fn text(&self) -> Result<String, Failure> {
        let mut lines = vec![
            format!("State: {}", self.job.state),
            format!(
                "Scenario: {}",
                self.job.label.clone().unwrap_or_else(|| "-".to_owned()),
            ),
            format!("Progress: {}/{}", self.job.completed, self.job.total),
            format!("Created: {}", self.job.created_at),
        ];
        if let Some(started) = &self.job.started_at {
            lines.push(format!("Started: {started}"));
        }
        if let Some(finished) = &self.job.finished_at {
            lines.push(format!("Finished: {finished}"));
        }
        lines.push(format!(
            "Configuration:\n{}",
            serde_json::to_string_pretty(&self.job.record["configuration"])?,
        ));
        lines.push(format!(
            "Provenance:\n{}",
            serde_json::to_string_pretty(&self.job.record["provenance"])?,
        ));
        if let Some(error) = &self.job.error {
            lines.push(format!("Error: {error}"));
        }
        Ok(lines.join("\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::ExitCode;

    #[test]
    fn maps_success_to_exit_zero() {
        assert_eq!(
            i32::from(ExitCode::Success),
            0,
            "a successful command must exit zero",
        );
    }

    #[test]
    fn maps_a_failed_job_to_exit_two() {
        assert_eq!(
            i32::from(ExitCode::Failed),
            2,
            "a failed job must exit with the contracted job-failure code",
        );
    }

    #[test]
    fn maps_a_cancelled_job_to_exit_three() {
        assert_eq!(
            i32::from(ExitCode::Cancelled),
            3,
            "a cancelled job must exit with the contracted cancellation code",
        );
    }
}
