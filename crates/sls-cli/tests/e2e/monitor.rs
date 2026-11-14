use super::support::{Launch, Process, ProcessResult};
use serde_json::{Value, json};
use sls_server::{Failure, ServiceRecord};

pub struct RemoteMonitor {
    page: Value,
    next_page: Option<(u16, Value)>,
}
impl RemoteMonitor {
    pub fn new(page: Value) -> Self {
        Self::with_next(page, None)
    }
    pub fn with_next(page: Value, next_page: Option<(u16, Value)>) -> Self {
        Self { page, next_page }
    }
}
pub trait MonitorObservation {
    fn row(&self) -> Result<Option<String>, Failure>;
    fn exit(&self) -> Result<i32, Failure>;
}
impl RemoteMonitor {
    fn observation(&self, row: bool) -> Result<(i32, Option<String>), Failure> {
        let directory = tempfile::tempdir()?;
        let server = tiny_http::Server::http("127.0.0.1:0")?;
        let record = ServiceRecord {
            api_major: 1,
            pid: None,
            port: server.server_addr().to_ip().ok_or("TCP peer")?.port(),
            server_id: uuid::Uuid::new_v4(),
        };
        std::fs::write(
            directory.path().join("server.json"),
            serde_json::to_vec(&record)?,
        )?;
        let server = std::sync::Arc::new(server);
        let serving = server.clone();
        let page = self.page.clone();
        let next_page = self.next_page.clone();
        let root = directory.path().to_owned();
        let thread = std::thread::spawn(move || -> Result<(), Failure> {
            for request in serving.incoming_requests() {
                let mut status = 200;
                let body = match request.url() {
                    "/v1/health" => json!({"status":"ready","server_id":record.server_id}),
                    "/v1/projects" => {
                        json!({"id":"df577ef8-51ba-4775-8db2-eb7f18810245","root":root,"created_at":"2026-01-01T00:00:00Z"})
                    }
                    "/v1/projects/df577ef8-51ba-4775-8db2-eb7f18810245/jobs" => page.clone(),
                    url if url.starts_with(
                        "/v1/projects/df577ef8-51ba-4775-8db2-eb7f18810245/jobs?cursor=",
                    ) =>
                    {
                        let (code, body) =
                            next_page.as_ref().ok_or("unexpected follow-up job page")?;
                        status = *code;
                        body.clone()
                    }
                    _ => return Err("monitor used an undocumented endpoint".into()),
                };
                request.respond(
                    tiny_http::Response::from_string(serde_json::to_string(&body)?)
                        .with_status_code(status),
                )?;
            }
            Ok(())
        });
        let _endpoint = Endpoint::new(server, Some(thread));
        let process = Process::new(directory.path(), directory.path(), &[]).launch()?;
        if row {
            let view = process.view()?;
            process.close()?;
            Ok((
                0,
                view.lines()
                    .find(|line| line.starts_with("3250b235-"))
                    .map(str::to_owned),
            ))
        } else {
            Ok((process.exit()?, None))
        }
    }
}
impl MonitorObservation for RemoteMonitor {
    fn row(&self) -> Result<Option<String>, Failure> {
        Ok(self.observation(true)?.1)
    }
    fn exit(&self) -> Result<i32, Failure> {
        Ok(self.observation(false)?.0)
    }
}
struct Endpoint {
    server: std::sync::Arc<tiny_http::Server>,
    thread: Option<std::thread::JoinHandle<Result<(), Failure>>>,
}
impl Endpoint {
    fn new(
        server: std::sync::Arc<tiny_http::Server>,
        thread: Option<std::thread::JoinHandle<Result<(), Failure>>>,
    ) -> Self {
        Self { server, thread }
    }
}
impl Drop for Endpoint {
    fn drop(&mut self) {
        self.server.unblock();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}
