//! Application failure contracts against a controlled real HTTP service.
use serde_json::json;
use sls_cli::{Application, CommandLine, Execution, Invocation};
use sls_server::{Failure, ServiceRecord};
use std::path::PathBuf;

trait Observation {
    fn fails(&self) -> Result<bool, Failure>;
}
struct RejectedOperation<'a> {
    scenario: &'a str,
}
impl<'a> RejectedOperation<'a> {
    fn new(scenario: &'a str) -> Self {
        Self { scenario }
    }
}
impl Observation for RejectedOperation<'_> {
    fn fails(&self) -> Result<bool, Failure> {
        let runtime = tempfile::tempdir()?;
        let listener = tiny_http::Server::http("127.0.0.1:0")?;
        let listener = std::sync::Arc::new(listener);
        let serving = listener.clone();
        let port = listener.server_addr().to_ip().ok_or("TCP listener")?.port();
        let id = uuid::Uuid::new_v4();
        std::fs::write(
            runtime.path().join("server.json"),
            serde_json::to_vec(&ServiceRecord {
                api_major: 1,
                pid: None,
                port,
                server_id: id,
            })?,
        )?;
        let scenario = self.scenario.to_owned();
        let thread = std::thread::spawn(move || -> Result<(), Failure> {
            for request in serving
                .incoming_requests()
                .take(if scenario == "jobs" { 3 } else { 2 })
            {
                let (status, body) = if request.url() == "/v1/health" {
                    (200, json!({"status":"ready","server_id":id}))
                } else if scenario == "project" {
                    (422, json!({"code":"invalid_project_root"}))
                } else if scenario == "id" {
                    (200, json!({"root":"/"}))
                } else if scenario == "root" {
                    (200, json!({"id":id}))
                } else if scenario == "jobs" && request.url() == "/v1/projects" {
                    (200, json!({"id":id,"root":"/"}))
                } else {
                    (409, json!({"code":"unavailable"}))
                };
                request.respond(
                    tiny_http::Response::from_string(serde_json::to_string(&body)?)
                        .with_status_code(status),
                )?;
            }
            Ok(())
        });
        let _server = OwnedHttp::new(listener, thread);
        let action = CommandLine::new(if self.scenario == "shutdown" {
            vec!["sls", "server", "shutdown"]
        } else {
            vec!["sls"]
        })
        .action()?;
        let result = Application::new(
            action,
            runtime.path().to_owned(),
            PathBuf::from("unused"),
            runtime.path().to_owned(),
        )
        .execute();
        Ok(result.is_err())
    }
}

#[test]
fn reports_project_registration_rejection() {
    assert!(
        RejectedOperation::new("project")
            .fails()
            .expect("observe rejected project"),
        "the application must expose a server-side project selection failure"
    );
}
#[test]
fn reports_missing_project_ids() {
    assert!(
        RejectedOperation::new("id")
            .fails()
            .expect("observe incomplete project"),
        "a monitor must not invent a project identity from an invalid response"
    );
}
#[test]
fn reports_missing_canonical_project_roots() {
    assert!(
        RejectedOperation::new("root")
            .fails()
            .expect("observe incomplete project root"),
        "a monitor must not display an invented canonical root"
    );
}
#[test]
fn reports_job_list_rejections() {
    assert!(
        RejectedOperation::new("jobs")
            .fails()
            .expect("observe rejected job list"),
        "job-list failures must not become an empty successful monitor table"
    );
}
#[test]
fn reports_shutdown_rejections() {
    assert!(
        RejectedOperation::new("shutdown")
            .fails()
            .expect("observe rejected shutdown"),
        "shutdown must retain the server's failure rather than printing success"
    );
}

struct OwnedHttp {
    listener: std::sync::Arc<tiny_http::Server>,
    thread: Option<std::thread::JoinHandle<Result<(), Failure>>>,
}
impl OwnedHttp {
    fn new(
        listener: std::sync::Arc<tiny_http::Server>,
        thread: std::thread::JoinHandle<Result<(), Failure>>,
    ) -> Self {
        Self {
            listener,
            thread: Some(thread),
        }
    }
}
impl Drop for OwnedHttp {
    fn drop(&mut self) {
        self.listener.unblock();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
