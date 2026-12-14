//! Process/filesystem checks for release packaging, the offline `install.sh`
//! flow, and the isolated source-install route, plus installed-build operation
//! over one shared runtime and Project store outside the checkout.

#[path = "../support/release.rs"]
mod release;

use super::commands::{Capture, OwnedWorkspace, Workspace};
use super::support::{Launch, Observation, Process, ProcessResult, RuntimeCleanup, ServiceCleanup};
use aestra_server::Failure;
use release::{
    ArchiveLayout, InstallSandbox, InstallerSandbox, LocalRelease, Payload, SandboxLayout, Served,
    Target,
};
use serde_json::{Value, json};
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

struct ExecutableVersion<'a> {
    executable: &'a Path,
}
impl<'a> ExecutableVersion<'a> {
    fn new(executable: &'a Path) -> Self {
        Self { executable }
    }
}
trait Version {
    fn text(&self) -> Result<String, Failure>;
}
impl Version for ExecutableVersion<'_> {
    fn text(&self) -> Result<String, Failure> {
        let run = Command::new(self.executable).arg("--version").output()?;
        if !run.status.success() {
            return Err(format!(
                "installed version probe failed: {}",
                String::from_utf8_lossy(&run.stderr)
            )
            .into());
        }
        Ok(String::from_utf8(run.stdout)?.trim().to_owned())
    }
}

struct InstallerReply<'a> {
    output: &'a std::process::Output,
}
impl<'a> InstallerReply<'a> {
    fn new(output: &'a std::process::Output) -> Self {
        Self { output }
    }
}
trait Receipt {
    fn success_announced(&self) -> bool;
}
impl Receipt for InstallerReply<'_> {
    fn success_announced(&self) -> bool {
        String::from_utf8_lossy(&self.output.stdout)
            .lines()
            .any(|line| line.starts_with("installed "))
    }
}

struct PackagedArchive<'a> {
    script: &'a Path,
}
impl<'a> PackagedArchive<'a> {
    fn new(script: &'a Path) -> Self {
        Self { script }
    }
}

impl PackagedArchive<'_> {
    fn package_for(
        &self,
        target: Target,
        binaries: &Path,
        notices: &Path,
        out: &Path,
    ) -> Result<Value, Failure> {
        let packaged = Command::new("sh")
            .arg(self.script.canonicalize()?)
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

impl Observation for PackagedArchive<'_> {
    fn observe(&self) -> Result<Value, Failure> {
        let space = tempfile::Builder::new()
            .prefix("aestra package check ")
            .tempdir()?;
        let binaries = space.path().join("bin");
        let output_dir = space.path().join("dist");
        std::fs::create_dir(&binaries)?;
        std::fs::create_dir(&output_dir)?;
        let executable = binaries.join("aestra");
        std::fs::write(&executable, b"#!/bin/sh\nprintf 'aestra 0.1.0\\n'\n")?;
        std::fs::set_permissions(&executable, std::fs::Permissions::from_mode(0o755))?;
        let notices = space.path().join("THIRD_PARTY_LICENSES.md");
        std::fs::write(&notices, "# Third-Party Licenses\n")?;
        let linux = self.package_for(Target::LinuxX86_64, &binaries, &notices, &output_dir)?;
        let macos =
            self.package_for(Target::MacosAppleSilicon, &binaries, &notices, &output_dir)?;
        Ok(json!([linux, macos]))
    }
}

struct FreshInstall {
    release: LocalRelease,
}
impl FreshInstall {
    fn new(release: LocalRelease) -> Self {
        Self { release }
    }
}

impl Observation for FreshInstall {
    fn observe(&self) -> Result<Value, Failure> {
        let root = tempfile::Builder::new()
            .prefix("aestra fresh install ")
            .tempdir()?;
        let sandbox = InstallSandbox::new(root.path());
        sandbox.prepare()?;
        let release = self.release.serve()?;
        let output = sandbox.install(&release)?;
        let paths = sandbox.paths();
        let primary = std::fs::metadata(paths.prefix.join("aestra"))?;
        let notices = std::fs::metadata(paths.prefix.join("THIRD_PARTY_LICENSES.md"))?;
        let rc = std::fs::read_to_string(paths.home.join(".bashrc"))?;
        let stdout = String::from_utf8(output.stdout)?;
        Ok(json!({
            "exit": output.status.code(),
            "aestra_mode": primary.permissions().mode() & 0o777,
            "notices_mode": notices.permissions().mode() & 0o777,
            "aestra_version": ExecutableVersion::new(&paths.prefix.join("aestra")).text()?,
            "legacy_preserved": std::fs::read_to_string(paths.prefix.join("sls"))? == "old-sls",
            "announces_primary": stdout.contains("installed aestra v9.9.9 to "),
            "path_entries": rc.matches("export PATH=\"").count(),
        }))
    }
}

