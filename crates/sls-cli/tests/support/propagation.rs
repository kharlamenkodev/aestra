use super::{Launch, Observation, OwnedProcess, Process, ProcessResult};
use serde_json::{Value, json};
use sls_server::{Exchange, Failure, HttpClient};
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

pub(super) struct LosWorkflow<'a> {
    runtime: &'a Path,
    project: &'a Path,
    client: &'a HttpClient,
    monitor: &'a OwnedProcess,
    scenario: &'a str,
}
impl<'a> LosWorkflow<'a> {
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
                return Err(format!("LOS monitor never displayed {marker}: {frame}").into());
            }
        }
    }
    fn result(&self) -> Result<Value, Failure> {
        let text = include_str!("../../../../docs/science/reference/uma-los/tiny.toml");
        let text = if self.scenario == "los-failed" {
            text.replace("ut_height_m = 1.5", "ut_height_m = 13")
        } else {
            text.to_owned()
        };
        std::fs::write(self.project.join("los.toml"), text)?;
        let arguments: &[&str] = if self.scenario == "los-detach" {
            &["run", "--config", "los.toml", "--detach"]
        } else {
            &["run", "--config", "los.toml"]
        };
        let process = Process::new(self.runtime, self.project, arguments).launch()?;
        let status = process.exit()?;
        if self.scenario == "los-failed" {
            self.frame("unsupported_propagation_input")?;
            return Ok(json!(status));
        }
        if status != 0 {
            return Err(format!("LOS submission exited with status {status}").into());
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
        if self.scenario == "los-detach" {
            return Ok(
                json!({"observed":output,"expected":job["id"].as_str().ok_or("job ID missing")?}),
            );
        }
        let result: Value = serde_json::from_str(&output)?;
        let job_id = job["id"].as_str().ok_or("job ID missing")?;
        if self.scenario == "los-wait" {
            let (_, record) = self
                .client
                .exchange("GET", &format!("{path}/{job_id}"), None)?;
            return Ok(
                json!({"observed":result,"expected":super::RecordedResult::new(&record).envelope()}),
            );
        }
        std::fs::write(
            self.project.join("los.toml"),
            "edited after completed submission",
        )?;
        if self.scenario == "los-snapshot" {
            let (_, retained) = self
                .client
                .exchange("GET", &format!("{path}/{job_id}"), None)?;
            return Ok(
                json!({"observed":retained["configuration"],"expected":result["configuration"]}),
            );
        }
        self.frame("UMa outdoor LOS propagation attenuation 74.628594639 dB; horizontal 35.000000000 m; 3D 42.157442996 m; breakpoint 560.000000000 m (PL1); no shadow fading; antenna gains separate")?;
        Ok(result["observation"]["path_loss_db"].clone())
    }
}
impl Observation for LosWorkflow<'_> {
    fn observe(&self) -> Result<Value, Failure> {
        let result = self.result()?;
        self.monitor.close()?;
        Ok(result)
    }
}
