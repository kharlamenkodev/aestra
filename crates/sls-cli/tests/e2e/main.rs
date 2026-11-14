//! End-to-end smoke tests launch the real executable in isolated project folders.
//! These checks cover process behavior, not an unimplemented server or TUI.

mod commits;
mod fixtures;
#[cfg(unix)]
mod pipeline;
#[cfg(unix)]
mod pipeline_fixture;

mod invocation;

use invocation::{Invocation, ProcessObservation};

#[test]
fn opens_in_a_fresh_project_successfully() {
    assert_eq!(
        Invocation::new(&[]).exit_code().expect("launch sls"),
        Some(0),
        "default invocation must succeed outside the repository",
    );
}

#[test]
fn identifies_the_simulator_in_default_help() {
    assert_eq!(
        Invocation::new(&[])
            .stdout()
            .expect("read help")
            .lines()
            .next(),
        Some("5G NR system-level simulator."),
        "default help must identify the simulator",
    );
}

#[test]
fn explains_the_scaffold_status() {
    assert_eq!(
        Invocation::new(&[])
            .stdout()
            .expect("read help")
            .lines()
            .nth(2),
        Some("Development scaffold: simulation commands and the TUI are not implemented yet."),
        "default help must disclose the scaffold status",
    );
}

#[test]
fn leaves_a_fresh_project_untouched() {
    assert_eq!(
        Invocation::new(&[])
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