struct RejectedRelease<'a> {
    release: LocalRelease,
    diagnostic: &'a str,
}

impl<'a> RejectedRelease<'a> {
    fn new(release: LocalRelease, diagnostic: &'a str) -> Self {
        Self {
            release,
            diagnostic,
        }
    }
}

impl Observation for RejectedRelease<'_> {
    fn observe(&self) -> Result<Value, Failure> {
        let root = tempfile::Builder::new()
            .prefix("aestra rejected release ")
            .tempdir()?;
        let sandbox = InstallSandbox::new(root.path());
        sandbox.prepare()?;
        let release = self.release.serve()?;
        let output = sandbox.install(&release)?;
        let paths = sandbox.paths();
        Ok(json!({
            "succeeded": output.status.success(),
            "reported_install": InstallerReply::new(&output).success_announced(),
            "explains_rejection": String::from_utf8_lossy(&output.stderr).contains(self.diagnostic),
            "prefix_untouched": !paths.prefix.join("aestra").exists()
                && !paths.prefix.join("THIRD_PARTY_LICENSES.md").exists()
                && std::fs::read_to_string(paths.prefix.join("sls"))? == "old-sls",
            "shell_untouched": std::fs::read_to_string(paths.home.join(".bashrc"))?
                == "# existing user configuration\n",
        }))
    }
}

struct RepeatInstall {
    release: LocalRelease,
}
impl RepeatInstall {
    fn new(release: LocalRelease) -> Self {
        Self { release }
    }
}

impl Observation for RepeatInstall {
    fn observe(&self) -> Result<Value, Failure> {
        let root = tempfile::Builder::new()
            .prefix("aestra repeat install ")
            .tempdir()?;
        let sandbox = InstallSandbox::new(root.path());
        sandbox.prepare()?;
        let release = self.release.serve()?;
        let first = sandbox.install(&release)?;
        let second = sandbox.install(&release)?;
        let paths = sandbox.paths();
        let rc = std::fs::read_to_string(paths.home.join(".bashrc"))?;
        let runtime = std::fs::read_to_string(paths.runtime.join("server.toml"))?;
        let csv = std::fs::read_to_string(paths.project.join(".aestra/jobs/existing.csv"))?;
        Ok(json!({
            "exits": [first.status.code(), second.status.code()],
            "path_entries": rc.matches("export PATH=\"").count(),
            "aestra_version": ExecutableVersion::new(&paths.prefix.join("aestra")).text()?,
            "legacy_preserved": std::fs::read_to_string(paths.prefix.join("sls"))? == "old-sls",
            "runtime_preserved": runtime == "port = 0\n",
            "project_preserved": csv == "tick,ue_id\n",
        }))
    }
}

struct TamperedInstall {
    release: LocalRelease,
}
impl TamperedInstall {
    fn new(release: LocalRelease) -> Self {
        Self { release }
    }
}

impl Observation for TamperedInstall {
    fn observe(&self) -> Result<Value, Failure> {
        let root = tempfile::Builder::new()
            .prefix("aestra tampered install ")
            .tempdir()?;
        let sandbox = InstallSandbox::new(root.path());
        sandbox.prepare()?;
        sandbox.seed_command("aestra", "trusted-aestra")?;
        let release = self.release.serve()?;
        let output = sandbox.install(&release)?;
        let stderr = std::str::from_utf8(&output.stderr)?;
        let paths = sandbox.paths();
        let primary = std::fs::read_to_string(paths.prefix.join("aestra"))?;
        let legacy = std::fs::read_to_string(paths.prefix.join("sls"))?;
        Ok(json!({
            "succeeded": output.status.success(),
            "reported_install": InstallerReply::new(&output).success_announced(),
            "names_checksum_mismatch": stderr.contains("error: checksum verification failed for aestra-"),
            "commands_untouched": primary == "trusted-aestra" && legacy == "old-sls",
        }))
    }
}

struct SourceInstall<'a> {
    crate_root: &'a Path,
}
impl<'a> SourceInstall<'a> {
    fn new(crate_root: &'a Path) -> Self {
        Self { crate_root }
    }
}

