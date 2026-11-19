//! End-to-end smoke tests launch the real executable in isolated project folders.
//! These checks cover shared-service lifecycle and CLI regression behavior.

mod commits;
mod conflict;
mod fixtures;
#[cfg(unix)]
mod pipeline;
#[cfg(unix)]
mod pipeline_fixture;

mod invocation;
mod monitor;
use monitor::{MonitorObservation, RemoteMonitor};
mod stopped;
use conflict::{ConflictObservation, HeldPort};
use stopped::StoppedService;
#[path = "../support/mod.rs"]
mod support;
use support::{Observation, Workflow};

use invocation::{Invocation, ProcessObservation};

#[test]
fn opens_help_in_a_fresh_project_successfully() {
    assert_eq!(
        Invocation::new(&["--help"])
            .exit_code()
            .expect("launch sls"),
        Some(0),
        "default invocation must succeed outside the repository",
    );
}

#[test]
fn identifies_the_simulator_in_explicit_help() {
    assert_eq!(
        Invocation::new(&["--help"])
            .stdout()
            .expect("read help")
            .lines()
            .next(),
        Some("5G NR system-level simulator."),
        "default help must identify the simulator",
    );
}

#[test]
fn explains_the_supported_numerical_submission() {
    assert_eq!(
        Invocation::new(&["--help"])
            .stdout()
            .expect("read help")
            .lines()
            .nth(2),
        Some(
            "Open the current project monitor or submit one antenna element with sls run --config sls.toml."
        ),
        "help must disclose supported scalar submission",
    );
}

#[test]
fn leaves_a_fresh_project_untouched() {
    assert_eq!(
        Invocation::new(&["--help"])
            .remaining_entries()
            .expect("inspect isolated project"),
        0,
        "displaying help must not initialize project state",
    );
}

#[test]
fn reports_version_successfully_outside_the_repository() {
    assert_eq!(
        Invocation::new(&["--version"])
            .exit_code()
            .expect("request version"),
        Some(0),
        "version must be available outside the repository",
    );
}

#[test]
fn reports_the_built_version() {
    assert_eq!(
        Invocation::new(&["--version"])
            .stdout()
            .expect("read version")
            .trim(),
        format!("sls {}", env!("CARGO_PKG_VERSION")),
        "version output must identify this build",
    );
}

#[test]
fn rejects_unsupported_options_with_exit_two() {
    assert_eq!(
        Invocation::new(&["--unknown-option"])
            .exit_code()
            .expect("reject option"),
        Some(2),
        "unsupported options must retain clap's usage-error exit code",
    );
}

#[test]
fn identifies_the_unsupported_option() {
    assert_eq!(
        Invocation::new(&["--unknown-option"])
            .stderr()
            .expect("read rejection")
            .lines()
            .next(),
        Some("error: unexpected argument '--unknown-option' found"),
        "argument rejection must identify the offending option on stderr",
    );
}

#[test]
fn reuses_one_server_for_subsequent_monitors() {
    assert_eq!(
        Workflow::new("reuse")
            .observe()
            .expect("reuse a discovered boot"),
        serde_json::json!({"same_boot":true,"same_project":true}),
        "subsequent clients must share boot and canonical project identity"
    );
}

#[test]
fn selects_distinct_projects_during_concurrent_startup() {
    assert_eq!(
        Workflow::new("concurrent")
            .observe()
            .expect("race two initial launches"),
        serde_json::json!({"same_boot":true,"different_project":true,"selected_root":true}),
        "simultaneous launches must share one service while preserving project selection"
    );
}

#[test]
fn exposes_the_monitor_project_to_external_http_clients() {
    assert_eq!(
        Workflow::new("external")
            .observe()
            .expect("observe through public HTTP"),
        serde_json::json!({"same_project":true,"jobs":{"items":[],"next_cursor":null}}),
        "HTTP clients must see the monitor's project and empty job page"
    );
}

