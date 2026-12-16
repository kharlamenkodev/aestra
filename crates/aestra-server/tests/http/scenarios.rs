//! HTTP contract for the scenario catalog listing, the atomic launch route
//! and the job lifecycle around a launched scenario: listing, detail,
//! cross-project isolation, cancellation and project reopening. Also the
//! deep numerical spot-checks of the committed perpendicular-crossing
//! scenario's promised SNR parabola and of the two-UE scenario's independent
//! reference samples, each launched by its catalog ID.
//!
//! Deep suite: the launch tests below run the committed 20 000-tick
//! move-away, 30 000-tick perpendicular-crossing, 20 000-tick two-UE and
//! 20 000-tick throughput-falloff scenarios through the real service code
//! (the independence test launches move-away twice, the parity test
//! additionally reads the full result table, the crossing, two-UE and
//! throughput-falloff tests read the full result tables), so they are
//! classified deep (a full process/resource check), not fast isolated checks;
//! the catalog listing and lifecycle-shape tests are fast.

use aestra_server::{Exchange, Failure, HttpClient, HttpService, Service};
use serde_json::{Value, json};
use std::time::Duration;

use super::support::resources::{Boot, OwnedServer, Readiness};
use super::support::scenario::{BoundaryObservation, LaunchAttempt, ServiceBoot};
use super::support::space::{RuntimeSpace, TemporaryStorage};

/// Agreed per-tick SNR tolerance against the committed independent reference
/// (docs/science/reference/scenario/independent.json), in dB.
const REFERENCE_TOLERANCE_DB: f64 = 1e-8;
const MOVE_AWAY_TICKS: usize = 20_000;
const CROSSING_TICK: usize = 15_000;
const CROSSING_TICKS: usize = 30_000;

/// Recorded start/end agreement tolerance, in dB. The perpendicular-crossing
/// trajectory is symmetric (UE `[100,-150,1.5]` to `[100,+150,1.5]` at fixed
/// `x = 100`), so both ends see the same distance and mirrored geometric
/// steering and their `snr_db` agrees exactly (observed 0.0 dB between the
/// committed run's ends). The bound is the `1e-8` dB tolerance of the
/// independent-reference vocabulary used by the committed evaluation
/// reference (docs/science/reference/scenario); it guards f64 rounding in the
/// mirrored azimuth evaluations without diluting the exactness the symmetry
/// promises.
const SYMMETRIC_ENDS_TOLERANCE_DB: f64 = 1e-8;

struct CatalogService {
    port: u16,
    _server: OwnedServer,
}

