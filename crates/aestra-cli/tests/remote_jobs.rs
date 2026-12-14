//! Deep transport check: full Job records use the existing bounded data-read contract, including slow validation.
use aestra_cli::{JobState, Jobs, RemoteJobs};
use aestra_server::Failure;
use serde_json::{Value, json};
use std::time::Duration;

struct DelayedJob {
    delay: Duration,
    body: Value,
}
impl DelayedJob {
    fn new(delay: Duration, body: Value) -> Self {
        Self { delay, body }
    }
}
trait Observation {
    fn state(&self) -> Result<JobState, Failure>;
}
impl Observation for DelayedJob {
    fn state(&self) -> Result<JobState, Failure> {
        let server = tiny_http::Server::http("127.0.0.1:0")?;
        let port = server.server_addr().to_ip().ok_or("TCP responder")?.port();
        let body = serde_json::to_vec(&self.body)?;
        std::thread::scope(|scope| {
            let response = scope.spawn(|| -> Result<(), Failure> {
                let request = server
                    .recv_timeout(Duration::from_secs(5))?
                    .ok_or("full Job request did not arrive")?;
                if request.url() != "/v1/projects/project/jobs/job" {
                    return Err("unexpected full Job request path".into());
                }
                // Deliberate response latency reproduces expensive terminal CSV validation.
                std::thread::sleep(self.delay);
                request.respond(tiny_http::Response::from_data(body))?;
                Ok(())
            });
            let observed = RemoteJobs::new(port).job("project", "job");
            let served = response.join().map_err(|_| "Job responder panicked")?;
            let job = observed?;
            served?;
            Ok(job.state)
        })
    }
}

#[test]
fn reads_a_full_job_when_validation_exceeds_the_probe_deadline() {
    assert_eq!(
        DelayedJob::new(
            Duration::from_secs(2),
            json!({
                "id":"job", "state":"succeeded", "created_at":"2026-12-14T00:00:00Z",
                "progress":{"completed_points":1,"total_points":1}
            }),
        )
        .state()
        .expect("read the delayed full Job record"),
        JobState::Succeeded,
        "full Job reads must use the existing data-read budget rather than the interactive probe deadline",
    );
}
