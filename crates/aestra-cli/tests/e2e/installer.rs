//! Process/filesystem checks for release packaging, the offline `install.sh`
//! flow, and the isolated source-install route, plus installed-build operation
//! over one shared runtime and Project store outside the checkout.

#[path = "../support/release.rs"]
mod release;

use super::commands::{Capture, OwnedWorkspace, Workspace};
use super::support::{Launch, Observation, Process, ProcessResult, RuntimeCleanup, ServiceCleanup};
use aestra_server::Failure;
use release::{
    InstallSandbox, InstallerSandbox, LocalRelease, Payload, SandboxLayout, Served, Target,
};
use serde_json::{Value, json};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

fn version_of(binary: PathBuf) -> Result<String, Failure> {
    let run = Command::new(binary).arg("--version").output()?;
    Ok(String::from_utf8(run.stdout)?.trim().to_owned())
}

fn reported_success(stdout: &[u8]) -> bool {
    String::from_utf8_lossy(stdout)
        .lines()
        .any(|line| line.starts_with("installed "))
}

struct PackagedArchive;

impl PackagedArchive {
    fn package_for(
        &self,
        script: &Path,
        target: Target,
        binaries: &Path,
        notices: &Path,
        out: &Path,
    ) -> Result<Value, Failure> {
        let packaged = Command::new("sh")
            .arg(script)
            .arg(target.triple())
            .arg(binaries)
            .arg(notices)
            .arg(out)
            .output()?;
        if !packaged.status.success() {
            return Err(format!(
                "packaging failed: {}",
                String::from_utf8_lossy(&packaged.stderr)
            )
            .into());
        }
        let archive = format!("aestra-{}.tar.gz", target.triple());
        let listed = Command::new("tar")
            .arg("-tzf")
            .arg(out.join(&archive))
            .output()?;
        let members: Vec<&str> = std::str::from_utf8(&listed.stdout)?.lines().collect();
        let manifest = std::fs::read_to_string(out.join(format!("{archive}.sha256")))?;
        let verified = if Command::new("sha256sum").arg("--version").output().is_ok() {
            Command::new("sha256sum")
                .arg("-c")
                .arg(format!("{archive}.sha256"))
                .current_dir(out)
                .status()?
        } else {
            Command::new("shasum")
                .arg("-a")
                .arg("256")
                .arg("-c")
                .arg(format!("{archive}.sha256"))
                .current_dir(out)
                .status()?
        };
        Ok(json!({
            "target": target.triple(),
            "archive_exists": out.join(&archive).is_file(),
            "members": members,
            "manifest_names_archive": manifest.contains(&archive),
            "checksum_valid": verified.success(),
        }))
    }
}

impl Observation for PackagedArchive {
    fn observe(&self) -> Result<Value, Failure> {
        let space = tempfile::Builder::new()
            .prefix("aestra package check ")
            .tempdir()?;
        let binaries = space.path().join("bin");
        let output_dir = space.path().join("dist");
        std::fs::create_dir(&binaries)?;
        std::fs::create_dir(&output_dir)?;
        for name in ["aestra", "sls"] {
            let path = binaries.join(name);
            std::fs::write(&path, b"#!/bin/sh\nprintf 'aestra 0.1.0\\n'\n")?;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))?;
        }
        let notices = space.path().join("THIRD_PARTY_LICENSES.md");
        std::fs::write(&notices, "# Third-Party Licenses\n")?;
        let script = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.config/ci/package-release.sh")
            .canonicalize()?;
        let linux = self.package_for(
            &script,
            Target::LinuxX86_64,
            &binaries,
            &notices,
            &output_dir,
        )?;
        let macos = self.package_for(
            &script,
            Target::MacosAppleSilicon,
            &binaries,
            &notices,
            &output_dir,
        )?;
        Ok(json!([linux, macos]))
    }
}

struct FreshInstall;

