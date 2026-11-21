use super::{Launch, Observation, OwnedProcess, Process, ProcessResult};
use serde_json::{Value, json};
use sls_server::{Exchange, Failure, HttpClient};
use std::io::Write;
use std::path::Path;
use std::time::Duration;

pub(super) struct EndpointWorkflow<'a> {
    runtime: &'a Path,
    project: &'a Path,
    client: &'a HttpClient,
    monitor: &'a OwnedProcess,
    scenario: &'a str,
}
impl<'a> EndpointWorkflow<'a> {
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
}
impl Observation for EndpointWorkflow<'_> {
    fn observe(&self) -> Result<Value, Failure> {
        let configuration = "schema_version = 1\nkind = \"antenna.endpoints.evaluate\"\n[model]\nid = \"3gpp-element\"\n[direction]\nzenith_deg = 90\nazimuth_deg = 0\n[gnb.orientation]\nbearing_deg = 32.5\ndowntilt_deg = 0\nslant_deg = 0\n[ue.orientation]\nbearing_deg = 180\ndowntilt_deg = 0\nslant_deg = 0\n";
        std::fs::write(self.project.join("sls.toml"), configuration)?;
        let arguments: &[&str] = if self.scenario == "endpoints-detach" {
            &["run", "--config", "sls.toml", "--detach"]
        } else {
            &["run", "--config", "sls.toml"]
        };
        let process = Process::new(self.runtime, self.project, arguments).launch()?;
        let code = process.exit()?;
        let mut output = String::new();
        loop {
            match process.output.recv_timeout(Duration::from_secs(30)) {
                Ok(line) => output.push_str(&line?),
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                Err(error) => return Err(error.into()),
            }
        }
        if self.scenario == "endpoints-exit" {
            return Ok(json!(code));
        }
        let (_, project) =
            self.client
                .exchange("POST", "/v1/projects", Some(&json!({"root":self.project})))?;
        let project_id = project["id"].as_str().ok_or("project ID missing")?;
        let (_, page) =
            self.client
                .exchange("GET", &format!("/v1/projects/{project_id}/jobs"), None)?;
        let job = &page["items"][0];
        let id = job["id"].as_str().ok_or("job ID missing")?;
        if self.scenario == "endpoints-detach" {
            return Ok(json!({"exit":code,"identifier":output == id,"state":job["state"]}));
        }
        let result: Value = serde_json::from_str(&output)?;
        if self.scenario == "endpoints-wait" {
            return Ok(result["observation"]["gnb"]["gain_dbi"].clone());
        }
        if self.scenario == "endpoints-http" {
            let (_, record) = self.client.exchange(
                "GET",
                &format!("/v1/projects/{project_id}/jobs/{id}"),
                None,
            )?;
            return Ok(
                json!({"observed":result,"expected":super::RecordedResult::new(&record).envelope()}),
            );
        }
        if self.scenario == "endpoints-snapshot" {
            std::fs::write(self.project.join("sls.toml"), "changed after submission")?;
            let (_, after_edit) = self.client.exchange(
                "GET",
                &format!("/v1/projects/{project_id}/jobs/{id}"),
                None,
            )?;
            return Ok(
                json!({"observed":after_edit["configuration"],"expected":job["configuration"]}),
            );
        }
        (&self.monitor.stdin).write_all(b"r\n")?;
        let view = self.monitor.view()?;
        self.monitor.close()?;
        let prefix = match self.scenario {
            "endpoints-global-view" => "global gNodeB -> UE",
            "endpoints-gnb-view" => "gNodeB: gain ",
            "endpoints-ue-view" | "endpoints-ue-gain" => "UE (looks toward gNodeB): gain ",
            _ => return Err(format!("unknown endpoint observation: {}", self.scenario).into()),
        };
        let line = view
            .lines()
            .find(|line| line.contains(prefix))
            .ok_or_else(|| format!("missing {prefix} result line in monitor: {view}"))?;
        if self.scenario == "endpoints-global-view" {
            return Ok(json!(
                line.split_once(": ")
                    .ok_or("job result separator missing")?
                    .1
            ));
        }
        if self.scenario == "endpoints-ue-gain" {
            let gain = line
                .strip_prefix(prefix)
                .ok_or("UE gain prefix missing")?
                .split_once(" dBi at ")
                .ok_or("UE gain unit missing")?
                .0
                .parse::<f64>()?;
            return Ok(json!(gain));
        }
        Ok(json!(
            LocalDirection::new(
                line.split_once(" dBi at ")
                    .ok_or("endpoint gain/geometry separator missing")?
                    .1
            )
            .angles()?
        ))
    }
}

struct LocalDirection<'a> {
    text: &'a str,
}
impl<'a> LocalDirection<'a> {
    fn new(text: &'a str) -> Self {
        Self { text }
    }
}
trait RenderedDirection {
    fn angles(&self) -> Result<[f64; 2], Failure>;
}
impl RenderedDirection for LocalDirection<'_> {
    fn angles(&self) -> Result<[f64; 2], Failure> {
        let (zenith, azimuth) = self
            .text
            .strip_prefix("local zenith ")
            .ok_or("local zenith label missing")?
            .split_once(" deg, azimuth ")
            .ok_or("local degree/azimuth labels missing")?;
        Ok([
            zenith.parse()?,
            azimuth
                .strip_suffix(" deg")
                .ok_or("azimuth degree unit missing")?
                .parse()?,
        ])
    }
}
