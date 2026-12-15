pub(crate) mod resources;
pub(crate) mod scenario;
pub(crate) mod space;
use aestra_server::{
    Exchange, Failure, HttpClient, HttpService, Registration, Service, ServiceRecord,
};
use resources::{Boot, OwnedServer, Readiness};
use serde_json::{Value, json};
use space::{RuntimeSpace, TemporaryStorage};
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

/// One job polled to its terminal state through its public route; the
/// thirty-second exchange budget is per request, so polling simply retries
/// until a committed scenario (tens of thousands of ticks in an unoptimized
/// test build) reaches a terminal state or the four-minute budget elapses.
struct TerminalJob<'a> {
    client: &'a HttpClient,
    path: String,
}
impl<'a> TerminalJob<'a> {
    fn new(client: &'a HttpClient, path: String) -> Self {
        Self { client, path }
    }
    /// The terminal job record; a non-200 inspection fails diagnostically.
    fn record(&self) -> Result<Value, Failure> {
        for _ in 0..960 {
            let (status, job) = self.client.exchange("GET", &self.path, None)?;
            if status != 200 {
                return Err(format!("job inspection {status}: {job}").into());
            }
            if !matches!(job["state"].as_str(), Some("queued" | "running")) {
                return Ok(job);
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        Err("terminal deadline exhausted".into())
    }
}

impl Observation for ApiCase<'_> {
    fn observe(&self) -> Result<Value, Failure> {
        let runtime = RuntimeSpace::new("aestra HTTP runtime ").directory()?;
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
            HttpService::new(&service_path, &home_path).serve(&mut Readiness::new(sender))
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
                let retained = aestra_server::Discovery::new(&runtime_path.join("selected.json"))
                    .live_record()?;
                return Ok(
                    json!({"status":status,"same_boot":health["server_id"] == record.server_id.to_string(),"reusable":retained == Some(record)}),
                );
            }
            "mismatch" => {
                use aestra_server::{Discovery, Registration};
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
            "operations" => {
                return Ok(client.exchange("GET", "/v1/openapi.json", None)?.1["paths"].clone());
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
            "retired-upload" => {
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
        if self.scenario == "scenario-storage" {
            std::fs::remove_dir(root.join(".aestra/jobs"))?;
            std::fs::write(root.join(".aestra/jobs"), "blocks job storage")?;
            let (launch_status, launch_problem) = client.exchange(
                "POST",
                &format!("{path}/scenarios/move-away/jobs"),
                Some(&json!({})),
            )?;
            let (list_status, list_problem) =
                client.exchange("GET", &format!("{path}/jobs"), None)?;
            return Ok(json!([
                [launch_status, launch_problem["code"]],
                [list_status, list_problem["code"]]
            ]));
        }
        if self.scenario == "scenario-pending" {
            let jobs = root.join(".aestra/jobs");
            std::fs::create_dir_all(&jobs)?;
            std::fs::write(
                jobs.join("a9466f94-2bab-472f-baba-324e13fb5822.pending"),
                "{",
            )?;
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
            "retired-admission" => {
                let mut outcomes = Vec::new();
                for configuration in retired_configurations() {
                    let observed = Problem::new(
                        &client,
                        "POST",
                        &format!("{path}/jobs"),
                        Some(json!({"configuration":configuration})),
                    )
                    .observe()?;
                    outcomes.push(observed);
                }
                let page = client.exchange("GET", &format!("{path}/jobs"), None)?.1;
                Ok(json!({"outcomes":outcomes,"page":page}))
            }
            "retired-malformed" => {
                // Retired paths answer the route problem before content-type,
                // JSON and project-identity checks.
                let agent = ureq::Agent::config_builder()
                    .proxy(None)
                    .timeout_global(Some(Duration::from_secs(30)))
                    .http_status_as_error(false)
                    .build()
                    .new_agent();
                let mut media_type = agent
                    .post(format!("http://127.0.0.1:{}{path}/jobs", record.port))
                    .header("Content-Type", "text/plain")
                    .send("{")?;
                let media_observed = json!([
                    media_type.status().as_u16(),
                    media_type.body_mut().read_json::<Value>()?["code"]
                ]);
                let mut malformed = agent
                    .post(format!("http://127.0.0.1:{}{path}/jobs", record.port))
                    .header("Content-Type", "application/json")
                    .send("{")?;
                let malformed_observed = json!([
                    malformed.status().as_u16(),
                    malformed.body_mut().read_json::<Value>()?["code"]
                ]);
                let unknown = Problem::new(
                    &client,
                    "POST",
                    "/v1/projects/66f81278-9445-43ca-a3c0-df3778426bb7/jobs",
                    Some(json!({})),
                )
                .observe()?;
                let upload = Problem::new(
                    &client,
                    "POST",
                    &format!("{path}/jobs/85d6edfb-d321-4bc0-850a-018d22f1bd39/ticks"),
                    Some(json!({})),
                )
                .observe()?;
                Ok(json!([media_observed, malformed_observed, unknown, upload]))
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
            "scenario-abort" => {
                use std::io::{BufRead, Write};
                let launch = format!("{path}/scenarios/move-away/jobs");
                let mut stream = std::net::TcpStream::connect(("127.0.0.1", record.port))?;
                stream.set_read_timeout(Some(Duration::from_secs(30)))?;
                stream.set_write_timeout(Some(Duration::from_secs(30)))?;
                write!(
                    stream,
                    "POST {} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nContent-Type: application/json\r\nContent-Length: 2\r\nExpect: 100-continue\r\n\r\n",
                    launch, record.port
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
                reader.get_mut().write_all(b"{}")?;
                reader.get_mut().flush()?;
                let mut admission = String::new();
                reader.read_line(&mut admission)?;
                if !admission.starts_with("HTTP/1.1 202 Accepted") {
                    return Err(
                        format!("job was not admitted before disconnect: {admission}").into(),
                    );
                }
                rustix::net::sockopt::set_socket_linger(reader.get_ref(), Some(Duration::ZERO))?;
                drop(reader);
                let (_, page) = client.exchange("GET", &format!("{path}/jobs"), None)?;
                let id = page["items"][0]["id"]
                    .as_str()
                    .ok_or("disconnected job missing")?
                    .to_owned();
                let job = TerminalJob::new(&client, format!("{path}/jobs/{id}")).record()?;
                Ok(json!([job["state"], job["result"]["rows"]]))
            }
            "scenario-canonical" => {
                let project_id = project["id"]
                    .as_str()
                    .ok_or("project ID missing")?
                    .to_uppercase();
                let (status, admitted) = client.exchange(
                    "POST",
                    &format!("/v1/projects/{project_id}/scenarios/move-away/jobs"),
                    Some(&json!({})),
                )?;
                if status != 202 {
                    return Ok(json!([status, admitted["code"]]));
                }
                let id = admitted["id"].as_str().ok_or("admitted ID missing")?;
                let job = TerminalJob::new(&client, format!("{path}/jobs/{id}")).record()?;
                Ok(json!(job["result"]["rows"].clone()))
            }
            "scenario-isolation" => {
                let (_, admitted) = client.exchange(
                    "POST",
                    &format!("{path}/scenarios/move-away/jobs"),
                    Some(&json!({})),
                )?;
                let id = admitted["id"].as_str().ok_or("admitted ID missing")?;
                let other = RuntimeSpace::new("aestra isolated HTTP project ").directory()?;
                let (_, other_project) =
                    client.exchange("POST", "/v1/projects", Some(&json!({"root":other.path()})))?;
                let other_id = other_project["id"]
                    .as_str()
                    .ok_or("other project ID missing")?;
                let (status, problem) =
                    client.exchange("GET", &format!("/v1/projects/{other_id}/jobs/{id}"), None)?;
                client.exchange(
                    "POST",
                    &format!("{path}/jobs/{id}/cancel"),
                    Some(&json!({})),
                )?;
                Ok(json!([status, problem["code"]]))
            }
            "scenario-pages" => {
                let mut ids = Vec::new();
                for _ in 0..2 {
                    let (_, admitted) = client.exchange(
                        "POST",
                        &format!("{path}/scenarios/move-away/jobs"),
                        Some(&json!({})),
                    )?;
                    ids.push(
                        admitted["id"]
                            .as_str()
                            .ok_or("admitted ID missing")?
                            .to_owned(),
                    );
                }
                let (_, first) = client.exchange("GET", &format!("{path}/jobs?limit=1"), None)?;
                let cursor = first["next_cursor"].as_str().ok_or("page cursor missing")?;
                let (_, second) = client.exchange(
                    "GET",
                    &format!("{path}/jobs?limit=1&cursor={cursor}"),
                    None,
                )?;
                for id in ids {
                    client.exchange(
                        "POST",
                        &format!("{path}/jobs/{id}/cancel"),
                        Some(&json!({})),
                    )?;
                }
                Ok(
                    json!({"first":first["items"].as_array().map(Vec::len),"second":second["items"].as_array().map(Vec::len),"distinct":first["items"][0]["id"] != second["items"][0]["id"],"end":second["next_cursor"].is_null()}),
                )
            }
            "scenario-filter" => {
                let (_, admitted) = client.exchange(
                    "POST",
                    &format!("{path}/scenarios/move-away/jobs"),
                    Some(&json!({})),
                )?;
                let id = admitted["id"].as_str().ok_or("admitted ID missing")?;
                let failed = client
                    .exchange("GET", &format!("{path}/jobs?state=failed"), None)?
                    .1;
                client.exchange(
                    "POST",
                    &format!("{path}/jobs/{id}/cancel"),
                    Some(&json!({})),
                )?;
                // Cancellation of an already running job is acknowledged
                // first and completes at the next cooperative boundary.
                let mut cancelled = 0;
                for _ in 0..240 {
                    let (_, page) =
                        client.exchange("GET", &format!("{path}/jobs?state=cancelled"), None)?;
                    cancelled = page["items"].as_array().map(Vec::len).unwrap_or(0);
                    if cancelled == 1 {
                        break;
                    }
                    std::thread::sleep(Duration::from_millis(250));
                }
                Ok(json!({"failed":failed,"cancelled":cancelled}))
            }
            "scenario-pending" => {
                let (_, admitted) = client.exchange(
                    "POST",
                    &format!("{path}/scenarios/move-away/jobs"),
                    Some(&json!({})),
                )?;
                let id = admitted["id"].as_str().ok_or("admitted ID missing")?;
                let job = TerminalJob::new(&client, format!("{path}/jobs/{id}")).record()?;
                Ok(json!(job["result"]["rows"].clone()))
            }
            _ => Err("unknown HTTP scenario".into()),
        }
    }
}

/// The formerly accepted request bodies of the retired configuration
/// admission, one per ingredient kind plus the timeline kind.
fn retired_configurations() -> Vec<Value> {
    vec![
        json!({"schema_version":1,"kind":"antenna.element.evaluate",
            "model":{"id":"3gpp-element"},"direction":{"zenith_deg":122.5,"azimuth_deg":32.5}}),
        json!({"schema_version":1,"kind":"antenna.endpoints.evaluate","model":{"id":"3gpp-element"},
            "direction":{"zenith_deg":90,"azimuth_deg":0},"gnb":{},"ue":{}}),
        json!({"schema_version":1,"kind":"antenna.array.evaluate","model":{"id":"3gpp-array"},
            "carrier_hz":3.5e9,"gnb":{"position_m":[0,0,0]},"ue":{"position_m":[100,0,0]}}),
        json!({"schema_version":1,"kind":"antenna.array.sweep","model":{"id":"3gpp-array"},
            "carrier_hz":599584916.0,"origin_m":[0.0,0.0,0.0],"distance_m":100.0,
            "grid":{"zenith":{"start_deg":90.0,"end_deg":90.0,"samples":1,"end":"included"},
                "azimuth":{"start_deg":-30.0,"end_deg":30.0,"samples":3,"end":"included"}},
            "gnb":{"panel":{"rows":1,"columns":2,"horizontal_spacing_wavelengths":0.5,"vertical_spacing_wavelengths":0.5},
                "steering":{"mode":"local-boresight"}},
            "ue":{"orientation":{"bearing_deg":180.0,"downtilt_deg":0.0,"slant_deg":0.0}}}),
        json!({"schema_version":1,"kind":"propagation.uma-los.evaluate",
            "model":{"id":"3gpp-uma-los"},"carrier":{"value":3.5,"unit":"GHz"},
            "geometry":{"representation":"horizontal","distance_m":35,"bs_height_m":25,"ut_height_m":1.5}}),
        json!({"schema_version":1,"kind":"link.uma-los.evaluate",
            "model":{"id":"uma-los-link-budget"},"carrier_hz":3.5e9,
            "gnb":{"position_m":[0,0,25]},"ue":{"position_m":[35,0,1.5]}}),
        json!({"schema_version":1,"kind":"link.uma-los.sweep",
            "model":{"id":"uma-los-link-budget"},"carrier_hz":3.5e9,
            "grid":{"start_m":35,"end_m":1000,"samples":2},
            "track":{"gnb_position_m":[0,0,25],"ue_height_m":1.5,"azimuth_deg":0},
            "gnb":{},"ue":{}}),
        json!({"schema_version":1,"kind":"link.uma-los.timeline",
            "model":{"id":"uma-los-link-budget"},"carrier_hz":3.5e9,
            "nodes":{"gnb":{"position_m":[0,0,25],
                "orientation":{"bearing_deg":0,"downtilt_deg":0,"slant_deg":0}},"ue":{}}}),
    ]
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
        if self.scenario == "retired-upload" {
            // The retired streaming probe: the original media type, the
            // declared tick count and one newline-terminated frame.
            let url = format!(
                "http://127.0.0.1:{}/v1/projects/66f81278-9445-43ca-a3c0-df3778426bb7/jobs/85d6edfb-d321-4bc0-850a-018d22f1bd39/ticks",
                self.port
            );
            let mut response = agent
                .post(url)
                .header("X-Tick-Count", "1")
                .header("Content-Type", "application/x-ndjson")
                .send("{\"ue\":{\"position_m\":[100.0,0.0,1.5],\"orientation\":{\"bearing_deg\":0.0,\"downtilt_deg\":0.0,\"slant_deg\":0.0}}}\n")?;
            let status = response.status().as_u16();
            let body: Value = response.body_mut().read_json()?;
            return Ok(json!([status, body["code"]]));
        }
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
