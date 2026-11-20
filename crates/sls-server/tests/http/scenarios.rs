//! HTTP contract for the scenario catalog listing and the atomic launch route.
//!
//! Deep suite: the launch tests below run the committed 20 000-tick move-away
//! scenario through the real service code (the independence test launches it
//! twice, and the parity test additionally reads the full result table), so
//! they are classified deep (a full process/resource check), not fast isolated
//! checks; the catalog listing tests are fast.

use serde_json::{Value, json};
use sls_server::{Exchange, Failure, HttpClient, HttpService, Service};
use std::time::{Duration, Instant};

use super::support::resources::{Boot, OwnedServer, Readiness};
use super::support::space::{RuntimeSpace, TemporaryStorage};

/// Agreed per-tick SNR tolerance against the committed independent reference
/// (docs/science/reference/scenario/independent.json), in dB.
const REFERENCE_TOLERANCE_DB: f64 = 1e-8;
const MOVE_AWAY_TICKS: usize = 20_000;

struct CatalogService {
    port: u16,
    _server: OwnedServer,
}

impl CatalogService {
    fn launch() -> Result<Self, Failure> {
        let runtime = RuntimeSpace::new("sls scenarios runtime ").directory()?;
        let path = runtime.path().to_owned();
        let (ready, readiness) = std::sync::mpsc::channel();
        let home = tempfile::tempdir()?;
        let home_path = home.path().to_owned();
        let thread = std::thread::spawn(move || {
            HttpService::new(&path, &sls_ui::StaticAssets, &home_path)
                .serve(&mut Readiness::new(ready))
        });
        let server = OwnedServer::new(runtime, home, thread, readiness);
        let port = server.record()?.port;
        Ok(Self {
            port,
            _server: server,
        })
    }

    fn list(&self) -> Result<Value, Failure> {
        let agent = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(60)))
            .http_status_as_error(false)
            .build()
            .new_agent();
        let mut response = agent
            .get(&format!("http://127.0.0.1:{}/v1/scenarios", self.port))
            .call()?;
        Ok(response.body_mut().read_json()?)
    }
}

#[test]
fn lists_exactly_two_scenarios() {
    let service = CatalogService::launch().expect("launch catalog service");
    let body = service.list().expect("list scenarios");
    let items = body.as_array().expect("scenario list array");
    assert_eq!(
        items.len(),
        2,
        "the catalog must list exactly two scenarios"
    );
}

#[test]
fn carries_every_required_metadata_field() {
    let service = CatalogService::launch().expect("launch catalog service");
    let body = service.list().expect("list scenarios");
    let items = body.as_array().expect("scenario list array");
    let all_fields_present = items.iter().all(|item| {
        [
            "id",
            "label",
            "description",
            "tags",
            "trajectory",
            "tick_count",
        ]
        .iter()
        .all(|key| item.get(key).is_some())
    });
    assert!(
        all_fields_present,
        "every scenario must carry id, label, description, tags, trajectory and tick_count"
    );
}

#[test]
fn never_exposes_configuration_or_tick_content() {
    let service = CatalogService::launch().expect("launch catalog service");
    let body = service.list().expect("list scenarios");
    let items = body.as_array().expect("scenario list array");
    let no_content = items
        .iter()
        .all(|item| item.get("configuration").is_none() && item.get("ticks").is_none());
    assert!(
        no_content,
        "scenario metadata must never expose configuration or tick content"
    );
}

#[test]
fn lists_both_bundled_scenario_ids() {
    let service = CatalogService::launch().expect("launch catalog service");
    let body = service.list().expect("list scenarios");
    let items = body.as_array().expect("scenario list array");
    let ids: Vec<&str> = items
        .iter()
        .filter_map(|item| item["id"].as_str())
        .collect();
    assert!(
        ids.contains(&"move-away") && ids.contains(&"perpendicular-crossing"),
        "both bundled scenario ids must be present; observed {ids:?}"
    );
}