impl Observation for SourceInstall<'_> {
    fn observe(&self) -> Result<Value, Failure> {
        let root = tempfile::Builder::new()
            .prefix("aestra source install ")
            .tempdir()?;
        let cargo_root = root.path().join("cargo root");
        let installed = Command::new("cargo")
            .arg("install")
            .arg("--path")
            .arg(self.crate_root)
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
        Ok(json!({
            "exit": installed.status.code(),
            "aestra_exists": primary.is_file(),
            "sls_exists": legacy.is_file(),
            "aestra_version": String::from_utf8(primary_run.stdout)?.trim(),
        }))
    }
}

struct InstalledRelease {
    release: LocalRelease,
}
impl InstalledRelease {
    fn new(release: LocalRelease) -> Self {
        Self { release }
    }
}

impl Observation for InstalledRelease {
    fn observe(&self) -> Result<Value, Failure> {
        let root = tempfile::Builder::new()
            .prefix("aestra installed release ")
            .tempdir()?;
        let sandbox = InstallSandbox::new(root.path());
        sandbox.prepare()?;
        let release = self.release.serve()?;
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
        let space = Workspace::acquire()?;
        let _runtime_cleanup = RuntimeCleanup::new(space.runtime());
        let bare = space.process(&primary, &[]).succeed()?;
        let bare_help = String::from_utf8(bare.stdout)?.contains("Usage: aestra")
            && !space.runtime().join("server.json").exists();
        space.process(&primary, &["project", "init"]).succeed()?;
        let admitted = space
            .process(&primary, &["run", "move-away", "--detach", "--quiet"])
            .succeed()?;
        let job = String::from_utf8(admitted.stdout)?.trim().to_owned();
        let boot = space.boot()?;
        let _service_cleanup = ServiceCleanup::acquire(&boot)?;
        let waiter =
            Process::with_executable(space.runtime(), space.project(), &["wait", &job], &primary)
                .launch()?;
        let wait_exit = waiter.exit_within(Duration::from_secs(240))?;
        let inspected = space
            .process(&primary, &["inspect", &job, "--json"])
            .succeed()?;
        let terminal: Value = serde_json::from_slice(&inspected.stdout)?;
        let status = space
            .process(&primary, &["server", "status", "--json"])
            .succeed()?;
        let ready: Value = serde_json::from_slice(&status.stdout)?;
        let same_boot = space.boot()? == boot;
        let stopped = space.process(&primary, &["server", "shutdown"]).succeed()?;
        let plotted = space.plots_png(&primary, &job)?;
        let offline = space
            .process(&primary, &["server", "status", "--json"])
            .succeed()?;
        let after_plot: Value = serde_json::from_slice(&offline.stdout)?;
        Ok(json!({
            "same_boot": same_boot,
            "bare_help_without_server": bare_help,
            "status_matches": ready["server_id"] == boot.server_id.to_string(),
            "offline_plot_state": after_plot["state"],
            "wait_exit": wait_exit,
            "terminal_state": terminal["state"],
            "result_csv": space.project().join(format!(".aestra/jobs/{job}.csv")).is_file(),
            "plot_png_signature": plotted,
            "shutdown_exit": stopped.status.code(),
        }))
    }
}

#[test]
fn packages_aestra_and_notices_under_both_target_archive_names() {
    assert_eq!(
        PackagedArchive::new(Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../.config/ci/package-release.sh"
        )))
        .observe()
        .expect("package both release targets"),
        json!([
            {
                "target": "x86_64-unknown-linux-gnu",
                "archive_exists": true,
                "members": ["aestra", "THIRD_PARTY_LICENSES.md"],
                "manifest_names_archive": true,
                "checksum_valid": true,
            },
            {
                "target": "aarch64-apple-darwin",
                "archive_exists": true,
                "members": ["aestra", "THIRD_PARTY_LICENSES.md"],
                "manifest_names_archive": true,
                "checksum_valid": true,
            },
        ]),
        "the release script must produce valid Aestra-only archives for both Linux x86_64 and Apple Silicon"
    );
}

