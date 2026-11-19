use crate::browser::{BrowserOpening, SystemBrowser};
use crate::export::{Export, ExportFiles, Selection};
use crate::{Action, ExportFormat};
use serde::Deserialize;
use sls_server::{
    Exchange, Failure, HttpClient, HttpService, LocalService, Service, ServiceLocation,
};
use std::io::{BufRead, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc;
use std::time::Duration;

/// Executable behavior after argument parsing.
pub trait Execution {
    /// Run a monitor or an explicit server lifecycle operation.
    fn execute(&self) -> Result<(), Failure>;
}

/// A command bound to the user's selected project and service location.
pub struct Application {
    action: Action,
    runtime: PathBuf,
    home: Option<PathBuf>,
    executable: PathBuf,
    project: PathBuf,
}

impl Application {
    /// Bind parsed arguments and selected paths without starting resources.
    pub fn new(
        action: Action,
        runtime: PathBuf,
        home: Option<PathBuf>,
        executable: PathBuf,
        project: PathBuf,
    ) -> Self {
        Self {
            action,
            runtime,
            home,
            executable,
            project,
        }
    }
}

impl Execution for Application {
    fn execute(&self) -> Result<(), Failure> {
        let location = LocalService::new(&self.runtime, &self.executable);
        match &self.action {
            Action::Run { config, detach } => {
                let record = location.connect()?;
                crate::submission::Submission::new(
                    HttpClient::new(record.port),
                    &self.project,
                    config,
                    *detach,
                )
                .execute()
            }
            Action::Export {
                job_id,
                format,
                output,
            } => {
                let record = location.connect()?;
                let client = HttpClient::new(record.port);
                let selection = match format {
                    ExportFormat::Json => Selection::Json,
                    ExportFormat::Csv => Selection::Csv,
                };
                Export::new(
                    &client,
                    &client,
                    &self.project,
                    job_id,
                    selection,
                    output.as_deref().unwrap_or(self.project.as_path()),
                )
                .execute()
            }
            Action::Serve => HttpService::with_port(
                &self.runtime,
                std::env::var_os("SLS_PORT"),
                &sls_ui::StaticAssets,
                self.home
                    .as_deref()
                    .ok_or("HOME must be set to serve the file listing")?,
            )
            .serve(&mut std::io::stdout()),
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
                println!("Server {} shutting down", record.server_id);
                Ok(())
            }
            Action::Monitor => {
                let record = location.connect()?;
                Monitor::new(HttpClient::new(record.port), &self.project).execute()
            }
            Action::Ui => {
                let record = location.connect()?;
                let url = format!("http://localhost:{}", record.port);
                println!("SLS UI: {url}");
                SystemBrowser::new().open(&url)
            }
        }
    }
}

struct Monitor<'a> {
    client: HttpClient,
    project: &'a Path,
}

impl<'a> Monitor<'a> {
    fn new(client: HttpClient, project: &'a Path) -> Self {
        Self { client, project }
    }
}

