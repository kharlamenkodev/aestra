//! End-to-end smoke tests launch the real executable in isolated project folders.
//! These checks cover shared-service lifecycle and CLI regression behavior.

mod commits;
mod fixtures;
#[cfg(unix)]
mod pipeline;
#[cfg(unix)]
mod pipeline_fixture;

mod invocation;
mod monitor;
use monitor::{MonitorObservation, RemoteMonitor};
mod stopped;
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

#[test]
fn completes_a_real_element_job_and_inspects_its_result_in_the_monitor() {
    assert_eq!(
        Workflow::new("element-result")
            .observe()
            .expect("complete supported scalar job"),
        serde_json::json!({"exit":0,"gain_dbi":2.0,"monitor":true}),
        "CLI and monitor must expose the real completed element observation"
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
