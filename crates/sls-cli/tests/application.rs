//! Command execution contracts against a controlled real HTTP service.
use serde_json::{Value, json};
use sls_cli::{
    Application, CommandLine, Companion, Desktop, Eligibility, Execution, Headless, Invocation,
    Launch, Report,
};
use sls_server::{Exchange, Failure, HttpClient, HttpService, ServiceRecord};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

trait Observation {
    fn outcome(&self) -> Result<Outcome, Failure>;
}
struct RejectedShutdown;
impl Observation for RejectedShutdown {
    fn outcome(&self) -> Result<Outcome, Failure> {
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
        let server = OwnedHttp::new(listener, thread);
        let action = CommandLine::new(vec!["sls", "server", "shutdown"]).action()?;
        let result = Application::new(
            action,
            runtime.path().to_owned(),
            Some(runtime.path().to_owned()),
            PathBuf::from("unused"),
            Box::new(CapturedOutput::new(std::fs::File::create(
                runtime.path().join("command-output.txt"),
            )?)),
            Box::new(CapturedOutput::new(std::fs::File::create(
                runtime.path().join("command-errors.txt"),
            )?)),
            Box::new(Headless),
        )
        .execute();
        server.finish()?;
        Ok(result
            .map(|code| Outcome::Exit(i32::from(code)))
            .unwrap_or(Outcome::Failed))
    }
}

#[test]
fn reports_shutdown_rejections() {
    assert_eq!(
        RejectedShutdown
            .outcome()
            .expect("observe rejected shutdown"),
        Outcome::Failed,
        "shutdown must retain the server's failure rather than printing success"
    );
}

/// The internal tray entry point on a target without a native menu: it must
/// reject clearly without touching the network or starting anything.
#[cfg(not(target_os = "macos"))]
struct UnsupportedCompanion;

#[cfg(not(target_os = "macos"))]
impl Observation for UnsupportedCompanion {
    fn outcome(&self) -> Result<Outcome, Failure> {
        let runtime = tempfile::tempdir()?;
        let action = CommandLine::new(vec![
            "sls",
            "server",
            "tray",
            "1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e",
        ])
        .action()?;
        Ok(Application::new(
            action,
            runtime.path().to_owned(),
            Some(runtime.path().to_owned()),
            PathBuf::from("unused"),
            Box::new(CapturedOutput::new(std::fs::File::create(
                runtime.path().join("command-output.txt"),
            )?)),
            Box::new(CapturedOutput::new(std::fs::File::create(
                runtime.path().join("command-errors.txt"),
            )?)),
            Box::new(Headless),
        )
        .execute()
        .map(|code| Outcome::Exit(i32::from(code)))
        .unwrap_or(Outcome::Failed))
    }
}

#[cfg(not(target_os = "macos"))]
#[test]
fn rejects_the_tray_companion_on_unsupported_targets() {
    assert_eq!(
        UnsupportedCompanion
            .outcome()
            .expect("observe the unsupported companion"),
        Outcome::Failed,
        "the internal tray entry must reject unsupported targets without starting anything"
    );
}

/// One executed command's observable behavior: the requests the controlled
/// service received, the captured output streams, the bound listener port,
/// and the typed outcome.
struct CommandRun {
    requests: Vec<String>,
    stdout: String,
    stderr: String,
    port: u16,
    outcome: Outcome,
}

/// The observed execution result mapped into a test-owned category, so a
/// failure is asserted as the contracted category rather than by its
/// unspecified wording. Fixture setup failures stay on the `Failure` path of
/// `CommandExercise::run` and can never masquerade as this category.
#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    /// The command completed with this process exit code.
    Exit(i32),
    /// The command surfaced an operational failure.
    Failed,
}

trait CommandExercise {
    fn run(&self) -> Result<CommandRun, Failure>;
}

/// A scenario catalog probe: a controlled loopback service answering the
/// health probe and the bound raw catalog reply, plus the command arguments.
struct CatalogProbe<'a> {
    status: u16,
    reply: &'a str,
    arguments: Vec<&'static str>,
}

impl<'a> CatalogProbe<'a> {
    fn new(status: u16, reply: &'a str, arguments: Vec<&'static str>) -> Self {
        Self {
            status,
            reply,
            arguments,
        }
    }

    fn listing(arguments: Vec<&'static str>) -> Self {
        Self::new(
            200,
            r#"[
                {
                    "id": "alpha-scan",
                    "label": "Alpha Scan",
                    "description": "First.",
                    "tags": ["a", "b"],
                    "tick_count": 12,
                    "ue_count": 2,
                    "preview": {"frames": []}
                },
                {
                    "id": "beta",
                    "label": "B",
                    "description": "Second one.",
                    "tags": [],
                    "tick_count": 7,
                    "ue_count": 1,
                    "preview": {"frames": []}
                }
            ]"#,
            arguments,
        )
    }
}

impl CommandExercise for CatalogProbe<'_> {
    fn run(&self) -> Result<CommandRun, Failure> {
        let runtime = tempfile::tempdir()?;
        let listener = Arc::new(tiny_http::Server::http("127.0.0.1:0")?);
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
        let body: Value = serde_json::from_str(self.reply)?;
        let request_log = runtime.path().join("requests.log");
        let mut log = std::fs::File::create(&request_log)?;
        let serving = listener.clone();
        let status = self.status;
        let thread = std::thread::spawn(move || -> Result<(), Failure> {
            for request in serving.incoming_requests() {
                use std::io::Write;
                writeln!(log, "{} {}", request.method(), request.url())?;
                let (code, reply) = if request.url() == "/v1/health" {
                    (200, json!({"status":"ready","server_id":id}))
                } else {
                    (status, body.clone())
                };
                request.respond(
                    tiny_http::Response::from_string(serde_json::to_string(&reply)?)
                        .with_status_code(code),
                )?;
            }
            Ok(())
        });
        let server = OwnedHttp::new(listener, thread);
        let output = runtime.path().join("command-output.txt");
        let errors = runtime.path().join("command-errors.txt");
        let action = CommandLine::new(self.arguments.clone()).action()?;
        let outcome = Application::new(
            action,
            runtime.path().to_owned(),
            Some(runtime.path().to_owned()),
            PathBuf::from("unused"),
            Box::new(CapturedOutput::new(std::fs::File::create(&output)?)),
            Box::new(CapturedOutput::new(std::fs::File::create(&errors)?)),
            Box::new(Headless),
        )
        .execute()
        .map(|code| Outcome::Exit(i32::from(code)))
        .unwrap_or(Outcome::Failed);
        server.finish()?;
        Ok(CommandRun {
            requests: std::fs::read_to_string(&request_log)?
                .lines()
                .map(str::to_owned)
                .collect(),
            stdout: std::fs::read_to_string(&output)?,
            stderr: std::fs::read_to_string(&errors)?,
            port,
            outcome,
        })
    }
}

/// An output boundary fake writing every reported block to a fixture-owned
/// file bound at construction.
struct CapturedOutput {
    file: std::fs::File,
}

impl CapturedOutput {
    fn new(file: std::fs::File) -> Self {
        Self { file }
    }
}

impl Report for CapturedOutput {
    fn report(&self, text: &str) -> Result<(), Failure> {
        use std::io::Write;
        let mut stream = &self.file;
        writeln!(stream, "{text}")?;
        Ok(())
    }
}

#[test]
fn prints_the_scenario_catalog_table() {
    assert_eq!(
        CatalogProbe::listing(vec!["sls", "scenario", "ls"])
            .run()
            .expect("list the catalog")
            .stdout,
        "ID          LABEL       TICKS  UES  DESCRIPTION  TAGS\n\
         alpha-scan  Alpha Scan  12     2    First.       a, b\n\
         beta        B           7      1    Second one.\n",
        "the default listing must render the catalog as an aligned table",
    );
}

#[test]
fn prints_the_raw_catalog_json_with_unmodeled_fields() {
    assert_eq!(
        CatalogProbe::listing(vec!["sls", "scenario", "ls", "--json"])
            .run()
            .expect("list the catalog as JSON")
            .stdout,
        [
            "[",
            "  {",
            "    \"description\": \"First.\",",
            "    \"id\": \"alpha-scan\",",
            "    \"label\": \"Alpha Scan\",",
            "    \"preview\": {",
            "      \"frames\": []",
            "    },",
            "    \"tags\": [",
            "      \"a\",",
            "      \"b\"",
            "    ],",
            "    \"tick_count\": 12,",
            "    \"ue_count\": 2",
            "  },",
            "  {",
            "    \"description\": \"Second one.\",",
            "    \"id\": \"beta\",",
            "    \"label\": \"B\",",
            "    \"preview\": {",
            "      \"frames\": []",
            "    },",
            "    \"tags\": [],",
            "    \"tick_count\": 7,",
            "    \"ue_count\": 1",
            "  }",
            "]",
            "",
        ]
        .join("\n"),
        "the JSON listing must preserve every served field, including unmodeled ones",
    );
}

#[test]
fn requests_health_then_the_catalog() {
    assert_eq!(
        CatalogProbe::listing(vec!["sls", "scenario", "ls"])
            .run()
            .expect("list the catalog")
            .requests,
        vec!["GET /v1/health", "GET /v1/scenarios"],
        "listing must discover the live server before requesting the catalog",
    );
}

#[test]
fn reports_a_successful_catalog_listing() {
    assert_eq!(
        CatalogProbe::listing(vec!["sls", "scenario", "ls"])
            .run()
            .expect("list the catalog")
            .outcome,
        Outcome::Exit(0),
        "a served catalog must exit successfully",
    );
}

#[test]
fn fails_on_a_non_array_catalog_reply() {
    assert_eq!(
        CatalogProbe::new(
            200,
            r#"{"unexpected": "object"}"#,
            vec!["sls", "scenario", "ls"],
        )
        .run()
        .expect("observe the malformed catalog")
        .outcome,
        Outcome::Failed,
        "a malformed catalog must surface an operational failure",
    );
}

#[test]
fn fails_on_a_rejected_catalog_request() {
    assert_eq!(
        CatalogProbe::new(
            500,
            r#"{"code": "internal_error"}"#,
            vec!["sls", "scenario", "ls"],
        )
        .run()
        .expect("observe the rejected catalog request")
        .outcome,
        Outcome::Failed,
        "a rejected catalog request must surface the server's failure",
    );
}