#[test]
fn reports_the_committed_tick_counts() {
    let service = CatalogService::launch().expect("launch catalog service");
    let body = service.list().expect("list scenarios");
    let items = body.as_array().expect("scenario list array");
    let tick_counts: Vec<u64> = items
        .iter()
        .filter_map(|item| item["tick_count"].as_u64())
        .collect();
    assert!(
        tick_counts.contains(&20_000) && tick_counts.contains(&30_000),
        "the committed tick counts 20000 and 30000 must be reported; observed {tick_counts:?}"
    );
}

/// One owned service with one opened project, ready for scenario launches.
struct LaunchService {
    client: HttpClient,
    port: u16,
    project: String,
    root: tempfile::TempDir,
    _server: OwnedServer,
}

impl LaunchService {
    fn launch() -> Result<Self, Failure> {
        let runtime = RuntimeSpace::new("sls launch runtime ").directory()?;
        let path = runtime.path().to_owned();
        let (ready, readiness) = std::sync::mpsc::channel();
        let home = tempfile::tempdir()?;
        let home_path = home.path().to_owned();
        let thread = std::thread::spawn(move || {
            HttpService::new(&path, &sls_ui::StaticAssets, &home_path)
                .serve(&mut Readiness::new(ready))
        });
        let server = OwnedServer::new(runtime, home, thread, readiness);
        let port = server.record()?.port;
        let client = HttpClient::new(port);
        let root = RuntimeSpace::new("sls launch project ").directory()?;
        let (_, opened) =
            client.exchange("POST", "/v1/projects", Some(&json!({"root":root.path()})))?;
        let id = opened["id"].as_str().ok_or("project ID missing")?;
        Ok(Self {
            client,
            port,
            project: id.to_owned(),
            root,
            _server: server,
        })
    }

    fn launch_scenario(&self, scenario_id: &str) -> Result<(u16, Value), sls_server::HttpFailure> {
        self.client.exchange(
            "POST",
            &format!("/v1/projects/{}/scenarios/{scenario_id}/jobs", self.project),
            Some(&json!({})),
        )
    }

    /// One GET with a generous budget: polls must survive a busy worker
    /// evaluating another launch of the same committed scenario.
    fn get(&self, path: &str) -> Result<Value, Failure> {
        let agent = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(60)))
            .http_status_as_error(false)
            .build()
            .new_agent();
        let mut response = agent
            .get(&format!("http://127.0.0.1:{}{path}", self.port))
            .call()?;
        Ok(response.body_mut().read_json()?)
    }

    fn job(&self, id: &str) -> Result<Value, Failure> {
        self.get(&format!("/v1/projects/{}/jobs/{id}", self.project))
    }

    fn terminal(&self, id: &str) -> Result<Value, Failure> {
        let deadline = Instant::now() + Duration::from_secs(180);
        loop {
            let job = self.job(id)?;
            if !matches!(job["state"].as_str(), Some("queued" | "running")) {
                return Ok(job);
            }
            if Instant::now() >= deadline {
                return Err(format!("scenario job {id} did not finish: {job}").into());
            }
        }
    }

    /// The full streamed `/result` envelope of one succeeded scenario job.
    fn result(&self, id: &str) -> Result<Value, Failure> {
        let agent = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(120)))
            .http_status_as_error(false)
            .build()
            .new_agent();
        let mut response = agent
            .get(&format!(
                "http://127.0.0.1:{}/v1/projects/{}/jobs/{id}/result",
                self.port, self.project
            ))
            .call()?;
        Ok(response
            .body_mut()
            .with_config()
            .limit(64 * 1024 * 1024)
            .read_json()?)
    }

    fn job_root(&self) -> std::path::PathBuf {
        self.root.path().join(".sls/jobs")
    }
}

#[test]
fn launches_a_scenario_and_reaches_a_succeeded_result() {
    let service = LaunchService::launch().expect("launch an owned service");
    let (status, admitted) = service
        .launch_scenario("move-away")
        .expect("launch move-away");
    let id = admitted["id"].as_str().expect("admitted job id");
    let terminal = service.terminal(id).expect("poll to a terminal state");
    let result = service.result(id).expect("read the succeeded result");
    let rows = result["observation"]["rows"]
        .as_array()
        .expect("result rows");
    assert_eq!(
        json!({"status": status, "state": terminal["state"], "rows": rows.len()}),
        json!({"status": 202, "state": "succeeded", "rows": MOVE_AWAY_TICKS}),
        "the launched scenario must evaluate from memory to exactly the known tick count"
    );
}

