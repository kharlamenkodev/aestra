use super::{Launch, Observation, Process};
use serde_json::{Value, json};
use sls_server::{Exchange, Failure, HttpClient};
use std::path::Path;
use std::time::{Duration, Instant};

const POLL_DEADLINE: Duration = Duration::from_secs(240);
const SCENARIO: &str = include_str!("../../../../docs/science/reference/scenario/evaluation.toml");

/// One exported CSV table bound as text; parsing happens in the observation.
struct CsvObservation<'a> {
    text: &'a str,
}
impl<'a> CsvObservation<'a> {
    /// Bind the exported text without parsing it.
    fn new(text: &'a str) -> Self {
        Self { text }
    }
    /// The row count, the raw unit-bearing header and the named first/last rows.
    fn observation(&self) -> Result<Value, Failure> {
        let mut lines = self.text.lines();
        let first = lines.next().ok_or("CSV header missing")?.to_owned();
        let second = lines.next().ok_or("CSV first row missing")?.to_owned();
        let mut last = second.clone();
        let mut rows = 1;
        for line in lines {
            if !line.is_empty() {
                last = line.to_owned();
                rows += 1;
            }
        }
        let fields = |line: &str| line.split(',').map(str::to_owned).collect::<Vec<_>>();
        let header = fields(&first);
        let named = |row: &str| -> Value {
            json!(
                header
                    .iter()
                    .zip(fields(row))
                    .map(|(name, value)| (name.clone(), json!(value)))
                    .collect::<serde_json::Map<_, _>>()
            )
        };
        Ok(json!({
            "rows": rows,
            "header": header.join(","),
            "first": named(&second),
            "last": named(&last),
        }))
    }
}

