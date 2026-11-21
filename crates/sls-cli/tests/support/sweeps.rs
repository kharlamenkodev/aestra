use super::{Launch, Observation, OwnedProcess, Process, ProcessResult};
use serde_json::{Value, json};
use sls_server::{Exchange, Failure, HttpClient};
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

pub(super) struct SweepWorkflow<'a> {
    runtime: &'a Path,
    project: &'a Path,
    client: &'a HttpClient,
    monitor: &'a OwnedProcess,
    scenario: &'a str,
}
impl<'a> SweepWorkflow<'a> {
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
            let view = self.monitor.view()?;
            if view.contains(marker) {
                return Ok(view);
            }
            if Instant::now() >= deadline {
                return Err(format!("monitor never displayed {marker}: {view}").into());
            }
        }
    }
}
impl SweepWorkflow<'_> {
    fn result(&self) -> Result<Value, Failure> {
        let samples = if self.scenario == "sweep-smoke" {
            3
        } else {
            33
        };
        std::fs::write(
            self.project.join("sweep.toml"),
            format!(
                "schema_version=1\nkind='antenna.array.sweep'\ncarrier_hz=599584916\norigin_m=[0,0,0]\ndistance_m=100\n[model]\nid='3gpp-array'\n[grid.zenith]\nstart_deg=90\nend_deg=90\nsamples=1\nend='included'\n[grid.azimuth]\nstart_deg=-30\nend_deg=30\nsamples={samples}\nend='included'\n[gnb]\n[gnb.steering]\nmode='local-boresight'\n[gnb.panel]\nrows=1\ncolumns=2\nhorizontal_spacing_wavelengths=0.5\nvertical_spacing_wavelengths=0.5\n[ue.orientation]\nbearing_deg=180\ndowntilt_deg=0\nslant_deg=0\n"
            ),
        )?;
        let args: &[&str] = if self.scenario == "sweep-detach" {
            &["run", "--config", "sweep.toml", "--detach"]
        } else {
            &["run", "--config", "sweep.toml"]
        };
        let process = Process::new(self.runtime, self.project, args).launch()?;
        if process.exit()? != 0 {
            return Err("sweep submission process failed".into());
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
        if self.scenario == "sweep-detach" {
            return Ok(json!({"observed":output,"expected":job["id"]}));
        }
        let result: Value = serde_json::from_str(&output)?;
        if self.scenario == "sweep-wait" {
            let job_id = job["id"].as_str().ok_or("job ID missing")?;
            let (_, record) = self
                .client
                .exchange("GET", &format!("{path}/{job_id}"), None)?;
            return Ok(
                json!({"observed":result,"expected":super::RecordedResult::new(&record).envelope()}),
            );
        }
        if self.scenario == "sweep-smoke" {
            self.frame(b"r\n", "rows 0-2 of 3; page 1/1")?;
            return Ok(result["observation"]["rows"][1]["gnb"]["array_power_gain"].clone());
        }
        self.frame(b"r\n", "rows 0-7 of 33; page 1/5")?;
        let next = self.frame(b"n\n", "rows 8-15 of 33; page 2/5")?;
        if self.scenario == "sweep-next" {
            return Ok(json!(
                next.lines()
                    .find(|l| l.starts_with("15  "))
                    .ok_or("last row on second page missing")?
                    .split_whitespace()
                    .take(3)
                    .collect::<Vec<_>>()
            ));
        }
        if self.scenario == "sweep-previous" {
            let previous = self.frame(b"p\n", "rows 0-7 of 33; page 1/5")?;
            return Ok(json!(
                previous
                    .lines()
                    .find(|l| l.starts_with("0  "))
                    .ok_or("first row after previous missing")?
                    .split_whitespace()
                    .take(3)
                    .collect::<Vec<_>>()
            ));
        }
        for marker in [
            "rows 16-23 of 33; page 3/5",
            "rows 24-31 of 33; page 4/5",
            "rows 32-32 of 33; page 5/5",
        ] {
            self.frame(b"n\n", marker)?;
        }
        self.frame(b"n\n", "rows 32-32 of 33; page 5/5")?;
        let last = self.frame(b"p\n", "rows 24-31 of 33; page 4/5")?;
        Ok(json!(
            last.lines()
                .find(|l| l.starts_with("31  "))
                .ok_or("previous after last boundary missing")?
                .split_whitespace()
                .take(3)
                .collect::<Vec<_>>()
        ))
    }
}

impl Observation for SweepWorkflow<'_> {
    fn observe(&self) -> Result<Value, Failure> {
        let result = self.result()?;
        self.monitor.close()?;
        Ok(result)
    }
}