impl Observation for FreshInstall {
    fn observe(&self) -> Result<Value, Failure> {
        let root = tempfile::Builder::new()
            .prefix("aestra fresh install ")
            .tempdir()?;
        let sandbox = InstallSandbox::new(root.path());
        sandbox.prepare()?;
        let release = LocalRelease::aestra(Payload::StubCommands)?.serve()?;
        let output = sandbox.install(&release)?;
        let paths = sandbox.paths();
        let primary = std::fs::metadata(paths.prefix.join("aestra"))?;
        let legacy = std::fs::metadata(paths.prefix.join("sls"))?;
        let notices = std::fs::metadata(paths.prefix.join("THIRD_PARTY_LICENSES.md"))?;
        let rc = std::fs::read_to_string(paths.home.join(".bashrc"))?;
        let stdout = String::from_utf8(output.stdout)?;
        Ok(json!({
            "exit": output.status.code(),
            "aestra_mode": primary.permissions().mode() & 0o777,
            "sls_mode": legacy.permissions().mode() & 0o777,
            "notices_mode": notices.permissions().mode() & 0o777,
            "aestra_version": version_of(paths.prefix.join("aestra"))?,
            "sls_version": version_of(paths.prefix.join("sls"))?,
            "announces_primary": stdout.contains("installed aestra v9.9.9 to "),
            "path_entries": rc.matches("export PATH=\"").count(),
        }))
    }
}

struct LegacyInstall;

impl Observation for LegacyInstall {
    fn observe(&self) -> Result<Value, Failure> {
        let root = tempfile::Builder::new()
            .prefix("aestra legacy install ")
            .tempdir()?;
        let sandbox = InstallSandbox::new(root.path());
        sandbox.prepare()?;
        let release = LocalRelease::legacy()?.serve()?;
        let output = sandbox.install(&release)?;
        if !output.status.success() {
            return Err(format!(
                "install.sh failed: {}",
                String::from_utf8_lossy(&output.stderr)
            )
            .into());
        }
        let paths = sandbox.paths();
        let stdout = String::from_utf8(output.stdout)?;
        Ok(json!({
            "exit": output.status.code(),
            "sls_version": version_of(paths.prefix.join("sls"))?,
            "aestra_installed": paths.prefix.join("aestra").exists(),
            "discloses_legacy": stdout.contains("publishes only the legacy sls-"),
            "names_missing_aestra": stdout.contains("does not include the aestra command"),
        }))
    }
}

struct RepeatInstall;

impl Observation for RepeatInstall {
    fn observe(&self) -> Result<Value, Failure> {
        let root = tempfile::Builder::new()
            .prefix("aestra repeat install ")
            .tempdir()?;
        let sandbox = InstallSandbox::new(root.path());
        sandbox.prepare()?;
        let release = LocalRelease::aestra(Payload::StubCommands)?.serve()?;
        let first = sandbox.install(&release)?;
        let second = sandbox.install(&release)?;
        let paths = sandbox.paths();
        let rc = std::fs::read_to_string(paths.home.join(".bashrc"))?;
        let runtime = std::fs::read_to_string(paths.runtime.join("server.toml"))?;
        let csv = std::fs::read_to_string(paths.project.join(".aestra/jobs/existing.csv"))?;
        Ok(json!({
            "exits": [first.status.code(), second.status.code()],
            "path_entries": rc.matches("export PATH=\"").count(),
            "aestra_version": version_of(paths.prefix.join("aestra"))?,
            "sls_version": version_of(paths.prefix.join("sls"))?,
            "runtime_preserved": runtime == "port = 0\n",
            "project_preserved": csv == "tick,ue_id\n",
        }))
    }
}

struct TamperedInstall;

impl Observation for TamperedInstall {
    fn observe(&self) -> Result<Value, Failure> {
        let root = tempfile::Builder::new()
            .prefix("aestra tampered install ")
            .tempdir()?;
        let sandbox = InstallSandbox::new(root.path());
        sandbox.prepare()?;
        sandbox.seed_command("aestra", "trusted-aestra")?;
        let release = LocalRelease::tampered()?.serve()?;
        let output = sandbox.install(&release)?;
        let stderr = String::from_utf8(output.stderr)?;
        let paths = sandbox.paths();
        let primary = std::fs::read_to_string(paths.prefix.join("aestra"))?;
        let legacy = std::fs::read_to_string(paths.prefix.join("sls"))?;
        Ok(json!({
            "succeeded": output.status.success(),
            "reported_install": reported_success(&output.stdout),
            "names_checksum_mismatch": stderr.contains("error: checksum verification failed for aestra-"),
            "commands_untouched": primary == "trusted-aestra" && legacy == "old-sls",
        }))
    }
}

struct MissingInstall;