const BOOT: &str = "0f8b6f6e-0d0a-4f1e-9a2b-3c4d5e6f7a8b";
const SERVER: &str = r#"{"server_id":"0f8b6f6e-0d0a-4f1e-9a2b-3c4d5e6f7a8b","server_version":"9.9.9","api_major":1,"state":"ready","features":{"job_submission":true},"supported_workloads":[{"kind":"link.uma-los.timeline"}]}"#;

/// A server status probe: a controlled loopback service answering the health
/// probe and the bound raw `GET /v1/server` reply, with the discovery record
/// optionally written and the health boot identity optionally stale, plus the
/// command arguments. Without a record the listener still runs, so any
/// contacted request stays observable, and the unused executable makes any
/// startup attempt fail instead of silently spawning.
struct StatusProbe<'a> {
    record: bool,
    live: bool,
    status: u16,
    reply: &'a str,
    arguments: Vec<&'static str>,
}

impl<'a> StatusProbe<'a> {
    fn new(
        record: bool,
        live: bool,
        status: u16,
        reply: &'a str,
        arguments: Vec<&'static str>,
    ) -> Self {
        Self {
            record,
            live,
            status,
            reply,
            arguments,
        }
    }

    fn running(arguments: Vec<&'static str>) -> Self {
        Self::new(true, true, 200, SERVER, arguments)
    }
}

impl CommandExercise for StatusProbe<'_> {
    fn run(&self) -> Result<CommandRun, Failure> {
        let runtime = tempfile::tempdir()?;
        let listener = Arc::new(tiny_http::Server::http("127.0.0.1:0")?);
        let port = listener.server_addr().to_ip().ok_or("TCP listener")?.port();
        let id = uuid::Uuid::parse_str(BOOT)?;
        if self.record {
            std::fs::write(
                runtime.path().join("server.json"),
                serde_json::to_vec(&ServiceRecord {
                    api_major: 1,
                    pid: None,
                    port,
                    server_id: id,
                })?,
            )?;
        }
        let health_id = if self.live {
            id
        } else {
            uuid::Uuid::parse_str("7c9e6679-7425-40de-944b-e07fc1f90ae7")?
        };
        let body: Value = serde_json::from_str(self.reply)?;
        let request_log = runtime.path().join("requests.log");
        let mut log = std::fs::File::create(&request_log)?;
        let serving = listener.clone();
        let status = self.status;
        let thread = std::thread::spawn(move || -> Result<(), Failure> {
            for request in serving.incoming_requests() {
                use std::io::Write;
                writeln!(log, "{} {}", request.method(), request.url())?;
                let (code, reply) = if request.url() == "/v1/health" {
                    (200, json!({"status":"ready","server_id":health_id}))
                } else {
                    (status, body.clone())
                };
                request.respond(
                    tiny_http::Response::from_string(serde_json::to_string(&reply)?)
                        .with_status_code(code),
                )?;
            }
            Ok(())
        });
        let server = OwnedHttp::new(listener, thread);
        let output = runtime.path().join("command-output.txt");
        let errors = runtime.path().join("command-errors.txt");
        let action = CommandLine::new(self.arguments.clone()).action()?;
        let outcome = Application::new(
            action,
            runtime.path().to_owned(),
            Some(runtime.path().to_owned()),
            PathBuf::from("unused"),
            Box::new(CapturedOutput::new(std::fs::File::create(&output)?)),
            Box::new(CapturedOutput::new(std::fs::File::create(&errors)?)),
            Box::new(Headless),
        )
        .execute()
        .map(|code| Outcome::Exit(i32::from(code)))
        .unwrap_or(Outcome::Failed);
        server.finish()?;
        Ok(CommandRun {
            requests: std::fs::read_to_string(&request_log)?
                .lines()
                .map(str::to_owned)
                .collect(),
            stdout: std::fs::read_to_string(&output)?,
            stderr: std::fs::read_to_string(&errors)?,
            port,
            outcome,
        })
    }
}

#[test]
fn prints_the_running_server_line() {
    assert_eq!(
        StatusProbe::running(vec!["sls", "server", "status"])
            .run()
            .map(|run| run
                .stdout
                .replace(&format!("port: {}", run.port), "port: <port>"))
            .expect("report the running server"),
        format!("running   server_id: {BOOT}   port: <port>   version: 9.9.9\n"),
        "the running report must name the discovered id, port, and served version",
    );
}

#[test]
fn requests_health_then_the_server_info() {
    assert_eq!(
        StatusProbe::running(vec!["sls", "server", "status"])
            .run()
            .expect("report the running server")
            .requests,
        vec!["GET /v1/health", "GET /v1/server"],
        "status must discover the live boot before requesting the server info",
    );
}

#[test]
fn prints_the_raw_server_json_with_unmodeled_fields() {
    assert_eq!(
        StatusProbe::running(vec!["sls", "server", "status", "--json"])
            .run()
            .expect("report the running server as JSON")
            .stdout,
        [
            "{",
            "  \"api_major\": 1,",
            "  \"features\": {",
            "    \"job_submission\": true",
            "  },",
            "  \"server_id\": \"0f8b6f6e-0d0a-4f1e-9a2b-3c4d5e6f7a8b\",",
            "  \"server_version\": \"9.9.9\",",
            "  \"state\": \"ready\",",
            "  \"supported_workloads\": [",
            "    {",
            "      \"kind\": \"link.uma-los.timeline\"",
            "    }",
            "  ]",
            "}",
            "",
        ]
        .join("\n"),
        "the JSON status must preserve every served field, including unmodeled ones",
    );
}

#[test]
fn reports_a_running_status_as_success() {
    assert_eq!(
        StatusProbe::running(vec!["sls", "server", "status"])
            .run()
            .expect("report the running server")
            .outcome,
        Outcome::Exit(0),
        "a live discovered server must report success",
    );
}

#[test]
fn reports_a_stopped_status_without_a_record() {
    assert_eq!(
        StatusProbe::new(false, true, 200, SERVER, vec!["sls", "server", "status"])
            .run()
            .expect("report the absent server")
            .stdout,
        "stopped\n",
        "a missing discovery record must report a stopped server",
    );
}

#[test]
fn never_contacts_a_server_without_a_record() {
    assert_eq!(
        StatusProbe::new(false, true, 200, SERVER, vec!["sls", "server", "status"])
            .run()
            .expect("report the absent server")
            .requests,
        Vec::<String>::new(),
        "status must discover only and never contact or start a server",
    );
}

#[test]
fn reports_a_stopped_status_as_success() {
    assert_eq!(
        StatusProbe::new(false, true, 200, SERVER, vec!["sls", "server", "status"])
            .run()
            .expect("report the absent server")
            .outcome,
        Outcome::Exit(0),
        "a stopped report must succeed without attempting a startup",
    );
}

#[test]
fn prints_the_stopped_json_state() {
    assert_eq!(
        StatusProbe::new(
            false,
            true,
            200,
            SERVER,
            vec!["sls", "server", "status", "--json"],
        )
        .run()
        .expect("report the absent server as JSON")
        .stdout,
        "{\n  \"state\": \"stopped\"\n}\n",
        "the JSON status of an absent server must carry the stopped state",
    );
}

#[test]
fn reports_a_stale_record_as_stopped() {
    assert_eq!(
        StatusProbe::new(true, false, 200, SERVER, vec!["sls", "server", "status"])
            .run()
            .expect("report the stale server")
            .stdout,
        "stopped\n",
        "a discovery record whose boot identity changed must report stopped",
    );
}

#[test]
fn probes_health_only_for_a_stale_record() {
    assert_eq!(
        StatusProbe::new(true, false, 200, SERVER, vec!["sls", "server", "status"])
            .run()
            .expect("report the stale server")
            .requests,
        vec!["GET /v1/health"],
        "a stale boot must never be asked for its server info",
    );
}

#[test]
fn fails_on_a_rejected_server_info() {
    assert_eq!(
        StatusProbe::new(
            true,
            true,
            500,
            r#"{"code":"unavailable"}"#,
            vec!["sls", "server", "status"],
        )
        .run()
        .expect("observe the rejected server info")
        .outcome,
        Outcome::Failed,
        "a rejected server info request must surface the failure, not stopped",
    );
}

const JOB: &str = "7c9e6679-7425-40de-944b-e07fc1f90ae7";
const ADMITTED: &str = r#"{"id":"7c9e6679-7425-40de-944b-e07fc1f90ae7","project_id":"proj-1","state":"queued","progress":{"completed_points":0,"total_points":12},"created_at":"2026-12-01T10:15:30Z","scenario_id":"two-ue","scenario_label":"Two UE"}"#;
const RUNNING: &str = r#"{"id":"7c9e6679-7425-40de-944b-e07fc1f90ae7","project_id":"proj-1","state":"running","progress":{"completed_points":3,"total_points":12},"created_at":"2026-12-01T10:15:30Z","scenario_id":"two-ue","scenario_label":"Two UE"}"#;
const SUCCEEDED: &str = r#"{"id":"7c9e6679-7425-40de-944b-e07fc1f90ae7","project_id":"proj-1","state":"succeeded","progress":{"completed_points":12,"total_points":12},"created_at":"2026-12-01T10:15:30Z","scenario_id":"two-ue","scenario_label":"Two UE"}"#;
const FAILED: &str = r#"{"id":"7c9e6679-7425-40de-944b-e07fc1f90ae7","project_id":"proj-1","state":"failed","progress":{"completed_points":4,"total_points":12},"created_at":"2026-12-01T10:15:30Z","error":{"code":"evaluation_panicked","message":"synthetic evaluator fault"},"scenario_id":"two-ue","scenario_label":"Two UE"}"#;
const CANCELLED: &str = r#"{"id":"7c9e6679-7425-40de-944b-e07fc1f90ae7","project_id":"proj-1","state":"cancelled","progress":{"completed_points":2,"total_points":12},"created_at":"2026-12-01T10:15:30Z","scenario_id":"two-ue","scenario_label":"Two UE"}"#;

/// A run probe: a controlled loopback service answering the health probe, the
/// project open, the scenario launch, and the staged job polls in order, plus
/// a temp project selected through the global flag. A poll beyond the staged
/// replies fails the serving thread, so a fixture mismatch can never
/// masquerade as the expected command failure.
struct RunProbe<'a> {
    admitted: &'a str,
    polls: &'a [&'a str],
    arguments: Vec<&'static str>,
    store: bool,
}