impl CatalogService {
    fn launch() -> Result<Self, Failure> {
        let runtime = RuntimeSpace::new("aestra scenarios runtime ").directory()?;
        let path = runtime.path().to_owned();
        let (ready, readiness) = std::sync::mpsc::channel();
        let home = tempfile::tempdir()?;
        let home_path = home.path().to_owned();
        let thread = std::thread::spawn(move || {
            HttpService::new(&path, &home_path).serve(&mut Readiness::new(ready))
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
fn lists_exactly_four_scenarios() {
    let service = CatalogService::launch().expect("launch catalog service");
    let body = service.list().expect("list scenarios");
    let items = body.as_array().expect("scenario list array");
    assert_eq!(
        items.len(),
        4,
        "the catalog must list exactly four scenarios"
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
            "tick_count",
            "ue_count",
            "preview",
        ]
        .iter()
        .all(|key| item.get(key).is_some())
    });
    assert!(
        all_fields_present,
        "every scenario must carry id, label, description, tags, tick_count, ue_count and preview"
    );
}

#[test]
fn omits_the_retired_free_text_trajectory_field() {
    let service = CatalogService::launch().expect("launch catalog service");
    let body = service.list().expect("list scenarios");
    let items = body.as_array().expect("scenario list array");
    let trajectory_absent = items.iter().all(|item| item.get("trajectory").is_none());
    assert!(
        trajectory_absent,
        "no scenario may carry the retired free-text trajectory field; the preview is the single depiction"
    );
}

#[test]
fn carries_a_well_shaped_preview() {
    let service = CatalogService::launch().expect("launch catalog service");
    let body = service.list().expect("list scenarios");
    let items = body.as_array().expect("scenario list array");
    let well_shaped = items.iter().all(|item| {
        let Some(preview) = item.get("preview") else {
            return false;
        };
        let Some(roster) = preview["nodes"].as_array() else {
            return false;
        };
        let Some(bounds_x) = preview["bounds"]["x"].as_array() else {
            return false;
        };
        let Some(bounds_y) = preview["bounds"]["y"].as_array() else {
            return false;
        };
        if bounds_x.len() != 2 || bounds_y.len() != 2 {
            return false;
        }
        if !roster
            .iter()
            .all(|node| node.get("id").is_some() && node.get("kind").is_some())
        {
            return false;
        }
        let roster_ids = roster
            .iter()
            .filter_map(|node| node["id"].as_str())
            .collect::<Vec<&str>>();
        let Some(frames) = preview["frames"].as_array() else {
            return false;
        };
        !frames.is_empty()
            && frames.iter().all(|frame| {
                roster_ids
                    .iter()
                    .all(|id| frame["nodes"][id].as_array().is_some_and(|p| p.len() == 3))
            })
    });
    assert!(
        well_shaped,
        "every scenario must carry a preview with a roster, bounds and sampled frames holding every roster node"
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
fn lists_every_bundled_scenario_id() {
    let service = CatalogService::launch().expect("launch catalog service");
    let body = service.list().expect("list scenarios");
    let items = body.as_array().expect("scenario list array");
    let ids: Vec<&str> = items
        .iter()
        .filter_map(|item| item["id"].as_str())
        .collect();
    assert!(
        ids.contains(&"move-away")
            && ids.contains(&"perpendicular-crossing")
            && ids.contains(&"two-ue")
            && ids.contains(&"throughput-falloff"),
        "every bundled scenario id must be present; observed {ids:?}"
    );
}

#[test]
fn reports_the_committed_tick_and_ue_counts() {
    let service = CatalogService::launch().expect("launch catalog service");
    let body = service.list().expect("list scenarios");
    let items = body.as_array().expect("scenario list array");
    let id_count_triples: Vec<(&str, u64, u64)> = items
        .iter()
        .filter_map(|item| {
            Some((
                item["id"].as_str()?,
                item["tick_count"].as_u64()?,
                item["ue_count"].as_u64()?,
            ))
        })
        .collect();
    assert_eq!(
        id_count_triples,
        vec![
            ("move-away", 20_000, 1),
            ("perpendicular-crossing", 30_000, 1),
            ("two-ue", 20_000, 2),
            ("throughput-falloff", 20_000, 1),
        ],
        "each bundled id must report its own committed tick count and roster-derived UE count"
    );
}

#[test]
fn launches_a_scenario_and_reaches_a_succeeded_result() {
    let mut service = ServiceBoot::new("aestra scenario")
        .start()
        .expect("start an owned service");
    let project = service.open_project().expect("open an owned project");
    let job = project.launch("move-away").expect("launch move-away");
    let terminal = job.terminal().expect("poll to a terminal state");
    let csv = job
        .csv()
        .observed()
        .expect("decode the job-owned CSV result");
    assert_eq!(
        json!({"state": terminal["state"], "rows": csv.rows().len()}),
        json!({"state": "succeeded", "rows": MOVE_AWAY_TICKS * 2}),
        "the launched scenario must evaluate from memory to two directional rows per known tick"
    );
}

#[test]
fn lists_the_admitted_job_by_its_returned_uuid() {
    let mut service = ServiceBoot::new("aestra scenario")
        .start()
        .expect("start an owned service");
    let project = service.open_project().expect("open an owned project");
    let job = project.launch("move-away").expect("launch move-away");
    let (status, detail) = project
        .job(job.identity())
        .expect("read the admitted job detail");
    let listed = project.list().expect("list the project's jobs")["items"]
        .as_array()
        .expect("job list array")
        .iter()
        .any(|item| item["id"] == json!(job.identity()));
    assert_eq!(
        json!({"status": status, "listed": listed, "scenario_id": detail["scenario_id"]}),
        json!({"status": 200, "listed": true, "scenario_id": "move-away"}),
        "the returned job UUID must appear in the project's job list and detail"
    );
}

#[test]
fn conceals_an_admitted_job_through_another_project() {
    let mut service = ServiceBoot::new("aestra scenario")
        .start()
        .expect("start an owned service");
    let first = service.open_project().expect("open the first project");
    let job = first.launch("move-away").expect("launch move-away");
    let second = service.open_project().expect("open the second project");
    let (status, problem) = second
        .job(job.identity())
        .expect("look the job up through another project");
    assert_eq!(
        json!({"status": status, "code": problem["code"]}),
        json!({"status": 404, "code": "job_not_found"}),
        "a job admitted in one project must stay invisible to every other project"
    );
}

#[test]
fn cancels_a_running_scenario_job_and_retains_it_after_project_reopen() {
    let mut service = ServiceBoot::new("aestra scenario")
        .start()
        .expect("start an owned service");
    let project = service.open_project().expect("open an owned project");
    let job = project.launch("move-away").expect("launch move-away");
    BoundaryObservation::new(&job, 1)
        .observed()
        .expect("observe the running job at a tick boundary");
    let (status, _) = job.cancel().expect("request cancellation");
    let terminal = job
        .terminal()
        .expect("poll to the cancelled terminal state");
    let (reopened_status, reopened) = project.reopen().expect("reopen the project");
    let (retained_status, retained) = project.job(job.identity()).expect("read the retained job");
    assert_eq!(
        json!({
            "acknowledged": status,
            "terminal": terminal["state"],
            "reopened_status": reopened_status,
            "same_project": retained["project_id"] == reopened["id"],
            "retained_status": retained_status,
            "retained": retained["state"]
        }),
        json!({
            "acknowledged": 202,
            "terminal": "cancelled",
            "reopened_status": 200,
            "same_project": true,
            "retained_status": 200,
            "retained": "cancelled"
        }),
        "the running cancellation must be acknowledged, reach a cancelled terminal state, and \
         survive reopening the project"
    );
}

/// The full self-describing CSV result of one launched scenario: metadata
/// round-trip, unit-bearing header, one downlink and one uplink row per tick,
/// and no legacy store.
struct LaunchedCsv {
    evidence: Value,
}
impl LaunchedCsv {
    fn observed() -> Result<Self, Failure> {
        let mut service = ServiceBoot::new("aestra scenario").start()?;
        let project = service.open_project()?;
        let job = project.launch("move-away")?;
        let terminal = job.terminal()?;
        if terminal["state"] != json!("succeeded") {
            return Err(format!("launched scenario did not succeed: {terminal}").into());
        }
        let csv = job.csv().observed()?;
        Ok(Self {
            evidence: json!({
                "provenance": csv.metadata("provenance")?,
                "configuration": csv.metadata("configuration")?,
                "header": csv.header(),
                "rows": csv.rows().len(),
                "legacy_store": job.csv().sidecar("result")?,
                "terminal_provenance": terminal["provenance"],
                "terminal_configuration": terminal["configuration"],
            }),
        })
    }
}

#[test]
fn publishes_one_self_describing_csv_result() {
    let observed = LaunchedCsv::observed().expect("launch move-away and read its CSV result");
    let evidence = observed.evidence;
    assert_eq!(
        evidence,
        json!({
            "provenance": evidence["terminal_provenance"],
            "configuration": evidence["terminal_configuration"],
            "header": [
                "tick [1]", "t_s [s]", "ue_id", "direction",
                "gnb_position_m_x [m]", "gnb_position_m_y [m]", "gnb_position_m_z [m]",
                "ue_position_m_x [m]", "ue_position_m_y [m]", "ue_position_m_z [m]",
                "gnb_orientation_bearing_deg [deg]", "gnb_orientation_downtilt_deg [deg]",
                "gnb_orientation_slant_deg [deg]",
                "ue_orientation_bearing_deg [deg]", "ue_orientation_downtilt_deg [deg]",
                "ue_orientation_slant_deg [deg]",
                "gnb_element_gain_dbi [dBi]", "gnb_array_power_gain_linear [1]",
                "gnb_total_gain_dbi [dBi]",
                "ue_element_gain_dbi [dBi]", "ue_array_power_gain_linear [1]",
                "ue_total_gain_dbi [dBi]",
                "propagation_path_loss_db [dB]", "propagation_horizontal_distance_m [m]",
                "propagation_spatial_distance_m [m]", "propagation_breakpoint_m [m]",
                "propagation_branch",
                "received_signal_w [W]", "received_signal_dbm [dBm]",
                "noise_w [W]", "noise_dbm [dBm]", "snr_db [dB]",
                "signal_integration_bandwidth_hz [Hz]",
                "noise_equivalent_bandwidth_hz [Hz]",
                "phy_delivered [1]", "phy_errored [1]", "phy_bler [1]",
                "phy_offered_bits [bit]", "phy_goodput_bits [bit]"
            ],
            "rows": MOVE_AWAY_TICKS * 2,
            "legacy_store": false,
            "terminal_provenance": evidence["terminal_provenance"],
            "terminal_configuration": evidence["terminal_configuration"],
        }),
        "the CSV must round-trip the run's provenance and resolved configuration, carry \
         every column unit, hold one downlink and one uplink row per tick, and leave no JSON-lines store"
    );
}

/// The PHY evidence of one launched scenario run: the first row's PHY and
/// traffic cells, the recorded curve version and the resolved seed.
struct LaunchedPhy {
    evidence: Value,
}
impl LaunchedPhy {
    fn observed() -> Result<Self, Failure> {
        let mut service = ServiceBoot::new("aestra scenario").start()?;
        let project = service.open_project()?;
        let job = project.launch("move-away")?;
        let terminal = job.terminal()?;
        if terminal["state"] != json!("succeeded") {
            return Err(format!("launched scenario did not succeed: {terminal}").into());
        }
        let csv = job.csv().observed()?;
        let first = csv
            .rows()
            .first()
            .cloned()
            .ok_or("the launched result has no rows")?;
        Ok(Self {
            evidence: json!({
                "delivered": first["phy_delivered"],
                "errored": first["phy_errored"],
                "bler": first["phy_bler"],
                "offered_bits": first["phy_offered_bits"],
                "goodput_bits": first["phy_goodput_bits"],
                "curve_version": terminal["provenance"]["bler_curves"]["version"],
                "seed": terminal["configuration"]["phy"]["downlink"]["seed"],
            }),
        })
    }
}

#[test]
fn a_launched_scenario_carries_seeded_phy_and_traffic_columns() {
    let evidence = LaunchedPhy::observed().expect("launch move-away and read its PHY columns");
    assert_eq!(
        evidence.evidence,
        json!({
            "delivered": 0.0,
            "errored": 0.0,
            "bler": 0.0,
            "offered_bits": 0.0,
            "goodput_bits": 0.0,
            "curve_version": "pdsch-bler-v1",
            "seed": 42
        }),
        "the launched run must carry its per-tick PHY columns through the HTTP API with the \
         curve version in provenance and the seed in the resolved configuration; the \
         reference trajectory's SNR lies above the generated grid, so its below-capacity \
         load offers no whole block and no verdict is fabricated"
    );
}

/// Two launches of the same seeded catalog scenario observed through the HTTP
/// API: the per-row PHY verdict cells of both runs plus the resolved seeds,
/// compared for replay.
struct RelaunchedPhy {
    evidence: Value,
}
impl RelaunchedPhy {
    fn observed() -> Result<Self, Failure> {
        let mut service = ServiceBoot::new("aestra scenario").start()?;
        let project = service.open_project()?;
        let mut runs = Vec::new();
        let mut seeds = Vec::new();
        for _ in 0..2 {
            let job = project.launch("move-away")?;
            let terminal = job.terminal()?;
            if terminal["state"] != json!("succeeded") {
                return Err(format!("launched scenario did not succeed: {terminal}").into());
            }
            let csv = job.csv().observed()?;
            runs.push(
                csv.rows()
                    .iter()
                    .map(|row| {
                        json!([
                            row["phy_delivered"],
                            row["phy_errored"],
                            row["phy_bler"],
                            row["phy_offered_bits"],
                            row["phy_goodput_bits"],
                        ])
                    })
                    .collect::<Vec<_>>(),
            );
            seeds.push(terminal["configuration"]["phy"]["downlink"]["seed"].clone());
        }
        Ok(Self {
            evidence: json!({
                "replayed": runs[0] == runs[1],
                "rows": runs[0].len(),
                "seeds": seeds,
            }),
        })
    }
}

#[test]
fn a_relaunched_scenario_replays_its_seeded_columns() {
    let evidence =
        RelaunchedPhy::observed().expect("launch move-away twice and compare its PHY columns");
    assert_eq!(
        evidence.evidence,
        json!({"replayed": true, "rows": MOVE_AWAY_TICKS * 2, "seeds": [42, 42]}),
        "re-launching the same seeded scenario through the HTTP API must replay identical \
         per-row PHY verdict columns under the single recorded seed"
    );
}

#[test]
fn records_scenario_id_and_label_on_the_job() {
    let mut service = ServiceBoot::new("aestra scenario")
        .start()
        .expect("start an owned service");
    let project = service.open_project().expect("open an owned project");
    let job = project.launch("move-away").expect("launch move-away");
    let (_, admitted) = project.job(job.identity()).expect("read the admitted job");
    job.terminal().expect("poll to a terminal state");
    let (_, persisted) = project.job(job.identity()).expect("read the persisted job");
    assert_eq!(
        json!({
            "admitted_scenario_id": admitted["scenario_id"],
            "admitted_scenario_label": admitted["scenario_label"],
            "admitted_tick_count": admitted["configuration"]["tick_count"],
            "admitted_ue_count": admitted["configuration"]["ue_count"],
            "admitted_total_points": admitted["progress"]["total_points"],
            "persisted_scenario_id": persisted["scenario_id"],
            "persisted_scenario_label": persisted["scenario_label"]
        }),
        json!({
            "admitted_scenario_id": "move-away",
            "admitted_scenario_label": "Move Away",
            "admitted_tick_count": MOVE_AWAY_TICKS,
            "admitted_ue_count": 1,
            "admitted_total_points": MOVE_AWAY_TICKS,
            "persisted_scenario_id": "move-away",
            "persisted_scenario_label": "Move Away"
        }),
        "the admitted and persisted jobs must record the scenario identity and the atomically known counts"
    );
}

#[test]
fn rejects_a_non_empty_launch_body() {
    let mut service = ServiceBoot::new("aestra scenario")
        .start()
        .expect("start an owned service");
    let project = service.open_project().expect("open an owned project");
    let (status, problem) = LaunchAttempt::new(&project, "move-away", json!({"unexpected": true}))
        .observed()
        .expect("launch with a non-empty body");
    assert_eq!(
        json!({"status": status, "code": problem["code"]}),
        json!({"status": 400, "code": "invalid_action"}),
        "the atomic launch must require an empty JSON object body"
    );
}

#[test]
fn returns_404_for_an_unknown_scenario() {
    let mut service = ServiceBoot::new("aestra scenario")
        .start()
        .expect("start an owned service");
    let project = service.open_project().expect("open an owned project");
    let (status, problem) = LaunchAttempt::new(&project, "no-such-scenario", json!({}))
        .observed()
        .expect("request an unknown scenario");
    assert_eq!(
        json!({"status": status, "code": problem["code"]}),
        json!({"status": 404, "code": "scenario_not_found"}),
        "an unknown scenario id must return a clear 404"
    );
}

#[test]
fn returns_404_for_an_unknown_project() {
    let runtime = RuntimeSpace::new("aestra launch runtime ")
        .directory()
        .unwrap();
    let path = runtime.path().to_owned();
    let (ready, readiness) = std::sync::mpsc::channel();
    let home = tempfile::tempdir().unwrap();
    let home_path = home.path().to_owned();
    let thread = std::thread::spawn(move || {
        HttpService::new(&path, &home_path).serve(&mut Readiness::new(ready))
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
    let mut service = ServiceBoot::new("aestra scenario")
        .start()
        .expect("start an owned service");
    let project = service.open_project().expect("open an owned project");
    let first = project.launch("move-away").expect("first launch");
    let second = project.launch("move-away").expect("second launch");
    let first_terminal = first.terminal().expect("poll the first launch");
    let second_terminal = second.terminal().expect("poll the second launch");
    assert_eq!(
        json!({
            "distinct_ids": first.identity() != second.identity(),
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
    let mut service = ServiceBoot::new("aestra scenario")
        .start()
        .expect("start an owned service");
    let project = service.open_project().expect("open an owned project");
    let job = project.launch("move-away").expect("launch move-away");
    job.terminal().expect("poll to a terminal state");
    assert!(
        !job.csv().sidecar("ticks").expect("inspect the job store"),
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
        let mut service = ServiceBoot::new("aestra scenario").start()?;
        let project = service.open_project()?;
        let job = project.launch("move-away")?;
        let terminal = job.terminal()?;
        if terminal["state"] != json!("succeeded") {
            return Err(format!("launched scenario did not succeed: {terminal}").into());
        }
        let csv = job.csv().observed()?;
        let rows = csv.rows();
        Ok(Self {
            start_db: rows[0]["snr_db"]
                .as_f64()
                .ok_or("first row snr_db missing")?,
            end_db: rows[2 * (MOVE_AWAY_TICKS - 1)]["snr_db"]
                .as_f64()
                .ok_or("last downlink row snr_db missing")?,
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

/// The observed SNR of one launched perpendicular-crossing run at both
/// trajectory ends and the boresight crossing (tick 15 000, the closest
/// approach at `y = 0`), with the unit-bearing CSV header.
struct CrossingSnr {
    start_db: f64,
    crossing_db: f64,
    end_db: f64,
    header: Vec<String>,
}

impl CrossingSnr {
    fn observed() -> Result<Self, Failure> {
        let mut service = ServiceBoot::new("aestra scenario").start()?;
        let project = service.open_project()?;
        let job = project.launch("perpendicular-crossing")?;
        let terminal = job.terminal()?;
        if terminal["state"] != json!("succeeded") {
            return Err(format!("launched scenario did not succeed: {terminal}").into());
        }
        let csv = job.csv().observed()?;
        let snr_db = |index: usize| {
            csv.rows()
                .get(index)
                .and_then(|row| row["snr_db"].as_f64())
                .ok_or("snr_db missing from the result row")
        };
        Ok(Self {
            start_db: snr_db(0)?,
            crossing_db: snr_db(2 * CROSSING_TICK)?,
            end_db: snr_db(2 * (CROSSING_TICKS - 1))?,
            header: csv.header().to_owned(),
        })
    }
}

#[test]
fn peaks_snr_at_the_crossing_and_matches_at_the_symmetric_ends() {
    let snr = CrossingSnr::observed()
        .expect("launch the committed perpendicular-crossing scenario by its catalog id");
    assert!(
        snr.crossing_db > snr.start_db
            && snr.crossing_db > snr.end_db
            && (snr.start_db - snr.end_db).abs() <= SYMMETRIC_ENDS_TOLERANCE_DB
            && snr.header.contains(&"snr_db [dB]".to_owned()),
        "expected the crossing tick {CROSSING_TICK} SNR to peak above both symmetric \
         ends, the ends to agree within {SYMMETRIC_ENDS_TOLERANCE_DB} dB, and the CSV \
         header to carry snr_db [dB]; observed start {:.12} dB, crossing {:.12} dB, \
         end {:.12} dB, header {:?}",
        snr.start_db,
        snr.crossing_db,
        snr.end_db,
        snr.header
    );
}

const TWO_UE_TICKS: u64 = 20_000;
const TWO_UE_COUNT: u64 = 2;

/// The complete identity/count evidence of one launched two-UE run: terminal
/// progress stays in ticks while the result and CSV carry tick times UE
/// observations in canonical (tick, lexicographic UE) order.
struct TwoUeRun {
    evidence: Value,
}
impl TwoUeRun {
    fn observed() -> Result<Self, Failure> {
        let mut service = ServiceBoot::new("aestra two-ue scenario").start()?;
        let project = service.open_project()?;
        let job = project.launch("two-ue")?;
        let terminal = job.terminal()?;
        if terminal["state"] != json!("succeeded") {
            return Err(format!("launched two-ue scenario did not succeed: {terminal}").into());
        }
        let csv = job.csv().observed()?;
        let rows = csv.rows();
        let canonical = rows.iter().enumerate().all(|(ordinal, row)| {
            let ordinal = ordinal as u64;
            let pair = ordinal / 2;
            row["tick"].as_f64() == Some((pair / TWO_UE_COUNT) as f64)
                && row["ue_id"].as_str()
                    == Some(if pair.is_multiple_of(TWO_UE_COUNT) {
                        "ue_1"
                    } else {
                        "ue_2"
                    })
                && row["direction"].as_str()
                    == Some(if ordinal.is_multiple_of(2) {
                        "downlink"
                    } else {
                        "uplink"
                    })
        });
        Ok(Self {
            evidence: json!({
                "state": terminal["state"],
                "progress": terminal["progress"],
                "result_rows": terminal["result"]["rows"],
                "csv_rows": rows.len(),
                "header_has_ue_id": csv.header().contains(&"ue_id".to_owned()),
                "canonical_pair_order": canonical,
            }),
        })
    }
}

#[test]
fn completes_the_two_ue_scenario_with_eighty_thousand_canonically_ordered_rows() {
    let run = TwoUeRun::observed().expect("launch two-ue and read its CSV result");
    assert_eq!(
        run.evidence,
        json!({
            "state": "succeeded",
            "progress": {"completed_points": TWO_UE_TICKS, "total_points": TWO_UE_TICKS},
            "result_rows": TWO_UE_TICKS*TWO_UE_COUNT*2,
            "csv_rows": (TWO_UE_TICKS*TWO_UE_COUNT*2) as usize,
            "header_has_ue_id": true,
            "canonical_pair_order": true,
        }),
        "the two-UE job must complete 20 000 ticks, publish 80 000 canonically ordered \
         directional rows, and keep progress in ticks"
    );
}

/// The committed two-UE independent reference observations at ticks 0, 10000
/// and 19999 for both UEs, decoded from docs/science/reference/two-ue.
struct TwoUeReference {
    observations: Vec<Value>,
}
impl TwoUeReference {
    fn committed() -> Self {
        let reference: Value = serde_json::from_slice(
            &std::fs::read(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../docs/science/reference/two-ue/independent.json"),
            )
            .expect("read the committed two-UE independent reference"),
        )
        .expect("decode the committed two-UE independent reference");
        Self {
            observations: reference["observations"]
                .as_array()
                .expect("reference observations")
                .clone(),
        }
    }
}

/// One launched two-UE run with its decoded CSV rows: a failed launch or a
/// non-succeeded terminal state is a fixture error, never a test assertion.
struct LaunchedTwoUeRun {
    rows: Vec<Value>,
}
impl LaunchedTwoUeRun {
    fn observed() -> Result<Self, Failure> {
        let mut service = ServiceBoot::new("aestra two-ue deep observation").start()?;
        let project = service.open_project()?;
        let job = project.launch("two-ue")?;
        let terminal = job.terminal()?;
        if terminal["state"] != json!("succeeded") {
            return Err(format!("launched two-ue scenario did not succeed: {terminal}").into());
        }
        Ok(Self {
            rows: job.csv().observed()?.rows().to_vec(),
        })
    }
    /// The per-sample maximum absolute dB error of this run across both
    /// directions of the committed independent reference, one entry per sample.
    fn reference_errors(&self, reference: &TwoUeReference) -> Result<Vec<f64>, Failure> {
        reference
            .observations
            .iter()
            .map(|sample| {
                let downlink = (sample["tick"].as_u64().ok_or("reference tick missing")?
                    * TWO_UE_COUNT
                    + u64::from(sample["ue_id"].as_str() == Some("ue_2")))
                    * 2;
                let mut worst = 0.0_f64;
                for (offset, key) in [(0, "expected"), (1, "uplink_expected")] {
                    let row = self
                        .rows
                        .get(usize::try_from(downlink + offset)?)
                        .ok_or("reference sample row missing")?;
                    let observed_snr = row["snr_db"].as_f64().ok_or("observed snr_db missing")?;
                    let observed_loss = row["propagation_path_loss_db"]
                        .as_f64()
                        .ok_or("observed path loss missing")?;
                    let reference_snr = sample[key]["snr_db"]
                        .as_str()
                        .ok_or("reference snr_db missing")?
                        .parse::<f64>()
                        .map_err(|_| "reference snr_db must be decimal".to_owned())?;
                    let reference_loss = sample[key]["path_loss_db"]
                        .as_str()
                        .ok_or("reference path loss missing")?
                        .parse::<f64>()
                        .map_err(|_| "reference path loss must be decimal".to_owned())?;
                    worst = worst
                        .max((observed_snr - reference_snr).abs())
                        .max((observed_loss - reference_loss).abs());
                }
                Ok(worst)
            })
            .collect()
    }
    /// The stationary UE's SNR observations in canonical row order.
    fn stationary_snr_db(&self) -> Result<Vec<f64>, Failure> {
        self.rows
            .iter()
            .filter(|row| row["ue_id"] == json!("ue_2") && row["direction"] == json!("downlink"))
            .map(|row| {
                row["snr_db"]
                    .as_f64()
                    .ok_or("stationary snr_db missing".into())
            })
            .collect()
    }
}

#[test]
fn matches_the_committed_two_ue_independent_reference_samples() {
    let errors = LaunchedTwoUeRun::observed()
        .expect("launch two-ue and decode its CSV result")
        .reference_errors(&TwoUeReference::committed())
        .expect("compare every sample with the committed reference");
    assert!(
        errors.iter().all(|error| *error <= REFERENCE_TOLERANCE_DB),
        "all six committed reference samples in both directions must agree within \
         {REFERENCE_TOLERANCE_DB} dB; observed absolute errors {errors:?} dB"
    );
}

#[test]
fn keeps_the_stationary_ue_observations_constant_over_the_run() {
    let stationary = LaunchedTwoUeRun::observed()
        .expect("launch two-ue and decode its CSV result")
        .stationary_snr_db()
        .expect("extract the stationary UE observations");
    assert!(
        stationary.iter().all(|snr| *snr == stationary[0]),
        "the stationary UE's SNR must stay constant while the other UE moves; \
         observed first {:.12} dB, last {:.12} dB",
        stationary[0],
        stationary.last().copied().unwrap_or(f64::NAN)
    );
}

const THROUGHPUT_FALLOFF_TICKS: usize = 20_000;

/// The first and last row of one launched throughput-falloff run: the
/// delivered and errored block counts and the goodput bits at both ends.
struct ThroughputFalloffEdges {
    evidence: Value,
}

impl ThroughputFalloffEdges {
    fn observed() -> Result<Self, Failure> {
        let mut service = ServiceBoot::new("aestra throughput-falloff scenario").start()?;
        let project = service.open_project()?;
        let job = project.launch("throughput-falloff")?;
        let terminal = job.terminal()?;
        if terminal["state"] != json!("succeeded") {
            return Err(format!(
                "launched throughput-falloff scenario did not succeed: {terminal}"
            )
            .into());
        }
        let rows = job.csv().observed()?.rows().to_vec();
        let edge = |row: &Value| {
            json!({
                "delivered": row["phy_delivered"],
                "errored": row["phy_errored"],
                "goodput_bits": row["phy_goodput_bits"],
            })
        };
        Ok(Self {
            evidence: json!({
                "rows": rows.len(),
                "first": edge(&rows[0]),
                "last": edge(&rows[2 * (THROUGHPUT_FALLOFF_TICKS - 1)]),
            }),
        })
    }
}

#[test]
fn falls_from_full_goodput_to_zero_over_the_run() {
    let edges =
        ThroughputFalloffEdges::observed().expect("launch throughput-falloff and read its edges");
    assert_eq!(
        edges.evidence,
        json!({
            "rows": THROUGHPUT_FALLOFF_TICKS * 2,
            "first": {"delivered": 1.0, "errored": 0.0, "goodput_bits": 3072.0},
            "last": {"delivered": 0.0, "errored": 1.0, "goodput_bits": 0.0},
        }),
        "the first tick must deliver the full 3072-bit block and the last must error, \
         falling the delivered goodput from 6.144 Mbps to zero"
    );
}

/// The committed throughput-falloff independent reference's expected SNR at
/// both trajectory ends, in dB.
struct ThroughputFalloffReference {
    start_db: f64,
    end_db: f64,
}

impl ThroughputFalloffReference {
    fn committed() -> Self {
        let reference: Value = serde_json::from_slice(
            &std::fs::read(
                std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("../../docs/science/reference/throughput-falloff/independent.json"),
            )
            .expect("read the committed throughput-falloff independent reference"),
        )
        .expect("decode the committed throughput-falloff independent reference");
        let snr_db = |endpoint: &str| {
            reference["endpoints"][endpoint]["expected"]["snr_db"]
                .as_str()
                .expect("reference snr_db")
                .parse::<f64>()
                .expect("reference snr_db decimal")
        };
        Self {
            start_db: snr_db("start"),
            end_db: snr_db("end"),
        }
    }
}

/// The observed SNR of one launched throughput-falloff run at both ends.
struct LaunchedThroughputFalloffSnr {
    start_db: f64,
    end_db: f64,
}

impl LaunchedThroughputFalloffSnr {
    fn observed() -> Result<Self, Failure> {
        let mut service = ServiceBoot::new("aestra throughput-falloff scenario").start()?;
        let project = service.open_project()?;
        let job = project.launch("throughput-falloff")?;
        let terminal = job.terminal()?;
        if terminal["state"] != json!("succeeded") {
            return Err(format!(
                "launched throughput-falloff scenario did not succeed: {terminal}"
            )
            .into());
        }
        let rows = job.csv().observed()?.rows().to_vec();
        Ok(Self {
            start_db: rows[0]["snr_db"]
                .as_f64()
                .ok_or("first row snr_db missing")?,
            end_db: rows[2 * (THROUGHPUT_FALLOFF_TICKS - 1)]["snr_db"]
                .as_f64()
                .ok_or("last downlink row snr_db missing")?,
        })
    }
}

#[test]
fn matches_the_committed_independent_reference_snr_at_both_ends() {
    let reference = ThroughputFalloffReference::committed();
    let launched = LaunchedThroughputFalloffSnr::observed()
        .expect("launch throughput-falloff and read the SNR at both ends");
    assert_eq!(
        json!({
            "start_within_tolerance": (launched.start_db - reference.start_db).abs()
                <= REFERENCE_TOLERANCE_DB,
            "end_within_tolerance": (launched.end_db - reference.end_db).abs()
                <= REFERENCE_TOLERANCE_DB
        }),
        json!({"start_within_tolerance": true, "end_within_tolerance": true}),
        "the two-sample SNR spot check at both ends must match the committed \
         independent reference within {REFERENCE_TOLERANCE_DB} dB"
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
