use crate::{Exchange, Failure, HttpClient, HttpFailure};
use serde::{Deserialize, Serialize};
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader};
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;
use uuid::Uuid;

/// Bound on a single server-startup readiness wait. The child parses the
/// bundled scenario catalog (which materializes every tick frame) before it
/// publishes readiness, so a cold or contended host can legitimately exceed a
/// few seconds. Thirty seconds matches the process fixtures' readiness bound.
const STARTUP_READINESS_BUDGET: Duration = Duration::from_secs(30);

/// Serialization boundary for one boot's loopback registration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ServiceRecord {
    /// Protocol compatibility version.
    pub api_major: u8,
    /// Optional OS process identity for diagnostics, never a substitute for the boot UUID.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    /// A new identity for every boot.
    pub server_id: Uuid,
    /// Loopback listener port.
    pub port: u16,
}

/// Discovery record behavior, including live boot identity validation.
pub trait Registration {
    /// Parse a supported record; malformed input is an observable failure.
    fn record(&self) -> Result<ServiceRecord, RecordError>;
    /// Verify that the recorded service is ready and still has the same boot identity.
    fn is_live(&self) -> Result<bool, Failure>;
    /// Return the same record whose boot identity was verified, or absence for an unavailable boot.
    fn live_record(&self) -> Result<Option<ServiceRecord>, Failure>;
}

/// A discovery record in a caller-selected filesystem location.
pub struct Discovery<'a> {
    path: &'a Path,
}

impl<'a> Discovery<'a> {
    /// Bind the record path without reading it.
    pub fn new(path: &'a Path) -> Self {
        Self { path }
    }
}

impl Registration for Discovery<'_> {
    fn record(&self) -> Result<ServiceRecord, RecordError> {
        let file = File::open(self.path).map_err(RecordError::Io)?;
        let record: ServiceRecord = serde_json::from_reader(file).map_err(RecordError::Json)?;
        if record.api_major != 1 || record.port == 0 {
            return Err(RecordError::Unsupported);
        }
        Ok(record)
    }

    fn is_live(&self) -> Result<bool, Failure> {
        Ok(self.live_record()?.is_some())
    }

    fn live_record(&self) -> Result<Option<ServiceRecord>, Failure> {
        let record = match self.record() {
            Ok(record) => record,
            Err(RecordError::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(None);
            }
            Err(error) => return Err(error.into()),
        };
        let (status, health) =
            match HttpClient::new(record.port).exchange("GET", "/v1/health", None) {
                Ok(response) => response,
                Err(HttpFailure::Transport(ureq::Error::Io(ref error)))
                    if error.kind() == std::io::ErrorKind::ConnectionRefused =>
                {
                    return Ok(None);
                }
                Err(error) => return Err(error.into()),
            };
        if status != 200 {
            return Err(
                format!("health probe returned HTTP {status}; no replacement attempted").into(),
            );
        }
        let health: Health = serde_json::from_value(health).map_err(HealthError::new)?;
        if health.status != "ready" {
            return Err(format!("health probe is not ready: {}", health.status).into());
        }
        Ok((health.server_id == record.server_id).then_some(record))
    }
}

#[derive(Deserialize)]
struct Health {
    status: String,
    server_id: Uuid,
}

#[derive(Debug)]
struct HealthError {
    cause: serde_json::Error,
}
impl HealthError {
    fn new(cause: serde_json::Error) -> Self {
        Self { cause }
    }
}
impl std::fmt::Display for HealthError {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(output, "invalid health response: {}", self.cause)
    }
}
impl std::error::Error for HealthError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.cause)
    }
}

/// A discovery-record failure, distinct from an absent or refused service.
#[derive(Debug)]
pub enum RecordError {
    /// Filesystem failure; only NotFound is normal discovery absence.
    Io(std::io::Error),
    /// Malformed discovery JSON, preserving the parser cause.
    Json(serde_json::Error),
    /// A record with an unsupported API major or listener port.
    Unsupported,
}
impl std::fmt::Display for RecordError {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(error) => write!(output, "discovery I/O failed: {error}"),
            Self::Json(error) => write!(output, "discovery JSON failed: {error}"),
            Self::Unsupported => output.write_str("unsupported discovery record"),
        }
    }
}
impl std::error::Error for RecordError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Json(error) => Some(error),
            Self::Unsupported => None,
        }
    }
}