impl<'a> RunProbe<'a> {
    fn new(admitted: &'a str, polls: &'a [&'a str], arguments: Vec<&'static str>) -> Self {
        Self {
            admitted,
            polls,
            arguments,
            store: true,
        }
    }

    fn outside(admitted: &'a str, arguments: Vec<&'static str>) -> Self {
        let mut probe = Self::new(admitted, &[], arguments);
        probe.store = false;
        probe
    }
}

impl CommandExercise for RunProbe<'_> {
    fn run(&self) -> Result<CommandRun, Failure> {
        let runtime = tempfile::tempdir()?;
        let project = tempfile::tempdir()?;
        let root = project.path().canonicalize()?;
        if self.store {
            std::fs::create_dir(root.join(".sls"))?;
        }
        let listener = Arc::new(tiny_http::Server::http("127.0.0.1:0")?);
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
        let registered = json!({"id": "proj-1", "root": root});
        let admitted: Value = serde_json::from_str(self.admitted)?;
        let polls = self
            .polls
            .iter()
            .map(|poll| serde_json::from_str::<Value>(poll))
            .collect::<Result<Vec<Value>, _>>()?;
        let request_log = runtime.path().join("requests.log");
        let mut log = std::fs::File::create(&request_log)?;
        let serving = listener.clone();
        let thread = std::thread::spawn(move || -> Result<(), Failure> {
            let mut next = 0;
            for request in serving.incoming_requests() {
                use std::io::Write;
                writeln!(log, "{} {}", request.method(), request.url())?;
                let (code, reply) = if request.url() == "/v1/health" {
                    (200, json!({"status":"ready","server_id":id}))
                } else if request.url() == "/v1/projects" {
                    (201, registered.clone())
                } else if request.method() == &tiny_http::Method::Post {
                    (202, admitted.clone())
                } else {
                    let reply = polls
                        .get(next)
                        .cloned()
                        .ok_or("more job polls than staged")?;
                    next += 1;
                    (200, reply)
                };
                request.respond(
                    tiny_http::Response::from_string(serde_json::to_string(&reply)?)
                        .with_status_code(code),
                )?;
            }
            Ok(())
        });
        let server = OwnedHttp::new(listener, thread);
        let output = runtime.path().join("command-output.txt");
        let errors = runtime.path().join("command-errors.txt");
        let mut arguments: Vec<String> = self
            .arguments
            .iter()
            .map(|argument| (*argument).to_owned())
            .collect();
        arguments.push("--project".to_owned());
        arguments.push(
            root.to_str()
                .ok_or("project root must be UTF-8")?
                .to_owned(),
        );
        let action = CommandLine::new(arguments).action()?;
        let outcome = Application::new(
            action,
            runtime.path().to_owned(),
            Some(runtime.path().to_owned()),
            PathBuf::from("unused"),
            Box::new(CapturedOutput::new(std::fs::File::create(&output)?)),
            Box::new(CapturedOutput::new(std::fs::File::create(&errors)?)),
            Box::new(Headless),
        )
        .execute()
        .map(|code| Outcome::Exit(i32::from(code)))
        .unwrap_or(Outcome::Failed);
        server.finish()?;
        Ok(CommandRun {
            requests: std::fs::read_to_string(&request_log)?
                .lines()
                .map(str::to_owned)
                .collect(),
            stdout: std::fs::read_to_string(&output)?,
            stderr: std::fs::read_to_string(&errors)?,
            port,
            outcome,
        })
    }
}

#[test]
fn requests_open_then_launch_and_never_polls_a_detached_run() {
    assert_eq!(
        RunProbe::new(ADMITTED, &[], vec!["sls", "run", "two-ue", "--detach"])
            .run()
            .expect("run detached")
            .requests,
        vec![
            "GET /v1/health",
            "POST /v1/projects",
            "POST /v1/projects/proj-1/scenarios/two-ue/jobs",
        ],
        "a detached run must open the project and launch without polling",
    );
}

#[test]
fn prints_the_admitted_id_of_a_detached_run() {
    assert_eq!(
        RunProbe::new(ADMITTED, &[], vec!["sls", "run", "two-ue", "--detach"])
            .run()
            .expect("run detached")
            .stdout,
        format!("{JOB}\n"),
        "a detached run must print the admitted job id",
    );
}

#[test]
fn reports_a_detached_run_as_success() {
    assert_eq!(
        RunProbe::new(ADMITTED, &[], vec!["sls", "run", "two-ue", "--detach"])
            .run()
            .expect("run detached")
            .outcome,
        Outcome::Exit(0),
        "a detached run must exit successfully once the job is admitted",
    );
}

#[test]
fn polls_the_launched_job_until_terminal() {
    assert_eq!(
        RunProbe::new(ADMITTED, &[SUCCEEDED], vec!["sls", "run", "two-ue"])
            .run()
            .expect("run attached")
            .requests,
        vec![
            "GET /v1/health",
            "POST /v1/projects",
            "POST /v1/projects/proj-1/scenarios/two-ue/jobs",
            "GET /v1/projects/proj-1/jobs/7c9e6679-7425-40de-944b-e07fc1f90ae7",
        ],
        "an attached run must poll the launched job after opening and launching",
    );
}

#[test]
fn reports_a_succeeded_run_as_exit_zero() {
    assert_eq!(
        RunProbe::new(ADMITTED, &[SUCCEEDED], vec!["sls", "run", "two-ue"])
            .run()
            .expect("run attached")
            .outcome,
        Outcome::Exit(0),
        "a succeeded job must exit with the contracted success code",
    );
}

#[test]
fn reports_a_failed_run_as_exit_two() {
    assert_eq!(
        RunProbe::new(ADMITTED, &[FAILED], vec!["sls", "run", "two-ue"])
            .run()
            .expect("run attached")
            .outcome,
        Outcome::Exit(2),
        "a failed job must exit with the contracted failure code",
    );
}

#[test]
fn reports_a_cancelled_run_as_exit_three() {
    assert_eq!(
        RunProbe::new(ADMITTED, &[CANCELLED], vec!["sls", "run", "two-ue"])
            .run()
            .expect("run attached")
            .outcome,
        Outcome::Exit(3),
        "a cancelled job must exit with the contracted cancellation code",
    );
}

#[test]
fn prints_the_id_and_terminal_summary_of_an_attached_run() {
    assert_eq!(
        RunProbe::new(ADMITTED, &[SUCCEEDED], vec!["sls", "run", "two-ue"])
            .run()
            .expect("run attached")
            .stdout,
        format!("{JOB}\njob {JOB} succeeded\n"),
        "an attached run must print the job id and the terminal summary",
    );
}

#[test]
fn names_the_served_error_in_a_failed_run_summary() {
    assert_eq!(
        RunProbe::new(ADMITTED, &[FAILED], vec!["sls", "run", "two-ue"])
            .run()
            .expect("run attached")
            .stdout,
        format!("{JOB}\njob {JOB} failed: synthetic evaluator fault\n"),
        "a failed run must print the served failure message",
    );
}

#[test]
fn renders_progress_on_the_diagnostics_stream() {
    assert_eq!(
        RunProbe::new(
            ADMITTED,
            &[RUNNING, SUCCEEDED],
            vec!["sls", "run", "two-ue"]
        )
        .run()
        .expect("run attached")
        .stderr,
        "3 / 12 points\n",
        "a running job must report completed/total points off the stdout stream",
    );
}

#[test]
fn prints_only_the_bare_id_of_a_quiet_run() {
    assert_eq!(
        RunProbe::new(ADMITTED, &[SUCCEEDED], vec!["sls", "run", "two-ue", "-q"])
            .run()
            .expect("run quietly")
            .stdout,
        format!("{JOB}\n"),
        "a quiet attached run must print the bare job id and nothing else",
    );
}

#[test]
fn prints_the_raw_terminal_job_json() {
    assert_eq!(
        RunProbe::new(
            ADMITTED,
            &[SUCCEEDED],
            vec!["sls", "run", "two-ue", "--json"]
        )
        .run()
        .expect("run with JSON output")
        .stdout,
        [
            "{",
            "  \"created_at\": \"2026-12-01T10:15:30Z\",",
            "  \"id\": \"7c9e6679-7425-40de-944b-e07fc1f90ae7\",",
            "  \"progress\": {",
            "    \"completed_points\": 12,",
            "    \"total_points\": 12",
            "  },",
            "  \"project_id\": \"proj-1\",",
            "  \"scenario_id\": \"two-ue\",",
            "  \"scenario_label\": \"Two UE\",",
            "  \"state\": \"succeeded\"",
            "}",
            "",
        ]
        .join("\n"),
        "a JSON run must print the raw terminal job record preserving every field",
    );
}

#[test]
fn prints_the_raw_admitted_job_json_when_detached() {
    assert_eq!(
        RunProbe::new(
            ADMITTED,
            &[],
            vec!["sls", "run", "two-ue", "--detach", "--json"],
        )
        .run()
        .expect("run detached with JSON output")
        .stdout,
        [
            "{",
            "  \"created_at\": \"2026-12-01T10:15:30Z\",",
            "  \"id\": \"7c9e6679-7425-40de-944b-e07fc1f90ae7\",",
            "  \"progress\": {",
            "    \"completed_points\": 0,",
            "    \"total_points\": 12",
            "  },",
            "  \"project_id\": \"proj-1\",",
            "  \"scenario_id\": \"two-ue\",",
            "  \"scenario_label\": \"Two UE\",",
            "  \"state\": \"queued\"",
            "}",
            "",
        ]
        .join("\n"),
        "a detached JSON run must print the raw admitted job record",
    );
}

#[test]
fn fails_a_run_outside_a_project() {
    assert_eq!(
        RunProbe::outside(ADMITTED, vec!["sls", "run", "two-ue"])
            .run()
            .expect("observe the projectless run")
            .outcome,
        Outcome::Failed,
        "a run without a resolved project must surface an operational failure",
    );
}

#[test]
fn never_contacts_the_server_outside_a_project() {
    assert_eq!(
        RunProbe::outside(ADMITTED, vec!["sls", "run", "two-ue"])
            .run()
            .expect("observe the projectless run")
            .requests,
        Vec::<String>::new(),
        "project resolution must fail before any online work",
    );
}