#[test]
fn records_scenario_id_and_label_on_the_job() {
    let service = LaunchService::launch().expect("launch an owned service");
    let (_, admitted) = service
        .launch_scenario("move-away")
        .expect("launch move-away");
    let id = admitted["id"].as_str().expect("admitted job id");
    let persisted = service.job(id).expect("read the persisted job");
    assert_eq!(
        json!({
            "admitted_scenario_id": admitted["scenario_id"],
            "admitted_scenario_label": admitted["scenario_label"],
            "admitted_tick_count": admitted["configuration"]["tick_count"],
            "admitted_total_points": admitted["progress"]["total_points"],
            "persisted_scenario_id": persisted["scenario_id"],
            "persisted_scenario_label": persisted["scenario_label"]
        }),
        json!({
            "admitted_scenario_id": "move-away",
            "admitted_scenario_label": "Move Away",
            "admitted_tick_count": MOVE_AWAY_TICKS,
            "admitted_total_points": MOVE_AWAY_TICKS,
            "persisted_scenario_id": "move-away",
            "persisted_scenario_label": "Move Away"
        }),
        "the admitted and persisted jobs must record the scenario identity and the atomically known counts"
    );
}

#[test]
fn rejects_a_non_empty_launch_body() {
    let service = LaunchService::launch().expect("launch an owned service");
    let (status, problem) = service
        .client
        .exchange(
            "POST",
            &format!("/v1/projects/{}/scenarios/move-away/jobs", service.project),
            Some(&json!({"unexpected": true})),
        )
        .expect("launch with a non-empty body");
    assert_eq!(
        json!({"status": status, "code": problem["code"]}),
        json!({"status": 400, "code": "invalid_action"}),
        "the atomic launch must require an empty JSON object body"
    );
}

#[test]
fn returns_404_for_an_unknown_scenario() {
    let service = LaunchService::launch().expect("launch an owned service");
    let (status, problem) = service
        .launch_scenario("no-such-scenario")
        .expect("request an unknown scenario");
    assert_eq!(
        json!({"status": status, "code": problem["code"]}),
        json!({"status": 404, "code": "scenario_not_found"}),
        "an unknown scenario id must return a clear 404"
    );
}

#[test]
fn returns_404_for_an_unknown_project() {
    let runtime = RuntimeSpace::new("sls launch runtime ")
        .directory()
        .unwrap();
    let path = runtime.path().to_owned();
    let (ready, readiness) = std::sync::mpsc::channel();
    let home = tempfile::tempdir().unwrap();
    let home_path = home.path().to_owned();
    let thread = std::thread::spawn(move || {
        HttpService::new(&path, &sls_ui::StaticAssets, &home_path).serve(&mut Readiness::new(ready))
    });
    let server = OwnedServer::new(runtime, home, thread, readiness);
    let port = server.record().expect("read server record").port;
    let client = HttpClient::new(port);
    let (status, problem) = client
        .exchange(
            "POST",
            &format!(
                "/v1/projects/{}/scenarios/move-away/jobs",
                uuid::Uuid::new_v4()
            ),
            Some(&json!({})),
        )
        .expect("launch against an unopened project");
    assert_eq!(
        json!({"status": status, "code": problem["code"]}),
        json!({"status": 404, "code": "project_not_found"}),
        "an unknown or unopened project must return a clear 404"
    );
}

#[test]
fn launches_the_same_scenario_independently_multiple_times() {
    let service = LaunchService::launch().expect("launch an owned service");
    let (_, first) = service.launch_scenario("move-away").expect("first launch");
    let (_, second) = service.launch_scenario("move-away").expect("second launch");
    let first_id = first["id"].as_str().expect("first job id");
    let second_id = second["id"].as_str().expect("second job id");
    let first_terminal = service.terminal(first_id).expect("poll the first launch");
    let second_terminal = service.terminal(second_id).expect("poll the second launch");
    assert_eq!(
        json!({
            "distinct_ids": first_id != second_id,
            "first_state": first_terminal["state"],
            "second_state": second_terminal["state"]
        }),
        json!({
            "distinct_ids": true,
            "first_state": "succeeded",
            "second_state": "succeeded"
        }),
        "each launch must admit an independent job and both must succeed"
    );
}