/// Shared service lifecycle operations.
pub trait ServiceLocation {
    /// Discover a ready boot or start one while holding the per-user startup lock.
    fn connect(&self) -> Result<ServiceRecord, Failure>;
    /// Discover only, without starting a server.
    fn current(&self) -> Result<ServiceRecord, Failure>;
}

/// A per-user service location and the executable that can host it.
pub struct LocalService<'a> {
    directory: &'a Path,
    executable: &'a Path,
}

impl<'a> LocalService<'a> {
    /// Bind runtime storage and executable without acquiring resources.
    pub fn new(directory: &'a Path, executable: &'a Path) -> Self {
        Self {
            directory,
            executable,
        }
    }

    fn start(&self) -> Result<ServiceRecord, Failure> {
        let log = OpenOptions::new()
            .create(true)
            .append(true)
            .open(self.directory.join("server.log"))?;
        let mut child = Command::new(self.executable)
            .args(["server", "serve"])
            .env("AESTRA_RUNTIME_DIR", self.directory)
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(log)
            .spawn()?;
        let stdout = child.stdout.take().ok_or("server readiness pipe missing")?;
        let (sender, receiver) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let mut line = String::new();
            let result = BufReader::new(stdout).read_line(&mut line).map(|_| line);
            let _ = sender.send(result);
        });
        let result = (|| {
            let line = receiver.recv_timeout(STARTUP_READINESS_BUDGET)??;
            // A child that has already exited must never be reported ready,
            // regardless of what its stdout pipe delivered.
            if let Some(status) = child.try_wait()? {
                return Err(format!("server exited before publishing readiness ({status})").into());
            }
            let record: ServiceRecord = serde_json::from_str(&line)?;
            if self.current()? != record {
                return Err("server readiness identity disagrees with discovery".into());
            }
            Ok(record)
        })();
        if result.is_err() {
            let _ = child.kill();
            let _ = child.wait();
        } else {
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
        result.map_err(|error: Failure| {
            StartupError::new(error, self.directory.join("server.log")).into()
        })
    }
}

#[derive(Debug)]
struct StartupError {
    cause: Failure,
    log: PathBuf,
}
impl StartupError {
    fn new(cause: Failure, log: PathBuf) -> Self {
        Self { cause, log }
    }
}
impl std::fmt::Display for StartupError {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            output,
            "server startup failed: {}; see {}",
            self.cause,
            self.log.display()
        )
    }
}
impl std::error::Error for StartupError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(self.cause.as_ref())
    }
}

impl ServiceLocation for LocalService<'_> {
    fn connect(&self) -> Result<ServiceRecord, Failure> {
        let runtime = RuntimeDirectory::new(self.directory);
        runtime.prepare()?;
        let lock = runtime.lock("startup.lock")?;
        let (sender, receiver) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let result = lock.lock().map(|()| lock);
            let _ = sender.send(result);
        });
        let _lease = receiver.recv_timeout(STARTUP_READINESS_BUDGET)??;
        match Discovery::new(&self.directory.join("server.json")).live_record()? {
            Some(record) => Ok(record),
            None => self.start(),
        }
    }

    fn current(&self) -> Result<ServiceRecord, Failure> {
        let path = self.directory.join("server.json");
        let discovery = Discovery::new(&path);
        discovery
            .live_record()?
            .ok_or_else(|| "registered server is stale or unavailable".into())
    }
}

pub(crate) trait RuntimeStorage {
    fn prepare(&self) -> Result<(), Failure>;
    fn lock(&self, name: &str) -> Result<File, Failure>;
    fn reclaim(&self) -> Result<(), Failure>;
}

pub(crate) struct RuntimeDirectory<'a> {
    path: &'a Path,
}

impl<'a> RuntimeDirectory<'a> {
    pub(crate) fn new(path: &'a Path) -> Self {
        Self { path }
    }
}

impl RuntimeStorage for RuntimeDirectory<'_> {
    fn reclaim(&self) -> Result<(), Failure> {
        for entry in std::fs::read_dir(self.path)? {
            let entry = entry?;
            let name = entry.file_name();
            let name = name
                .to_str()
                .ok_or("runtime artifact names must be UTF-8")?;
            let metadata = std::fs::symlink_metadata(entry.path())?;
            if name == "server.pending" && metadata.is_file() {
                std::fs::remove_file(entry.path())?;
            }
            if name
                .strip_prefix("projects-")
                .is_some_and(|suffix| Uuid::parse_str(suffix).is_ok())
                && metadata.is_dir()
            {
                BootDirectory::new(&entry.path()).reclaim()?;
            }
        }
        Ok(())
    }

    fn prepare(&self) -> Result<(), Failure> {
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(self.path)?;
        let metadata = std::fs::symlink_metadata(self.path)?;
        if !metadata.is_dir() || metadata.permissions().mode() & 0o077 != 0 {
            return Err("runtime directory must be a private directory (mode 0700)".into());
        }
        Ok(())
    }

    fn lock(&self, name: &str) -> Result<File, Failure> {
        Ok(OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(self.path.join(name))?)
    }
}

