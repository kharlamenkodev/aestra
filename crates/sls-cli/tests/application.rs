//! Shutdown failure contract against a controlled real HTTP service.
use serde_json::json;
use sls_cli::{Application, CommandLine, Execution, Invocation};
use sls_server::{Failure, ServiceRecord};
use std::path::PathBuf;

trait Observation {
    fn fails(&self) -> Result<bool, Failure>;
}
struct RejectedShutdown;
impl Observation for RejectedShutdown {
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
        let thread = std::thread::spawn(move || -> Result<(), Failure> {
            for request in serving.incoming_requests() {
                let (status, body) = if request.url() == "/v1/health" {
                    (200, json!({"status":"ready","server_id":id}))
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
        let action = CommandLine::new(vec!["sls", "server", "shutdown"]).action()?;
        let result = Application::new(
            action,
            runtime.path().to_owned(),
            Some(runtime.path().to_owned()),
            PathBuf::from("unused"),
        )
        .execute();
        Ok(result.is_err())
    }
}

#[test]
fn reports_shutdown_rejections() {
    assert!(
        RejectedShutdown.fails().expect("observe rejected shutdown"),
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
