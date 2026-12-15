use super::Observation;
use aestra_server::{Exchange, Failure, HttpClient, Raw};
use serde_json::{Value, json};
use std::path::Path;
use std::time::{Duration, Instant};

const POLL_DEADLINE: Duration = Duration::from_secs(240);

/// One job-owned CSV result bound as text; parsing happens in the observation.
struct CsvObservation<'a> {
    text: &'a str,
}
impl<'a> CsvObservation<'a> {
    /// Bind the CSV text without parsing it.
    fn new(text: &'a str) -> Self {
        Self { text }
    }
    /// The header cells after the metadata section.
    fn header(&self) -> Result<Vec<String>, Failure> {
        let line = self
            .text
            .lines()
            .find(|line| !line.starts_with("# "))
            .ok_or("CSV header missing")?;
        Ok(line.split(',').map(str::to_owned).collect())
    }
    /// One parsed row per non-metadata, non-header line, keyed by column name.
    fn rows(&self) -> Result<Vec<serde_json::Map<String, serde_json::Value>>, Failure> {
        let header = self.header()?;
        let mut rows = Vec::new();
        for line in self.text.lines().filter(|line| !line.is_empty()) {
            if line.starts_with("# ") {
                continue;
            }
            let fields = line.split(',').map(str::to_owned).collect::<Vec<_>>();
            if fields == header {
                continue;
            }
            if fields.len() != header.len() {
                return Err("CSV row width differs from its header".into());
            }
            rows.push(
                header
                    .iter()
                    .zip(fields)
                    .map(|(name, value)| {
                        let key = name
                            .split_once(" [")
                            .map_or(name.as_str(), |(key, _)| key)
                            .to_owned();
                        let value = value
                            .parse::<f64>()
                            .map_or_else(|_| json!(value), |number| json!(number));
                        (key, value)
                    })
                    .collect(),
            );
        }
        Ok(rows)
    }
    /// The row count, the raw unit-bearing header and the named first/last rows.
    fn observation(&self) -> Result<Value, Failure> {
        let rows = self.rows()?;
        let first = rows.first().ok_or("CSV first row missing")?;
        let last = rows.last().ok_or("CSV last row missing")?;
        Ok(json!({
            "rows": rows.len(),
            "header": self.header()?.join(","),
            "first": Value::Object(first.clone()),
            "last": Value::Object(last.clone()),
        }))
    }
}

