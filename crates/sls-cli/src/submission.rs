use crate::Execution;
use sls_server::{Exchange, Failure, HttpClient};
use std::path::Path;
use std::time::{Duration, Instant};

pub(crate) struct Submission<'a> {
    client: HttpClient,
    project: &'a Path,
    configuration: &'a Path,
    detach: bool,
}
impl<'a> Submission<'a> {
    pub(crate) fn new(
        client: HttpClient,
        project: &'a Path,
        configuration: &'a Path,
        detach: bool,
    ) -> Self {
        Self {
            client,
            project,
            configuration,
            detach,
        }
    }
}
impl Execution for Submission<'_> {
    fn execute(&self) -> Result<(), Failure> {
        let text = std::fs::read_to_string(self.configuration)?;
        let configuration: toml::Value = toml::from_str(&text)?;
        let (status, project) = self.client.exchange(
            "POST",
            "/v1/projects",
            Some(&serde_json::json!({"root":self.project})),
        )?;
        if status != 200 && status != 201 {
            return Err(format!("open project failed ({status}): {project}").into());
        }
        let project_id = project["id"].as_str().ok_or("project ID missing")?;
        let path = format!("/v1/projects/{project_id}/jobs");
        let (status, job) = self.client.exchange(
            "POST",
            &path,
            Some(&serde_json::json!({"configuration":configuration})),
        )?;
        if status != 202 {
            return Err(format!("submission failed ({status}): {job}").into());
        }
        let id = job["id"].as_str().ok_or("job ID missing")?;
        if self.detach {
            println!("{id}");
            return Ok(());
        }
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            let (status, job) = self.client.exchange("GET", &format!("{path}/{id}"), None)?;
            if status != 200 {
                return Err(format!("job inspection failed ({status}): {job}").into());
            }
            match job["state"].as_str() {
                Some("succeeded") => {
                    let (status, result) =
                        self.client
                            .exchange("GET", &format!("{path}/{id}/result"), None)?;
                    if status != 200 {
                        return Err(format!("result failed ({status}): {result}").into());
                    }
                    println!("{}", serde_json::to_string_pretty(&result)?);
                    return Ok(());
                }
                Some("cancelled") => return Err(format!("job {id} cancelled").into()),
                Some("failed") => return Err(format!("job {id} failed: {}", job["error"]).into()),
                Some("queued" | "running") if Instant::now() < deadline => std::thread::yield_now(),
                Some("queued" | "running") => {
                    return Err(format!(
                        "job {id} wait deadline exceeded; server retains admitted work"
                    )
                    .into());
                }
                _ => return Err(format!("job {id} has unsupported state: {}", job["state"]).into()),
            }
        }
    }
}
