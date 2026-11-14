use serde_json::{Value, json};
use sls_server::{
    Exchange, Failure, HttpClient, HttpService, Registration, Service, ServiceRecord,
};
use std::io::Write;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;
use std::time::Duration;

pub trait Observation {
    fn observe(&self) -> Result<Value, Failure>;
}

pub struct ApiCase<'a> {
    scenario: &'a str,
}

impl<'a> ApiCase<'a> {
    pub fn new(scenario: &'a str) -> Self {
        Self { scenario }
    }
}

impl Observation for ApiCase<'_> {
    fn observe(&self) -> Result<Value, Failure> {
        let runtime = tempfile::Builder::new()
            .prefix("sls HTTP runtime ")
            .tempdir()?;
        let old = runtime
            .path()
            .join("projects-c3a7c8a5-fbd6-40db-b3ec-08498b2686dc");
        if self.scenario == "artifacts" {
            std::fs::create_dir(&old)?;
            std::fs::write(old.join("unfinished"), "partial")?;
            std::fs::write(runtime.path().join("server.pending"), "partial")?;
            std::fs::create_dir(runtime.path().join("projects-unowned"))?;
        }
        let path = runtime.path().to_owned();
        let (sender, receiver) = mpsc::channel();
        let thread =
            std::thread::spawn(move || HttpService::new(&path).serve(&mut Readiness::new(sender)));
        let server = OwnedServer::new(runtime, thread, receiver);
        let record = server.record()?;
        let client = HttpClient::new(record.port);
        match self.scenario {
            "artifacts" => {
                return Ok(
                    json!({"old_boot":old.exists(),"pending":server.directory.path().join("server.pending").exists(),"unowned":server.directory.path().join("projects-unowned").exists()}),
                );
            }
            "abort" => {
                use std::io::{BufRead, Write};
                let mut stream = std::net::TcpStream::connect(("127.0.0.1", record.port))?;
                stream.set_read_timeout(Some(Duration::from_millis(50)))?;
                stream.set_write_timeout(Some(Duration::from_millis(50)))?;
                write!(
                    stream,
                    "POST /v1/projects HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Type: application/json\r\nContent-Length: 2\r\nExpect: 100-continue\r\n\r\n",
                    record.port
                )?;
                let mut stream = std::io::BufReader::new(stream);
                let mut interim = String::new();
                loop {
                    let mut line = String::new();
                    stream.read_line(&mut line)?;
                    interim.push_str(&line);
                    if line == "\r\n" {
                        break;
                    }
                    if line.is_empty() {
                        return Err("server closed before 100-continue".into());
                    }
                }
                if !interim.starts_with("HTTP/1.1 100 Continue") {
                    return Err(format!("request not admitted to body reading: {interim}").into());
                }
                rustix::net::sockopt::set_socket_linger(stream.get_ref(), Some(Duration::ZERO))?;
                drop(stream);
                let (status, health) = client.exchange("GET", "/v1/health", None)?;
                std::fs::write(
                    server.directory.path().join("selected.json"),
                    serde_json::to_vec(&record)?,
                )?;
                let retained =
                    sls_server::Discovery::new(&server.directory.path().join("selected.json"))
                        .live_record()?;
                return Ok(
                    json!({"status":status,"same_boot":health["server_id"] == record.server_id.to_string(),"reusable":retained == Some(record)}),
                );
            }
            "mismatch" => {
                use sls_server::{Discovery, Registration};
                let path = server.directory.path().join("other.json");
                std::fs::write(
                    &path,
                    serde_json::to_vec(&ServiceRecord {
                        api_major: 1,
                        pid: None,
                        port: record.port,
                        server_id: uuid::Uuid::new_v4(),
                    })?,
                )?;
                return Ok(json!(Discovery::new(&path).is_live()?));
            }
            "health" => return Ok(client.exchange("GET", "/v1/health", None)?.1["status"].clone()),
            "features" => {
                return Ok(client.exchange("GET", "/v1/server", None)?.1["features"].clone());
            }
            "openapi" => {
                return Ok(client.exchange("GET", "/v1/openapi.json", None)?.1["openapi"].clone());
            }
            "unknown" => {
                return Problem::new(
                    &client,
                    "GET",
                    "/v1/projects/548c5917-a38c-4d32-9021-acb85c01735d",
                    None,
                )
                .observe();
            }
            "unknown-project-route" => {
                return Problem::new(
                    &client,
                    "GET",
                    "/v1/projects/66f81278-9445-43ca-a3c0-df3778426bb7/jobs/pretend",
                    None,
                )
                .observe();
            }
            "route" => return Problem::new(&client, "GET", "/v1/nothing", None).observe(),
            "relative" => {
                return Problem::new(
                    &client,
                    "POST",
                    "/v1/projects",
                    Some(json!({"root":"relative"})),
                )
                .observe();
            }
            "missing" => {
                return Problem::new(
                    &client,
                    "POST",
                    "/v1/projects",
                    Some(json!({"root":server.directory.path().join("missing")})),
                )
                .observe();
            }
            "fields" => {
                return Problem::new(
                    &client,
                    "POST",
                    "/v1/projects",
                    Some(json!({"root":"/","extra":1})),
                )
                .observe();
            }
            "action" => {
                return Problem::new(
                    &client,
                    "POST",
                    "/v1/server/shutdown",
                    Some(json!({"force":true})),
                )
                .observe();
            }
            "content-type" | "json" | "size" | "request-id" | "host" => {
                return RawRequest::new(record.port, self.scenario).observe();
            }
            _ => {}
        }
        let root = server.directory.path().join("project");
        std::fs::create_dir(&root)?;
        if self.scenario == "pending" {
            let store = server
                .directory
                .path()
                .join(format!("projects-{}", record.server_id));
            std::fs::write(store.join("abandoned.pending"), "{")?;
        }
        let (_, project) = client.exchange("POST", "/v1/projects", Some(&json!({"root":root})))?;
        let path = format!(
            "/v1/projects/{}",
            project["id"].as_str().ok_or("project id missing")?
        );
        match self.scenario {
            "pending" => {
                let (status, reopened) =
                    client.exchange("POST", "/v1/projects", Some(&json!({"root":root})))?;
                Ok(json!({"status":status,"same":reopened == project}))
            }
            "reopen" => {
                let (status, reopened) = client.exchange(
                    "POST",
                    "/v1/projects",
                    Some(&json!({"root":root.join(".")})),
                )?;
                Ok(json!({"status":status,"same":project == reopened}))
            }
            "project" => Ok(json!(client.exchange("GET", &path, None)?.1 == project)),
            "jobs" => Ok(client
                .exchange(
                    "GET",
                    &format!("{path}/jobs?limit=1000&state=queued&state=running"),
                    None,
                )?
                .1),
            "trailing" => Problem::new(&client, "GET", &format!("{path}/jobs/"), None).observe(),
            "unknown-job-route" => Problem::new(
                &client,
                "GET",
                &format!("{path}/jobs/not-a-route/anything"),
                None,
            )
            .observe(),
            "deferred-read" => Problem::new(
                &client,
                "GET",
                &format!("{path}/jobs/85d6edfb-d321-4bc0-850a-018d22f1bd39"),
                None,
            )
            .observe(),
            "deferred-cancel" => Problem::new(
                &client,
                "POST",
                &format!("{path}/jobs/85d6edfb-d321-4bc0-850a-018d22f1bd39/cancel"),
                Some(json!({})),
            )
            .observe(),
            "deferred-result" => Problem::new(
                &client,
                "GET",
                &format!("{path}/jobs/85d6edfb-d321-4bc0-850a-018d22f1bd39/result"),
                None,
            )
            .observe(),
            "unknown-action" => Problem::new(
                &client,
                "GET",
                &format!("{path}/jobs/85d6edfb-d321-4bc0-850a-018d22f1bd39/pretend"),
                None,
            )
            .observe(),
            "submission" => {
                Problem::new(&client, "POST", &format!("{path}/jobs"), Some(json!({}))).observe()
            }
            "limit" => {
                Problem::new(&client, "GET", &format!("{path}/jobs?limit=0"), None).observe()
            }
            "cursor" => Problem::new(
                &client,
                "GET",
                &format!("{path}/jobs?cursor=obsolete"),
                None,
            )
            .observe(),
            "query" => Problem::new(&client, "GET", &format!("{path}/jobs?limit"), None).observe(),
            "query-name" => {
                Problem::new(&client, "GET", &format!("{path}/jobs?unexpected=1"), None).observe()
            }
            _ => Err("unknown HTTP scenario".into()),
        }
    }
}