pub(super) struct EvaluationWorkflow<'a> {
    project: &'a Path,
    client: &'a HttpClient,
    scenario_id: &'a str,
    // The peak-RSS observation reads procfs, which exists only on Linux; other
    // platforms neither run the memory test nor carry the service PID.
    #[cfg(target_os = "linux")]
    server_pid: Option<u32>,
    result_table: bool,
}
impl<'a> EvaluationWorkflow<'a> {
    #[cfg(target_os = "linux")]
    pub(super) fn new(
        project: &'a Path,
        client: &'a HttpClient,
        server_pid: Option<u32>,
        scenario_id: &'a str,
        result_table: bool,
    ) -> Self {
        Self {
            project,
            client,
            scenario_id,
            server_pid,
            result_table,
        }
    }
    #[cfg(not(target_os = "linux"))]
    pub(super) fn new(
        project: &'a Path,
        client: &'a HttpClient,
        scenario_id: &'a str,
        result_table: bool,
    ) -> Self {
        Self {
            project,
            client,
            scenario_id,
            result_table,
        }
    }
    fn admitted(&self) -> Result<(String, u16, String), Failure> {
        let (_, opened) =
            self.client
                .exchange("POST", "/v1/projects", Some(&json!({"root":self.project})))?;
        let project_id = opened["id"]
            .as_str()
            .ok_or("project ID missing")?
            .to_owned();
        let path = format!(
            "/v1/projects/{project_id}/scenarios/{}/jobs",
            self.scenario_id
        );
        let (status, admitted) = self.client.exchange("POST", &path, Some(&json!({})))?;
        let identifier = admitted["id"]
            .as_str()
            .ok_or("admitted job ID missing")?
            .to_owned();
        Ok((identifier, status, project_id))
    }
    fn completed(&self, project_id: &str, identifier: &str) -> Result<Value, Failure> {
        // The job list validates lightly (summary and result existence); a succeeded
        // 20 000-tick single-record read validates the CSV result row by row, so the
        // byte-exact data-read transport (not the parsed exchange) is used here.
        let path = format!("/v1/projects/{project_id}/jobs");
        let deadline = Instant::now() + POLL_DEADLINE;
        loop {
            // The job list validates the result CSV row by row; a 20 000-tick
            // single-record read needs the byte-exact thirty-second budget.
            let (status, bytes) = self.client.raw(&path)?;
            if status == 200 {
                let page: Value = serde_json::from_slice(&bytes)?;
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
                    format!("evaluation job {identifier} did not terminate: {status}").into(),
                );
            }
            std::thread::yield_now();
        }
    }
    /// Read the job-owned CSV result from the project storage; results are no
    /// longer served over HTTP.
    fn csv(&self, identifier: &str) -> Result<String, Failure> {
        Ok(std::fs::read_to_string(
            self.project
                .join(".aestra/jobs")
                .join(format!("{identifier}.csv")),
        )?)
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
        let (identifier, launch_status, project_id) = self.admitted()?;
        let job = self.completed(&project_id, &identifier)?;
        let mut observation = json!({
            "launch_status": launch_status,
            "identifier": identifier,
            "state": job["state"],
            "reported_rows": job["result"]["rows"],
            "total_points": job["progress"]["total_points"],
        });
        #[cfg(target_os = "linux")]
        {
            observation["peak_rss_kib"] = self.peak_rss_kib();
        }
        if self.result_table {
            let csv = self.csv(&identifier)?;
            observation["csv"] = CsvObservation::new(&csv).observation()?;
            let rows = CsvObservation::new(&csv).rows()?;
            let columns = rows
                .first()
                .map(|record| {
                    let mut keys: Vec<String> = record.keys().cloned().collect();
                    keys.sort();
                    keys
                })
                .ok_or("CSV first record missing")?;
            let endpoint = |row: &serde_json::Map<String, Value>| -> Value {
                json!({
                    "tick": row["tick"],
                    "t_s": row["t_s"],
                    "ue_id": row["ue_id"],
                    "ue_position_m": [
                        row["ue_position_m_x"],
                        row["ue_position_m_y"],
                        row["ue_position_m_z"],
                    ],
                })
            };
            let physics = |row: &serde_json::Map<String, Value>| -> Value {
                json!({
                    "path_loss_db": row["propagation_path_loss_db"],
                    "snr_db": row["snr_db"],
                })
            };
            observation["endpoints"] = json!({
                "first": endpoint(rows.first().ok_or("CSV first row missing")?),
                "last": endpoint(rows.last().ok_or("CSV last row missing")?),
            });
            let last_downlink = rows
                .iter()
                .rfind(|row| row["direction"] == json!("downlink"))
                .ok_or("CSV last downlink row missing")?;
            let last_uplink = rows.last().ok_or("CSV last row missing")?;
            observation["physics"] = json!({
                "first": physics(rows.first().ok_or("CSV first row missing")?),
                "last": physics(last_downlink),
                "uplink_first": physics(&rows[1]),
                "uplink_last": physics(last_uplink),
            });
            observation["csv_table"] = json!({
                "rows": rows.len(),
                "columns": columns,
            });
            if self.scenario_id == "two-ue" {
                // One downlink sample per committed reference (tick, UE): each
                // tick has four rows (ue_1 DL/UL, then ue_2 DL/UL).
                let sample = |ordinal: usize| -> Result<Value, Failure> {
                    let row = rows.get(ordinal).ok_or("sample row missing")?;
                    Ok(json!({
                        "ue_id": row["ue_id"],
                        "tick": row["tick"],
                        "t_s": row["t_s"],
                        "ue_position_m": [
                            row["ue_position_m_x"],
                            row["ue_position_m_y"],
                            row["ue_position_m_z"],
                        ],
                        "path_loss_db": row["propagation_path_loss_db"],
                        "snr_db": row["snr_db"],
                    }))
                };
                observation["samples"] = json!([
                    sample(0)?,
                    sample(2)?,
                    sample(40_000)?,
                    sample(40_002)?,
                    sample(79_996)?,
                    sample(79_998)?,
                ]);
            }
        }
        Ok(observation)
    }
}