const FIRST_ID: &str = "1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e";
const SECOND_ID: &str = "9f1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d";
const THIRD_ID: &str = "5e6f7a8b-9c0d-4e1f-a2b3-c4d5e6f7a8b9";
const FIRST_PAGE: &str = concat!(
    r#"{"items":[{"id":"1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e","project_id":"proj-1","#,
    r#""state":"running","admission_sequence":2,"progress":{"completed_points":3,"#,
    r#""total_points":12},"created_at":"2026-12-01T10:15:30Z","configuration":{},"#,
    r#""provenance":{},"scenario_id":"two-ue","scenario_label":"Two UE"},{"id":"#,
    r#""9f1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d","project_id":"proj-1","state":"queued","#,
    r#""admission_sequence":3,"progress":{"completed_points":0,"total_points":12},"#,
    r#""created_at":"2026-12-01T11:00:00Z","configuration":{},"provenance":{},"#,
    r#""scenario_id":"alpha-scan","scenario_label":"Alpha Scan"}],"next_cursor":"#,
    r#""9f1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d"}"#,
);
const SECOND_PAGE: &str = concat!(
    r#"{"items":[{"id":"5e6f7a8b-9c0d-4e1f-a2b3-c4d5e6f7a8b9","project_id":"proj-1","#,
    r#""state":"succeeded","admission_sequence":1,"progress":{"completed_points":12,"#,
    r#""total_points":12},"created_at":"2026-11-30T09:00:00Z","configuration":{},"#,
    r#""provenance":{},"scenario_id":"two-ue","scenario_label":"Two UE"}],"#,
    r#""next_cursor":null}"#,
);
const EMPTY_PAGE: &str = r#"{"items":[],"next_cursor":null}"#;
const RUNNING_PAGE: &str = concat!(
    r#"{"items":[{"id":"1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e","project_id":"proj-1","#,
    r#""state":"running","admission_sequence":2,"progress":{"completed_points":3,"#,
    r#""total_points":12},"created_at":"2026-12-01T10:15:30Z","configuration":{},"#,
    r#""provenance":{},"scenario_id":"two-ue","scenario_label":"Two UE"}],"#,
    r#""next_cursor":"1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e"}"#,
);
const REPEATED_PAGE: &str = concat!(
    r#"{"items":[{"id":"1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e","project_id":"proj-1","#,
    r#""state":"running","admission_sequence":2,"progress":{"completed_points":3,"#,
    r#""total_points":12},"created_at":"2026-12-01T10:15:30Z","configuration":{},"#,
    r#""provenance":{},"scenario_id":"two-ue","scenario_label":"Two UE"}],"#,
    r#""next_cursor":"stuck"}"#,
);

/// A job listing probe: a controlled loopback service answering the health
/// probe, the project open, and the staged listing pages keyed by their exact
/// request URLs, plus a temp project selected through the global flag. A jobs
/// request beyond the staged pages fails the serving thread, so a fixture
/// mismatch can never masquerade as the expected command failure.
struct PsProbe<'a> {
    status: u16,
    pages: &'a [(&'a str, &'a str)],
    arguments: Vec<&'static str>,
    store: bool,
}

impl<'a> PsProbe<'a> {
    fn new(pages: &'a [(&'a str, &'a str)], arguments: Vec<&'static str>) -> Self {
        Self {
            status: 200,
            pages,
            arguments,
            store: true,
        }
    }

    fn rejected(
        status: u16,
        pages: &'a [(&'a str, &'a str)],
        arguments: Vec<&'static str>,
    ) -> Self {
        let mut probe = Self::new(pages, arguments);
        probe.status = status;
        probe
    }

    fn outside(arguments: Vec<&'static str>) -> Self {
        let mut probe = Self::new(&[], arguments);
        probe.store = false;
        probe
    }
}

impl CommandExercise for PsProbe<'_> {
    fn run(&self) -> Result<CommandRun, Failure> {
        let runtime = tempfile::tempdir()?;
        let project = tempfile::tempdir()?;
        let root = project.path().canonicalize()?;
        if self.store {
            std::fs::create_dir(root.join(".sls"))?;
        }
        let listener = Arc::new(tiny_http::Server::http("127.0.0.1:0")?);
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
        let registered = json!({"id": "proj-1", "root": root});
        let pages = self
            .pages
            .iter()
            .map(|(url, body)| Ok(((*url).to_owned(), serde_json::from_str::<Value>(body)?)))
            .collect::<Result<Vec<(String, Value)>, Failure>>()?;
        let request_log = runtime.path().join("requests.log");
        let mut log = std::fs::File::create(&request_log)?;
        let serving = listener.clone();
        let status = self.status;
        let thread = std::thread::spawn(move || -> Result<(), Failure> {
            for request in serving.incoming_requests() {
                use std::io::Write;
                writeln!(log, "{} {}", request.method(), request.url())?;
                let (code, reply) = if request.url() == "/v1/health" {
                    (200, json!({"status":"ready","server_id":id}))
                } else if request.url() == "/v1/projects" {
                    (201, registered.clone())
                } else {
                    let page = pages
                        .iter()
                        .find(|(url, _)| url == request.url())
                        .map(|(_, body)| body.clone())
                        .ok_or("unstaged jobs request")?;
                    (status, page)
                };
                request.respond(
                    tiny_http::Response::from_string(serde_json::to_string(&reply)?)
                        .with_status_code(code),
                )?;
            }
            Ok(())
        });
        let server = OwnedHttp::new(listener, thread);
        let output = runtime.path().join("command-output.txt");
        let errors = runtime.path().join("command-errors.txt");
        let mut arguments: Vec<String> = self
            .arguments
            .iter()
            .map(|argument| (*argument).to_owned())
            .collect();
        arguments.push("--project".to_owned());
        arguments.push(
            root.to_str()
                .ok_or("project root must be UTF-8")?
                .to_owned(),
        );
        let action = CommandLine::new(arguments).action()?;
        let outcome = Application::new(
            action,
            runtime.path().to_owned(),
            Some(runtime.path().to_owned()),
            PathBuf::from("unused"),
            Box::new(CapturedOutput::new(std::fs::File::create(&output)?)),
            Box::new(CapturedOutput::new(std::fs::File::create(&errors)?)),
            Box::new(Headless),
        )
        .execute()
        .map(|code| Outcome::Exit(i32::from(code)))
        .unwrap_or(Outcome::Failed);
        server.finish()?;
        Ok(CommandRun {
            requests: std::fs::read_to_string(&request_log)?
                .lines()
                .map(str::to_owned)
                .collect(),
            stdout: std::fs::read_to_string(&output)?,
            stderr: std::fs::read_to_string(&errors)?,
            port,
            outcome,
        })
    }
}

#[test]
fn requests_every_listing_page_in_server_order() {
    assert_eq!(
        PsProbe::new(
            &[
                ("/v1/projects/proj-1/jobs", FIRST_PAGE),
                (
                    "/v1/projects/proj-1/jobs?cursor=9f1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d",
                    SECOND_PAGE,
                ),
            ],
            vec!["sls", "ps"],
        )
        .run()
        .expect("list the jobs")
        .requests,
        vec![
            "GET /v1/health",
            "POST /v1/projects",
            "GET /v1/projects/proj-1/jobs",
            "GET /v1/projects/proj-1/jobs?cursor=9f1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d",
        ],
        "listing must follow every served cursor after opening the project",
    );
}

#[test]
fn carries_the_state_filter_on_every_listing_page() {
    assert_eq!(
        PsProbe::new(
            &[
                ("/v1/projects/proj-1/jobs?state=running", RUNNING_PAGE),
                (
                    "/v1/projects/proj-1/jobs?state=running&cursor=1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e",
                    EMPTY_PAGE,
                ),
            ],
            vec!["sls", "ps", "--state", "running"],
        )
        .run()
        .expect("list the running jobs")
        .requests,
        vec![
            "GET /v1/health",
            "POST /v1/projects",
            "GET /v1/projects/proj-1/jobs?state=running",
            "GET /v1/projects/proj-1/jobs?state=running&cursor=1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e",
        ],
        "the state filter must stay on every paged listing request",
    );
}

#[test]
fn percent_encodes_the_listing_cursor() {
    assert_eq!(
        PsProbe::new(
            &[
                (
                    "/v1/projects/proj-1/jobs",
                    r#"{"items":[],"next_cursor":"job 2"}"#,
                ),
                ("/v1/projects/proj-1/jobs?cursor=job%202", EMPTY_PAGE),
            ],
            vec!["sls", "ps"],
        )
        .run()
        .expect("list the jobs")
        .requests,
        vec![
            "GET /v1/health",
            "POST /v1/projects",
            "GET /v1/projects/proj-1/jobs",
            "GET /v1/projects/proj-1/jobs?cursor=job%202",
        ],
        "a cursor with reserved characters must be percent-encoded in the request",
    );
}

#[test]
fn prints_the_jobs_table() {
    assert_eq!(
        PsProbe::new(
            &[
                ("/v1/projects/proj-1/jobs", FIRST_PAGE),
                (
                    "/v1/projects/proj-1/jobs?cursor=9f1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d",
                    SECOND_PAGE,
                ),
            ],
            vec!["sls", "ps"],
        )
        .run()
        .expect("list the jobs")
        .stdout,
        [
            "ID                                    STATE      PROGRESS  SCENARIO    CREATED",
            "1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e  running    3/12      Two UE      2026-12-01T10:15:30Z",
            "9f1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d  queued     0/12      Alpha Scan  2026-12-01T11:00:00Z",
            "5e6f7a8b-9c0d-4e1f-a2b3-c4d5e6f7a8b9  succeeded  12/12     Two UE      2026-11-30T09:00:00Z",
            "",
        ]
        .join("\n"),
        "the default listing must render id, state, progress, scenario, and created",
    );
}

#[test]
fn prints_bare_ids_of_the_job_listing_when_quiet() {
    assert_eq!(
        PsProbe::new(
            &[
                ("/v1/projects/proj-1/jobs", FIRST_PAGE),
                (
                    "/v1/projects/proj-1/jobs?cursor=9f1b2c3d-4e5f-4a6b-8c7d-9e0f1a2b3c4d",
                    SECOND_PAGE,
                ),
            ],
            vec!["sls", "ps", "-q"],
        )
        .run()
        .expect("list the job ids")
        .stdout,
        format!("{FIRST_ID}\n{SECOND_ID}\n{THIRD_ID}\n"),
        "a quiet listing must print one bare job id per line",
    );
}

