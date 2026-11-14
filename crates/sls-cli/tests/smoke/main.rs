//! Black-box launch checks for the currently implemented SLS executable.

mod fixture;

use fixture::{Invocation, ProcessObservation};

#[test]
fn launches_in_a_clean_project() {
    assert_eq!(
        Invocation::new(&[])
            .exit_code()
            .expect("launch the real executable"),
        Some(0),
        "the scaffold must launch successfully from a fresh project directory",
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
fn leaves_an_uninitialized_project_untouched() {
    assert_eq!(
        Invocation::new(&[])
            .remaining_entries()
            .expect("inspect the fresh project"),
        0,
        "the current scaffold must not create project state while displaying help",
    );
}