impl Execution for Monitor<'_> {
    fn execute(&self) -> Result<(), Failure> {
        let (status, project) = self.client.exchange(
            "POST",
            "/v1/projects",
            Some(&serde_json::json!({"root":self.project})),
        )?;
        if status != 200 && status != 201 {
            return Err(format!("open project failed ({status}): {project}").into());
        }
        let id = project["id"].as_str().ok_or("project ID missing")?;
        let root = project["root"].as_str().ok_or("project root missing")?;
        let (sender, receiver) = mpsc::sync_channel(8);
        std::thread::spawn(move || {
            for line in std::io::stdin().lock().lines() {
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        let mut result_page = 0_usize;
        let mut notice: Option<String> = None;
        loop {
            let (status, mut jobs) =
                self.client
                    .exchange("GET", &format!("/v1/projects/{id}/jobs"), None)?;
            if status != 200 {
                return Err(format!("job refresh failed ({status}): {jobs}").into());
            }
            let mut cursors = std::collections::HashSet::new();
            while let Some(cursor) = jobs["next_cursor"].as_str().map(str::to_owned) {
                if !cursors.insert(cursor.clone()) {
                    return Err("repeated job cursor".into());
                }
                let (status, page) = self.client.exchange(
                    "GET",
                    &format!("/v1/projects/{id}/jobs?cursor={cursor}"),
                    None,
                )?;
                if status != 200 {
                    return Err(format!("job page failed ({status}): {page}").into());
                }
                JobTable::new(&page).text()?;
                jobs["items"]
                    .as_array_mut()
                    .ok_or("job items missing")?
                    .extend(
                        page["items"]
                            .as_array()
                            .ok_or("job page items missing")?
                            .iter()
                            .cloned(),
                    );
                jobs["next_cursor"] = page["next_cursor"].clone();
            }
            let mut table = JobTable::new(&jobs).text()?;
            let mut maximum_page = 0;
            for job in jobs["items"].as_array().ok_or("job items missing")? {
                if job["state"] == "succeeded" {
                    let job_id = job["id"].as_str().ok_or("job ID missing")?;
                    let (status, result) = self.client.exchange(
                        "GET",
                        &format!("/v1/projects/{id}/jobs/{job_id}/result"),
                        None,
                    )?;
                    if status != 200 {
                        return Err(format!("result inspection failed ({status}): {result}").into());
                    }
                    let rendered = if result["configuration"]["kind"] == "antenna.array.sweep"
                        || result["configuration"]["kind"] == "link.uma-los.sweep"
                        || result["configuration"]["kind"] == "link.uma-los.timeline"
                    {
                        let count = result["observation"]["rows"]
                            .as_array()
                            .ok_or("result rows missing")?
                            .len();
                        maximum_page = maximum_page.max(count.saturating_sub(1) / 8);
                        if result["configuration"]["kind"] == "link.uma-los.sweep" {
                            crate::distance::DistanceTable::new(&result, result_page).text()?
                        } else if result["configuration"]["kind"] == "link.uma-los.timeline" {
                            crate::timeline::TimelineTable::new(&result, result_page).text()?
                        } else {
                            crate::sweep::SweepTable::new(&result, result_page).text()?
                        }
                    } else {
                        ResultTable::new(&result).text()?
                    };
                    table.push_str(&format!("{job_id}: {rendered}"));
                }
                if job["state"] == "failed" {
                    let code = job["error"]["code"]
                        .as_str()
                        .ok_or("failed job error code missing")?;
                    let message = job["error"]["message"]
                        .as_str()
                        .ok_or("failed job error message missing")?;
                    table.push_str(&format!("{}: {code}: {message}\n", job["id"]));
                }
            }
            let mut output = std::io::stdout().lock();
            if output.is_terminal() {
                write!(output, "\x1b[2J\x1b[H")?;
            }
            writeln!(
                output,
                "SLS project monitor\nProject: {root}\nProject ID: {id}\n\n{table}\n{}\nq + Enter: close monitor | r + Enter: refresh | n/p + Enter: next/previous result page | c <job UUID> + Enter: cancel | e <job UUID> + Enter: export\nServer remains running; sls server shutdown stops it.",
                notice.as_deref().unwrap_or("")
            )?;
            output.flush()?;
            match receiver.recv_timeout(Duration::from_secs(1)) {
                Ok(Ok(line)) if line.trim() == "q" => return Ok(()),
                Ok(Ok(line)) if line.trim() == "n" => {
                    result_page = result_page.saturating_add(1).min(maximum_page)
                }
                Ok(Ok(line)) if line.trim() == "p" => result_page = result_page.saturating_sub(1),
                Ok(Ok(line)) if line.trim().starts_with("c ") => {
                    let job = line.trim()[2..].trim();
                    let job = uuid::Uuid::parse_str(job)?;
                    let (status, response) = self.client.exchange(
                        "POST",
                        &format!("/v1/projects/{id}/jobs/{job}/cancel"),
                        Some(&serde_json::json!({})),
                    )?;
                    if status != 200 && status != 202 {
                        return Err(format!("cancellation failed ({status}): {response}").into());
                    }
                }
                Ok(Ok(line)) if line.trim().starts_with("e ") => {
                    let requested = line.trim()[2..].trim();
                    notice = match uuid::Uuid::parse_str(requested) {
                        Ok(job) => {
                            let job = job.to_string();
                            match Export::new(
                                &self.client,
                                &self.client,
                                Path::new(&root),
                                &job,
                                Selection::All,
                                Path::new(&root),
                            )
                            .files()
                            {
                                Ok(paths) => Some(format!(
                                    "Exported: {}",
                                    paths
                                        .iter()
                                        .map(|path| path.display().to_string())
                                        .collect::<Vec<_>>()
                                        .join(", ")
                                )),
                                Err(error) => Some(format!("Export failed: {error}")),
                            }
                        }
                        Err(error) => Some(format!("Export failed: {error}")),
                    };
                }
                Ok(Err(error)) => return Err(error.into()),
                Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
                _ => {}
            }
        }
    }
}

/// A validated rendering of the public job-page payload.
pub trait Table {
    /// Render ID/state/progress rows, rejecting malformed pages instead of fabricating an empty table.
    fn text(&self) -> Result<String, Failure>;
}

/// A monitor table bound to a received JSON page.
pub struct JobTable<'a> {
    page: &'a serde_json::Value,
}
impl<'a> JobTable<'a> {
    /// Bind the received payload without parsing or rendering it.
    pub fn new(page: &'a serde_json::Value) -> Self {
        Self { page }
    }
}

#[derive(Deserialize)]
struct JobPage {
    items: Vec<JobRow>,
    next_cursor: Option<String>,
}
#[derive(Deserialize)]
struct JobRow {
    id: uuid::Uuid,
    state: JobState,
    progress: Progress,
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum JobState {
    Queued,
    Running,
    Succeeded,
    Failed,
    Cancelled,
}
#[derive(Deserialize)]
struct Progress {
    completed_points: u64,
    total_points: u64,
}

impl Table for JobTable<'_> {
    fn text(&self) -> Result<String, Failure> {
        use std::fmt::Write;
        if self.page.get("next_cursor").is_none() {
            return Err("job page is missing next_cursor".into());
        }
        let page: JobPage = serde_json::from_value(self.page.clone())?;
        let mut table = String::from("ID  STATE  PROGRESS\n");
        if page.items.is_empty() {
            table.push_str("No jobs\n");
        }
        for row in page.items {
            if row.progress.total_points == 0
                || row.progress.completed_points > row.progress.total_points
            {
                return Err(format!("invalid progress for job {}", row.id).into());
            }
            let state = match row.state {
                JobState::Queued => "queued",
                JobState::Running => "running",
                JobState::Succeeded => "succeeded",
                JobState::Failed => "failed",
                JobState::Cancelled => "cancelled",
            };
            writeln!(
                table,
                "{}  {state}  {}/{}",
                row.id, row.progress.completed_points, row.progress.total_points
            )?;
        }
        if page.next_cursor.is_some() {
            table.push_str("More jobs are available; showing the first page.\n");
        }
        Ok(table)
    }
}

/// A completed public result rendered with endpoint geometry and units.
pub struct ResultTable<'a> {
    result: &'a serde_json::Value,
}
impl<'a> ResultTable<'a> {
    /// Bind a received result envelope without rendering it.
    pub fn new(result: &'a serde_json::Value) -> Self {
        Self { result }
    }
    fn local(&self, observation: &serde_json::Value) -> Result<String, Failure> {
        let gain = observation["gain_dbi"]
            .as_f64()
            .ok_or("result gain_dbi missing")?;
        let zenith = observation["zenith_deg"]
            .as_f64()
            .ok_or("result zenith_deg missing")?;
        let azimuth = observation["azimuth_deg"]
            .as_f64()
            .ok_or("result azimuth_deg missing")?;
        Ok(format!(
            "gain {gain} dBi at local zenith {zenith} deg, azimuth {azimuth} deg\n"
        ))
    }
}
impl Table for ResultTable<'_> {
    fn text(&self) -> Result<String, Failure> {
        let observation = &self.result["observation"];
        if self.result["configuration"]["kind"] == "link.uma-los.sweep" {
            return crate::distance::DistanceTable::new(self.result, 0).text();
        }
        if self.result["configuration"]["kind"] == "link.uma-los.evaluate" {
            return crate::budget::BudgetTable::new(self.result).text();
        }
        if self.result["configuration"]["kind"] == "propagation.uma-los.evaluate" {
            return crate::propagation::PropagationTable::new(self.result).text();
        }
        if self.result["configuration"]["kind"] == "antenna.array.sweep" {
            return crate::sweep::SweepTable::new(self.result, 0).text();
        }
        if self.result["configuration"]["kind"] == "link.uma-los.timeline" {
            return crate::timeline::TimelineTable::new(self.result, 0).text();
        }
        if self.result["configuration"]["kind"] == "antenna.array.evaluate" {
            return ArrayTable::new(self.result).text();
        }
        if self.result["configuration"]["kind"] == "antenna.endpoints.evaluate" {
            let zenith = observation["global_direction"]["zenith_deg"]
                .as_f64()
                .ok_or("global zenith_deg missing")?;
            let azimuth = observation["global_direction"]["azimuth_deg"]
                .as_f64()
                .ok_or("global azimuth_deg missing")?;
            Ok(format!(
                "global gNodeB -> UE zenith {zenith} deg, azimuth {azimuth} deg; matched single polarization\ngNodeB: {}UE (looks toward gNodeB): {}",
                self.local(&observation["gnb"])?,
                self.local(&observation["ue"])?
            ))
        } else {
            self.local(observation)
        }
    }
}

