use super::{Launch, Observation, OwnedProcess, Process, ProcessResult};
use serde_json::{Value, json};
use sls_server::{Exchange, Failure, HttpClient};
use std::io::Write;
use std::path::Path;
use std::time::Duration;

pub(super) struct ArrayWorkflow<'a> {
    runtime: &'a Path,
    project: &'a Path,
    client: &'a HttpClient,
    monitor: &'a OwnedProcess,
    observation: &'a str,
}
impl<'a> ArrayWorkflow<'a> {
    pub(super) fn new(
        runtime: &'a Path,
        project: &'a Path,
        client: &'a HttpClient,
        monitor: &'a OwnedProcess,
        observation: &'a str,
    ) -> Self {
        Self {
            runtime,
            project,
            client,
            monitor,
            observation,
        }
    }
}
impl Observation for ArrayWorkflow<'_> {
    fn observe(&self) -> Result<Value, Failure> {
        std::fs::write(
            self.project.join("array.toml"),
            "schema_version=1\nkind='antenna.array.evaluate'\ncarrier_hz=599584916\n[model]\nid='3gpp-array'\n[gnb]\nposition_m=[0,0,0]\n[gnb.panel]\nrows=2\ncolumns=2\nhorizontal_spacing_wavelengths=0.5\nvertical_spacing_wavelengths=0.5\n[ue]\nposition_m=[10.125,0,0]\n[ue.orientation]\nbearing_deg=180\ndowntilt_deg=0\nslant_deg=0\n",
        )?;
        let args: &[&str] = if self.observation == "array-detach" {
            &["run", "--config", "array.toml", "--detach"]
        } else {
            &["run", "--config", "array.toml"]
        };
        let process = Process::new(self.runtime, self.project, args).launch()?;
        if process.exit()? != 0 {
            return Err("array submission process failed".into());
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
        let (_, page) = self.client.exchange("GET", &path, None)?;
        let job = &page["items"][0];
        let job_id = job["id"].as_str().ok_or("array job ID missing")?;
        if self.observation == "array-detach" {
            return Ok(json!({"observed":output,"expected":job_id}));
        }
        let result: Value = serde_json::from_str(&output)?;
        if self.observation == "array-http" {
            let (_, record) = self
                .client
                .exchange("GET", &format!("{path}/{job_id}"), None)?;
            return Ok(
                json!({"observed":result,"expected":super::RecordedResult::new(&record).envelope()}),
            );
        }
        if self.observation == "array-coefficient" {
            return Ok(result["observation"]["coefficient"]["imaginary"].clone());
        }
        if self.observation == "array-snapshot" {
            std::fs::write(self.project.join("array.toml"), "edited after admission")?;
            let (_, terminal) = self
                .client
                .exchange("GET", &format!("{path}/{job_id}"), None)?;
            return Ok(
                json!({"observed":terminal["configuration"],"expected":result["configuration"]}),
            );
        }
        (&self.monitor.stdin).write_all(b"r\n")?;
        let view = self.monitor.view()?;
        self.monitor.close()?;
        let line = view
            .lines()
            .find(|line| line.starts_with("gnb: "))
            .ok_or_else(|| format!("missing array gNodeB result line: {view}"))?;
        Ok(json!(line))
    }
}
