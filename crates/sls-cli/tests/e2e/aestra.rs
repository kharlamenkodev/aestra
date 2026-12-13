//! Executable-boundary checks for the primary `aestra` command and its
//! retained `sls` compatibility alias over one shared server and Project store.

#[path = "../support/commands.rs"]
mod commands;

use super::support::{Launch, Observation, Process, ProcessResult, RuntimeCleanup, ServiceCleanup};
use commands::{Capture, CommandName, Installed, InstalledCommands, OwnedWorkspace, Workspace};
use serde_json::{Value, json};
use sls_server::{Exchange, Failure, HttpClient};
use std::path::Path;
use std::time::Duration;

const WAIT_BOUND: Duration = Duration::from_secs(240);

struct HelpReply<'a> {
    executable: &'a Path,
}

impl Observation for HelpReply<'_> {
    fn observe(&self) -> Result<Value, Failure> {
        let space = Workspace::acquire()?;
        let output = space.process(self.executable, &["--help"]).capture()?;
        let stdout = String::from_utf8(output.stdout)?;
        let usage = stdout
            .lines()
            .find(|line| line.starts_with("Usage: "))
            .ok_or("help output carries no Usage line")?;
        Ok(json!({
            "exit": output.status.code(),
            "usage": usage,
            "mentions_legacy_alias": stdout.contains(
                "The legacy `sls` command remains available as a compatibility alias."
            ),
        }))
    }
}

struct VersionReply<'a> {
    executable: &'a Path,
}

impl Observation for VersionReply<'_> {
    fn observe(&self) -> Result<Value, Failure> {
        let space = Workspace::acquire()?;
        let output = space.process(self.executable, &["--version"]).capture()?;
        Ok(json!({
            "exit": output.status.code(),
            "stdout": String::from_utf8(output.stdout)?.trim(),
        }))
    }
}

struct RejectedOption<'a> {
    executable: &'a Path,
}

impl Observation for RejectedOption<'_> {
    fn observe(&self) -> Result<Value, Failure> {
        let space = Workspace::acquire()?;
        let output = space
            .process(self.executable, &["--unknown-option"])
            .capture()?;
        let stderr = String::from_utf8(output.stderr)?;
        Ok(json!({
            "exit": output.status.code(),
            "diagnostic": stderr.lines().next(),
        }))
    }
}

struct UnregisteredShutdown<'a> {
    executable: &'a Path,
}

impl Observation for UnregisteredShutdown<'_> {
    fn observe(&self) -> Result<Value, Failure> {
        let space = Workspace::acquire()?;
        let output = space
            .process(self.executable, &["server", "shutdown"])
            .capture()?;
        let stderr = String::from_utf8(output.stderr)?;
        Ok(json!({
            "exit": output.status.code(),
            "prefix": stderr.split(':').next(),
            "started": space.runtime().join("server.log").exists(),
        }))
    }
}

struct MixedCompletion;

impl Observation for MixedCompletion {
    fn observe(&self) -> Result<Value, Failure> {
        let installed = InstalledCommands::acquire()?;
        let space = Workspace::acquire()?;
        let _runtime_cleanup = RuntimeCleanup::new(space.runtime());
        space
            .process(
                &installed.executable(CommandName::Sls),
                &["project", "init"],
            )
            .succeed()?;
        let legacy = installed.executable(CommandName::Sls);
        let primary = installed.executable(CommandName::Aestra);
        let admitted = space
            .process(&primary, &["run", "move-away", "--detach", "--quiet"])
            .succeed()?;
        let job = String::from_utf8(admitted.stdout)?.trim().to_owned();
        let launched_boot = space.boot()?;
        let _service_cleanup = ServiceCleanup::acquire(&launched_boot)?;
        let inspected = space
            .process(&legacy, &["inspect", &job, "--json"])
            .succeed()?;
        let during: Value = serde_json::from_slice(&inspected.stdout)?;
        let waiter =
            Process::with_executable(space.runtime(), space.project(), &["wait", &job], &legacy)
                .launch()?;
        let wait_exit = waiter.exit_within(WAIT_BOUND)?;
        let settled = space
            .process(&primary, &["inspect", &job, "--json"])
            .succeed()?;
        let terminal: Value = serde_json::from_slice(&settled.stdout)?;
        let (_, health) =
            HttpClient::new(launched_boot.port).exchange("GET", "/v1/health", None)?;
        let plotted = space.plots_png(&legacy, &job)?;
        let shutdown = space.process(&primary, &["server", "shutdown"]).succeed()?;
        Ok(json!({
            "launch_exit": admitted.status.code(),
            "same_boot": space.boot()? == launched_boot,
            "healthy_boot": health["server_id"] == launched_boot.server_id.to_string(),
            "inspected_scenario": during["scenario_id"],
            "preserved_revision": during["provenance"]["model_revision"],
            "wait_exit": wait_exit,
            "terminal_state": terminal["state"],
            "result_csv": space.project().join(format!(".sls/jobs/{job}.csv")).is_file(),
            "plot_png_signature": plotted,
            "shutdown_exit": shutdown.status.code(),
        }))
    }
}

struct MixedControl;

