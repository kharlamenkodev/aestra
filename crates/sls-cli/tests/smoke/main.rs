//! Black-box launch checks for the currently implemented SLS executable.

mod fixture;
#[path = "../support/mod.rs"]
mod support;
use support::{Observation, Workflow};

use fixture::{Invocation, ProcessObservation};

#[test]
fn opens_a_ready_project_monitor() {
    assert_eq!(
        Workflow::new("ready")
            .observe()
            .expect("open a ready isolated monitor"),
        serde_json::json!({"ready":true,"empty":true,"root":true}),
        "a plain invocation must render the selected project after HTTP readiness"
    );
}

macro_rules! assert_retained_boot {
    ($observation:expr) => {{
        let observation = $observation.expect("close only the monitor and observe its server");
        assert_eq!(
            observation["actual"], observation["expected"],
            "closing the monitor must retain the original server boot identity"
        );
    }};
}

#[test]
fn keeps_the_shared_server_alive_after_monitor_exit() {
    assert_retained_boot!(Workflow::new("close").observe());
}

#[test]
fn shuts_down_the_owned_server_explicitly() {
    assert_eq!(
        Workflow::new("shutdown")
            .observe()
            .expect("stop the isolated server"),
        serde_json::json!(0),
        "explicit shutdown must succeed and release the service lifetime lock"
    );
}

#[test]
fn responds_to_a_help_request() {
    assert_eq!(
        Invocation::new(&["--help"])
            .exit_code()
            .expect("request executable help"),
        Some(0),
        "the executable must handle an explicit help request successfully",
    );
}

#[test]
fn reports_the_built_version_successfully() {
    assert_eq!(
        Invocation::new(&["--version"])
            .reply()
            .expect("observe the version response"),
        (Some(0), format!("sls {}", env!("CARGO_PKG_VERSION"))),
        "the version response must pair success with this build's version",
    );
}

#[test]
fn rejects_an_unsupported_option() {
    assert_eq!(
        Invocation::new(&["--unrecognized-smoke-option"])
            .exit_code()
            .expect("observe argument rejection"),
        Some(2),
        "the executable must reject unsupported options instead of silently accepting them",
    );
}

#[test]
fn leaves_an_uninitialized_project_untouched_when_requesting_help() {
    assert_eq!(
        Invocation::new(&["--help"])
            .remaining_entries()
            .expect("inspect the fresh project"),
        0,
        "explicit help must not create project state",
    );
}

#[test]
fn redraws_the_monitor_on_a_real_terminal() {
    assert_eq!(
        Workflow::new("terminal")
            .observe()
            .expect("open a controlled PTY"),
        serde_json::json!(true),
        "the monitor must redraw in place on terminal output"
    );
}

#[test]
fn exports_readable_csv_with_the_real_executable() {
    let observed = Workflow::new("element-result-export-smoke")
        .observe()
        .expect("complete and export a supported scalar job");
    assert_eq!(
        observed["csv"], "gain_dbi [dBi],zenith_deg [deg],azimuth_deg [deg]\r\n2,122.5,32.5\r\n",
        "the real export command must write a readable unit-bearing CSV row"
    );
}

