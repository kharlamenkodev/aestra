pub(crate) mod resources;
pub(crate) mod scenario;
use endpoints::terminal::{TerminalJob, TerminalObservation};
mod session;
pub(crate) mod space;
use resources::{Boot, OwnedServer, Readiness};
use space::{RuntimeSpace, TemporaryStorage};
pub mod endpoints;
use serde_json::{Value, json};
use sls_server::{
    Exchange, Failure, HttpClient, HttpService, Registration, Service, ServiceRecord,
};
use std::sync::mpsc;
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
        let runtime = RuntimeSpace::new("sls HTTP runtime ").directory()?;
        let old = runtime
            .path()
            .join("projects-c3a7c8a5-fbd6-40db-b3ec-08498b2686dc");
        if self.scenario == "artifacts" {
            std::fs::create_dir(&old)?;
            std::fs::write(old.join("5f5512a4-d7c9-49bb-924f-ae15b0daf989"), "partial")?;
            std::fs::write(runtime.path().join("server.pending"), "partial")?;
            std::fs::create_dir(runtime.path().join("projects-unowned"))?;
        }
        let runtime_path = runtime.path().to_owned();
        let service_path = runtime_path.clone();
        let home = tempfile::tempdir()?;
        let home_path = home.path().to_owned();
        let (sender, receiver) = mpsc::channel();
        let thread = std::thread::spawn(move || {
            HttpService::new(&service_path, &sls_ui::StaticAssets, &home_path)
                .serve(&mut Readiness::new(sender))
        });
        let server = OwnedServer::new(runtime, home, thread, receiver);
        let record = server.record()?;
        let client = HttpClient::new(record.port);
        match self.scenario {
            "artifacts" => {
                return Ok(
                    json!({"old_boot":old.exists(),"pending":runtime_path.join("server.pending").exists(),"unowned":runtime_path.join("projects-unowned").exists()}),
                );
            }
            "abort" => {
                use std::io::{BufRead, Write};
                let mut stream = std::net::TcpStream::connect(("127.0.0.1", record.port))?;
                stream.set_read_timeout(Some(Duration::from_secs(30)))?;
                stream.set_write_timeout(Some(Duration::from_secs(30)))?;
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
                    runtime_path.join("selected.json"),
                    serde_json::to_vec(&record)?,
                )?;
                let retained = sls_server::Discovery::new(&runtime_path.join("selected.json"))
                    .live_record()?;
                return Ok(
                    json!({"status":status,"same_boot":health["server_id"] == record.server_id.to_string(),"reusable":retained == Some(record)}),
                );
            }
            "mismatch" => {
                use sls_server::{Discovery, Registration};
                let path = runtime_path.join("other.json");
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
            "capabilities" => return Ok(client.exchange("GET", "/v1/server", None)?.1),
            "server-schema" => return Ok(client.exchange("GET", "/v1/openapi.json", None)?.1["components"]["schemas"]["Server"].clone()),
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
                    Some(json!({"root":runtime_path.join("missing")})),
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
            "content-type" | "json" | "size" | "request-id" | "host" | "response-length" => {
                return RawRequest::new(record.port, self.scenario).observe();
            }
            _ => {}
        }
        let root = runtime_path.join("project");
        std::fs::create_dir(&root)?;
        if self.scenario == "pending" {
            let store = runtime_path.join(format!("projects-{}", record.server_id));
            std::fs::write(
                store.join("a9466f94-2bab-472f-baba-324e13fb5822.pending"),
                "{",
            )?;
        }
        let (_, project) = client.exchange("POST", "/v1/projects", Some(&json!({"root":root})))?;
        let path = format!(
            "/v1/projects/{}",
            project["id"].as_str().ok_or("project id missing")?
        );
        if matches!(self.scenario, "element-storage" | "element-list-storage") {
            std::fs::remove_dir(root.join(".sls/jobs"))?;
            std::fs::write(root.join(".sls/jobs"), "blocks job storage")?;
        }
        if self.scenario == "element-pending" {
            let jobs = root.join(".sls/jobs");
            std::fs::create_dir_all(&jobs)?;
            std::fs::write(
                jobs.join("a9466f94-2bab-472f-baba-324e13fb5822.pending"),
                "{",
            )?;
        }
        if self.scenario.starts_with("element-") {
            return ElementCase::new(&client, record.port, &format!("{path}/jobs"), self.scenario)
                .observe();
        }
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
            .timeout_global(Some(Duration::from_secs(30)))
            .http_status_as_error(false)
            .build()
            .new_agent();
        let endpoint = if self.scenario == "response-length" {
            "/v1/openapi.json"
        } else {
            "/v1/projects"
        };
        let url = format!("http://127.0.0.1:{}{endpoint}", self.port);
        let mut response = match self.scenario {
            "response-length" => agent.get(url).call()?,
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
        if self.scenario == "response-length" {
            let declared = response
                .headers()
                .get("Content-Length")
                .and_then(|header| header.to_str().ok())
                .and_then(|text| text.parse::<usize>().ok());
            let bytes = response.body_mut().read_to_vec()?;
            return Ok(json!({"content_length":declared,"body_bytes":bytes.len()}));
        }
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

struct ElementCase<'a> {
    client: &'a HttpClient,
    port: u16,
    path: &'a str,
    scenario: &'a str,
}
impl<'a> ElementCase<'a> {
    fn new(client: &'a HttpClient, port: u16, path: &'a str, scenario: &'a str) -> Self {
        Self {
            client,
            port,
            path,
            scenario,
        }
    }
}
impl Observation for ElementCase<'_> {
    fn observe(&self) -> Result<Value, Failure> {
        let mut configuration = json!({"schema_version":1,"kind":"antenna.element.evaluate",
            "model":{"id":"3gpp-element"},"direction":{"zenith_deg":122.5,"azimuth_deg":32.5}});
        match self.scenario {
            "element-model" => configuration["model"]["id"] = json!("other"),
            "element-revision" => configuration["model"]["revision"] = json!("future"),
            "element-schema" => configuration["schema_version"] = json!(2),
            "element-sweep" => configuration["kind"] = json!("antenna.element.sweep"),
            "element-array" => configuration["array"] = json!({"rows":4}),
            "element-range" | "element-failed-result" => {
                configuration["direction"]["zenith_deg"] = json!(-1)
            }
            "element-parameters" => {
                configuration["element_parameters"] = json!({
                "horizontal_3db_beamwidth_deg":60,"vertical_3db_beamwidth_deg":30,
                "peak_gain_dbi":7,"maximum_attenuation_db":27,"vertical_sidelobe_attenuation_db":12})
            }
            _ => {}
        }
        if self.scenario == "element-abort" {
            use std::io::{BufRead, Write};
            let mut stream = std::net::TcpStream::connect(("127.0.0.1", self.port))?;
            stream.set_read_timeout(Some(Duration::from_secs(30)))?;
            stream.set_write_timeout(Some(Duration::from_secs(30)))?;
            let body = serde_json::to_vec(&json!({"configuration":configuration}))?;
            write!(
                stream,
                "POST {} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nExpect: 100-continue\r\n\r\n",
                self.path,
                self.port,
                body.len()
            )?;
            let mut reader = std::io::BufReader::new(stream);
            let mut line = String::new();
            reader.read_line(&mut line)?;
            if !line.starts_with("HTTP/1.1 100 Continue") {
                return Err(format!("body not admitted: {line}").into());
            }
            loop {
                let mut header = String::new();
                reader.read_line(&mut header)?;
                if header == "\r\n" {
                    break;
                }
                if header.is_empty() {
                    return Err("peer closed within interim admission response".into());
                }
            }
            reader.get_mut().write_all(&body)?;
            reader.get_mut().flush()?;
            let mut admission = String::new();
            reader.read_line(&mut admission)?;
            if !admission.starts_with("HTTP/1.1 202 Accepted") {
                return Err(format!("job was not admitted before disconnect: {admission}").into());
            }
            rustix::net::sockopt::set_socket_linger(reader.get_ref(), Some(Duration::ZERO))?;
            drop(reader);
            let (_, page) = self.client.exchange("GET", self.path, None)?;
            let id = page["items"][0]["id"]
                .as_str()
                .ok_or("disconnected job missing")?;
            let terminal =
                TerminalJob::new(self.client, &format!("{}/{id}", self.path)).terminal()?;
            return Ok(json!([terminal["state"], terminal["result"]["gain_dbi"]]));
        }
        if self.scenario == "element-list-storage" {
            let (status, problem) = self.client.exchange("GET", self.path, None)?;
            return Ok(json!([status, problem["code"]]));
        }
        let project_id = self
            .path
            .split('/')
            .nth(3)
            .ok_or("project route ID missing")?;
        let admission_path = if self.scenario == "element-canonical" {
            self.path.replace(project_id, &project_id.to_uppercase())
        } else {
            self.path.to_owned()
        };
        let (status, admitted) = self.client.exchange(
            "POST",
            &admission_path,
            Some(&json!({"configuration":configuration})),
        )?;
        if status != 202 {
            return Ok(json!([status, admitted["code"]]));
        }
        if self.scenario == "element-admission" {
            return Ok(json!([status, admitted["state"], admitted["progress"]]));
        }
        let id = admitted["id"].as_str().ok_or("admitted job ID missing")?;
        let path = format!("{}/{id}", self.path);
        let job = TerminalJob::new(self.client, &path).terminal()?;
        if self.scenario == "element-range" {
            return Ok(json!([
                job["state"],
                job["error"]["code"],
                job.get("result").is_none()
            ]));
        }
        if self.scenario == "element-failed-result" {
            let (status, problem) = self
                .client
                .exchange("GET", &format!("{path}/result"), None)?;
            return Ok(json!([status, problem["code"]]));
        }
        let result = job["result"].clone();
        if matches!(
            self.scenario,
            "element-result" | "element-canonical" | "element-pending"
        ) {
            return Ok(result);
        }
        if self.scenario == "element-equivalence" {
            return Ok(json!({"observed":result["gain_dbi"],"expected":2.0}));
        }
        if self.scenario == "element-parameters" {
            return Ok(job["configuration"]["element_parameters"].clone());
        }
        if self.scenario == "element-isolation" {
            let other = RuntimeSpace::new("sls isolated HTTP project ").directory()?;
            let (_, project) = self.client.exchange(
                "POST",
                "/v1/projects",
                Some(&json!({"root":other.path()})),
            )?;
            let other_id = project["id"].as_str().ok_or("other project ID missing")?;
            let (status, problem) =
                self.client
                    .exchange("GET", &format!("/v1/projects/{other_id}/jobs/{id}"), None)?;
            return Ok(json!([status, problem["code"]]));
        }
        if self.scenario == "element-reproduce" {
            let (_, repeat) = self.client.exchange(
                "POST",
                self.path,
                Some(&json!({"configuration":job["configuration"]})),
            )?;
            let repeat_id = repeat["id"].as_str().ok_or("repeat job ID missing")?;
            let repeated =
                TerminalJob::new(self.client, &format!("{}/{repeat_id}", self.path)).terminal()?;
            return Ok(
                json!({"configuration":job["configuration"] == repeated["configuration"],
                "provenance":job["provenance"] == repeated["provenance"],"result":job["result"] == repeated["result"]}),
            );
        }
        if self.scenario == "element-snapshot" {
            return Ok(job["configuration"].clone());
        }
        if self.scenario == "element-filter" {
            return Ok(self
                .client
                .exchange("GET", &format!("{}?state=failed", self.path), None)?
                .1);
        }
        if self.scenario == "element-pages" {
            self.client.exchange(
                "POST",
                self.path,
                Some(&json!({"configuration":configuration})),
            )?;
            let (_, first) =
                self.client
                    .exchange("GET", &format!("{}?limit=1", self.path), None)?;
            let cursor = first["next_cursor"].as_str().ok_or("page cursor missing")?;
            let (_, second) = self.client.exchange(
                "GET",
                &format!("{}?limit=1&cursor={cursor}", self.path),
                None,
            )?;
            return Ok(
                json!({"first":first["items"].as_array().map(Vec::len),"second":second["items"].as_array().map(Vec::len),"distinct":first["items"][0]["id"] != second["items"][0]["id"],"end":second["next_cursor"].is_null()}),
            );
        }
        Err("unknown element scenario".into())
    }
}

pub mod oriented;
