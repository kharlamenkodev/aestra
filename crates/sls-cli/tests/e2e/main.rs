//! End-to-end smoke tests launch the real executable in isolated project folders.
//! These checks cover shared-service lifecycle and CLI regression behavior.

mod aestra;
mod commits;
mod conflict;
mod fixtures;
#[cfg(unix)]
mod pipeline;
#[cfg(unix)]
mod pipeline_fixture;

mod init;
mod installer;
mod invocation;
mod plot;
mod scenario;
mod stopped;
mod tray;
use conflict::{ConflictObservation, HeldPort};
use stopped::StoppedService;
#[path = "../support/commands.rs"]
mod commands;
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
fn explains_the_browser_surface() {
    assert_eq!(
        Invocation::new(&["--help"])
            .stdout()
            .expect("read help")
            .lines()
            .nth(2),
        Some("Open the Aestra UI in the default browser."),
        "help must disclose the browser surface",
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
        format!("aestra {}", env!("CARGO_PKG_VERSION")),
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
fn rejects_the_retired_submission_subcommand_with_exit_two() {
    assert_eq!(
        Invocation::new(&["run", "--config", "sls.toml"])
            .exit_code()
            .expect("reject the retired subcommand"),
        Some(2),
        "the removed submission surface must retain clap's usage-error exit code",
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
fn opens_the_default_browser_at_the_discovered_address() {
    let observed = Workflow::new("browser-ui")
        .observe()
        .expect("open the UI in the stubbed browser");
    let port = observed["port"].as_u64().expect("published port");
    assert_eq!(
        observed,
        serde_json::json!({
            "exit": 0,
            "printed": format!("Aestra UI: http://localhost:{port}"),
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