pub(super) struct EvaluationWorkflow<'a> {
    runtime: &'a Path,
    project: &'a Path,
    client: &'a HttpClient,
    port: u16,
    // The peak-RSS observation reads procfs, which exists only on Linux; other
    // platforms neither run the memory test nor carry the service PID.
    #[cfg(target_os = "linux")]
    server_pid: Option<u32>,
    exports: bool,
}
impl<'a> EvaluationWorkflow<'a> {
    #[cfg(target_os = "linux")]
    pub(super) fn new(
        runtime: &'a Path,
        project: &'a Path,
        client: &'a HttpClient,
        port: u16,
        server_pid: Option<u32>,
        exports: bool,
    ) -> Self {
        Self {
            runtime,
            project,
            client,
            port,
            server_pid,
            exports,
        }
    }
    #[cfg(not(target_os = "linux"))]
    pub(super) fn new(
        runtime: &'a Path,
        project: &'a Path,
        client: &'a HttpClient,
        port: u16,
        exports: bool,
    ) -> Self {
        Self {
            runtime,
            project,
            client,
            port,
            exports,
        }
    }
    fn admitted(&self) -> Result<(String, i32, String), Failure> {
        std::fs::write(self.project.join("evaluation.toml"), SCENARIO)?;
        let process = Process::new(
            self.runtime,
            self.project,
            &["run", "--config", "evaluation.toml", "--detach"],
        )
        .launch()?;
        let identifier = process
            .output
            .recv_timeout(Duration::from_secs(30))??
            .trim()
            .to_owned();
        let exit = process
            .exit
            .recv_timeout(Duration::from_secs(30))??
            .code()
            .ok_or("evaluation submission was signalled")?;
        let (_, opened) =
            self.client
                .exchange("POST", "/v1/projects", Some(&json!({"root":self.project})))?;
        let project_id = opened["id"]
            .as_str()
            .ok_or("project ID missing")?
            .to_owned();
        Ok((identifier, exit, project_id))
    }
    fn completed(&self, project_id: &str, identifier: &str) -> Result<Value, Failure> {
        // The job list validates lightly (summary and store existence); a succeeded
        // 20 000-tick single-record read streams every stored row and exceeds the
        // interactive client's one-second response bound.
        let path = format!("/v1/projects/{project_id}/jobs");
        let deadline = Instant::now() + POLL_DEADLINE;
        loop {
            let (status, page) = self.client.exchange("GET", &path, None)?;
            if status == 200 {
                let jobs = page["items"].as_array().ok_or("job list items missing")?;
                if let Some(job) = jobs.iter().find(|job| job["id"] == identifier)
                    && job["state"]
                        .as_str()
                        .is_some_and(|state| state != "queued" && state != "running")
                {
                    return Ok(job.clone());
                }
            }
            if Instant::now() >= deadline {
                return Err(
                    format!("evaluation job {identifier} did not terminate: {page}").into(),
                );
            }
            std::thread::yield_now();
        }
    }
    fn export(&self, project_id: &str, identifier: &str, query: &str) -> Result<Vec<u8>, Failure> {
        // The deep-suite export budget: a 20 000-row streamed transfer exceeds
        // the interactive client's one-second response bound.
        let agent = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(10)))
            .http_status_as_error(false)
            .build()
            .new_agent();
        let url = format!(
            "http://127.0.0.1:{}/v1/projects/{project_id}/jobs/{identifier}/export{query}",
            self.port
        );
        let mut response = agent.get(url).call()?;
        Ok(response
            .body_mut()
            .with_config()
            .limit(64 * 1024 * 1024)
            .read_to_vec()?)
    }
    #[cfg(target_os = "linux")]
    fn peak_rss_kib(&self) -> Value {
        self.server_pid
            .and_then(|pid| std::fs::read_to_string(format!("/proc/{pid}/status")).ok())
            .and_then(|status| {
                status
                    .lines()
                    .find(|line| line.starts_with("VmHWM:"))
                    .and_then(|line| line.split_whitespace().nth(1))
                    .and_then(|value| value.parse::<u64>().ok())
            })
            .map_or(Value::Null, |kib| json!(kib))
    }
}
impl Observation for EvaluationWorkflow<'_> {
    fn observe(&self) -> Result<Value, Failure> {
        let (identifier, exit, project_id) = self.admitted()?;
        let job = self.completed(&project_id, &identifier)?;
        let mut observation = json!({
            "exit": exit,
            "identifier": identifier,
            "state": job["state"],
            "reported_ticks": job["result"]["rows"],
            "total_points": job["progress"]["total_points"],
        });
        #[cfg(target_os = "linux")]
        {
            observation["peak_rss_kib"] = self.peak_rss_kib();
        }
        if self.exports {
            let csv = String::from_utf8(self.export(&project_id, &identifier, "?format=csv")?)?;
            observation["csv"] = CsvObservation::new(&csv).observation()?;
            let exported: Value =
                serde_json::from_slice(&self.export(&project_id, &identifier, "")?)?;
            let columns = exported["rows"][0]
                .as_object()
                .map(|record| {
                    let mut keys: Vec<String> = record.keys().cloned().collect();
                    keys.sort();
                    keys
                })
                .ok_or("JSON export first record missing")?;
            let rows = exported["rows"]
                .as_array()
                .ok_or("JSON export rows missing")?;
            let endpoint = |row: &Value| -> Value {
                json!({
                    "tick": row["tick"],
                    "t_s": row["t_s"],
                    "ue_position_m": [
                        row["ue_position_m_x"],
                        row["ue_position_m_y"],
                        row["ue_position_m_z"],
                    ],
                })
            };
            let physics = |row: &Value| -> Value {
                json!({
                    "path_loss_db": row["propagation_path_loss_db"],
                    "snr_db": row["snr_db"],
                })
            };
            observation["endpoints"] = json!({
                "first": endpoint(rows.first().ok_or("JSON export first row missing")?),
                "last": endpoint(rows.last().ok_or("JSON export last row missing")?),
            });
            observation["physics"] = json!({
                "first": physics(rows.first().ok_or("JSON export first row missing")?),
                "last": physics(rows.last().ok_or("JSON export last row missing")?),
            });
            observation["json"] = json!({
                "rows": rows.len(),
                "columns": columns,
            });
        }
        Ok(observation)
    }
}
