//! Owned local release archives and isolated installer sandboxes for
//! exercising `install.sh` and `package-release.sh` without network access.

use aestra_server::Failure;
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

const RELEASE_TAG: &str = "v9.9.9";
const INSTALL_BOUND: Duration = Duration::from_secs(60);

/// Supported release target triple.
#[derive(Clone, Copy)]
pub enum Target {
    /// Linux on x86_64.
    LinuxX86_64,
    /// macOS on Apple Silicon.
    MacosAppleSilicon,
}

impl Target {
    /// The Rust target triple passed to `package-release.sh` and matched by `install.sh`.
    pub fn triple(self) -> &'static str {
        match self {
            Self::LinuxX86_64 => "x86_64-unknown-linux-gnu",
            Self::MacosAppleSilicon => "aarch64-apple-darwin",
        }
    }

    /// The supported release target of the host running this test process.
    pub fn host() -> Result<Self, Failure> {
        match (std::env::consts::OS, std::env::consts::ARCH) {
            ("linux", "x86_64") => Ok(Self::LinuxX86_64),
            ("macos", "aarch64") => Ok(Self::MacosAppleSilicon),
            (os, arch) => Err(format!("unsupported test host: {os}/{arch}").into()),
        }
    }
}

/// Archive layout published by a release for the detected host target.
#[derive(Clone, Copy)]
pub enum ArchiveLayout {
    /// Dual-command `aestra-<target>.tar.gz` prepared by the Aestra workflow.
    Aestra,
    /// Legacy `sls-<target>.tar.gz` published before the Aestra command existed.
    LegacySls,
}

/// Executable payload placed into the owned release archive.
#[derive(Clone, Copy)]
pub enum Payload {
    /// Small POSIX executables reporting distinct per-command stub versions.
    StubCommands,
    /// The real debug binaries built by Cargo for this test run.
    BuiltCommands,
}

/// Immutable plan for one locally served release fixture.
pub struct LocalRelease {
    layout: ArchiveLayout,
    payload: Payload,
    target: Target,
    tampered: bool,
    omit_target: bool,
}

impl LocalRelease {
    /// Bind the release layout, target, and fixture behavior without touching disk.
    pub fn new(
        layout: ArchiveLayout,
        payload: Payload,
        target: Target,
        tampered: bool,
        omit_target: bool,
    ) -> Self {
        Self {
            layout,
            payload,
            target,
            tampered,
            omit_target,
        }
    }

    /// Bind a valid dual-command Aestra release for the host carrying the supplied payload.
    pub fn aestra(payload: Payload) -> Result<Self, Failure> {
        Ok(Self::new(
            ArchiveLayout::Aestra,
            payload,
            Target::host()?,
            false,
            false,
        ))
    }

    /// Bind a legacy `sls`-only host release in the shape published for `v0.1.0`.
    pub fn legacy() -> Result<Self, Failure> {
        Ok(Self::new(
            ArchiveLayout::LegacySls,
            Payload::StubCommands,
            Target::host()?,
            false,
            false,
        ))
    }

    /// Bind a host Aestra release whose manifest disagrees with the archive bytes.
    pub fn tampered() -> Result<Self, Failure> {
        Ok(Self::new(
            ArchiveLayout::Aestra,
            Payload::StubCommands,
            Target::host()?,
            true,
            false,
        ))
    }

    /// Bind a host release that publishes no archive for the detected host target.
    pub fn missing() -> Result<Self, Failure> {
        Ok(Self::new(
            ArchiveLayout::Aestra,
            Payload::StubCommands,
            Target::host()?,
            false,
            true,
        ))
    }

    fn populate(&self, staging: &Path) -> Result<(), Failure> {
        for name in ["aestra", "sls"] {
            let destination = staging.join(name);
            match self.payload {
                Payload::StubCommands => {
                    let stub = format!(
                        "#!/bin/sh\nif [ \"${{1:-}}\" = \"--version\" ]; then\n  printf 'aestra 0.0.0-stub-{name}\\n'\n  exit 0\nfi\nprintf 'stub %s\\n' \"$(basename \"$0\")\"\n"
                    );
                    std::fs::write(&destination, stub)?;
                }
                Payload::BuiltCommands => {
                    let built = match name {
                        "aestra" => env!("CARGO_BIN_EXE_aestra"),
                        _ => env!("CARGO_BIN_EXE_sls"),
                    };
                    std::fs::copy(built, &destination)?;
                }
            }
            std::fs::set_permissions(&destination, std::fs::Permissions::from_mode(0o755))?;
        }
        Ok(())
    }

