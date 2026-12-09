//! Owned observations of the automatic menu bar companion around real
//! executable lifecycles in one isolated runtime.

#[cfg(target_os = "macos")]
use crate::support::ProcessResult;
use crate::support::{Launch, OwnedProcess, Process};
use serde_json::json;
use sls_cli::Eligibility;
use sls_server::{Exchange, Failure, HttpClient, ServiceRecord};
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
#[cfg(target_os = "macos")]
use uuid::Uuid;

/// The pause between observations while awaiting a server or lease state.
const POLL: Duration = Duration::from_millis(100);
/// The bound on awaiting a ready server or a companion lease state change.
const BOUND: Duration = Duration::from_secs(30);
/// The bounded settle used to observe that no companion appears.
const ABSENCE_SETTLE: Duration = Duration::from_secs(3);

/// The observation contract of the automatic companion exercises.
pub trait TrayObservation {
    /// The witness one exercise produces; `None` means the host offers no
    /// eligible desktop session, so the native check is skipped rather than
    /// passed.
    type Witness;
    /// Run the exercise against owned processes and an isolated runtime.
    fn observed(&self) -> Result<Option<Self::Witness>, Failure>;
}

/// The desktop-session eligibility of this test host, answered through the
/// same public query the product uses.
pub struct HostSession;

impl Eligibility for HostSession {
    fn eligible(&self) -> Result<bool, Failure> {
        #[cfg(target_os = "macos")]
        {
            sls_cli::MacosSession.eligible()
        }
        #[cfg(not(target_os = "macos"))]
        {
            Ok(false)
        }
    }
}

/// The companion lease of one runtime, observed without keeping it held.
pub struct LeaseProbe<'a> {
    runtime: &'a Path,
}

impl<'a> LeaseProbe<'a> {
    /// Bind the runtime location without touching the lease file.
    pub fn new(runtime: &'a Path) -> Self {
        Self { runtime }
    }

    /// Whether a companion currently holds the lease; a successfully probed
    /// lock is released immediately.
    pub fn held(&self) -> Result<bool, Failure> {
        let path = self.runtime.join("tray.lock");
        if !path.exists() {
            return Ok(false);
        }
        let file = OpenOptions::new().read(true).write(true).open(&path)?;
        match file.try_lock() {
            Ok(()) => {
                file.unlock()?;
                Ok(false)
            }
            Err(std::fs::TryLockError::WouldBlock) => Ok(true),
            Err(std::fs::TryLockError::Error(cause)) => Err(cause.into()),
        }
    }

    /// Whether the lease becomes held within the bound.
    pub fn awaits_held(&self, bound: Duration) -> Result<bool, Failure> {
        let deadline = Instant::now() + bound;
        while !self.held()? {
            if Instant::now() >= deadline {
                return Ok(false);
            }
            std::thread::sleep(POLL);
        }
        Ok(true)
    }

    /// Whether the lease becomes released within the bound.
    pub fn awaits_released(&self, bound: Duration) -> Result<bool, Failure> {
        let deadline = Instant::now() + bound;
        while self.held()? {
            if Instant::now() >= deadline {
                return Ok(false);
            }
            std::thread::sleep(POLL);
        }
        Ok(true)
    }

    /// The boot identity the current lease holder recorded, when readable.
    #[cfg(target_os = "macos")]
    pub fn recorded(&self) -> Result<Option<Uuid>, Failure> {
        match std::fs::read_to_string(self.runtime.join("tray.lock")) {
            Ok(text) => Ok(Uuid::parse_str(text.trim()).ok()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error.into()),
        }
    }
}

/// One isolated runtime with a stubbed browser, owning every launched client
/// and shutting the shared server down when the exercise ends.
pub struct DesktopSpace {
    _directory: tempfile::TempDir,
    runtime: PathBuf,
    project: PathBuf,
    stub: PathBuf,
}

