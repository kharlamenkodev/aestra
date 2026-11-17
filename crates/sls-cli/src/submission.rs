use crate::Execution;
use sls_server::{Exchange, Failure, HttpClient, Streaming};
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
impl Submission<'_> {
    /// Validate and serialize tick frames before admission; TOML floats include
    /// NaN/Infinity, which cannot enter JSON tick frames.
    fn tick_lines(&self, ticks: &toml::Value) -> Result<Vec<String>, Failure> {
        let frames = ticks
            .as_array()
            .ok_or("timeline ticks must be a TOML array")?;
        let mut lines = Vec::with_capacity(frames.len());
        for frame in frames {
            self.finite(frame)?;
            lines.push(serde_json::to_string(frame)?);
        }
        Ok(lines)
    }
    fn finite(&self, value: &toml::Value) -> Result<(), Failure> {
        match value {
            toml::Value::Float(number) if !number.is_finite() => {
                Err("timeline ticks must be finite numbers".into())
            }
            toml::Value::Array(items) => items.iter().try_for_each(|item| self.finite(item)),
            toml::Value::Table(table) => table.values().try_for_each(|item| self.finite(item)),
            _ => Ok(()),
        }
    }
    fn stream_ticks(&self, cancel: &str, path: &str, lines: Vec<String>) -> Result<(), Failure> {
        let declared = u64::try_from(lines.len())?;
        let mut lines = lines.into_iter();
        let streamed = self.client.stream(path, declared, &mut lines);
        let (status, problem) = match streamed {
            Ok(response) => response,
            // The admitted job would otherwise await ticks forever: cancel it, then
            // report the transport failure.
            Err(cause) => {
                let _ = self
                    .client
                    .exchange("POST", cancel, Some(&serde_json::json!({})));
                return Err(cause.into());
            }
        };
        if status != 202 {
            let _ = self
                .client
                .exchange("POST", cancel, Some(&serde_json::json!({})));
            return Err(format!("tick streaming failed ({status}): {problem}").into());
        }
        Ok(())
    }
}
impl Execution for Submission<'_> {
    fn execute(&self) -> Result<(), Failure> {
        let text = std::fs::read_to_string(self.configuration)?;
        let mut configuration: toml::Value = toml::from_str(&text)?;
        let timeline = configuration.get("kind").and_then(toml::Value::as_str)
            == Some("link.uma-los.timeline");
        let ticks = if timeline {
            match configuration
                .as_table_mut()
                .and_then(|table| table.remove("ticks"))
            {
                Some(ticks) => Some(ticks),
                None => return Err("timeline configurations require a [[ticks]] array".into()),
            }
        } else {
            None
        };
        // Shape, finiteness and serialization are validated before admission so a
        // malformed scenario never leaves an admitted job awaiting ticks.
        let lines = match &ticks {
            Some(ticks) => Some(self.tick_lines(ticks)?),
            None => None,
        };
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
        if let Some(lines) = lines {
            self.stream_ticks(
                &format!("{path}/{id}/cancel"),
                &format!("{path}/{id}/ticks"),
                lines,
            )?;
        }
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
                _ => {
                    return Err(format!("job {id} has unsupported state: {}", job["state"]).into());
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Execution, Submission};
    use sls_server::HttpClient;
    use std::path::Path;
    use std::sync::{Arc, Mutex};

    const TICKLESS_SCENARIO: &str =
        "schema_version = 1\nkind = \"link.uma-los.timeline\"\ncarrier_hz = 3.5e9\n";

    const NONFINITE_SCENARIO: &str = "schema_version = 1\nkind = \"link.uma-los.timeline\"\n\
        carrier_hz = 3.5e9\n[[ticks]]\n[ticks.ue]\nposition_m = [nan, 0.0, 1.5]\n\
        [ticks.ue.orientation]\nbearing_deg = 180\ndowntilt_deg = 0\nslant_deg = 0\n";

    fn frame() -> toml::Value {
        toml::Value::try_from(serde_json::json!({"ue":{"position_m":[100.0,0.0,1.5],
            "orientation":{"bearing_deg":180.0,"downtilt_deg":0.0,"slant_deg":0.0}}}))
        .expect("tick frame")
    }

    fn line() -> String {
        serde_json::to_string(&serde_json::to_value(frame()).expect("tick json")).expect("line")
    }

    fn submission(port: u16) -> Submission<'static> {
        let project: &'static Path = Path::new("/unused/project");
        let configuration: &'static Path = Path::new("/unused/config");
        Submission::new(HttpClient::new(port), project, configuration, false)
    }

    /// A recording peer; it drops /ticks requests without answering when `drop_ticks`.
    fn peer(drop_ticks: bool) -> (u16, Arc<Mutex<Vec<String>>>) {
        let listener = tiny_http::Server::http("127.0.0.1:0").expect("bind recording peer");
        let port = listener.server_addr().to_ip().expect("TCP peer").port();
        let seen: Arc<Mutex<Vec<String>>> = Arc::default();
        let record = Arc::clone(&seen);
        std::thread::spawn(move || {
            for request in listener.incoming_requests() {
                record.lock().expect("peer record").push(format!(
                    "{} {}",
                    request.method(),
                    request.url()
                ));
                if drop_ticks && request.url() == "/ticks" {
                    drop(request);
                    continue;
                }
                let status = if request.url() == "/ticks" { 422 } else { 200 };
                let _ = request.respond(
                    tiny_http::Response::from_string(
                        serde_json::json!({"code":"invalid_configuration"}).to_string(),
                    )
                    .with_status_code(status),
                );
            }
        });
        (port, seen)
    }

    fn cancels(seen: &Arc<Mutex<Vec<String>>>) -> usize {
        seen.lock()
            .expect("peer record")
            .iter()
            .filter(|request| *request == "POST /cancel")
            .count()
    }

    fn configuration_space(content: &str) -> (tempfile::TempDir, std::path::PathBuf) {
        let directory = tempfile::tempdir().expect("owned configuration space");
        let project = directory.path().join("project");
        std::fs::create_dir(&project).expect("create project directory");
        let configuration = directory.path().join("timeline.toml");
        std::fs::write(&configuration, content).expect("write configuration");
        (directory, configuration)
    }

    fn execute_configuration(content: &str) -> Result<(), String> {
        let (_directory, configuration) = configuration_space(content);
        Submission::new(
            HttpClient::new(1),
            Path::new("/unused/project"),
            &configuration,
            false,
        )
        .execute()
        .map_err(|cause| cause.to_string())
    }

    fn rejection_evidence(
        submission: &Submission<'_>,
        seen: &Arc<Mutex<Vec<String>>>,
    ) -> (bool, usize) {
        let message = match submission.stream_ticks("/cancel", "/ticks", vec![line()]) {
            Ok(()) => panic!("the rejected stream must fail; observed success"),
            Err(cause) => cause.to_string(),
        };
        (
            message.contains("tick streaming failed (422)"),
            cancels(seen),
        )
    }

    #[test]
    fn rejects_nonfinite_tick_frames_before_any_submission() {
        assert_eq!(
            execute_configuration(NONFINITE_SCENARIO),
            Err("timeline ticks must be finite numbers".to_owned()),
            "a nonfinite tick frame must fail before admission and any client contact"
        );
    }

    #[test]
    fn cancels_the_admitted_job_when_the_server_rejects_the_stream() {
        let (port, seen) = peer(false);
        assert_eq!(
            rejection_evidence(&submission(port), &seen),
            (true, 1),
            "a rejected stream must cancel the admitted job exactly once and report the failure"
        );
    }

    #[test]
    fn cancels_the_admitted_job_when_the_stream_transport_fails() {
        let (port, seen) = peer(true);
        let outcome = submission(port).stream_ticks("/cancel", "/ticks", vec![line()]);
        assert_eq!(
            (outcome.is_err(), cancels(&seen)),
            (true, 1),
            "a transport failure after admission must still cancel the admitted job"
        );
    }

    #[test]
    fn rejects_a_timeline_configuration_without_ticks_before_any_submission() {
        assert_eq!(
            execute_configuration(TICKLESS_SCENARIO),
            Err("timeline configurations require a [[ticks]] array".to_owned()),
            "a timeline configuration without [[ticks]] must fail before contacting a service"
        );
    }
}