#[test]
fn installs_aestra_and_notices_without_replacing_a_legacy_binary() {
    assert_eq!(
        FreshInstall::new(LocalRelease::new(
            ArchiveLayout::Aestra,
            Payload::StubExecutable,
            Target::host().expect("supported host"),
            false,
            false
        ))
        .observe()
        .expect("install the local Aestra release"),
        json!({
            "exit": 0,
            "aestra_mode": 0o755,
            "notices_mode": 0o644,
            "aestra_version": "aestra 0.0.0-stub-aestra",
            "legacy_preserved": true,
            "announces_primary": true,
            "path_entries": 1,
        }),
        "the installer must place aestra and readable notices while preserving an existing legacy binary"
    );
}

#[test]
fn rejects_a_legacy_only_release_without_installing_it() {
    assert_eq!(
        RejectedRelease::new(
            LocalRelease::new(
                ArchiveLayout::LegacySls,
                Payload::StubExecutable,
                Target::host().expect("supported host"),
                false,
                false
            ),
            "does not publish the required aestra-",
        )
        .observe()
        .expect("reject a legacy-only release"),
        json!({"succeeded":false,"reported_install":false,"explains_rejection":true,"prefix_untouched":true,"shell_untouched":true}),
        "an old-only release must fail before changing the prefix or shell configuration",
    );
}

#[test]
fn rejects_a_branded_archive_that_contains_only_a_retired_executable() {
    assert_eq!(
        RejectedRelease::new(
            LocalRelease::new(
                ArchiveLayout::AestraWithoutExecutable,
                Payload::StubExecutable,
                Target::host().expect("supported host"),
                false,
                false
            ),
            "does not contain the aestra executable",
        )
        .observe()
        .expect("reject an archive without aestra"),
        json!({"succeeded":false,"reported_install":false,"explains_rejection":true,"prefix_untouched":true,"shell_untouched":true}),
        "a branded filename must not allow a legacy-only payload to be installed",
    );
}

#[test]
fn updates_an_existing_prefix_without_relocating_runtime_or_project_state() {
    assert_eq!(
        RepeatInstall::new(LocalRelease::new(
            ArchiveLayout::Aestra,
            Payload::StubExecutable,
            Target::host().expect("supported host"),
            false,
            false
        ))
        .observe()
        .expect("reinstall the local release"),
        json!({
            "exits": [0, 0],
            "path_entries": 1,
            "aestra_version": "aestra 0.0.0-stub-aestra",
            "legacy_preserved": true,
            "runtime_preserved": true,
            "project_preserved": true,
        }),
        "reinstalling must update Aestra idempotently and preserve legacy binaries without moving runtime configuration or stored Results"
    );
}

#[test]
fn rejects_a_tampered_archive_without_overwriting_existing_commands() {
    assert_eq!(
        TamperedInstall::new(LocalRelease::new(
            ArchiveLayout::Aestra,
            Payload::StubExecutable,
            Target::host().expect("supported host"),
            true,
            false
        ))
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
        RejectedRelease::new(
            LocalRelease::new(
                ArchiveLayout::Aestra,
                Payload::StubExecutable,
                Target::host().expect("supported host"),
                false,
                true
            ),
            "does not publish the required aestra-",
        )
        .observe()
        .expect("reject the missing release asset"),
        json!({"succeeded":false,"reported_install":false,"explains_rejection":true,"prefix_untouched":true,"shell_untouched":true}),
        "a release without a matching target archive must fail clearly and leave the prefix untouched",
    );
}

#[test]
fn installs_only_aestra_from_source_into_an_isolated_cargo_root() {
    assert_eq!(
        SourceInstall::new(Path::new(env!("CARGO_MANIFEST_DIR")))
            .observe()
            .expect("install from source into an isolated root"),
        json!({
            "exit": 0,
            "aestra_exists": true,
            "sls_exists": false,
            "aestra_version": format!("aestra {}", env!("CARGO_PKG_VERSION")),
        }),
        "the documented Cargo source-install route must install only the working Aestra executable"
    );
}

#[test]
fn runs_and_plots_with_the_installed_release_outside_the_checkout() {
    assert_eq!(
        InstalledRelease::new(LocalRelease::new(
            ArchiveLayout::Aestra,
            Payload::BuiltExecutable,
            Target::host().expect("supported host"),
            false,
            false
        ))
        .observe()
        .expect("run the installed release workflow"),
        json!({
            "same_boot": true,
            "bare_help_without_server": true,
            "status_matches": true,
            "offline_plot_state": "stopped",
            "wait_exit": 0,
            "terminal_state": "succeeded",
            "result_csv": true,
            "plot_png_signature": true,
            "shutdown_exit": 0,
        }),
        "the installed Aestra release must persist and plot a Result through one server outside the checkout"
    );
}