impl DesktopSpace {
    /// Acquire the isolated workspace, project, and stubbed browser.
    pub fn acquire() -> Result<Self, Failure> {
        let directory = tempfile::tempdir()?;
        let runtime = directory.path().join("runtime");
        let project = directory.path().join("project");
        std::fs::create_dir(&project)?;
        let stub = directory.path().join("browser stub");
        std::fs::create_dir(&stub)?;
        let opener = if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        use std::os::unix::fs::OpenOptionsExt;
        OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o755)
            .open(stub.join(opener))?
            .write_all(b"#!/bin/sh\nexit 0\n")?;
        Ok(Self {
            _directory: directory,
            runtime,
            project,
            stub,
        })
    }

    /// Launch one real `sls ui` client and return once the shared server
    /// answers its public health operation.
    pub fn client(&self) -> Result<OwnedProcess, Failure> {
        let client = self.spawn_client()?;
        self.await_ready()?;
        Ok(client)
    }

    /// Launch several real clients before awaiting the shared server, so
    /// their startups overlap.
    #[cfg(target_os = "macos")]
    pub fn concurrent_clients(&self, count: usize) -> Result<Vec<OwnedProcess>, Failure> {
        let clients = (0..count)
            .map(|_| self.spawn_client())
            .collect::<Result<Vec<_>, _>>()?;
        self.await_ready()?;
        Ok(clients)
    }

    /// Stop the shared server through the public lifecycle command and
    /// return its exit code.
    #[cfg(target_os = "macos")]
    pub fn shutdown(&self) -> Result<i32, Failure> {
        Process::new(&self.runtime, &self.project, &["server", "shutdown"])
            .launch()?
            .exit()
    }

    /// The registered boot of the shared server.
    #[cfg(target_os = "macos")]
    pub fn boot(&self) -> Result<ServiceRecord, Failure> {
        Ok(serde_json::from_slice(&std::fs::read(
            self.runtime.join("server.json"),
        )?)?)
    }

    /// The lease observation of this runtime.
    pub fn lease(&self) -> LeaseProbe<'_> {
        LeaseProbe::new(&self.runtime)
    }

    fn spawn_client(&self) -> Result<OwnedProcess, Failure> {
        Process::with_path(&self.runtime, &self.project, &["ui"], &self.stub).launch()
    }

    fn await_ready(&self) -> Result<(), Failure> {
        let deadline = Instant::now() + BOUND;
        loop {
            if let Ok(bytes) = std::fs::read(self.runtime.join("server.json"))
                && let Ok(record) = serde_json::from_slice::<ServiceRecord>(&bytes)
                && let Ok((200, health)) =
                    HttpClient::new(record.port).exchange("GET", "/v1/health", None)
                && health["server_id"] == record.server_id.to_string()
            {
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err("the shared server never became ready".into());
            }
            std::thread::sleep(POLL);
        }
    }
}

impl Drop for DesktopSpace {
    fn drop(&mut self) {
        if let Ok(bytes) = std::fs::read(self.runtime.join("server.json"))
            && let Ok(record) = serde_json::from_slice::<ServiceRecord>(&bytes)
            && let Ok((200, health)) =
                HttpClient::new(record.port).exchange("GET", "/v1/health", None)
            && health["server_id"] == record.server_id.to_string()
        {
            let _ = HttpClient::new(record.port).exchange(
                "POST",
                "/v1/server/shutdown",
                Some(&json!({})),
            );
            let _ = LeaseProbe::new(&self.runtime).awaits_released(BOUND);
        }
    }
}

/// Whether a companion lease appears after a real client startup exactly
/// when the host session is eligible.
pub struct AutomaticAppearance;

impl TrayObservation for AutomaticAppearance {
    type Witness = bool;
    fn observed(&self) -> Result<Option<bool>, Failure> {
        let eligible = HostSession.eligible()?;
        let space = DesktopSpace::acquire()?;
        let _client = space.client()?;
        let bound = if eligible { BOUND } else { ABSENCE_SETTLE };
        space.lease().awaits_held(bound).map(Some)
    }
}

#[cfg(target_os = "macos")]
/// The one companion observed after several overlapping client startups.
pub struct ConcurrentCompanion;

#[cfg(target_os = "macos")]
impl TrayObservation for ConcurrentCompanion {
    type Witness = (Option<Uuid>, Uuid);
    fn observed(&self) -> Result<Option<(Option<Uuid>, Uuid)>, Failure> {
        if !HostSession.eligible()? {
            return Ok(None);
        }
        let space = DesktopSpace::acquire()?;
        let clients = space.concurrent_clients(3)?;
        for client in &clients {
            if client.exit()? != 0 {
                return Err("a concurrent client failed".into());
            }
        }
        if !space.lease().awaits_held(BOUND)? {
            return Err("no companion lease appeared after concurrent startup".into());
        }
        Ok(Some((space.lease().recorded()?, space.boot()?.server_id)))
    }
}

#[cfg(target_os = "macos")]
/// Whether the companion lease stays held after the starting client exits.
pub struct CompanionBeyondClient;

#[cfg(target_os = "macos")]
impl TrayObservation for CompanionBeyondClient {
    type Witness = bool;
    fn observed(&self) -> Result<Option<bool>, Failure> {
        if !HostSession.eligible()? {
            return Ok(None);
        }
        let space = DesktopSpace::acquire()?;
        let client = space.client()?;
        if client.exit()? != 0 {
            return Err("the starting client failed".into());
        }
        space.lease().awaits_held(BOUND).map(Some)
    }
}

#[cfg(target_os = "macos")]
/// Whether the companion releases its lease after the normal server stop.
pub struct CompanionRelease;

#[cfg(target_os = "macos")]
impl TrayObservation for CompanionRelease {
    type Witness = bool;
    fn observed(&self) -> Result<Option<bool>, Failure> {
        if !HostSession.eligible()? {
            return Ok(None);
        }
        let space = DesktopSpace::acquire()?;
        let client = space.client()?;
        if client.exit()? != 0 {
            return Err("the starting client failed".into());
        }
        if !space.lease().awaits_held(BOUND)? {
            return Err("no companion lease appeared before shutdown".into());
        }
        if space.shutdown()? != 0 {
            return Err("the explicit shutdown failed".into());
        }
        space.lease().awaits_released(BOUND).map(Some)
    }
}