#[test]
fn prints_nothing_when_quiet_and_no_jobs_exist() {
    assert_eq!(
        PsProbe::new(
            &[("/v1/projects/proj-1/jobs", EMPTY_PAGE)],
            vec!["sls", "ps", "-q"],
        )
        .run()
        .expect("list no job ids")
        .stdout,
        "",
        "an empty quiet listing must emit zero bytes rather than a phantom id",
    );
}

#[test]
fn prints_the_raw_jobs_json_with_unmodeled_fields() {
    assert_eq!(
        PsProbe::new(
            &[
                ("/v1/projects/proj-1/jobs", RUNNING_PAGE),
                (
                    "/v1/projects/proj-1/jobs?cursor=1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e",
                    EMPTY_PAGE,
                ),
            ],
            vec!["sls", "ps", "--json"],
        )
        .run()
        .expect("list the jobs as JSON")
        .stdout,
        [
            "[",
            "  {",
            "    \"admission_sequence\": 2,",
            "    \"configuration\": {},",
            "    \"created_at\": \"2026-12-01T10:15:30Z\",",
            "    \"id\": \"1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e\",",
            "    \"progress\": {",
            "      \"completed_points\": 3,",
            "      \"total_points\": 12",
            "    },",
            "    \"project_id\": \"proj-1\",",
            "    \"provenance\": {},",
            "    \"scenario_id\": \"two-ue\",",
            "    \"scenario_label\": \"Two UE\",",
            "    \"state\": \"running\"",
            "  }",
            "]",
            "",
        ]
        .join("\n"),
        "the JSON listing must aggregate raw items preserving every served field",
    );
}

#[test]
fn prints_an_empty_json_array_when_no_jobs_exist() {
    assert_eq!(
        PsProbe::new(
            &[("/v1/projects/proj-1/jobs", EMPTY_PAGE)],
            vec!["sls", "ps", "--json"],
        )
        .run()
        .expect("list no jobs as JSON")
        .stdout,
        "[]\n",
        "an empty JSON listing must be one empty aggregate array",
    );
}

#[test]
fn reports_a_successful_listing() {
    assert_eq!(
        PsProbe::new(
            &[("/v1/projects/proj-1/jobs", EMPTY_PAGE)],
            vec!["sls", "ps"],
        )
        .run()
        .expect("list the jobs")
        .outcome,
        Outcome::Exit(0),
        "a served job listing must exit successfully",
    );
}

#[test]
fn fails_on_a_repeated_listing_cursor() {
    assert_eq!(
        PsProbe::new(
            &[
                ("/v1/projects/proj-1/jobs", REPEATED_PAGE),
                ("/v1/projects/proj-1/jobs?cursor=stuck", REPEATED_PAGE),
            ],
            vec!["sls", "ps"],
        )
        .run()
        .expect("observe the repeated cursor")
        .outcome,
        Outcome::Failed,
        "a repeated cursor must fail rather than loop or fabricate completeness",
    );
}

#[test]
fn fails_on_a_rejected_listing_request() {
    assert_eq!(
        PsProbe::rejected(
            500,
            &[("/v1/projects/proj-1/jobs", r#"{"code":"internal_error"}"#,)],
            vec!["sls", "ps"],
        )
        .run()
        .expect("observe the rejected listing")
        .outcome,
        Outcome::Failed,
        "a rejected listing request must surface the server's failure",
    );
}

#[test]
fn fails_on_a_listing_item_without_a_created_time() {
    assert_eq!(
        PsProbe::new(
            &[(
                "/v1/projects/proj-1/jobs",
                concat!(
                    r#"{"items":[{"id":"1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e","#,
                    r#""project_id":"proj-1","state":"running","progress":{"#,
                    r#""completed_points":3,"total_points":12},"scenario_id":"two-ue","#,
                    r#""scenario_label":"Two UE"}],"next_cursor":null}"#,
                ),
            )],
            vec!["sls", "ps"],
        )
        .run()
        .expect("observe the timeless listing item")
        .outcome,
        Outcome::Failed,
        "a listing item missing the required created time must fail rather than render a sentinel",
    );
}

#[test]
fn fails_on_a_malformed_listing_page() {
    assert_eq!(
        PsProbe::new(
            &[(
                "/v1/projects/proj-1/jobs",
                r#"{"items":"unexpected","next_cursor":null}"#,
            )],
            vec!["sls", "ps"],
        )
        .run()
        .expect("observe the malformed page")
        .outcome,
        Outcome::Failed,
        "a malformed listing page must surface an operational failure",
    );
}

#[test]
fn fails_a_listing_outside_a_project() {
    assert_eq!(
        PsProbe::outside(vec!["sls", "ps"])
            .run()
            .expect("observe the projectless listing")
            .outcome,
        Outcome::Failed,
        "a listing without a resolved project must surface an operational failure",
    );
}

#[test]
fn never_contacts_the_server_for_a_projectless_listing() {
    assert_eq!(
        PsProbe::outside(vec!["sls", "ps"])
            .run()
            .expect("observe the projectless listing")
            .requests,
        Vec::<String>::new(),
        "project resolution must fail before any online work",
    );
}

const DETAIL_RUNNING: &str = concat!(
    r#"{"id":"7c9e6679-7425-40de-944b-e07fc1f90ae7","project_id":"proj-1","#,
    r#""submitted_server_id":"0f0e0d0c-0b0a-4908-8706-050403020100","record_version":1,"#,
    r#""state":"running","cancellation_requested":false,"admission_sequence":2,"#,
    r#""progress":{"completed_points":3,"total_points":12},"#,
    r#""created_at":"2026-12-01T10:15:30Z","started_at":"2026-12-01T10:15:31Z","#,
    r#""configuration":{"kind":"link.uma-los.timeline","tick_count":12,"ue_count":2},"#,
    r#""provenance":{"engine_version":"0.1.0","model_id":"uma-los-link-budget","#,
    r#""model_revision":"uma-los-timeline-v3"},"#,
    r#""scenario_id":"two-ue","scenario_label":"Two UE"}"#,
);
const DETAIL_FAILED: &str = concat!(
    r#"{"id":"7c9e6679-7425-40de-944b-e07fc1f90ae7","project_id":"proj-1","#,
    r#""submitted_server_id":"0f0e0d0c-0b0a-4908-8706-050403020100","record_version":1,"#,
    r#""state":"failed","cancellation_requested":false,"admission_sequence":2,"#,
    r#""progress":{"completed_points":4,"total_points":12},"#,
    r#""created_at":"2026-12-01T10:15:30Z","started_at":"2026-12-01T10:15:31Z","#,
    r#""finished_at":"2026-12-01T10:15:34Z","#,
    r#""configuration":{"kind":"link.uma-los.timeline","tick_count":12,"ue_count":2},"#,
    r#""provenance":{"engine_version":"0.1.0","model_id":"uma-los-link-budget","#,
    r#""model_revision":"uma-los-timeline-v3"},"#,
    r#""error":{"code":"evaluation_panicked","message":"synthetic evaluator fault"},"#,
    r#""scenario_id":"two-ue","scenario_label":"Two UE"}"#,
);
const DETAIL_CANCELLED: &str = concat!(
    r#"{"id":"7c9e6679-7425-40de-944b-e07fc1f90ae7","project_id":"proj-1","#,
    r#""submitted_server_id":"0f0e0d0c-0b0a-4908-8706-050403020100","record_version":1,"#,
    r#""state":"cancelled","cancellation_requested":true,"admission_sequence":2,"#,
    r#""progress":{"completed_points":0,"total_points":12},"#,
    r#""created_at":"2026-12-01T10:15:30Z","finished_at":"2026-12-01T10:15:32Z","#,
    r#""configuration":{"kind":"link.uma-los.timeline","tick_count":12,"ue_count":2},"#,
    r#""provenance":{"engine_version":"0.1.0","model_id":"uma-los-link-budget","#,
    r#""model_revision":"uma-los-timeline-v3"},"#,
    r#""scenario_id":"two-ue","scenario_label":"Two UE"}"#,
);
const DETAIL_CANCELLING: &str = concat!(
    r#"{"id":"7c9e6679-7425-40de-944b-e07fc1f90ae7","project_id":"proj-1","#,
    r#""submitted_server_id":"0f0e0d0c-0b0a-4908-8706-050403020100","record_version":1,"#,
    r#""state":"running","cancellation_requested":true,"admission_sequence":2,"#,
    r#""progress":{"completed_points":3,"total_points":12},"#,
    r#""created_at":"2026-12-01T10:15:30Z","started_at":"2026-12-01T10:15:31Z","#,
    r#""configuration":{"kind":"link.uma-los.timeline","tick_count":12,"ue_count":2},"#,
    r#""provenance":{"engine_version":"0.1.0","model_id":"uma-los-link-budget","#,
    r#""model_revision":"uma-los-timeline-v3"},"#,
    r#""scenario_id":"two-ue","scenario_label":"Two UE"}"#,
);
const JOB_ROUTE: &str = concat!(
    "GET /v1/projects/proj-1/jobs/",
    "7c9e6679-7425-40de-944b-e07fc1f90ae7",
);
const CANCEL_ROUTE: &str = concat!(
    "POST /v1/projects/proj-1/jobs/",
    "7c9e6679-7425-40de-944b-e07fc1f90ae7/cancel",
);
const MISSING_JOB: &str = concat!(
    r#"{"code":"job_not_found","message":"no stored job matches the requested id","#,
    r#""request_id":"3b2a1f90-8c7d-4e5f-a6b7-c8d9e0f1a2b3"}"#,
);

/// A single-job probe: a controlled loopback service answering the health
/// probe, the project open, and the staged single-job routes keyed by their
/// exact method and URL, plus a temp project selected through the global
/// flag. An unstaged request fails the serving thread, so a fixture mismatch
/// can never masquerade as the expected command failure.
struct JobProbe<'a> {
    staged: &'a [(&'a str, u16, &'a str)],
    arguments: Vec<&'static str>,
    store: bool,
}

impl<'a> JobProbe<'a> {
    fn new(staged: &'a [(&'a str, u16, &'a str)], arguments: Vec<&'static str>) -> Self {
        Self {
            staged,
            arguments,
            store: true,
        }
    }

    fn outside(arguments: Vec<&'static str>) -> Self {
        let mut probe = Self::new(&[], arguments);
        probe.store = false;
        probe
    }
}

impl CommandExercise for JobProbe<'_> {
    fn run(&self) -> Result<CommandRun, Failure> {
        let runtime = tempfile::tempdir()?;
        let project = tempfile::tempdir()?;
        let root = project.path().canonicalize()?;
        if self.store {
            std::fs::create_dir(root.join(".sls"))?;
        }
        let listener = Arc::new(tiny_http::Server::http("127.0.0.1:0")?);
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
        let registered = json!({"id": "proj-1", "root": root});
        let staged = self
            .staged
            .iter()
            .map(|(route, status, body)| {
                Ok((
                    (*route).to_owned(),
                    (*status, serde_json::from_str::<Value>(body)?),
                ))
            })
            .collect::<Result<Vec<(String, (u16, Value))>, Failure>>()?;
        let request_log = runtime.path().join("requests.log");
        let mut log = std::fs::File::create(&request_log)?;
        let serving = listener.clone();
        let thread = std::thread::spawn(move || -> Result<(), Failure> {
            for request in serving.incoming_requests() {
                use std::io::Write;
                writeln!(log, "{} {}", request.method(), request.url())?;
                let (code, reply) = if request.url() == "/v1/health" {
                    (200, json!({"status":"ready","server_id":id}))
                } else if request.url() == "/v1/projects" {
                    (201, registered.clone())
                } else {
                    let route = format!("{} {}", request.method(), request.url());
                    staged
                        .iter()
                        .find(|(staged, _)| staged == &route)
                        .map(|(_, reply)| reply.clone())
                        .ok_or("unstaged single-job request")?
                };
                request.respond(
                    tiny_http::Response::from_string(serde_json::to_string(&reply)?)
                        .with_status_code(code),
                )?;
            }
            Ok(())
        });
        let server = OwnedHttp::new(listener, thread);
        let output = runtime.path().join("command-output.txt");
        let errors = runtime.path().join("command-errors.txt");
        let mut arguments: Vec<String> = self
            .arguments
            .iter()
            .map(|argument| (*argument).to_owned())
            .collect();
        arguments.push("--project".to_owned());
        arguments.push(
            root.to_str()
                .ok_or("project root must be UTF-8")?
                .to_owned(),
        );
        let action = CommandLine::new(arguments).action()?;
        let outcome = Application::new(
            action,
            runtime.path().to_owned(),
            Some(runtime.path().to_owned()),
            PathBuf::from("unused"),
            Box::new(CapturedOutput::new(std::fs::File::create(&output)?)),
            Box::new(CapturedOutput::new(std::fs::File::create(&errors)?)),
            Box::new(Headless),
        )
        .execute()
        .map(|code| Outcome::Exit(i32::from(code)))
        .unwrap_or(Outcome::Failed);
        server.finish()?;
        Ok(CommandRun {
            requests: std::fs::read_to_string(&request_log)?
                .lines()
                .map(str::to_owned)
                .collect(),
            stdout: std::fs::read_to_string(&output)?,
            stderr: std::fs::read_to_string(&errors)?,
            port,
            outcome,
        })
    }
}