impl Observation for MissingInstall {
    fn observe(&self) -> Result<Value, Failure> {
        let root = tempfile::Builder::new()
            .prefix("aestra missing install ")
            .tempdir()?;
        let sandbox = InstallSandbox::new(root.path());
        sandbox.prepare()?;
        let release = LocalRelease::missing()?.serve()?;
        let output = sandbox.install(&release)?;
        let stderr = String::from_utf8(output.stderr)?;
        let paths = sandbox.paths();
        let legacy = std::fs::read_to_string(paths.prefix.join("sls"))?;
        Ok(json!({
            "succeeded": output.status.success(),
            "reported_install": reported_success(&output.stdout),
            "explains_missing_target": stderr.contains("publishes neither aestra-")
                && stderr.contains("for this platform"),
            "prefix_untouched": !paths.prefix.join("aestra").exists() && legacy == "old-sls",
        }))
    }
}

struct SourceInstall;

impl Observation for SourceInstall {
    fn observe(&self) -> Result<Value, Failure> {
        let root = tempfile::Builder::new()
            .prefix("aestra source install ")
            .tempdir()?;
        let cargo_root = root.path().join("cargo root");
        let installed = Command::new("cargo")
            .arg("install")
            .arg("--path")
            .arg(env!("CARGO_MANIFEST_DIR"))
            .arg("--locked")
            .arg("--offline")
            .arg("--debug")
            .arg("--root")
            .arg(&cargo_root)
            .current_dir(root.path())
            .output()?;
        if !installed.status.success() {
            return Err(format!(
                "cargo install failed: {}",
                String::from_utf8_lossy(&installed.stderr)
            )
            .into());
        }
        let primary = cargo_root.join("bin/aestra");
        let legacy = cargo_root.join("bin/sls");
        let primary_run = Command::new(&primary)
            .arg("--version")
            .current_dir(root.path())
            .output()?;
        let legacy_run = Command::new(&legacy)
            .arg("--version")
            .current_dir(root.path())
            .output()?;
        Ok(json!({
            "exit": installed.status.code(),
            "aestra_exists": primary.is_file(),
            "sls_exists": legacy.is_file(),
            "aestra_version": String::from_utf8(primary_run.stdout)?.trim(),
            "sls_version": String::from_utf8(legacy_run.stdout)?.trim(),
        }))
    }
}

struct InstalledPair;

impl Observation for InstalledPair {
    fn observe(&self) -> Result<Value, Failure> {
        let root = tempfile::Builder::new()
            .prefix("aestra installed pair ")
            .tempdir()?;
        let sandbox = InstallSandbox::new(root.path());
        sandbox.prepare()?;
        let release = LocalRelease::aestra(Payload::BuiltCommands)?.serve()?;
        let installed = sandbox.install(&release)?;
        if !installed.status.success() {
            return Err(format!(
                "install.sh failed: {}",
                String::from_utf8_lossy(&installed.stderr)
            )
            .into());
        }
        let paths = sandbox.paths();
        let primary = paths.prefix.join("aestra");
        let legacy = paths.prefix.join("sls");
        let space = Workspace::acquire()?;
        let _runtime_cleanup = RuntimeCleanup::new(space.runtime());
        space.process(&legacy, &["project", "init"]).succeed()?;
        let admitted = space
            .process(&primary, &["run", "move-away", "--detach", "--quiet"])
            .succeed()?;
        let job = String::from_utf8(admitted.stdout)?.trim().to_owned();
        let boot = space.boot()?;
        let _service_cleanup = ServiceCleanup::acquire(&boot)?;
        let waiter =
            Process::with_executable(space.runtime(), space.project(), &["wait", &job], &legacy)
                .launch()?;
        let wait_exit = waiter.exit_within(Duration::from_secs(240))?;
        let inspected = space
            .process(&primary, &["inspect", &job, "--json"])
            .succeed()?;
        let terminal: Value = serde_json::from_slice(&inspected.stdout)?;
        let stopped = space.process(&legacy, &["server", "shutdown"]).succeed()?;
        Ok(json!({
            "same_boot": space.boot()? == boot,
            "wait_exit": wait_exit,
            "terminal_state": terminal["state"],
            "result_csv": space.project().join(format!(".aestra/jobs/{job}.csv")).is_file(),
            "shutdown_exit": stopped.status.code(),
        }))
    }
}