pub(crate) trait BootCleanup {
    fn reclaim(&self) -> Result<(), Failure>;
}
pub(crate) struct BootDirectory<'a> {
    path: &'a Path,
}
impl<'a> BootDirectory<'a> {
    pub(crate) fn new(path: &'a Path) -> Self {
        Self { path }
    }
}
impl BootCleanup for BootDirectory<'_> {
    fn reclaim(&self) -> Result<(), Failure> {
        for entry in std::fs::read_dir(self.path)? {
            let entry = entry?;
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            let owned = name == "admission.sequence"
                || Uuid::parse_str(name).is_ok()
                || name
                    .strip_suffix(".pending")
                    .is_some_and(|stem| Uuid::parse_str(stem).is_ok());
            if owned && entry.file_type()?.is_file() {
                std::fs::remove_file(entry.path())?;
            }
        }
        match std::fs::remove_dir(self.path) {
            Ok(()) => Ok(()),
            Err(cause) if cause.kind() == std::io::ErrorKind::DirectoryNotEmpty => Ok(()),
            Err(cause) => Err(cause.into()),
        }
    }
}

/// Runtime location resolution from explicit environment-bound input.
pub trait RuntimeLocation {
    /// Select an override or a private directory below the user's home.
    fn directory(&self) -> Result<PathBuf, Failure>;
}

/// The environment paths used for local discovery, captured by the executable boundary.
pub struct UserRuntime {
    override_path: Option<PathBuf>,
    home: Option<PathBuf>,
}

impl UserRuntime {
    /// Bind environment inputs without consulting global environment state.
    pub fn new(override_path: Option<PathBuf>, home: Option<PathBuf>) -> Self {
        Self {
            override_path,
            home,
        }
    }
}

impl RuntimeLocation for UserRuntime {
    fn directory(&self) -> Result<PathBuf, Failure> {
        let path = match &self.override_path {
            Some(path) => path.clone(),
            None => self
                .home
                .as_ref()
                .ok_or("HOME or AESTRA_RUNTIME_DIR must be set")?
                .join(".local/state/aestra"),
        };
        if !path.is_absolute() {
            return Err("runtime directory must be absolute".into());
        }
        Ok(path)
    }
}

#[cfg(test)]
mod tests {
    use super::{Discovery, Registration, RuntimeLocation, UserRuntime};
    use crate::Failure;
    use serde_json::json;
    use std::error::Error;
    use std::path::PathBuf;