#[test]
fn reports_invalid_discovery_without_starting_a_replacement() {
    assert_eq!(
        Workflow::new("invalid")
            .observe()
            .expect("replace a damaged registration"),
        serde_json::json!({"exit":1,"record":"{","started":false}),
        "damaged discovery must remain observable without starting a replacement"
    );
}
#[test]
fn replaces_stale_discovery_before_opening_a_monitor() {
    assert_eq!(
        Workflow::new("stale")
            .observe()
            .expect("replace a stale registration"),
        serde_json::json!({"ready":true,"empty":true,"root":true}),
        "stale ports must not prevent a fresh service startup"
    );
}
#[test]
fn refuses_a_competing_service_after_live_discovery_is_damaged() {
    assert_eq!(
        Workflow::new("invalid-live")
            .observe()
            .expect("observe lifetime ownership"),
        serde_json::json!({"exit":1,"same_boot":true}),
        "the lifetime lock must prevent duplicate services even with corrupted discovery"
    );
}
#[test]
fn reports_a_service_failure_during_monitor_refresh() {
    assert_eq!(
        Workflow::new("refresh-failure")
            .observe()
            .expect("refresh after shutdown"),
        serde_json::json!(1),
        "a failed refresh must terminate with a visible failure instead of a fabricated empty table"
    );
}

#[test]
fn reports_invalid_terminal_input_as_a_failure() {
    assert_eq!(
        Workflow::new("input-error")
            .observe()
            .expect("send invalid UTF-8 input"),
        serde_json::json!(1),
        "input read errors must not be treated as successful monitor closure"
    );
}

#[test]
fn keeps_the_server_alive_when_the_terminal_interrupts_the_monitor() {
    assert_eq!(
        Workflow::new("interrupt")
            .observe()
            .expect("interrupt only the client group"),
        serde_json::json!({"monitor_interrupted":true,"server_ready":true}),
        "terminal signals must not control the shared server lifetime"
    );
}

#[test]
fn rejects_shutdown_when_no_service_is_registered() {
    assert_eq!(
        StoppedService::new("missing")
            .observe()
            .expect("shutdown without discovery"),
        serde_json::json!({"exit":1,"started":false}),
        "shutdown must fail without creating a service when discovery is absent"
    );
}
#[test]
fn rejects_shutdown_when_the_service_record_is_stale() {
    assert_eq!(
        StoppedService::new("stale")
            .observe()
            .expect("shutdown a refused isolated listener"),
        serde_json::json!({"exit":1,"started":false}),
        "shutdown must fail without replacement startup when discovery is stale"
    );
}

#[test]
fn displays_a_job_received_from_a_contractual_http_peer() {
    assert_eq!(RemoteMonitor::new(serde_json::json!({"items":[{"id":"3250b235-98d5-4090-9d2e-25f0d937b4e1","state":"running","progress":{"completed_points":3,"total_points":11}}],"next_cursor":null})).row().expect("open the monitor over a nonempty peer page"), Some("3250b235-98d5-4090-9d2e-25f0d937b4e1  running  3/11".to_owned()), "the real monitor must display the received job rather than unconditional No jobs");
}
#[test]
fn rejects_a_malformed_job_page_in_the_real_monitor() {
    assert_eq!(
        RemoteMonitor::new(serde_json::json!({"items":"corrupt","next_cursor":null}))
            .exit()
            .expect("open the monitor over malformed peer data"),
        1,
        "malformed job data must produce a visible process failure instead of a fabricated empty table"
    );
}