#[test]
fn requests_the_single_job_route_when_inspecting() {
    assert_eq!(
        JobProbe::new(
            &[(JOB_ROUTE, 200, DETAIL_RUNNING)],
            vec!["sls", "inspect", JOB],
        )
        .run()
        .expect("inspect the job")
        .requests,
        vec![
            "GET /v1/health",
            "POST /v1/projects",
            "GET /v1/projects/proj-1/jobs/7c9e6679-7425-40de-944b-e07fc1f90ae7",
        ],
        "inspection must open the project then request the single job route",
    );
}

#[test]
fn prints_the_inspected_job_detail() {
    assert_eq!(
        JobProbe::new(
            &[(JOB_ROUTE, 200, DETAIL_RUNNING)],
            vec!["sls", "inspect", JOB],
        )
        .run()
        .expect("inspect the job")
        .stdout,
        [
            "State: running",
            "Scenario: Two UE",
            "Progress: 3/12",
            "Created: 2026-12-01T10:15:30Z",
            "Started: 2026-12-01T10:15:31Z",
            "Configuration:",
            "{",
            "  \"kind\": \"link.uma-los.timeline\",",
            "  \"tick_count\": 12,",
            "  \"ue_count\": 2",
            "}",
            "Provenance:",
            "{",
            "  \"engine_version\": \"0.1.0\",",
            "  \"model_id\": \"uma-los-link-budget\",",
            "  \"model_revision\": \"uma-los-timeline-v3\"",
            "}",
            "",
        ]
        .join("\n"),
        "the detail must show state, scenario, progress, times, configuration, and provenance",
    );
}

#[test]
fn prints_the_finished_time_and_error_of_a_failed_job() {
    assert_eq!(
        JobProbe::new(
            &[(JOB_ROUTE, 200, DETAIL_FAILED)],
            vec!["sls", "inspect", JOB],
        )
        .run()
        .expect("inspect the failed job")
        .stdout,
        [
            "State: failed",
            "Scenario: Two UE",
            "Progress: 4/12",
            "Created: 2026-12-01T10:15:30Z",
            "Started: 2026-12-01T10:15:31Z",
            "Finished: 2026-12-01T10:15:34Z",
            "Configuration:",
            "{",
            "  \"kind\": \"link.uma-los.timeline\",",
            "  \"tick_count\": 12,",
            "  \"ue_count\": 2",
            "}",
            "Provenance:",
            "{",
            "  \"engine_version\": \"0.1.0\",",
            "  \"model_id\": \"uma-los-link-budget\",",
            "  \"model_revision\": \"uma-los-timeline-v3\"",
            "}",
            "Error: synthetic evaluator fault",
            "",
        ]
        .join("\n"),
        "a failed job's detail must add the finished time and the served error",
    );
}

#[test]
fn prints_the_raw_job_detail_json() {
    assert_eq!(
        serde_json::from_str::<Value>(
            &JobProbe::new(
                &[(JOB_ROUTE, 200, DETAIL_RUNNING)],
                vec!["sls", "inspect", JOB, "--json"],
            )
            .run()
            .expect("inspect the job as JSON")
            .stdout,
        )
        .expect("parse the printed JSON"),
        serde_json::from_str::<Value>(DETAIL_RUNNING).expect("parse the staged record"),
        "the JSON inspection must preserve every served field, including unmodeled ones",
    );
}

#[test]
fn reports_a_successful_inspection() {
    assert_eq!(
        JobProbe::new(
            &[(JOB_ROUTE, 200, DETAIL_RUNNING)],
            vec!["sls", "inspect", JOB],
        )
        .run()
        .expect("inspect the job")
        .outcome,
        Outcome::Exit(0),
        "a served job detail must exit successfully",
    );
}

#[test]
fn requests_the_cancel_route_when_stopping() {
    assert_eq!(
        JobProbe::new(
            &[(CANCEL_ROUTE, 200, DETAIL_CANCELLED)],
            vec!["sls", "stop", JOB],
        )
        .run()
        .expect("stop the job")
        .requests,
        vec![
            "GET /v1/health",
            "POST /v1/projects",
            "POST /v1/projects/proj-1/jobs/7c9e6679-7425-40de-944b-e07fc1f90ae7/cancel",
        ],
        "stopping must open the project then post to the cancel route",
    );
}

#[test]
fn prints_the_cancelled_state_after_stopping() {
    assert_eq!(
        JobProbe::new(
            &[(CANCEL_ROUTE, 200, DETAIL_CANCELLED)],
            vec!["sls", "stop", JOB],
        )
        .run()
        .expect("stop the job")
        .stdout,
        format!("job {JOB} cancelled\n"),
        "stopping a queued job must print the served cancelled state",
    );
}

#[test]
fn prints_the_running_state_when_cancellation_is_only_requested() {
    assert_eq!(
        JobProbe::new(
            &[(CANCEL_ROUTE, 202, DETAIL_CANCELLING)],
            vec!["sls", "stop", JOB],
        )
        .run()
        .expect("stop a running job")
        .stdout,
        format!("job {JOB} running\n"),
        "a running job's stop must print the served running state, never a fabricated one",
    );
}

#[test]
fn reports_a_successful_stop() {
    assert_eq!(
        JobProbe::new(
            &[(CANCEL_ROUTE, 200, DETAIL_CANCELLED)],
            vec!["sls", "stop", JOB],
        )
        .run()
        .expect("stop the job")
        .outcome,
        Outcome::Exit(0),
        "a served cancellation must exit successfully",
    );
}

#[test]
fn reports_a_missing_inspected_job_as_an_operational_failure() {
    assert_eq!(
        JobProbe::new(
            &[(JOB_ROUTE, 404, MISSING_JOB)],
            vec!["sls", "inspect", JOB],
        )
        .run()
        .expect("observe the missing job")
        .outcome,
        Outcome::Failed,
        "a missing job must surface an operational failure rather than a detail",
    );
}

#[test]
fn reports_a_missing_stopped_job_as_an_operational_failure() {
    assert_eq!(
        JobProbe::new(
            &[(CANCEL_ROUTE, 404, MISSING_JOB)],
            vec!["sls", "stop", JOB],
        )
        .run()
        .expect("observe the missing job")
        .outcome,
        Outcome::Failed,
        "stopping a missing job must surface an operational failure",
    );
}

#[test]
fn fails_an_inspection_outside_a_project() {
    assert_eq!(
        JobProbe::outside(vec!["sls", "inspect", JOB])
            .run()
            .expect("observe the projectless inspection")
            .outcome,
        Outcome::Failed,
        "an inspection without a resolved project must surface an operational failure",
    );
}

#[test]
fn never_contacts_the_server_for_a_projectless_stop() {
    assert_eq!(
        JobProbe::outside(vec!["sls", "stop", JOB])
            .run()
            .expect("observe the projectless stop")
            .requests,
        Vec::<String>::new(),
        "project resolution must fail before any online work",
    );
}

