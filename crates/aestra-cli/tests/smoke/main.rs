//! Black-box launch checks for the currently implemented Aestra executable.

mod fixture;
#[path = "../support/mod.rs"]
mod support;
use support::{Observation, Workflow};

use fixture::{Invocation, ProcessObservation};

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
        (Some(0), format!("aestra {}", env!("CARGO_PKG_VERSION"))),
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
fn shows_help_on_bare_invocation_without_creating_state() {
    assert_eq!(
        Invocation::new(&[])
            .remaining_entries()
            .expect("observe bare invocation"),
        0,
        "bare invocation must show help without creating Project or runtime state",
    );
}

#[test]
fn displays_successful_help_without_runtime_environment() {
    assert_eq!(
        Invocation::new(&[])
            .reply()
            .expect("request default help")
            .0,
        Some(0),
        "bare invocation must succeed without HOME or an existing runtime directory",
    );
}

#[test]
fn rejects_the_removed_browser_command() {
    assert_eq!(
        Invocation::new(&["ui"]).exit_code().expect("reject ui"),
        Some(2),
        "the removed ui command must report a usage error",
    );
}