    trait Observation {
        fn result(&self) -> Result<bool, Failure>;
    }
    struct RecordedBoot<'a> {
        scenario: &'a str,
    }
    impl<'a> RecordedBoot<'a> {
        fn new(scenario: &'a str) -> Self {
            Self { scenario }
        }
    }
    impl Observation for RecordedBoot<'_> {
        fn result(&self) -> Result<bool, Failure> {
            let directory = tempfile::tempdir()?;
            let path = directory.path().join("server.json");
            let record = Discovery::new(&path);
            match self.scenario {
                "missing" => match record.record() {
                    Err(error) => Ok(error.source().is_some()),
                    Ok(_) => Ok(false),
                },
                "malformed" => {
                    std::fs::write(&path, "{")?;
                    match record.record() {
                        Err(error) => Ok(error.source().is_some()),
                        Ok(_) => Ok(false),
                    }
                }
                "stale" => {
                    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
                    let port = listener.local_addr()?.port();
                    drop(listener);
                    std::fs::write(
                        &path,
                        serde_json::to_vec(
                            &json!({"api_major":1,"port":port,"server_id":uuid::Uuid::new_v4()}),
                        )?,
                    )?;
                    Ok(!record.is_live()?)
                }
                _ => {
                    let (version, port) = match self.scenario {
                        "version" => (2, 12345),
                        "port" => (1, 0),
                        _ => (1, 12345),
                    };
                    std::fs::write(
                        &path,
                        serde_json::to_vec(
                            &json!({"api_major":version,"port":port,"server_id":uuid::Uuid::new_v4()}),
                        )?,
                    )?;
                    if self.scenario == "valid" {
                        Ok(record.record()?.port == port)
                    } else {
                        Ok(record.record().is_err())
                    }
                }
            }
        }
    }

    struct FailedStartup<'a> {
        scenario: &'a str,
    }
    impl<'a> FailedStartup<'a> {
        fn new(scenario: &'a str) -> Self {
            Self { scenario }
        }
    }
    impl Observation for FailedStartup<'_> {
        fn result(&self) -> Result<bool, Failure> {
            use super::{LocalService, ServiceLocation};
            use std::os::unix::fs::PermissionsExt;
            use std::path::Path;
            let directory = tempfile::tempdir()?;
            if self.scenario == "permissions" {
                std::fs::set_permissions(directory.path(), std::fs::Permissions::from_mode(0o755))?;
            }
            let executable = if self.scenario == "exit" {
                Path::new("/bin/false")
            } else {
                Path::new("/nonexistent/aestra-test-binary")
            };
            match LocalService::new(directory.path(), executable).connect() {
                Err(_) => Ok(true),
                Ok(_) => Ok(false),
            }
        }
    }
    #[test]
    fn reports_server_executable_spawn_failures() {
        assert!(
            FailedStartup::new("spawn")
                .result()
                .expect("attempt an absent executable"),
            "failed server spawning must remain a failure"
        );
    }
    #[test]
    fn reports_early_server_exits_without_false_readiness() {
        assert!(
            FailedStartup::new("exit")
                .result()
                .expect("observe an early child exit"),
            "an exited child must never publish successful readiness"
        );
    }
    #[test]
    fn rejects_shared_runtime_permissions() {
        assert!(
            FailedStartup::new("permissions")
                .result()
                .expect("observe insecure runtime"),
            "discovery must not expose single-user control in a shared directory"
        );
    }
    #[test]
    fn reads_a_supported_boot_record() {
        assert!(
            RecordedBoot::new("valid")
                .result()
                .expect("read isolated record"),
            "a valid record must preserve its listener port"
        );
    }
    #[test]
    fn rejects_missing_records() {
        assert!(
            RecordedBoot::new("missing")
                .result()
                .expect("observe absent record"),
            "missing discovery must remain observable"
        );
    }
    #[test]
    fn rejects_malformed_records() {
        assert!(
            RecordedBoot::new("malformed")
                .result()
                .expect("parse damaged record"),
            "damaged discovery JSON must not supply an endpoint"
        );
    }
    #[test]
    fn rejects_incompatible_record_versions() {
        assert!(
            RecordedBoot::new("version")
                .result()
                .expect("parse future record"),
            "discovery must reject an incompatible API major"
        );
    }
    #[test]
    fn rejects_zero_listener_ports() {
        assert!(
            RecordedBoot::new("port")
                .result()
                .expect("parse invalid listener"),
            "zero cannot identify a ready listener"
        );
    }
    #[test]
    fn detects_a_stale_listener_record() {
        assert!(
            RecordedBoot::new("stale")
                .result()
                .expect("probe an owned closed port"),
            "a record without a live service must not be reused"
        );
    }
    #[test]
    fn selects_an_explicit_runtime_location() {
        assert_eq!(
            UserRuntime::new(Some(PathBuf::from("/isolated/runtime")), None)
                .directory()
                .expect("select override"),
            PathBuf::from("/isolated/runtime"),
            "explicit discovery isolation must take precedence over HOME"
        );
    }
    #[test]
    fn selects_a_user_private_default_location() {
        assert_eq!(
            UserRuntime::new(None, Some(PathBuf::from("/home/example")))
                .directory()
                .expect("select home location"),
            PathBuf::from("/home/example/.local/state/aestra"),
            "normal clients must share a per-user location outside projects"
        );
    }
    #[test]
    fn rejects_absent_user_runtime_inputs() {
        assert!(
            UserRuntime::new(None, None).directory().is_err(),
            "missing HOME and runtime override must produce a startup failure"
        );
    }
    #[test]
    fn rejects_relative_runtime_overrides() {
        assert!(
            UserRuntime::new(Some(PathBuf::from("relative")), None)
                .directory()
                .is_err(),
            "runtime paths must be absolute to remain independent of selected project"
        );
    }
}