impl Observation for MixedControl {
    fn observe(&self) -> Result<Value, Failure> {
        let installed = InstalledCommands::acquire()?;
        let space = Workspace::acquire()?;
        let _runtime_cleanup = RuntimeCleanup::new(space.runtime());
        let primary = installed.executable(CommandName::Aestra);
        let legacy = installed.executable(CommandName::Sls);
        space.process(&primary, &["project", "init"]).succeed()?;
        let admitted = space
            .process(&legacy, &["run", "move-away", "--detach", "--quiet"])
            .succeed()?;
        let job = String::from_utf8(admitted.stdout)?.trim().to_owned();
        let launched_boot = space.boot()?;
        let _service_cleanup = ServiceCleanup::acquire(&launched_boot)?;
        let inspected = space
            .process(&primary, &["inspect", &job, "--json"])
            .succeed()?;
        let during: Value = serde_json::from_slice(&inspected.stdout)?;
        let stopped = space.process(&primary, &["stop", &job]).succeed()?;
        let waiter =
            Process::with_executable(space.runtime(), space.project(), &["wait", &job], &legacy)
                .launch()?;
        let cancel_exit = waiter.exit_within(Duration::from_secs(30))?;
        let settled = space
            .process(&primary, &["inspect", &job, "--json"])
            .succeed()?;
        let terminal: Value = serde_json::from_slice(&settled.stdout)?;
        let status = space
            .process(&primary, &["server", "status", "--json"])
            .succeed()?;
        let reported: Value = serde_json::from_slice(&status.stdout)?;
        let shutdown = space.process(&legacy, &["server", "shutdown"]).succeed()?;
        Ok(json!({
            "observed_job": during["id"] == job,
            "preserved_revision": during["provenance"]["model_revision"],
            "stop_exit": stopped.status.code(),
            "cancel_exit": cancel_exit,
            "terminal_state": terminal["state"],
            "same_server": reported["server_id"] == launched_boot.server_id.to_string(),
            "shutdown_exit": shutdown.status.code(),
        }))
    }
}

#[test]
fn identifies_aestra_and_its_retained_alias_in_primary_help() {
    assert_eq!(
        HelpReply {
            executable: Path::new(env!("CARGO_BIN_EXE_aestra")),
        }
        .observe()
        .expect("request primary help"),
        json!({
            "exit": 0,
            "usage": "Usage: aestra [OPTIONS] [COMMAND]",
            "mentions_legacy_alias": true,
        }),
        "primary help must present the aestra usage spelling and the retained sls alias"
    );
}

#[test]
fn identifies_aestra_and_its_retained_alias_in_legacy_help() {
    assert_eq!(
        HelpReply {
            executable: Path::new(env!("CARGO_BIN_EXE_sls")),
        }
        .observe()
        .expect("request legacy help"),
        json!({
            "exit": 0,
            "usage": "Usage: aestra [OPTIONS] [COMMAND]",
            "mentions_legacy_alias": true,
        }),
        "legacy sls help must present the same Aestra identity and preferred usage spelling"
    );
}

#[test]
fn reports_the_aestra_version_from_the_primary_command() {
    assert_eq!(
        VersionReply {
            executable: Path::new(env!("CARGO_BIN_EXE_aestra")),
        }
        .observe()
        .expect("request primary version"),
        json!({"exit": 0, "stdout": format!("aestra {}", env!("CARGO_PKG_VERSION"))}),
        "the primary executable must report the built version under the Aestra identity"
    );
}

#[test]
fn reports_the_aestra_version_from_the_legacy_command() {
    assert_eq!(
        VersionReply {
            executable: Path::new(env!("CARGO_BIN_EXE_sls")),
        }
        .observe()
        .expect("request legacy version"),
        json!({"exit": 0, "stdout": format!("aestra {}", env!("CARGO_PKG_VERSION"))}),
        "the compatibility executable must report the built version under the Aestra identity"
    );
}

#[test]
fn rejects_an_unsupported_option_under_the_primary_command() {
    assert_eq!(
        RejectedOption {
            executable: Path::new(env!("CARGO_BIN_EXE_aestra")),
        }
        .observe()
        .expect("reject an unsupported primary option"),
        json!({
            "exit": 2,
            "diagnostic": "error: unexpected argument '--unknown-option' found",
        }),
        "unsupported options must retain the usage-error exit status and diagnostic"
    );
}

#[test]
fn fails_an_unregistered_shutdown_without_starting_a_server() {
    assert_eq!(
        UnregisteredShutdown {
            executable: Path::new(env!("CARGO_BIN_EXE_aestra")),
        }
        .observe()
        .expect("observe an unregistered shutdown"),
        json!({
            "exit": 1,
            "prefix": "aestra",
            "started": false,
        }),
        "a discover-only shutdown must fail with the Aestra prefix and never spawn a server"
    );
}

#[test]
fn completes_a_primary_launch_through_the_legacy_command_on_one_server() {
    assert_eq!(
        MixedCompletion
            .observe()
            .expect("run the mixed-name workflow"),
        json!({
            "launch_exit": 0,
            "same_boot": true,
            "healthy_boot": true,
            "inspected_scenario": "move-away",
            "preserved_revision": "uma-los-timeline-v3",
            "wait_exit": 0,
            "terminal_state": "succeeded",
            "result_csv": true,
            "plot_png_signature": true,
            "shutdown_exit": 0,
        }),
        "aestra launch and sls inspect/wait/plot must share one live server and the persisted Result"
    );
}

#[test]
fn controls_a_legacy_launch_through_the_primary_command_on_one_server() {
    assert_eq!(
        MixedControl
            .observe()
            .expect("run the reverse mixed-name workflow"),
        json!({
            "observed_job": true,
            "preserved_revision": "uma-los-timeline-v3",
            "stop_exit": 0,
            "cancel_exit": 3,
            "terminal_state": "cancelled",
            "same_server": true,
            "shutdown_exit": 0,
        }),
        "sls launch and aestra inspect/stop/wait must share one server and preserve exit code 3"
    );
}