struct ArrayTable<'a> {
    result: &'a serde_json::Value,
}
impl<'a> ArrayTable<'a> {
    fn new(result: &'a serde_json::Value) -> Self {
        Self { result }
    }
    fn endpoint(&self, name: &str) -> Result<String, Failure> {
        let observation = &self.result["observation"][name];
        let configuration = &self.result["configuration"][name];
        let rows = configuration["panel"]["rows"]
            .as_u64()
            .ok_or("array rows missing")?;
        let columns = configuration["panel"]["columns"]
            .as_u64()
            .ok_or("array columns missing")?;
        let mode = configuration["steering"]["mode"]
            .as_str()
            .ok_or("steering mode missing")?;
        let power = observation["array_power_gain"]
            .as_f64()
            .ok_or("array power gain missing")?;
        let local = ResultTable::new(self.result).local(&observation["element"])?;
        Ok(format!(
            "{name}: {rows}x{columns}; steering {mode}; array power gain {power} linear; element {local}"
        ))
    }
}
impl Table for ArrayTable<'_> {
    fn text(&self) -> Result<String, Failure> {
        let observation = &self.result["observation"];
        let re = observation["coefficient"]["real"]
            .as_f64()
            .ok_or("coefficient real missing")?;
        let im = observation["coefficient"]["imaginary"]
            .as_f64()
            .ok_or("coefficient imaginary missing")?;
        let phases: Vec<Vec<f64>> =
            serde_json::from_value(observation["direct_path_phases_rad"].clone())?;
        Ok(format!(
            "antenna-only array response; matched single polarization; fixed total conducted power\n{}{}coefficient real {re}, imaginary {im} (amplitude); direct path phases [UE][gNodeB] rad: {phases:?}\n",
            self.endpoint("gnb")?,
            self.endpoint("ue")?
        ))
    }
}