/// A wait probe: a controlled loopback service answering the health probe,
/// the project open, and the staged job polls in order, plus a temp project
/// selected through the global flag. A launch or any request beyond the
/// staged polls fails the serving thread, so a fixture mismatch can never
/// masquerade as the expected command failure.
struct WaitProbe<'a> {
    polls: &'a [(u16, &'a str)],
    arguments: Vec<&'static str>,
    store: bool,
}

impl<'a> WaitProbe<'a> {
    fn new(polls: &'a [(u16, &'a str)], arguments: Vec<&'static str>) -> Self {
        Self {
            polls,
            arguments,
            store: true,
        }
    }

    fn outside(arguments: Vec<&'static str>) -> Self {
        let mut probe = Self::new(&[], arguments);
        probe.store = false;
        probe
    }
}

impl CommandExercise for WaitProbe<'_> {
    fn run(&self) -> Result<CommandRun, Failure> {
        let runtime = tempfile::tempdir()?;
        let project = tempfile::tempdir()?;
        let root = project.path().canonicalize()?;
        if self.store {
            std::fs::create_dir(root.join(".sls"))?;
        }
        let listener = Arc::new(tiny_http::Server::http("127.0.0.1:0")?);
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
        let registered = json!({"id": "proj-1", "root": root});
        let polls = self
            .polls
            .iter()
            .map(|(status, poll)| Ok((*status, serde_json::from_str::<Value>(poll)?)))
            .collect::<Result<Vec<(u16, Value)>, Failure>>()?;
        let request_log = runtime.path().join("requests.log");
        let mut log = std::fs::File::create(&request_log)?;
        let serving = listener.clone();
        let thread = std::thread::spawn(move || -> Result<(), Failure> {
            let mut next = 0;
            for request in serving.incoming_requests() {
                use std::io::Write;
                writeln!(log, "{} {}", request.method(), request.url())?;
                let (code, reply) = if request.url() == "/v1/health" {
                    (200, json!({"status":"ready","server_id":id}))
                } else if request.url() == "/v1/projects" {
                    (201, registered.clone())
                } else if request.method() == &tiny_http::Method::Get {
                    let reply = polls
                        .get(next)
                        .cloned()
                        .ok_or("more job polls than staged")?;
                    next += 1;
                    reply
                } else {
                    return Err("unstaged wait request".into());
                };
                request.respond(
                    tiny_http::Response::from_string(serde_json::to_string(&reply)?)
                        .with_status_code(code),
                )?;
            }
            Ok(())
        });
        let server = OwnedHttp::new(listener, thread);
        let output = runtime.path().join("command-output.txt");
        let errors = runtime.path().join("command-errors.txt");
        let mut arguments: Vec<String> = self
            .arguments
            .iter()
            .map(|argument| (*argument).to_owned())
            .collect();
        arguments.push("--project".to_owned());
        arguments.push(
            root.to_str()
                .ok_or("project root must be UTF-8")?
                .to_owned(),
        );
        let action = CommandLine::new(arguments).action()?;
        let outcome = Application::new(
            action,
            runtime.path().to_owned(),
            Some(runtime.path().to_owned()),
            PathBuf::from("unused"),
            Box::new(CapturedOutput::new(std::fs::File::create(&output)?)),
            Box::new(CapturedOutput::new(std::fs::File::create(&errors)?)),
            Box::new(Headless),
        )
        .execute()
        .map(|code| Outcome::Exit(i32::from(code)))
        .unwrap_or(Outcome::Failed);
        server.finish()?;
        Ok(CommandRun {
            requests: std::fs::read_to_string(&request_log)?
                .lines()
                .map(str::to_owned)
                .collect(),
            stdout: std::fs::read_to_string(&output)?,
            stderr: std::fs::read_to_string(&errors)?,
            port,
            outcome,
        })
    }
}

#[test]
fn opens_the_project_then_polls_the_existing_job_without_launching() {
    assert_eq!(
        WaitProbe::new(
            &[(200, RUNNING), (200, SUCCEEDED)],
            vec!["sls", "wait", JOB],
        )
        .run()
        .expect("wait for the job")
        .requests,
        vec![
            "GET /v1/health",
            "POST /v1/projects",
            "GET /v1/projects/proj-1/jobs/7c9e6679-7425-40de-944b-e07fc1f90ae7",
            "GET /v1/projects/proj-1/jobs/7c9e6679-7425-40de-944b-e07fc1f90ae7",
        ],
        "waiting must open the project and poll the existing job without a launch",
    );
}

#[test]
fn reports_a_succeeded_wait_as_exit_zero() {
    assert_eq!(
        WaitProbe::new(&[(200, SUCCEEDED)], vec!["sls", "wait", JOB])
            .run()
            .expect("wait for the job")
            .outcome,
        Outcome::Exit(0),
        "a succeeded job must exit with the contracted success code",
    );
}

#[test]
fn reports_a_failed_wait_as_exit_two() {
    assert_eq!(
        WaitProbe::new(&[(200, FAILED)], vec!["sls", "wait", JOB])
            .run()
            .expect("wait for the job")
            .outcome,
        Outcome::Exit(2),
        "a failed job must exit with the contracted failure code",
    );
}

#[test]
fn reports_a_cancelled_wait_as_exit_three() {
    assert_eq!(
        WaitProbe::new(&[(200, CANCELLED)], vec!["sls", "wait", JOB])
            .run()
            .expect("wait for the job")
            .outcome,
        Outcome::Exit(3),
        "a cancelled job must exit with the contracted cancellation code",
    );
}

#[test]
fn prints_the_terminal_summary_when_waiting() {
    assert_eq!(
        WaitProbe::new(&[(200, SUCCEEDED)], vec!["sls", "wait", JOB])
            .run()
            .expect("wait for the job")
            .stdout,
        format!("job {JOB} succeeded\n"),
        "a wait must print the terminal summary and nothing else",
    );
}

#[test]
fn keeps_the_diagnostics_silent_without_the_progress_flag() {
    assert_eq!(
        WaitProbe::new(
            &[(200, RUNNING), (200, SUCCEEDED)],
            vec!["sls", "wait", JOB],
        )
        .run()
        .expect("wait for the job")
        .stderr,
        "",
        "a wait without --progress must never render progress lines",
    );
}

#[test]
fn renders_progress_on_the_diagnostics_stream_when_requested() {
    assert_eq!(
        WaitProbe::new(
            &[(200, RUNNING), (200, SUCCEEDED)],
            vec!["sls", "wait", JOB, "--progress"],
        )
        .run()
        .expect("wait for the job with progress")
        .stderr,
        "3 / 12 points\n",
        "a progress wait must report completed/total points off the stdout stream",
    );
}

#[test]
fn prints_the_raw_terminal_job_json_when_waiting() {
    assert_eq!(
        serde_json::from_str::<Value>(
            &WaitProbe::new(&[(200, SUCCEEDED)], vec!["sls", "wait", JOB, "--json"],)
                .run()
                .expect("wait for the job as JSON")
                .stdout,
        )
        .expect("parse the printed JSON"),
        serde_json::from_str::<Value>(SUCCEEDED).expect("parse the staged record"),
        "a JSON wait must print exactly the raw terminal record preserving every field",
    );
}

#[test]
fn reports_a_missing_waited_job_as_an_operational_failure() {
    assert_eq!(
        WaitProbe::new(&[(404, MISSING_JOB)], vec!["sls", "wait", JOB])
            .run()
            .expect("observe the missing job")
            .outcome,
        Outcome::Failed,
        "waiting on a missing job must surface an operational failure",
    );
}

#[test]
fn fails_a_wait_outside_a_project() {
    assert_eq!(
        WaitProbe::outside(vec!["sls", "wait", JOB])
            .run()
            .expect("observe the projectless wait")
            .outcome,
        Outcome::Failed,
        "a wait without a resolved project must surface an operational failure",
    );
}

#[test]
fn never_contacts_the_server_for_a_projectless_wait() {
    assert_eq!(
        WaitProbe::outside(vec!["sls", "wait", JOB])
            .run()
            .expect("observe the projectless wait")
            .requests,
        Vec::<String>::new(),
        "project resolution must fail before any online work",
    );
}

const PLOT_RESULT: &str = concat!(
    "# provenance: {\"scenario\":\"fixture\",\"seed\":7}\r\n",
    "# configuration: {\"kind\":\"link.uma-los.timeline\"}\r\n",
    "tick [1],ue_id,propagation_horizontal_distance_m [m],snr_db [dB]\r\n",
    "0,ue_1,100,12.5\r\n",
);
const PLOT_SPEC: &str = r#"{
  "$schema": "https://vega.github.io/schema/vega-lite/v5.json",
  "data": { "url": "result.csv" },
  "mark": "line",
  "encoding": {
    "x": { "field": "propagation_horizontal_distance_m", "type": "quantitative" },
    "y": { "field": "snr_db", "type": "quantitative" }
  }
}"#;

/// An offline plot probe: a fixture project whose `.sls/` store optionally
/// holds one job's Result, a bound Vega-Lite spec, and a live discovery
/// record whose controlled listener proves the command never goes online.
struct PlotProbe {
    store: bool,
}

impl PlotProbe {
    fn new() -> Self {
        Self { store: true }
    }

    fn outside() -> Self {
        let mut probe = Self::new();
        probe.store = false;
        probe
    }
}