#[test]
fn exports_a_unit_manifest_with_the_real_executable() {
    let observed = Workflow::new("element-result-export-smoke")
        .observe()
        .expect("complete and export a supported scalar job");
    let expected = serde_json::from_str::<serde_json::Value>(r#"[{"key":"gain_dbi","unit":"dBi","kind":"number"},{"key":"zenith_deg","unit":"deg","kind":"number"},{"key":"azimuth_deg","unit":"deg","kind":"number"}]"#).expect("decode independent manifest reference");
    assert_eq!(
        observed["manifest"]["columns"], expected,
        "the real export command must write a manifest naming every column and unit"
    );
}

macro_rules! assert_oriented_gain {
    ($workflow:expr, $expected:expr) => {{
        let observed = $workflow.observe().expect("complete oriented job through compiled client/server");
        let gain = observed.as_f64().expect("completed gNodeB gain must be a number");
        let expected: f64 = $expected;
        assert!((gain-expected).abs() <= 1e-9,
            "expected completed gNodeB gain {expected} dBi, observed {gain} dBi; absolute tolerance 1e-9 dB");
    }};
}
#[test]
fn completes_an_oriented_endpoint_job_with_an_off_boresight_gain() {
    assert_oriented_gain!(Workflow::new("endpoints-wait"), 5.0);
}

#[test]
fn completes_a_tiny_real_array_response_with_direct_path_phase() {
    assert_array_coefficient!(Workflow::new("array-coefficient"));
}
macro_rules! assert_array_coefficient {
    ($workflow:expr) => {{
        let observed=$workflow.observe().expect("complete tiny real array response").as_f64().expect("array coefficient must be numerical");
        let expected = -12.619146889603866;
        assert!((observed-expected).abs() <= 2e-7,"expected array coefficient imaginary component {expected}, observed {observed}; absolute tolerance 2e-7");
    }};
}
use assert_array_coefficient;

#[test]
fn completes_and_displays_a_tiny_three_point_angular_sweep() {
    assert_array_coefficient_sweep!(Workflow::new("sweep-smoke"));
}
macro_rules! assert_array_coefficient_sweep {
    ($workflow:expr) => {{
        let observed = $workflow
            .observe()
            .expect("complete tiny angular sweep")
            .as_f64()
            .expect("array power");
        assert!(
            (observed - 2.0).abs() <= 1e-9,
            "expected coherent two-element power 2 linear, observed {observed}"
        );
    }};
}
use assert_array_coefficient_sweep;

#[test]
fn completes_and_displays_a_tiny_scalar_los_job() {
    assert_eq!(
        Workflow::new("los-smoke")
            .observe()
            .expect("complete real scalar LOS job"),
        serde_json::json!(74.62859463890854),
        "client/server and monitor must expose the unit-labelled reference LOS attenuation"
    );
}

#[test]
fn completes_one_tiny_aggregate_link_budget() {
    assert_eq!(
        Workflow::new("budget-smoke")
            .observe()
            .expect("complete real budget smoke")["observed"],
        serde_json::json!(60.0),
        "tiny budget must produce expected rounded SNR 60 dB and render the bounded monitor"
    );
}

#[test]
fn completes_and_displays_a_tiny_two_point_distance_sweep() {
    assert_eq!(
        Workflow::new("distance-smoke")
            .observe()
            .expect("tiny distance workflow"),
        serde_json::json!(1),
        "tiny distance job must complete and expose its last ordered row in the monitor"
    );
}

#[test]
fn cancels_one_controlled_job_from_the_real_monitor() {
    assert_eq!(
        Workflow::new("cancel")
            .observe()
            .expect("cancel through public HTTP from the actual TUI"),
        serde_json::json!("cancelled"),
        "real monitor cancellation must reach the public terminal outcome"
    );
}

#[test]
fn completes_a_tiny_timeline_scenario() {
    assert_eq!(
        Workflow::new("timeline-smoke")
            .observe()
            .expect("complete a tiny timeline scenario through the real executable"),
        serde_json::json!({"exit": 0, "ticks": 2, "finite": true, "ordered": true, "stored": 1}),
        "a two-tick scenario must stream into job storage and complete with two ordered rows"
    );
}

#[path = "../support/persistence.rs"]
mod persistence;
use persistence::{ReopenedMonitor, RestartObservation};
#[test]
fn reopens_a_completed_result_in_the_actual_monitor_after_service_restart() {
    assert_eq!(
        ReopenedMonitor::new(std::path::Path::new(env!("CARGO_BIN_EXE_sls")))
            .gain_line()
            .expect("restart owned services and reopen the actual TUI"),
        "gain 2 dBi at local zenith 122.5 deg, azimuth 32.5 deg",
        "the reopened project must show its historical numerical result without TOML"
    );
}