struct Readiness {
    sender: Sender<Vec<u8>>,
}

impl Readiness {
    fn new(sender: Sender<Vec<u8>>) -> Self {
        Self { sender }
    }
}

impl Write for Readiness {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.sender
            .send(bytes.to_vec())
            .map_err(std::io::Error::other)?;
        Ok(bytes.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

struct OwnedServer {
    directory: tempfile::TempDir,
    thread: Option<JoinHandle<Result<(), Failure>>>,
    readiness: Receiver<Vec<u8>>,
}

impl OwnedServer {
    fn new(
        directory: tempfile::TempDir,
        thread: JoinHandle<Result<(), Failure>>,
        readiness: Receiver<Vec<u8>>,
    ) -> Self {
        Self {
            directory,
            thread: Some(thread),
            readiness,
        }
    }
}

trait Boot {
    fn record(&self) -> Result<ServiceRecord, Failure>;
}

impl Boot for OwnedServer {
    fn record(&self) -> Result<ServiceRecord, Failure> {
        Ok(serde_json::from_slice(
            &self.readiness.recv_timeout(Duration::from_millis(50))?,
        )?)
    }
}

impl Drop for OwnedServer {
    fn drop(&mut self) {
        if let Ok(bytes) = std::fs::read(self.directory.path().join("server.json"))
            && let Ok(record) = serde_json::from_slice::<ServiceRecord>(&bytes)
        {
            let _ = HttpClient::new(record.port).exchange(
                "POST",
                "/v1/server/shutdown",
                Some(&json!({})),
            );
        }
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

struct Problem<'a> {
    client: &'a HttpClient,
    method: &'a str,
    path: &'a str,
    body: Option<Value>,
}

impl<'a> Problem<'a> {
    fn new(client: &'a HttpClient, method: &'a str, path: &'a str, body: Option<Value>) -> Self {
        Self {
            client,
            method,
            path,
            body,
        }
    }
}

impl Observation for Problem<'_> {
    fn observe(&self) -> Result<Value, Failure> {
        let (status, body) = self
            .client
            .exchange(self.method, self.path, self.body.as_ref())?;
        Ok(json!([status, body["code"]]))
    }
}

struct RawRequest<'a> {
    port: u16,
    scenario: &'a str,
}

impl<'a> RawRequest<'a> {
    fn new(port: u16, scenario: &'a str) -> Self {
        Self { port, scenario }
    }
}

impl Observation for RawRequest<'_> {
    fn observe(&self) -> Result<Value, Failure> {
        let agent = ureq::Agent::config_builder()
            .proxy(None)
            .timeout_global(Some(Duration::from_millis(50)))
            .http_status_as_error(false)
            .build()
            .new_agent();
        let url = format!("http://127.0.0.1:{}/v1/projects", self.port);
        let mut response = match self.scenario {
            "host" => agent.get(url).header("Host", "untrusted.example").call()?,
            "content-type" => agent
                .post(url)
                .header("Content-Type", "text/plain")
                .send("{}")?,
            "json" => agent
                .post(url)
                .header("Content-Type", "application/json")
                .send("{")?,
            "size" => agent
                .post(url)
                .header("Content-Type", "application/json")
                .send(" ".repeat(65537))?,
            _ => agent
                .get(format!("http://127.0.0.1:{}/absent", self.port))
                .call()?,
        };
        let status = response.status().as_u16();
        let id = response
            .headers()
            .get("X-Request-Id")
            .ok_or("request header missing")?
            .to_str()?
            .to_owned();
        let media = response
            .headers()
            .get("Content-Type")
            .ok_or("media type missing")?
            .to_str()?
            .to_owned();
        let body: Value = response.body_mut().read_json()?;
        if self.scenario == "request-id" {
            Ok(json!(
                body["request_id"] == id
                    && uuid::Uuid::parse_str(&id).is_ok()
                    && media == "application/problem+json"
            ))
        } else {
            Ok(json!([status, body["code"]]))
        }
    }
}