impl CommandExercise for PlotProbe {
    fn run(&self) -> Result<CommandRun, Failure> {
        let runtime = tempfile::tempdir()?;
        let project = tempfile::tempdir()?;
        let root = project.path().canonicalize()?;
        if self.store {
            let jobs = root.join(".sls/jobs");
            std::fs::create_dir_all(&jobs)?;
            std::fs::write(jobs.join(format!("{JOB}.csv")), PLOT_RESULT)?;
        }
        let spec = root.join("plot.vl.json");
        std::fs::write(&spec, PLOT_SPEC)?;
        let listener = Arc::new(tiny_http::Server::http("127.0.0.1:0")?);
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
        let request_log = runtime.path().join("requests.log");
        let mut log = std::fs::File::create(&request_log)?;
        let serving = listener.clone();
        let thread = std::thread::spawn(move || -> Result<(), Failure> {
            for request in serving.incoming_requests() {
                use std::io::Write;
                writeln!(log, "{} {}", request.method(), request.url())?;
                request.respond(
                    tiny_http::Response::from_string(serde_json::to_string(
                        &json!({"status":"ready","server_id":id}),
                    )?)
                    .with_status_code(200),
                )?;
            }
            Ok(())
        });
        let server = OwnedHttp::new(listener, thread);
        let output = runtime.path().join("command-output.txt");
        let errors = runtime.path().join("command-errors.txt");
        let artifact = root.join("plot.svg");
        let arguments: Vec<String> = [
            "sls".to_owned(),
            "plot".to_owned(),
            JOB.to_owned(),
            spec.to_str().ok_or("spec path must be UTF-8")?.to_owned(),
            "--format".to_owned(),
            "svg".to_owned(),
            "--output".to_owned(),
            artifact
                .to_str()
                .ok_or("artifact path must be UTF-8")?
                .to_owned(),
            "--project".to_owned(),
            root.to_str()
                .ok_or("project root must be UTF-8")?
                .to_owned(),
        ]
        .into_iter()
        .collect();
        let action = CommandLine::new(arguments).action()?;
        let outcome = Application::new(
            action,
            runtime.path().to_owned(),
            Some(runtime.path().to_owned()),
            PathBuf::from("unused"),
            Box::new(CapturedOutput::new(std::fs::File::create(&output)?)),
            Box::new(CapturedOutput::new(std::fs::File::create(&errors)?)),
            Box::new(Headless),
        )
        .execute()
        .map(|code| Outcome::Exit(i32::from(code)))
        .unwrap_or(Outcome::Failed);
        server.finish()?;
        Ok(CommandRun {
            requests: std::fs::read_to_string(&request_log)?
                .lines()
                .map(str::to_owned)
                .collect(),
            stdout: std::fs::read_to_string(&output)?,
            stderr: std::fs::read_to_string(&errors)?,
            port,
            outcome,
        })
    }
}

#[test]
fn renders_a_plot_through_the_project_override() {
    assert_eq!(
        PlotProbe::new()
            .run()
            .expect("plot the fixture result")
            .outcome,
        Outcome::Exit(0),
        "a plot with an initialized project override must render the job's Result",
    );
}

#[test]
fn never_contacts_a_server_for_a_plot() {
    assert_eq!(
        PlotProbe::new()
            .run()
            .expect("plot the fixture result")
            .requests,
        Vec::<String>::new(),
        "plot must stay offline even when a live server record exists",
    );
}

#[test]
fn refuses_a_plot_override_without_a_project_store() {
    assert_eq!(
        PlotProbe::outside()
            .run()
            .expect("observe the refused plot")
            .outcome,
        Outcome::Failed,
        "a plot override without a .sls/ store must fail rather than render",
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

    /// Stop the listener and join the serving thread on the normal path,
    /// propagating a join or request-handler failure instead of discarding
    /// it; `Drop` remains the deterministic cleanup for failed paths.
    fn finish(mut self) -> Result<(), Failure> {
        self.listener.unblock();
        match self.thread.take() {
            Some(thread) => thread.join().map_err(|_| "serving thread panicked")?,
            None => Ok(()),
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

/// The bound on waiting for a fixture event in the desktop launch exercises.
const EVENT: Duration = Duration::from_secs(30);

trait LaunchExercise {
    type Witness;
    fn observed(&self) -> Result<Self::Witness, Failure>;
}

/// An eligible desktop session fixture for the launch composition.
struct EligibleSession;

impl Eligibility for EligibleSession {
    fn eligible(&self) -> Result<bool, Failure> {
        Ok(true)
    }
}

/// The served readiness sink: every flushed chunk reaches the test.
struct AnnouncedWriter {
    buffer: Vec<u8>,
    sender: mpsc::Sender<String>,
}

impl AnnouncedWriter {
    fn new(sender: mpsc::Sender<String>) -> Self {
        Self {
            buffer: Vec::new(),
            sender,
        }
    }
}

impl Write for AnnouncedWriter {
    fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
        self.buffer.extend_from_slice(buffer);
        Ok(buffer.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        if !self.buffer.is_empty() {
            let chunk = String::from_utf8_lossy(&self.buffer).into_owned();
            self.buffer.clear();
            // A closed receiver means the test already read its record.
            let _ = self.sender.send(chunk);
        }
        Ok(())
    }
}

/// A desktop launcher reporting its start, then holding desktop
/// initialization on a fixture-owned event until the test releases it.
struct GatedLaunch {
    started: mpsc::Sender<()>,
    gate: Mutex<mpsc::Receiver<()>>,
}

impl Launch for GatedLaunch {
    fn launched(&self, _announcement: &str) -> Result<(), Failure> {
        let _ = self.started.send(());
        self.gate
            .lock()
            .map_err(|_| "launch gate poisoned")?
            .recv_timeout(EVENT)
            .map_err(|_| "the desktop launch gate was never released")?;
        Ok(())
    }
}

/// A desktop launcher that always fails after reporting the failure moment.
struct FailingLaunch {
    failed: mpsc::Sender<()>,
}

impl Launch for FailingLaunch {
    fn launched(&self, _announcement: &str) -> Result<(), Failure> {
        let _ = self.failed.send(());
        Err("companion launch denied by the fixture".into())
    }
}

/// What one composed serve observed: the observer's value and the desktop
/// diagnostics captured during the run.
struct ComposedRun<T> {
    observed: T,
    diagnostics: String,
}

/// One real served boot composed with a fixture desktop attachment; the
/// observer runs against the live boot between readiness and the public
/// shutdown, and the serve loop's own result must stay successful.
struct ComposedServe<L> {
    launch: L,
}

impl<L: Launch + Send + Sync + 'static> ComposedServe<L> {
    fn new(launch: L) -> Self {
        Self { launch }
    }

    fn observed<T: Send>(
        self,
        observe: impl FnOnce(&ServiceRecord) -> Result<T, Failure> + Send,
    ) -> Result<ComposedRun<T>, Failure> {
        let runtime = tempfile::tempdir()?;
        let diagnostics = runtime.path().join("desktop-diagnostics.txt");
        let desktop = Companion::new(
            EligibleSession,
            self.launch,
            Box::new(CapturedOutput::new(std::fs::File::create(&diagnostics)?)),
        );
        let service = HttpService::with_port(
            runtime.path(),
            Some(std::ffi::OsString::from("0")),
            &sls_ui::StaticAssets,
            runtime.path(),
        );
        let (announced, records) = mpsc::channel::<String>();
        std::thread::scope(|scope| -> Result<ComposedRun<T>, Failure> {
            let observer = scope.spawn(move || -> Result<T, Failure> {
                let record: ServiceRecord = serde_json::from_str(&records.recv_timeout(EVENT)?)?;
                let observed = observe(&record);
                // Shut the server down even when the observation failed, so a
                // regression fails this test instead of hanging the serve
                // loop without its shutdown request.
                let shutdown = HttpClient::new(record.port).exchange(
                    "POST",
                    "/v1/server/shutdown",
                    Some(&json!({})),
                );
                let observed = observed?;
                let (status, _) = shutdown?;
                if status != 202 {
                    return Err(format!("shutdown returned HTTP {status}").into());
                }
                Ok(observed)
            });
            let served = desktop.serve(&service, &mut AnnouncedWriter::new(announced));
            let observed = observer.join().map_err(|_| "observer thread panicked")??;
            served?;
            Ok(ComposedRun {
                observed,
                diagnostics: std::fs::read_to_string(&diagnostics)?,
            })
        })
    }
}

/// A composed serve whose desktop launcher blocks on a fixture-owned event
/// while the real service must already answer health.
struct GatedDesktopLaunch;

/// Releases the gated desktop launch when the observation ends, however it
/// ends, so a failed observation can never strand the launch worker and
/// hang the serve loop on the worker join.
struct ReleaseOnDrop(mpsc::Sender<()>);

impl Drop for ReleaseOnDrop {
    fn drop(&mut self) {
        let _ = self.0.send(());
    }
}

impl LaunchExercise for GatedDesktopLaunch {
    type Witness = u16;
    fn observed(&self) -> Result<u16, Failure> {
        let (started, starting) = mpsc::channel::<()>();
        let (release, gate) = mpsc::channel::<()>();
        ComposedServe::new(GatedLaunch {
            started,
            gate: Mutex::new(gate),
        })
        .observed(move |record| {
            starting.recv_timeout(EVENT)?;
            let _release = ReleaseOnDrop(release.clone());
            let (health, _) = HttpClient::new(record.port).exchange("GET", "/v1/health", None)?;
            Ok(health)
        })
        .map(|run| run.observed)
    }
}

/// What a failed desktop launch left behind: the still-served health status
/// and the captured diagnostics.
struct FailedLaunch {
    health: u16,
    diagnostics: String,
}

/// A composed serve whose desktop launcher fails after readiness.
struct FailingDesktopLaunch;

impl LaunchExercise for FailingDesktopLaunch {
    type Witness = FailedLaunch;
    fn observed(&self) -> Result<FailedLaunch, Failure> {
        let (failed, failures) = mpsc::channel::<()>();
        ComposedServe::new(FailingLaunch { failed })
            .observed(move |record| {
                failures.recv_timeout(EVENT)?;
                let (health, _) =
                    HttpClient::new(record.port).exchange("GET", "/v1/health", None)?;
                Ok(health)
            })
            .map(|run| FailedLaunch {
                health: run.observed,
                diagnostics: run.diagnostics,
            })
    }
}

#[test]
fn announces_server_readiness_before_desktop_initialization_finishes() {
    assert_eq!(
        GatedDesktopLaunch
            .observed()
            .expect("observe readiness during a blocked desktop launch"),
        200,
        "the real service must answer health while desktop initialization is still blocked",
    );
}

#[test]
fn keeps_the_server_available_when_desktop_launch_fails() {
    assert_eq!(
        FailingDesktopLaunch
            .observed()
            .expect("observe a failed desktop launch")
            .health,
        200,
        "the server must stay reachable after the desktop launch failure",
    );
}

#[test]
fn keeps_a_diagnostic_when_desktop_launch_fails() {
    assert!(
        !FailingDesktopLaunch
            .observed()
            .expect("observe a failed desktop launch")
            .diagnostics
            .is_empty(),
        "a failed optional desktop launch must retain an observable diagnostic",
    );
}