#[test]
fn packages_both_commands_and_notices_under_both_target_archive_names() {
    assert_eq!(
        PackagedArchive
            .observe()
            .expect("package both release targets"),
        json!([
            {
                "target": "x86_64-unknown-linux-gnu",
                "archive_exists": true,
                "members": ["aestra", "sls", "THIRD_PARTY_LICENSES.md"],
                "manifest_names_archive": true,
                "checksum_valid": true,
            },
            {
                "target": "aarch64-apple-darwin",
                "archive_exists": true,
                "members": ["aestra", "sls", "THIRD_PARTY_LICENSES.md"],
                "manifest_names_archive": true,
                "checksum_valid": true,
            },
        ]),
        "the release script must produce valid dual-command archives for both Linux x86_64 and Apple Silicon"
    );
}

#[test]
fn installs_both_commands_and_notices_from_a_local_aestra_release() {
    assert_eq!(
        FreshInstall
            .observe()
            .expect("install the local Aestra release"),
        json!({
            "exit": 0,
            "aestra_mode": 0o755,
            "sls_mode": 0o755,
            "notices_mode": 0o644,
            "aestra_version": "aestra 0.0.0-stub-aestra",
            "sls_version": "aestra 0.0.0-stub-sls",
            "announces_primary": true,
            "path_entries": 1,
        }),
        "the installer must place executable aestra and sls commands and readable notices in the selected prefix"
    );
}

#[test]
fn installs_only_sls_and_discloses_the_legacy_build_from_a_legacy_release() {
    assert_eq!(
        LegacyInstall.observe().expect("install the legacy release"),
        json!({
            "exit": 0,
            "sls_version": "aestra 0.0.0-stub-sls",
            "aestra_installed": false,
            "discloses_legacy": true,
            "names_missing_aestra": true,
        }),
        "a legacy sls-<target> release must install sls without fabricating aestra and must say so"
    );
}

#[test]
fn updates_an_existing_prefix_without_relocating_runtime_or_project_state() {
    assert_eq!(
        RepeatInstall
            .observe()
            .expect("reinstall the local release"),
        json!({
            "exits": [0, 0],
            "path_entries": 1,
            "aestra_version": "aestra 0.0.0-stub-aestra",
            "sls_version": "aestra 0.0.0-stub-sls",
            "runtime_preserved": true,
            "project_preserved": true,
        }),
        "reinstalling must update both commands idempotently without moving runtime configuration or stored Results"
    );
}

#[test]
fn rejects_a_tampered_archive_without_overwriting_existing_commands() {
    assert_eq!(
        TamperedInstall
            .observe()
            .expect("reject the tampered release"),
        json!({
            "succeeded": false,
            "reported_install": false,
            "names_checksum_mismatch": true,
            "commands_untouched": true,
        }),
        "a checksum mismatch must fail before replacing installed commands or reporting success"
    );
}

#[test]
fn fails_without_installing_when_the_release_lacks_the_target_archive() {
    assert_eq!(
        MissingInstall
            .observe()
            .expect("reject the missing release asset"),
        json!({
            "succeeded": false,
            "reported_install": false,
            "explains_missing_target": true,
            "prefix_untouched": true,
        }),
        "a release without a matching target archive must fail clearly and leave the prefix untouched"
    );
}

#[test]
fn installs_both_commands_from_source_into_an_isolated_cargo_root() {
    assert_eq!(
        SourceInstall
            .observe()
            .expect("install from source into an isolated root"),
        json!({
            "exit": 0,
            "aestra_exists": true,
            "sls_exists": true,
            "aestra_version": format!("aestra {}", env!("CARGO_PKG_VERSION")),
            "sls_version": format!("aestra {}", env!("CARGO_PKG_VERSION")),
        }),
        "the documented Cargo source-install route must place working aestra and sls commands in an isolated root"
    );
}

#[test]
fn runs_both_installed_names_against_one_shared_runtime_and_project() {
    assert_eq!(
        InstalledPair
            .observe()
            .expect("run the installed pair workflow"),
        json!({
            "same_boot": true,
            "wait_exit": 0,
            "terminal_state": "succeeded",
            "result_csv": true,
            "shutdown_exit": 0,
        }),
        "the installed aestra and sls commands must share one server boot and persist the same Job Result outside the checkout"
    );
}
