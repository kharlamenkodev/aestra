use super::{Launch, Observation, OwnedProcess, Process, ProcessResult};
use serde_json::{Value, json};
use sls_server::{Exchange, Failure, HttpClient};
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

pub(super) struct BudgetWorkflow<'a> {
    runtime: &'a Path,
    project: &'a Path,
    client: &'a HttpClient,
    monitor: &'a OwnedProcess,
    scenario: &'a str,
}
impl<'a> BudgetWorkflow<'a> {
    pub(super) fn new(
        runtime: &'a Path,
        project: &'a Path,
        client: &'a HttpClient,
        monitor: &'a OwnedProcess,
        scenario: &'a str,
    ) -> Self {
        Self {
            runtime,
            project,
            client,
            monitor,
            scenario,
        }
    }
    fn frame(&self, marker: &str) -> Result<String, Failure> {
        (&self.monitor.stdin).write_all(b"r\n")?;
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            let frame = self.monitor.view()?;
            if frame.contains(marker) {
                return Ok(frame);
            }
            if Instant::now() >= deadline {
                return Err(format!("budget monitor never displayed {marker}: {frame}").into());
            }
        }
    }
    fn result(&self) -> Result<Value, Failure> {
        let text = include_str!("../../../../docs/science/reference/link-budget/tiny.toml");
        let text = if self.scenario == "budget-failed" {
            text.replace("ue_noise_figure_db = 7", "ue_noise_figure_db = -1")
        } else {
            text.to_owned()
        };
        std::fs::write(self.project.join("budget.toml"), text)?;
        let arguments: &[&str] = if self.scenario == "budget-detach" {
            &["run", "--config", "budget.toml", "--detach"]
        } else {
            &["run", "--config", "budget.toml"]
        };
        let process = Process::new(self.runtime, self.project, arguments).launch()?;
        let status = process.exit()?;
        if self.scenario == "budget-failed" {
            self.frame("invalid_link_budget_input")?;
            return Ok(json!(status));
        }
        if status != 0 {
            return Err(format!("budget submission exited with status {status}").into());
        }
        let mut output = String::new();
        loop {
            match process.output.recv_timeout(Duration::from_secs(30)) {
                Ok(line) => output.push_str(&line?),
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                Err(error) => return Err(error.into()),
            }
        }
        let (_, project) =
            self.client
                .exchange("POST", "/v1/projects", Some(&json!({"root":self.project})))?;
        let id = project["id"].as_str().ok_or("project ID missing")?;
        let path = format!("/v1/projects/{id}/jobs");
        let (_, jobs) = self.client.exchange("GET", &path, None)?;
        let job = &jobs["items"][0];
        if self.scenario == "budget-detach" {
            return Ok(
                json!({"observed":output,"expected":job["id"].as_str().ok_or("job ID missing")?}),
            );
        }
        let result: Value = serde_json::from_str(&output)?;
        let job_id = job["id"].as_str().ok_or("job ID missing")?;
        if self.scenario == "budget-wait" {
            let (_, record) = self
                .client
                .exchange("GET", &format!("{path}/{job_id}"), None)?;
            return Ok(
                json!({"observed":result,"expected":super::RecordedResult::new(&record).envelope()}),
            );
        }
        std::fs::write(
            self.project.join("budget.toml"),
            "edited after completed submission",
        )?;
        if self.scenario == "budget-snapshot" {
            let (_, retained) = self
                .client
                .exchange("GET", &format!("{path}/{job_id}"), None)?;
            return Ok(
                json!({"observed":retained["configuration"],"expected":result["configuration"]}),
            );
        }
        self.frame("SNR 60.117595263 dB")?;
        Ok(
            json!({"observed":result["observation"]["snr_db"].as_f64().ok_or("numeric SNR missing")?.round(),"expected":60.0}),
        )
    }
}
impl Observation for BudgetWorkflow<'_> {
    fn observe(&self) -> Result<Value, Failure> {
        let result = self.result()?;
        self.monitor.close()?;
        Ok(result)
    }
}
