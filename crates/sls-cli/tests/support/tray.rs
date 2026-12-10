//! Owned observations of the automatic menu bar companion around real
//! executable lifecycles in one isolated runtime.

use crate::support::{Launch, OwnedProcess, Process, ProcessResult};
use serde_json::json;
use sls_cli::Eligibility;
use sls_server::{Exchange, Failure, HttpClient, ServiceRecord};
#[cfg(target_os = "macos")]
use sls_tray::{Activation, CompanionLease};
use sls_tray::{Cancel, Cancellation, Observation, Presence, Present, RunUntil, Session};
use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc;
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

    /// Whether the lease is held with the given boot recorded within the
    /// bound; the recorded identity distinguishes a predecessor still
    /// holding from its replacement already having won.
    #[cfg(target_os = "macos")]
    pub fn awaits_boot(&self, boot: Uuid, bound: Duration) -> Result<bool, Failure> {
        let deadline = Instant::now() + bound;
        loop {
            if self.held()? && self.recorded()? == Some(boot) {
                return Ok(true);
            }
            if Instant::now() >= deadline {
                return Ok(false);
            }
            std::thread::sleep(POLL);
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

    /// Launch the shared server directly and return once it answers its
    /// public health operation.
    pub fn serve(&self) -> Result<OwnedProcess, Failure> {
        let server = Process::new(&self.runtime, &self.project, &["server", "serve"]).launch()?;
        self.await_ready()?;
        Ok(server)
    }

    /// Launch the shared server from the given executable, proving the
    /// installed artifact serves outside the checkout.
    pub fn serve_from(&self, executable: &Path) -> Result<OwnedProcess, Failure> {
        let server = Process::with_executable(
            &self.runtime,
            &self.project,
            &["server", "serve"],
            executable,
        )
        .launch()?;
        self.await_ready()?;
        Ok(server)
    }

    /// Launch one real `sls ui` client from the given executable and return
    /// once the shared server answers its public health operation.
    #[cfg(target_os = "macos")]
    pub fn client_from(&self, executable: &Path) -> Result<OwnedProcess, Failure> {
        let client = Process::with_path(
            &self.runtime,
            &self.project,
            &["ui"],
            &self.stub,
            executable,
        )
        .launch()?;
        self.await_ready()?;
        Ok(client)
    }

    /// Stop the shared server through the public lifecycle command and
    /// return its exit code.
    #[cfg(target_os = "macos")]
    pub fn shutdown(&self) -> Result<i32, Failure> {
        Process::new(&self.runtime, &self.project, &["server", "shutdown"])
            .launch()?
            .exit()
    }

    /// Stop the shared server through the public lifecycle command issued by
    /// the given executable and return its exit code.
    pub fn shutdown_from(&self, executable: &Path) -> Result<i32, Failure> {
        Process::with_executable(
            &self.runtime,
            &self.project,
            &["server", "shutdown"],
            executable,
        )
        .launch()?
        .exit()
    }

    /// The registered boot of the shared server.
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
        Process::with_path(
            &self.runtime,
            &self.project,
            &["ui"],
            &self.stub,
            Path::new(env!("CARGO_BIN_EXE_sls")),
        )
        .launch()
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

/// The channel-backed presentation recorder of the portable session
/// exercise.
struct ChannelPresenter(mpsc::Sender<Observation>);

impl Present for ChannelPresenter {
    fn present(&self, observation: &Observation) {
        // Deliberate: the exercise may stop draining once the session ended.
        let _ = self.0.send(observation.clone());
    }
}

/// The complete presentation sequence of a portable companion session run
/// against the owned real server while one Job executes, paired with the
/// Job state observed alongside the first verified presentation.
pub struct SessionDuringJob;

impl TrayObservation for SessionDuringJob {
    type Witness = (Vec<Observation>, String);
    fn observed(&self) -> Result<Option<(Vec<Observation>, String)>, Failure> {
        let space = DesktopSpace::acquire()?;
        let server = space.serve()?;
        let record = space.boot()?;
        let client = HttpClient::new(record.port);
        let (sender, receiver) = mpsc::channel();
        let cancellation = Cancellation::new();
        let cancelled = cancellation.clone();
        let runtime = space.runtime.clone();
        let session = std::thread::spawn(move || {
            Session::new(
                Presence::new(runtime, record.server_id),
                ChannelPresenter(sender),
                Duration::from_millis(100),
                Duration::from_secs(5),
            )
            .run_until(&cancelled)
        });
        let (_, opened) = client.exchange(
            "POST",
            "/v1/projects",
            Some(&json!({"root": space.project})),
        )?;
        let project_id = opened["id"].as_str().ok_or("project ID missing")?;
        let path = format!("/v1/projects/{project_id}/scenarios/move-away/jobs");
        let (_, admitted) = client.exchange("POST", &path, Some(&json!({})))?;
        let identifier = admitted["id"].as_str().ok_or("job ID missing")?;
        Self::running(&client, project_id, identifier)?;
        let first = receiver
            .recv_timeout(Duration::from_secs(30))
            .map_err(|_| "the session never presented the ready server".to_owned())?;
        let (_, state) = Self::state(&client, project_id, identifier)?;
        Self::terminated(&client, project_id, identifier)?;
        let shutdown =
            Process::new(&space.runtime, &space.project, &["server", "shutdown"]).launch()?;
        if shutdown.exit()? != 0 {
            return Err("the explicit shutdown failed".into());
        }
        if server.exit()? != 0 {
            return Err("the served server failed".into());
        }
        let deadline = Instant::now() + Duration::from_secs(30);
        let mut presentations = vec![first];
        while !matches!(presentations.last(), Some(Observation::Stopped)) {
            let remaining = deadline
                .checked_duration_since(Instant::now())
                .ok_or("the session never observed the server stop")?;
            match receiver.recv_timeout(remaining) {
                Ok(observation) => presentations.push(observation),
                Err(_) => return Err("the session never observed the server stop".into()),
            }
        }
        cancellation.cancel();
        let run = session.join().map_err(|_| "session thread panicked")?;
        run?;
        while let Ok(observation) = receiver.recv() {
            presentations.push(observation);
        }
        Ok(Some((presentations, state)))
    }
}

impl SessionDuringJob {
    fn state(
        client: &HttpClient,
        project_id: &str,
        identifier: &str,
    ) -> Result<(u16, String), Failure> {
        let path = format!("/v1/projects/{project_id}/jobs");
        let (status, page) = client.exchange("GET", &path, None)?;
        let jobs = page["items"].as_array().ok_or("job list items missing")?;
        let job = jobs
            .iter()
            .find(|job| job["id"] == identifier)
            .ok_or("the admitted job is missing from the list")?;
        let state = job["state"]
            .as_str()
            .ok_or("the admitted job state is missing")?
            .to_owned();
        Ok((status, state))
    }

    fn running(client: &HttpClient, project_id: &str, identifier: &str) -> Result<(), Failure> {
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            let (status, state) = Self::state(client, project_id, identifier)?;
            if status == 200 && state == "running" {
                return Ok(());
            }
            if state != "queued" && state != "running" {
                return Err(
                    format!("the job left the queue without being observed: {state}").into(),
                );
            }
            if Instant::now() >= deadline {
                return Err("the admitted job never started executing".into());
            }
            std::thread::sleep(POLL);
        }
    }

    fn terminated(client: &HttpClient, project_id: &str, identifier: &str) -> Result<(), Failure> {
        let deadline = Instant::now() + Duration::from_secs(60);
        loop {
            let (status, state) = Self::state(client, project_id, identifier)?;
            if status == 200 && state != "queued" && state != "running" {
                return if state == "succeeded" {
                    Ok(())
                } else {
                    Err(format!("the admitted job did not succeed: {state}").into())
                };
            }
            if Instant::now() >= deadline {
                return Err("the admitted job never terminated".into());
            }
            std::thread::sleep(POLL);
        }
    }
}

#[cfg(target_os = "macos")]
/// The boot identities the companion lease records across a real stop and
/// restart of the owned server.
pub struct CompanionRestart;

#[cfg(target_os = "macos")]
impl TrayObservation for CompanionRestart {
    type Witness = (Uuid, Uuid);
    fn observed(&self) -> Result<Option<(Uuid, Uuid)>, Failure> {
        if !HostSession.eligible()? {
            return Ok(None);
        }
        let space = DesktopSpace::acquire()?;
        let first_client = space.client()?;
        if first_client.exit()? != 0 {
            return Err("the starting client failed".into());
        }
        if !space.lease().awaits_held(BOUND)? {
            return Err("no companion lease appeared before the restart".into());
        }
        let first = space.boot()?.server_id;
        if space.shutdown()? != 0 {
            return Err("the explicit shutdown failed".into());
        }
        if !space.lease().awaits_released(BOUND)? {
            return Err("the companion held the lease after shutdown".into());
        }
        let second_client = space.client()?;
        if second_client.exit()? != 0 {
            return Err("the restarting client failed".into());
        }
        if !space.lease().awaits_held(BOUND)? {
            return Err("no companion lease appeared after the restart".into());
        }
        Ok(Some((first, space.boot()?.server_id)))
    }
}

/// The copied build artifact of this build's executable, installed into an
/// isolated root outside the checkout so no launch can reach repository
/// files.
pub struct Installation {
    _root: tempfile::TempDir,
    executable: PathBuf,
}

impl Installation {
    /// Bind an isolated install root and its executable path without copying.
    fn bound(root: tempfile::TempDir, executable: PathBuf) -> Self {
        Self {
            _root: root,
            executable,
        }
    }

    /// Copy this build's executable into a fresh isolated install root.
    pub fn copied() -> Result<Self, Failure> {
        let root = tempfile::Builder::new()
            .prefix("sls installation ")
            .tempdir()?;
        let executable = root.path().join("sls");
        std::fs::copy(Path::new(env!("CARGO_BIN_EXE_sls")), &executable)?;
        Ok(Self::bound(root, executable))
    }

    /// Launch the shared server from this copied build artifact and return
    /// once it answers its public health operation.
    pub fn serve(&self, space: &DesktopSpace) -> Result<OwnedProcess, Failure> {
        space.serve_from(&self.executable)
    }

    /// Launch one real `sls ui` client from this copied build artifact and
    /// return once the shared server answers its public health operation.
    #[cfg(target_os = "macos")]
    pub fn client(&self, space: &DesktopSpace) -> Result<OwnedProcess, Failure> {
        space.client_from(&self.executable)
    }

    /// Stop the shared server through the public lifecycle command issued by
    /// this copied build artifact and return its exit code.
    pub fn shutdown(&self, space: &DesktopSpace) -> Result<i32, Failure> {
        space.shutdown_from(&self.executable)
    }
}

#[cfg(target_os = "macos")]
/// The companion activation observed after the installed executable starts
/// the shared server from outside the checkout.
pub struct InstalledAppearance;

#[cfg(target_os = "macos")]
impl TrayObservation for InstalledAppearance {
    type Witness = (Option<Uuid>, Uuid);
    fn observed(&self) -> Result<Option<(Option<Uuid>, Uuid)>, Failure> {
        if !HostSession.eligible()? {
            return Ok(None);
        }
        let installation = Installation::copied()?;
        let space = DesktopSpace::acquire()?;
        let client = installation.client(&space)?;
        if client.exit()? != 0 {
            return Err("the installed client failed".into());
        }
        if !space.lease().awaits_held(BOUND)? {
            return Err("no companion lease appeared from the installed executable".into());
        }
        Ok(Some((space.lease().recorded()?, space.boot()?.server_id)))
    }
}

#[cfg(target_os = "macos")]
/// The contended lease handoff of the copied build artifact's companion: a
/// fixture-held lease for the stopped boot deliberately delays the
/// predecessor's exit, the replacement companion must enter the bounded
/// handoff instead of acquiring a free lock, and the predecessor's release
/// must end with exactly one held lease recording the new boot.
pub struct InstalledLeaseHandoff;

#[cfg(target_os = "macos")]
impl TrayObservation for InstalledLeaseHandoff {
    type Witness = (bool, Option<Uuid>, Uuid);
    fn observed(&self) -> Result<Option<(bool, Option<Uuid>, Uuid)>, Failure> {
        if !HostSession.eligible()? {
            return Ok(None);
        }
        let installation = Installation::copied()?;
        let space = DesktopSpace::acquire()?;
        let first_client = installation.client(&space)?;
        if first_client.exit()? != 0 {
            return Err("the first installed client failed".into());
        }
        if !space.lease().awaits_held(BOUND)? {
            return Err("no companion lease appeared before the restart".into());
        }
        let first = space.boot()?.server_id;
        if installation.shutdown(&space)? != 0 {
            return Err("the explicit shutdown through the installed executable failed".into());
        }
        if !space.lease().awaits_released(BOUND)? {
            return Err("the predecessor companion held the lease after shutdown".into());
        }
        // The predecessor's exit is delayed deterministically: the fixture
        // itself holds the lease for the stopped boot, exactly as the
        // still-exiting predecessor would, so the replacement companion
        // launched below must enter the product's bounded handoff.
        let predecessor = match CompanionLease::new(&space.runtime, first).acquire()? {
            Activation::Owned(lease) => lease,
            Activation::Redundant => {
                return Err("the stopped boot's lease was held redundantly".into());
            }
        };
        let second_client = installation.client(&space)?;
        if second_client.exit()? != 0 {
            return Err("the restarting installed client failed".into());
        }
        let second = space.boot()?.server_id;
        // The lease was held continuously from before the replacement's
        // launch, still recording the predecessor: the replacement can only
        // win through the handoff, never a free lock.
        if !space.lease().awaits_boot(first, Duration::from_secs(5))? {
            return Err("the predecessor lease was not held when the replacement began".into());
        }
        drop(predecessor);
        if !space.lease().awaits_boot(second, BOUND)? {
            return Err("the replacement boot never won the contended lease".into());
        }
        Ok(Some((
            space.lease().held()?,
            space.lease().recorded()?,
            second,
        )))
    }
}

/// The verified serve of the copied build artifact outside the checkout: the
/// served boot answers its public health operation with its own identity.
pub struct InstalledServe;

impl TrayObservation for InstalledServe {
    type Witness = u16;
    fn observed(&self) -> Result<Option<u16>, Failure> {
        let installation = Installation::copied()?;
        let space = DesktopSpace::acquire()?;
        let _server = installation.serve(&space)?;
        let record = space.boot()?;
        let (status, health) = HttpClient::new(record.port).exchange("GET", "/v1/health", None)?;
        if health["server_id"] != record.server_id.to_string() {
            return Err("the installed server answered with a foreign identity".into());
        }
        Ok(Some(status))
    }
}

/// The clean stop of the copied build artifact's server through the public
/// lifecycle command, issued by the copied build artifact itself.
pub struct InstalledShutdown;

impl TrayObservation for InstalledShutdown {
    type Witness = i32;
    fn observed(&self) -> Result<Option<i32>, Failure> {
        let installation = Installation::copied()?;
        let space = DesktopSpace::acquire()?;
        let server = installation.serve(&space)?;
        let _record = space.boot()?;
        let code = installation.shutdown(&space)?;
        if server.exit()? != 0 {
            return Err("the installed server failed".into());
        }
        Ok(Some(code))
    }
}