#[test]
fn does_not_materialize_a_per_job_ticks_store() {
    let service = LaunchService::launch().expect("launch an owned service");
    let (_, admitted) = service
        .launch_scenario("move-away")
        .expect("launch move-away");
    let id = admitted["id"].as_str().expect("admitted job id");
    service.terminal(id).expect("poll to a terminal state");
    assert!(
        !service
            .job_root()
            .join(format!("{id}.ticks"))
            .try_exists()
            .expect("inspect the job store"),
        "a scenario-launched job evaluates from memory and must not materialize a .ticks store"
    );
}

/// The committed independent reference's expected per-tick SNR at both
/// trajectory ends, in dB.
struct ReferenceSnr {
    start_db: f64,
    end_db: f64,
}

impl ReferenceSnr {
    fn committed() -> Self {
        let reference: Value = serde_json::from_slice(
            &std::fs::read(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../docs/science/reference/scenario/independent.json"),
            )
            .expect("read the committed independent reference"),
        )
        .expect("decode the committed independent reference");
        Self {
            start_db: reference["endpoints"]["start"]["expected"]["snr_db"]
                .as_str()
                .expect("start reference snr_db")
                .parse()
                .expect("start reference snr_db decimal"),
            end_db: reference["endpoints"]["end"]["expected"]["snr_db"]
                .as_str()
                .expect("end reference snr_db")
                .parse()
                .expect("end reference snr_db decimal"),
        }
    }
}

/// The observed SNR of one launched move-away run at both trajectory ends.
struct LaunchedSnr {
    start_db: f64,
    end_db: f64,
}

impl LaunchedSnr {
    fn observed() -> Result<Self, Failure> {
        let service = LaunchService::launch()?;
        let (_, admitted) = service.launch_scenario("move-away")?;
        let id = admitted["id"].as_str().ok_or("admitted job id missing")?;
        let terminal = service.terminal(id)?;
        if terminal["state"] != json!("succeeded") {
            return Err(format!("launched scenario did not succeed: {terminal}").into());
        }
        let result = service.result(id)?;
        let rows = result["observation"]["rows"]
            .as_array()
            .ok_or("result rows missing")?;
        Ok(Self {
            start_db: rows[0]["snr_db"]
                .as_f64()
                .ok_or("first row snr_db missing")?,
            end_db: rows[MOVE_AWAY_TICKS - 1]["snr_db"]
                .as_f64()
                .ok_or("last row snr_db missing")?,
        })
    }
}

/// Parity note: this is a two-sample spot check of the launched in-memory path
/// against the committed 70-digit independent reference at both trajectory
/// ends. Full per-tick parity of the two frame sources (memory vs job-owned
/// store) is covered at the unit level by
/// `evaluates_in_memory_frames_identically_to_the_store`, which proves the
/// shared evaluation loop produces byte-identical rows for either source.
#[test]
fn matches_the_committed_independent_reference_snr_at_both_trajectory_ends() {
    let reference = ReferenceSnr::committed();
    let launched =
        LaunchedSnr::observed().expect("launch move-away and read the SNR at both trajectory ends");
    assert_eq!(
        json!({
            "start_within_tolerance": (launched.start_db - reference.start_db).abs()
                <= REFERENCE_TOLERANCE_DB,
            "end_within_tolerance": (launched.end_db - reference.end_db).abs()
                <= REFERENCE_TOLERANCE_DB
        }),
        json!({"start_within_tolerance": true, "end_within_tolerance": true}),
        "the two-sample SNR spot check at both trajectory ends must match the committed independent reference within {REFERENCE_TOLERANCE_DB} dB"
    );
}

#[test]
fn returns_identical_responses_across_repeated_requests() {
    let service = CatalogService::launch().expect("launch catalog service");
    let first = service.list().expect("first list scenarios");
    let second = service.list().expect("second list scenarios");
    assert_eq!(
        first, second,
        "repeated GET /v1/scenarios must return identical responses"
    );
}