struct MonitorExportExpectation {
    csv: &'static str,
    json_gain: f64,
    manifest_rows: u64,
    view_tokens: [&'static str; 4],
}
impl MonitorExportExpectation {
    fn new() -> Self {
        Self {
            csv: "gain_dbi [dBi],zenith_deg [deg],azimuth_deg [deg]\r\n2,122.5,32.5\r\n",
            json_gain: 2.0,
            manifest_rows: 1,
            view_tokens: [
                "gain 2 dBi at local zenith 122.5 deg, azimuth 32.5 deg",
                ".csv",
                ".json",
                ".manifest.json",
            ],
        }
    }
    fn observation(&self) -> serde_json::Value {
        Workflow::new("element-result-export")
            .observe()
            .expect("complete and export a scalar job through the actual TUI")
    }
    fn files(&self, observed: &serde_json::Value) -> serde_json::Value {
        serde_json::json!({
            "exit": observed["exit"],
            "csv": observed["csv"],
            "json_gain": observed["json"]["rows"][0]["gain_dbi"],
            "manifest_rows": observed["manifest"]["row_count"]
        })
    }
    fn expected_files(&self) -> serde_json::Value {
        serde_json::json!({
            "exit":0,
            "csv":self.csv,
            "json_gain":self.json_gain,
            "manifest_rows":self.manifest_rows
        })
    }
    fn missing_tokens(&self, view: &str) -> Vec<String> {
        self.view_tokens
            .iter()
            .filter(|token| !view.contains(**token))
            .map(|token| (*token).to_owned())
            .collect()
    }
}

#[test]
fn completes_a_real_element_job_and_exports_it_from_the_monitor() {
    let expectation = MonitorExportExpectation::new();
    let observed = expectation.observation();
    assert_eq!(
        expectation.files(&observed),
        expectation.expected_files(),
        "the monitor e interaction must write complete JSON, CSV and manifest files"
    );
}

#[test]
fn renders_the_result_and_export_paths_after_the_monitor_export() {
    let expectation = MonitorExportExpectation::new();
    let observed = expectation.observation();
    let view = observed["view"].as_str().expect("monitor view text");
    assert_eq!(
        expectation.missing_tokens(view),
        Vec::<String>::new(),
        "expected monitor result and all export paths, observed {view}"
    );
}

#[test]
fn returns_a_detached_job_identifier() {
    assert_eq!(
        Workflow::new("element-detach")
            .observe()
            .expect("observe isolated submission"),
        serde_json::json!({"exit":0,"identifier":true,"state":"succeeded"}),
        "verify detach CLI submission contract"
    );
}

#[test]
fn matches_the_external_http_result_from_cli() {
    assert_eq!(
        Workflow::new("element-equivalence")
            .observe()
            .expect("observe isolated submission"),
        serde_json::json!(true),
        "verify equivalence CLI submission contract"
    );
}

#[test]
fn rejects_malformed_toml() {
    assert_eq!(
        Workflow::new("element-malformed")
            .observe()
            .expect("observe isolated submission"),
        serde_json::json!(1),
        "verify malformed CLI submission contract"
    );
}

#[test]
fn rejects_unsupported_toml_models() {
    assert_eq!(
        Workflow::new("element-rejected")
            .observe()
            .expect("observe isolated submission"),
        serde_json::json!(1),
        "verify rejected CLI submission contract"
    );
}

#[test]
fn reports_failed_numerical_jobs() {
    assert_eq!(
        Workflow::new("element-failed")
            .observe()
            .expect("observe isolated submission"),
        serde_json::json!({"exit":1,"failure":true}),
        "verify failed CLI submission contract"
    );
}

#[test]
fn rejects_nonfinite_toml_angles() {
    assert_eq!(
        Workflow::new("element-nan")
            .observe()
            .expect("observe isolated submission"),
        serde_json::json!(1),
        "verify nan CLI submission contract"
    );
}

#[test]
fn reports_missing_configuration_files() {
    assert_eq!(
        Workflow::new("element-missing")
            .observe()
            .expect("observe isolated submission"),
        serde_json::json!(1),
        "verify missing CLI submission contract"
    );
}

#[test]
fn detaches_an_oriented_endpoint_job_and_retains_its_completed_result() {
    assert_eq!(
        support::Workflow::new("endpoints-detach")
            .observe()
            .expect("detach supported endpoint job"),
        serde_json::json!({"exit":0,"identifier":true,"state":"succeeded"}),
        "detach must print the admitted UUID and leave endpoint execution alive"
    );
}

macro_rules! assert_endpoint_agreement {
    ($workflow:expr, $contract:expr) => {{
        let comparison = $workflow
            .observe()
            .expect("observe oriented endpoint contract");
        assert_eq!(
            comparison
                .get("observed")
                .expect("observed response required"),
            comparison
                .get("expected")
                .expect("reference response required"),
            "{}",
            $contract
        );
    }};
}
#[test]
fn returns_the_same_oriented_result_through_cli_and_http() {
    assert_endpoint_agreement!(
        Workflow::new("endpoints-http"),
        "CLI JSON must equal the external HTTP result envelope"
    );
}
#[test]
fn preserves_the_complete_oriented_input_after_the_toml_file_changes() {
    assert_endpoint_agreement!(
        Workflow::new("endpoints-snapshot"),
        "editing TOML must preserve the complete admitted configuration"
    );
}
#[test]
fn exits_successfully_after_waiting_for_an_oriented_job() {
    assert_eq!(
        Workflow::new("endpoints-exit")
            .observe()
            .expect("wait for oriented CLI process"),
        serde_json::json!(0),
        "a supported oriented submission must exit successfully"
    );
}
#[test]
fn renders_the_oriented_global_direction_in_the_running_monitor() {
    assert_eq!(
        Workflow::new("endpoints-global-view")
            .observe()
            .expect("refresh oriented monitor"),
        serde_json::json!(
            "global gNodeB -> UE zenith 90 deg, azimuth 0 deg; matched single polarization"
        ),
        "monitor must render the submitted global link direction and polarization"
    );
}
macro_rules! assert_rendered_direction {
    ($workflow:expr, $expected:expr) => {{
        let observed = $workflow.observe().expect("observe monitor local direction");
        let values: [f64;2] = serde_json::from_value(observed).expect("local angles must be numbers");
        let expected: [f64;2] = $expected;
        assert!(values.iter().zip(expected).all(|(actual,reference)| (actual-reference).abs() <= 1e-10),
            "expected monitor [zenith,azimuth] {expected:?} deg, observed {values:?} deg; absolute tolerance 1e-10 deg");
    }};
}
#[test]
fn renders_the_gnodeb_local_direction_in_the_running_monitor() {
    assert_rendered_direction!(Workflow::new("endpoints-gnb-view"), [90.0, -32.5]);
}
#[test]
fn renders_the_ue_local_direction_in_the_running_monitor() {
    assert_rendered_direction!(Workflow::new("endpoints-ue-view"), [90.0, 0.0]);
}
macro_rules! assert_rendered_gain {
    ($workflow:expr, $expected:expr) => {{
        let observed = $workflow.observe().expect("observe monitor UE gain");
        let gain = observed.as_f64().expect("rendered UE gain must be a number");
        let expected: f64 = $expected;
        assert!((gain-expected).abs() <= 1e-9,
            "expected monitor UE gain {expected} dBi, observed {gain} dBi; absolute tolerance 1e-9 dB");
    }};
}
#[test]
fn renders_the_ue_gain_in_the_running_monitor() {
    assert_rendered_gain!(Workflow::new("endpoints-ue-gain"), 8.0);
}

mod arrays;

mod pages;
mod sweeps;

mod propagation;

mod budget;

mod distance;

mod scenario;

#[test]
fn displays_the_actual_monitor_cancellation_outcome() {
    assert_eq!(
        Workflow::new("cancel-view")
            .observe()
            .expect("observe actual monitor cancellation"),
        serde_json::json!("cancelled  0/1"),
        "the actual TUI must show cancellation and truthful zero-point progress"
    );
}

#[test]
fn opens_the_default_browser_at_the_discovered_address() {
    let observed = Workflow::new("browser-ui")
        .observe()
        .expect("open the UI in the stubbed browser");
    let port = observed["port"].as_u64().expect("published port");
    assert_eq!(
        observed,
        serde_json::json!({
            "exit": 0,
            "printed": format!("SLS UI: http://localhost:{port}"),
            "opened": format!("http://localhost:{port}"),
            "port": port
        }),
        "the stub-recorded URL and the stdout line must match the discovered server.json port"
    );
}

#[test]
fn reports_a_clear_failure_when_the_configured_port_is_taken() {
    let conflict = HeldPort::new(&["server", "serve"])
        .outcome()
        .expect("observe the held-port startup");
    assert!(
        conflict.exit != 0
            && conflict.stderr.contains(&conflict.port.to_string())
            && conflict.stderr.contains("server.toml"),
        "serve must exit nonzero naming port {} and the configuration file; exit {}, stderr: {}",
        conflict.port,
        conflict.exit,
        conflict.stderr
    );
}