    fn package(&self, staging: &Path, notices: &Path, output: &Path) -> Result<String, Failure> {
        let script = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../.config/ci/package-release.sh")
            .canonicalize()?;
        let archive = format!("aestra-{}.tar.gz", self.target.triple());
        let status = Command::new("sh")
            .arg(script)
            .arg(self.target.triple())
            .arg(staging)
            .arg(notices)
            .arg(output)
            .status()?;
        if !status.success() {
            return Err(format!("package-release.sh exited with {status}").into());
        }
        Ok(std::fs::read_to_string(
            output.join(format!("{archive}.sha256")),
        )?)
    }

    fn package_legacy(
        &self,
        staging: &Path,
        output: &Path,
        archive: &str,
    ) -> Result<String, Failure> {
        let status = Command::new("tar")
            .arg("-czf")
            .arg(output.join(archive))
            .arg("-C")
            .arg(staging)
            .arg("sls")
            .arg("THIRD_PARTY_LICENSES.md")
            .status()?;
        if !status.success() {
            return Err(format!("legacy tar exited with {status}").into());
        }
        let hashed = if Command::new("sha256sum").arg("--version").output().is_ok() {
            Command::new("sha256sum")
                .arg(archive)
                .current_dir(output)
                .output()?
        } else {
            Command::new("shasum")
                .arg("-a")
                .arg("256")
                .arg(archive)
                .current_dir(output)
                .output()?
        };
        if !hashed.status.success() {
            return Err("failed to checksum the legacy fixture archive".into());
        }
        Ok(String::from_utf8(hashed.stdout)?)
    }
}

/// Loopback serving contract of one locally packaged release fixture.
pub trait Served {
    /// Build the owned archive and manifest, then serve both over loopback HTTP.
    fn serve(&self) -> Result<ServedRelease, Failure>;
}

impl Served for LocalRelease {
    fn serve(&self) -> Result<ServedRelease, Failure> {
        let directory = tempfile::Builder::new()
            .prefix("aestra local release ")
            .tempdir()?;
        let target = self.target.triple();
        let staging = directory.path().join("staging");
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&staging)?;
        self.populate(&staging)?;
        let notices = staging.join("THIRD_PARTY_LICENSES.md");
        std::fs::write(&notices, "# Third-Party Licenses\n\nFixture notices.\n")?;
        let archive = match self.layout {
            ArchiveLayout::Aestra => format!("aestra-{target}.tar.gz"),
            ArchiveLayout::LegacySls => format!("sls-{target}.tar.gz"),
        };
        let checksum = match self.layout {
            ArchiveLayout::Aestra => self.package(&staging, &notices, directory.path())?,
            ArchiveLayout::LegacySls => {
                self.package_legacy(&staging, directory.path(), &archive)?
            }
        };
        let manifest = if self.tampered {
            format!("{}  {archive}\n", "0".repeat(64))
        } else {
            checksum
        };
        let assets = if self.omit_target {
            Vec::new()
        } else {
            vec![archive.clone()]
        };
        let metadata = serde_json::json!({
            "tag_name": RELEASE_TAG,
            "assets": assets.iter().map(|name| serde_json::json!({"name": name})).collect::<Vec<_>>(),
        });
        let archive_bytes = std::fs::read(directory.path().join(&archive))?;
        let server = Arc::new(tiny_http::Server::http("127.0.0.1:0")?);
        let port = server
            .server_addr()
            .to_ip()
            .ok_or("release listener must bind TCP")?
            .port();
        let base_url = format!("http://127.0.0.1:{port}");
        let serving = Arc::clone(&server);
        let thread = std::thread::spawn(move || -> Result<(), Failure> {
            for request in serving.incoming_requests() {
                let url = request.url().to_owned();
                let archive_path = format!("/download/{RELEASE_TAG}/{archive}");
                let manifest_path = format!("/download/{RELEASE_TAG}/sha256sums.txt");
                let (status, body) = match url.as_str() {
                    "/releases/latest" => (200, serde_json::to_vec(&metadata)?),
                    path if path == archive_path && !assets.is_empty() => {
                        (200, archive_bytes.clone())
                    }
                    path if path == manifest_path => (200, manifest.as_bytes().to_vec()),
                    _ => (404, b"not found".to_vec()),
                };
                request.respond(tiny_http::Response::from_data(body).with_status_code(status))?;
            }
            Ok(())
        });
        Ok(ServedRelease {
            _directory: directory,
            api_url: format!("{base_url}/releases/latest"),
            download_base: format!("{base_url}/download"),
            server,
            thread: Some(thread),
        })
    }
}

/// One loopback release endpoint; dropping it stops and joins the listener.
pub struct ServedRelease {
    _directory: tempfile::TempDir,
    api_url: String,
    download_base: String,
    server: Arc<tiny_http::Server>,
    thread: Option<std::thread::JoinHandle<Result<(), Failure>>>,
}

