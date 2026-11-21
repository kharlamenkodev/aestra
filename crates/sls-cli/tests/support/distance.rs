use super::{Launch, Observation, OwnedProcess, Process, ProcessResult};
use serde_json::{Value, json};
use sls_server::{Exchange, Failure, HttpClient};
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

pub(super) struct DistanceWorkflow<'a> {
    runtime: &'a Path,
    project: &'a Path,
    client: &'a HttpClient,
    monitor: &'a OwnedProcess,
    scenario: &'a str,
}
impl<'a> DistanceWorkflow<'a> {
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
    fn frame(&self, command: &[u8], marker: &str) -> Result<String, Failure> {
        (&self.monitor.stdin).write_all(command)?;
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            let frame = self.monitor.view()?;
            if frame.contains(marker) {
                return Ok(frame);
            }
            if Instant::now() >= deadline {
                return Err(format!("expected {marker}, observed {frame}").into());
            }
        }
    }
    fn result(&self) -> Result<Value, Failure> {
        let source = if self.scenario == "distance-smoke" {
            include_str!("../../../../docs/science/reference/distance/tiny.toml")
        } else {
            include_str!("../../../../docs/science/reference/distance/reference.toml")
        };
        let text = if self.scenario == "distance-failed" {
            source.replace("ue_height_m = 1.5", "ue_height_m = 13")
        } else {
            source.to_owned()
        };
        std::fs::write(self.project.join("distance.toml"), text)?;
        let args: &[&str] = if self.scenario == "distance-detach" {
            &["run", "--config", "distance.toml", "--detach"]
        } else {
            &["run", "--config", "distance.toml"]
        };
        let process = Process::new(self.runtime, self.project, args).launch()?;
        let status = process.exit()?;
        if self.scenario == "distance-failed" {
            self.frame(b"r\n", "invalid_distance_point")?;
            return Ok(json!(status));
        }
        if status != 0 {
            return Err(format!("distance CLI expected exit 0, observed {status}").into());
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
        if self.scenario == "distance-detach" {
            return Ok(json!({"observed":output,"expected":job["id"]}));
        }
        let result: Value = serde_json::from_str(&output)?;
        let job_id = job["id"].as_str().ok_or("job ID missing")?;
        if self.scenario == "distance-wait" {
            let (_, record) = self
                .client
                .exchange("GET", &format!("{path}/{job_id}"), None)?;
            return Ok(
                json!({"observed":result,"expected":super::RecordedResult::new(&record).envelope()}),
            );
        }
        if self.scenario == "distance-snapshot" {
            std::fs::write(
                self.project.join("distance.toml"),
                "changed after submission",
            )?;
            let (_, retained) = self
                .client
                .exchange("GET", &format!("{path}/{job_id}"), None)?;
            return Ok(
                json!({"observed":retained["configuration"],"expected":result["configuration"]}),
            );
        }
        if self.scenario == "distance-smoke" {
            self.frame(b"r\n", "ROW 1 horizontal sample 1000.000000000 m")?;
            return Ok(result["observation"]["rows"][1]["index"].clone());
        }
        self.frame(b"r\n", "rows 0-7 of 194; page 1/25")?;
        self.frame(b"n\n", "rows 8-15 of 194; page 2/25")?;
        self.frame(b"p\n", "rows 0-7 of 194; page 1/25")?;
        self.frame(b"p\n", "rows 0-7 of 194; page 1/25")?;
        for page in 1..25 {
            let start = page * 8;
            self.frame(
                b"n\n",
                &format!(
                    "rows {start}-{} of 194; page {}/25",
                    (start + 7).min(193),
                    page + 1
                ),
            )?;
        }
        let last = self.frame(b"n\n", "rows 192-193 of 194; page 25/25")?;
        self.frame(b"p\n", "rows 184-191 of 194; page 24/25")?;
        Ok(json!(
            last.lines()
                .find(|line| line.starts_with("ROW 193 "))
                .ok_or("last row missing")?
        ))
    }
}
impl Observation for DistanceWorkflow<'_> {
    fn observe(&self) -> Result<Value, Failure> {
        let result = self.result()?;
        self.monitor.close()?;
        Ok(result)
    }
}