impl Drop for ServedRelease {
    fn drop(&mut self) {
        self.server.unblock();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Mutating steps of one isolated installer sandbox.
pub trait InstallerSandbox {
    /// Create the isolated directories and seed an older `sls` command and stored work.
    fn prepare(&self) -> Result<(), Failure>;
    /// Write one command in the selected prefix with the supplied contents and executable mode.
    fn seed_command(&self, name: &str, body: &str) -> Result<(), Failure>;
    /// Run `install.sh` against the served release with every user path redirected.
    fn install(&self, release: &ServedRelease) -> Result<Output, Failure>;
}

/// Observation contract returning all sandbox locations as one bundle.
pub trait SandboxLayout {
    /// Snapshot the selected prefix, home, runtime, and Project paths.
    fn paths(&self) -> ObservedPaths;
}

/// Immutable path bundle observed from one installer sandbox.
pub struct ObservedPaths {
    /// The selected installation prefix.
    pub prefix: PathBuf,
    /// The isolated home directory holding the user's `.bashrc`.
    pub home: PathBuf,
    /// The isolated user runtime directory.
    pub runtime: PathBuf,
    /// The isolated Project directory.
    pub project: PathBuf,
}

/// Isolated prefix, home, runtime, and Project directories under an owned root.
pub struct InstallSandbox {
    prefix: PathBuf,
    home: PathBuf,
    runtime: PathBuf,
    project: PathBuf,
}

impl InstallSandbox {
    /// Bind sandbox locations beneath the caller-owned root without touching disk.
    pub fn new(root: &Path) -> Self {
        Self {
            prefix: root.join("custom prefix"),
            home: root.join("home"),
            runtime: root.join("runtime"),
            project: root.join("project"),
        }
    }
}

impl InstallerSandbox for InstallSandbox {
    fn prepare(&self) -> Result<(), Failure> {
        for directory in [&self.prefix, &self.home, &self.runtime, &self.project] {
            std::fs::DirBuilder::new()
                .recursive(true)
                .mode(0o700)
                .create(directory)?;
        }
        std::fs::write(self.home.join(".bashrc"), "# existing user configuration\n")?;
        std::fs::write(self.runtime.join("server.toml"), "port = 0\n")?;
        std::fs::create_dir_all(self.project.join(".aestra/jobs"))?;
        std::fs::write(
            self.project.join(".aestra/jobs/existing.csv"),
            "tick,ue_id\n",
        )?;
        self.seed_command("sls", "old-sls")
    }

    fn seed_command(&self, name: &str, body: &str) -> Result<(), Failure> {
        let path = self.prefix.join(name);
        std::fs::write(&path, body)?;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755))?;
        Ok(())
    }

    fn install(&self, release: &ServedRelease) -> Result<Output, Failure> {
        let script = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../install.sh")
            .canonicalize()?;
        let mut child = Command::new("sh")
            .arg(script)
            .env("AESTRA_INSTALL_DIR", &self.prefix)
            .env("HOME", &self.home)
            .env("SHELL", "/bin/bash")
            .env("AESTRA_RELEASE_API_URL", &release.api_url)
            .env("AESTRA_RELEASE_DOWNLOAD_BASE", &release.download_base)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let mut stdout = child.stdout.take().ok_or("installer stdout pipe")?;
        let mut stderr = child.stderr.take().ok_or("installer stderr pipe")?;
        let out_reader = std::thread::spawn(move || -> std::io::Result<Vec<u8>> {
            let mut bytes = Vec::new();
            std::io::Read::read_to_end(&mut stdout, &mut bytes)?;
            Ok(bytes)
        });
        let err_reader = std::thread::spawn(move || -> std::io::Result<Vec<u8>> {
            let mut bytes = Vec::new();
            std::io::Read::read_to_end(&mut stderr, &mut bytes)?;
            Ok(bytes)
        });
        let deadline = Instant::now() + INSTALL_BOUND;
        let status = loop {
            if let Some(status) = child.try_wait()? {
                break status;
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                let _ = child.wait();
                return Err("install.sh did not finish within 60 seconds".into());
            }
            std::thread::sleep(Duration::from_millis(25));
        };
        let stdout = out_reader.join().map_err(|_| "stdout reader panicked")??;
        let stderr = err_reader.join().map_err(|_| "stderr reader panicked")??;
        Ok(Output {
            status,
            stdout,
            stderr,
        })
    }
}

impl SandboxLayout for InstallSandbox {
    fn paths(&self) -> ObservedPaths {
        ObservedPaths {
            prefix: self.prefix.clone(),
            home: self.home.clone(),
            runtime: self.runtime.clone(),
            project: self.project.clone(),
        }
    }
}
