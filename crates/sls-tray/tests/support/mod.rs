//! Owned local fixtures for public companion-session behavior: a scripted
//! loopback boot with replaceable registration and gated responses, plus a
//! driven companion session recording every presentation in order.

use serde_json::json;
use sls_server::{Failure, Raw, ServiceRecord};
use sls_tray::{
    Activation, Cancel, Cancellation, CompanionLease, Observation, Presence, Present, RunUntil,
    Session,
};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};
use uuid::Uuid;

/// The pause after each completed observation inside a driven session.
const PAUSE: Duration = Duration::from_millis(50);
/// The freshness window for exercises whose worker always completes.
pub const FRESH: Duration = Duration::from_secs(5);
/// The fixture-controlled freshness window for staleness exercises.
pub const SHORT_FRESH: Duration = Duration::from_millis(300);
/// The bound on awaiting one fixture-owned event before the exercise fails.
pub const EVENT: Duration = Duration::from_secs(10);

/// The scripted health reply of one boot.
#[derive(Clone)]
pub enum HealthScript {
    /// A ready health document for this boot.
    Ready { server_id: Uuid },
    /// A well-formed health document that is not ready.
    Starting { server_id: Uuid },
    /// A response body that is not JSON.
    Malformed,
    /// A problem status with a well-formed body.
    Http(u16),
}

/// One scripted server-information reply; `Hold` waits for the fixture's
/// release and then answers ready for the fixture's boot.
#[derive(Clone)]
pub enum InfoScript {
    /// A complete, ready, compatible document for this boot.
    Ready {
        server_id: Uuid,
        version: &'static str,
    },
    /// A document carrying an unsupported API major.
    Incompatible {
        server_id: Uuid,
        version: &'static str,
    },
    /// A complete document whose state is not ready.
    NotReady {
        server_id: Uuid,
        version: &'static str,
    },
    /// A document carrying identity but no version.
    Versionless { server_id: Uuid },
    /// A response body that is not JSON.
    Malformed,
    /// A problem status with a well-formed body.
    Http(u16),
    /// Withhold the response until the fixture releases the gate.
    Hold,
}

/// The complete script of one scripted boot: its registration, its health
/// reply, its server-information plan (the last entry repeats), and how many
/// requests it serves before closing its listener.
pub struct FixtureScript {
    /// The boot identity the registration record carries.
    pub registration: Uuid,
    /// The boot identity a released `Hold` answer carries.
    pub boot: Uuid,
    /// The version a released `Hold` answer carries.
    pub version: &'static str,
    /// The health reply for every health request.
    pub health: HealthScript,
    /// The server-information plan, one entry per request; the last repeats.
    pub info: Vec<InfoScript>,
    /// The listener closes after serving this many requests.
    pub close_after: usize,
}

impl FixtureScript {
    /// Bind a boot whose registration, health, and information all agree.
    pub fn ready(registration: Uuid, version: &'static str) -> Self {
        Self {
            registration,
            boot: registration,
            version,
            health: HealthScript::Ready {
                server_id: registration,
            },
            info: vec![InfoScript::Ready {
                server_id: registration,
                version,
            }],
            close_after: usize::MAX,
        }
    }
}

/// A gate withholding one scripted response until released.
#[derive(Default)]
struct Gate {
    opened: Mutex<bool>,
    changed: Condvar,
}

impl Gate {
    fn await_open(&self) {
        let mut opened = self
            .opened
            .lock()
            .unwrap_or_else(|error| error.into_inner());
        while !*opened {
            opened = self
                .changed
                .wait(opened)
                .unwrap_or_else(|error| error.into_inner());
        }
    }

    fn open(&self) {
        if let Ok(mut opened) = self.opened.lock() {
            *opened = true;
            self.changed.notify_all();
        }
    }
}

/// The count of registration publications, awaited by event.
#[derive(Default)]
struct Publication {
    count: Mutex<usize>,
    changed: Condvar,
}

impl Publication {
    fn published(&self) {
        if let Ok(mut count) = self.count.lock() {
            *count += 1;
            self.changed.notify_all();
        }
    }

    fn await_count(&self, count: usize, bound: Duration) -> Result<(), Failure> {
        let deadline = Instant::now() + bound;
        let mut seen = self.count.lock().map_err(|_| "publication log poisoned")?;
        while *seen < count {
            let remaining = deadline
                .checked_duration_since(Instant::now())
                .ok_or("timed out awaiting the registration publication")?;
            let (guard, _) = self
                .changed
                .wait_timeout(seen, remaining)
                .map_err(|_| "publication log poisoned")?;
            seen = guard;
        }
        Ok(())
    }
}

/// One launched scripted boot: an owned runtime, a gated listener, and a
/// replaceable registration.
pub struct Fixture {
    runtime: tempfile::TempDir,
    port: u16,
    info_gate: Arc<Gate>,
    publication: Arc<Publication>,
    stop: Arc<AtomicBool>,
    serving: Mutex<Option<JoinHandle<Result<(), Failure>>>>,
}

impl Fixture {
    /// Launch the scripted boot: bind the listener, publish the registration,
    /// and serve the script until it closes or is finished.
    pub fn launch(script: FixtureScript) -> Result<Self, Failure> {
        let runtime = tempfile::tempdir()?;
        let listener = tiny_http::Server::http("127.0.0.1:0")?;
        let port = listener.server_addr().to_ip().ok_or("TCP listener")?.port();
        let publication = Arc::new(Publication::default());
        write_registration(runtime.path(), port, script.registration, None)?;
        publication.published();
        Self::serving(runtime, port, listener, script, publication)
    }

    /// Launch a runtime with no registration and no listener: complete
    /// discovery absence.
    pub fn absent() -> Result<Self, Failure> {
        Ok(Self {
            runtime: tempfile::tempdir()?,
            port: 0,
            info_gate: Arc::new(Gate::default()),
            publication: Arc::new(Publication::default()),
            stop: Arc::new(AtomicBool::new(true)),
            serving: Mutex::new(None),
        })
    }

    /// Launch a boot whose registration file holds the given raw bytes
    /// (malformed or unsupported records) while its listener serves the
    /// script for later recovery.
    pub fn corrupt(script: FixtureScript, record: Vec<u8>) -> Result<Self, Failure> {
        let runtime = tempfile::tempdir()?;
        let listener = tiny_http::Server::http("127.0.0.1:0")?;
        let port = listener.server_addr().to_ip().ok_or("TCP listener")?.port();
        write_registration_atomic(runtime.path(), &record)?;
        Self::serving(
            runtime,
            port,
            listener,
            script,
            Arc::new(Publication::default()),
        )
    }

    /// Launch a boot whose listener is already closed: the registration
    /// exists and its listener refuses every connection.
    pub fn refusing(registration: Uuid) -> Result<Self, Failure> {
        let runtime = tempfile::tempdir()?;
        let listener = tiny_http::Server::http("127.0.0.1:0")?;
        let port = listener.server_addr().to_ip().ok_or("TCP listener")?.port();
        drop(listener);
        write_registration(runtime.path(), port, registration, None)?;
        Ok(Self {
            runtime,
            port,
            info_gate: Arc::new(Gate::default()),
            publication: Arc::new(Publication::default()),
            stop: Arc::new(AtomicBool::new(true)),
            serving: Mutex::new(None),
        })
    }

    fn serving(
        runtime: tempfile::TempDir,
        port: u16,
        listener: tiny_http::Server,
        script: FixtureScript,
        publication: Arc<Publication>,
    ) -> Result<Self, Failure> {
        let info_gate = Arc::new(Gate::default());
        let stop = Arc::new(AtomicBool::new(false));
        let (info, boot, version) = (script.info, script.boot, script.version);
        let health = script.health;
        let close_after = script.close_after;
        let thread_stop = Arc::clone(&stop);
        let thread_gate = Arc::clone(&info_gate);
        let serving = std::thread::spawn(move || -> Result<(), Failure> {
            let mut served = 0_usize;
            let mut info_seen = 0_usize;
            for request in listener.incoming_requests() {
                if thread_stop.load(Ordering::SeqCst) {
                    break;
                }
                served += 1;
                let response = if request.url() == "/v1/health" {
                    health_response(&health)?
                } else {
                    let entry = info
                        .get(info_seen.min(info.len().saturating_sub(1)))
                        .ok_or("the information plan is empty")?;
                    info_seen += 1;
                    info_response(entry, boot, version, &thread_gate)?
                };
                // Deliberate: a client that already timed out or was
                // cancelled cannot receive the response; the observation
                // the session made is unaffected.
                let _ = request.respond(response);
                if served >= close_after {
                    break;
                }
            }
            drop(listener);
            Ok(())
        });
        Ok(Self {
            runtime,
            port,
            info_gate,
            publication,
            stop,
            serving: Mutex::new(Some(serving)),
        })
    }

    /// Publish a replacement registration atomically (temp file + rename)
    /// and record the publication event.
    pub fn publish_registration(&self, server_id: Uuid) -> Result<(), Failure> {
        write_registration(
            self.runtime.path(),
            self.port,
            server_id,
            Some(&self.publication),
        )
    }

    /// Drive one companion session against this boot with the given freshness
    /// window, recording every presentation in order. The fixture stays owned
    /// by the drive so its registration stays replaceable while observing.
    pub fn drive(self, expected: Uuid, fresh: Duration) -> Driven {
        let (recorder, log, awakened) = Recorder::new();
        let session = Session::new(
            Presence::new(self.runtime.path(), expected),
            recorder,
            PAUSE,
            fresh,
        );
        let cancellation = Cancellation::new();
        let cancelled = cancellation.clone();
        let worker = std::thread::spawn(move || session.run_until(&cancelled));
        Driven {
            fixture: self,
            log,
            awakened,
            cancellation,
            worker: Mutex::new(Some(worker)),
        }
    }

    fn finish(&self) -> Result<(), Failure> {
        self.stop.store(true, Ordering::SeqCst);
        self.info_gate.open();
        // Wake the accept loop so the serving thread can observe the stop.
        let _ = sls_server::HttpClient::new(self.port).raw("/v1/health");
        match self
            .serving
            .lock()
            .map_err(|_| "fixture server poisoned")?
            .take()
        {
            Some(serving) => serving.join().map_err(|_| "fixture server panicked")?,
            None => Ok(()),
        }
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        // Deliberate: cleanup races the exercise's own finish; a fixture that
        // was never finished is released best-effort, never left blocking.
        let _ = self.finish();
    }
}

fn write_registration(
    runtime: &std::path::Path,
    port: u16,
    server_id: Uuid,
    publication: Option<&Publication>,
) -> Result<(), Failure> {
    write_registration_atomic(
        runtime,
        &serde_json::to_vec(&ServiceRecord {
            api_major: 1,
            pid: None,
            port,
            server_id,
        })?,
    )?;
    if let Some(publication) = publication {
        publication.published();
    }
    Ok(())
}

fn write_registration_atomic(runtime: &std::path::Path, record: &[u8]) -> Result<(), Failure> {
    let target = runtime.join("server.json");
    let pending = runtime.join("server.pending");
    std::fs::write(&pending, record)?;
    std::fs::rename(&pending, &target)?;
    Ok(())
}

fn health_response(
    script: &HealthScript,
) -> Result<tiny_http::Response<std::io::Cursor<Vec<u8>>>, Failure> {
    Ok(match script {
        HealthScript::Ready { server_id } => {
            json_response(200, &json!({"status":"ready","server_id":server_id}))?
        }
        HealthScript::Starting { server_id } => {
            json_response(200, &json!({"status":"starting","server_id":server_id}))?
        }
        HealthScript::Malformed => {
            tiny_http::Response::from_string("not json").with_status_code(200)
        }
        HealthScript::Http(status) => {
            tiny_http::Response::from_string("{}").with_status_code(*status)
        }
    })
}

fn info_response(
    script: &InfoScript,
    boot: Uuid,
    version: &str,
    gate: &Gate,
) -> Result<tiny_http::Response<std::io::Cursor<Vec<u8>>>, Failure> {
    let body = match script {
        InfoScript::Ready { server_id, version } => json!({
            "server_id": server_id,
            "server_version": version,
            "api_major": 1,
            "state": "ready",
        }),
        InfoScript::Incompatible { server_id, version } => json!({
            "server_id": server_id,
            "server_version": version,
            "api_major": 2,
            "state": "ready",
        }),
        InfoScript::NotReady { server_id, version } => json!({
            "server_id": server_id,
            "server_version": version,
            "api_major": 1,
            "state": "draining",
        }),
        InfoScript::Versionless { server_id } => json!({
            "server_id": server_id,
            "api_major": 1,
            "state": "ready",
        }),
        InfoScript::Malformed => {
            return Ok(tiny_http::Response::from_string("not json").with_status_code(200));
        }
        InfoScript::Http(status) => {
            return Ok(tiny_http::Response::from_string("{}").with_status_code(*status));
        }
        InfoScript::Hold => {
            gate.await_open();
            json!({
                "server_id": boot,
                "server_version": version,
                "api_major": 1,
                "state": "ready",
            })
        }
    };
    json_response(200, &body)
}

fn json_response(
    status: u16,
    body: &serde_json::Value,
) -> Result<tiny_http::Response<std::io::Cursor<Vec<u8>>>, Failure> {
    Ok(tiny_http::Response::from_data(serde_json::to_vec(body)?).with_status_code(status))
}

/// The recording presentation boundary shared with the driving test.
#[derive(Clone)]
struct Recorder {
    log: Arc<Mutex<Vec<Observation>>>,
    notify: mpsc::Sender<()>,
}

impl Recorder {
    fn new() -> (Self, Arc<Mutex<Vec<Observation>>>, mpsc::Receiver<()>) {
        let log = Arc::new(Mutex::new(Vec::new()));
        let (notify, awakened) = mpsc::channel();
        (
            Self {
                log: Arc::clone(&log),
                notify,
            },
            log,
            awakened,
        )
    }
}

impl Present for Recorder {
    fn present(&self, observation: &Observation) {
        if let Ok(mut log) = self.log.lock() {
            log.push(observation.clone());
        }
        // Deliberate: the test may stop awaiting notifications at any time.
        let _ = self.notify.send(());
    }
}

/// One companion session driven against a launched fixture, with every
/// presentation recorded in delivery order.
pub struct Driven {
    fixture: Fixture,
    log: Arc<Mutex<Vec<Observation>>>,
    awakened: mpsc::Receiver<()>,
    cancellation: Cancellation,
    worker: Mutex<Option<JoinHandle<Result<(), Failure>>>>,
}

impl Driven {
    /// Publish a replacement registration and wait until the publication is
    /// complete.
    pub fn publish_replacement(&self, server_id: Uuid, bound: Duration) -> Result<(), Failure> {
        let count = *self
            .fixture
            .publication
            .count
            .lock()
            .map_err(|_| "publication log poisoned")?;
        self.fixture.publish_registration(server_id)?;
        self.fixture.publication.await_count(count + 1, bound)
    }

    /// Whether a registration file currently exists in the runtime.
    pub fn registration_exists(&self) -> Result<bool, Failure> {
        Ok(self.fixture.runtime.path().join("server.json").exists())
    }

    /// Release every withheld server-information response.
    pub fn release_info(&self) {
        self.fixture.info_gate.open();
    }

    /// Wait until at least `count` presentations arrived or the bound passes.
    pub fn await_presentations(&self, count: usize, bound: Duration) -> Result<(), Failure> {
        let deadline = Instant::now() + bound;
        loop {
            let len = self
                .log
                .lock()
                .map_err(|_| "presentation log poisoned")?
                .len();
            if len >= count {
                return Ok(());
            }
            let remaining = deadline
                .checked_duration_since(Instant::now())
                .ok_or("timed out awaiting presentations")?;
            self.awakened
                .recv_timeout(remaining)
                .map_err(|_| "timed out awaiting presentations")?;
        }
    }

    /// The presentations recorded so far, in delivery order.
    pub fn presentations(&self) -> Result<Vec<Observation>, Failure> {
        Ok(self
            .log
            .lock()
            .map_err(|_| "presentation log poisoned")?
            .clone())
    }

    /// Cancel the session, join every owned thread, and return the complete
    /// recorded presentation sequence.
    pub fn finish(self) -> Result<Vec<Observation>, Failure> {
        self.cancellation.cancel();
        // Release withheld responses first: the observation worker may be
        // blocked inside a gated probe, and the join below must stay bounded.
        self.fixture.info_gate.open();
        if let Some(worker) = self
            .worker
            .lock()
            .map_err(|_| "session worker poisoned")?
            .take()
        {
            worker.join().map_err(|_| "session worker panicked")??;
        }
        let presentations = self.presentations()?;
        self.fixture.finish()?;
        Ok(presentations)
    }
}

/// The bound on waiting for a lease exercise event before it fails.
const LEASE_EVENT: Duration = Duration::from_secs(30);

/// The comparable category of one lease activation outcome.
pub trait Categorized {
    /// The stable spelling of the activation outcome.
    fn category(&self) -> &'static str;
}

impl Categorized for Activation {
    fn category(&self) -> &'static str {
        match self {
            Activation::Owned(_) => "owned",
            Activation::Redundant => "redundant",
        }
    }
}

/// The lease behavior observed by the duplicate/release/handoff exercises.
pub trait LeaseObservation {
    /// Run one owned lease scenario and report the activation categories.
    fn observed(&self) -> Result<Vec<&'static str>, Failure>;
}

/// One owned companion-lease scenario against a real runtime directory.
pub struct LeaseExercise<'a> {
    scenario: &'a str,
}

impl<'a> LeaseExercise<'a> {
    /// Bind the scenario name without acquiring any lease.
    pub fn new(scenario: &'a str) -> Self {
        Self { scenario }
    }
}

impl LeaseObservation for LeaseExercise<'_> {
    fn observed(&self) -> Result<Vec<&'static str>, Failure> {
        let runtime = tempfile::tempdir()?;
        let boot = Uuid::new_v4();
        match self.scenario {
            "duplicate" => {
                let first = CompanionLease::new(runtime.path(), boot).acquire()?;
                let second = CompanionLease::new(runtime.path(), boot).acquire()?;
                Ok(vec![first.category(), second.category()])
            }
            "reacquire" => {
                drop(CompanionLease::new(runtime.path(), boot).acquire()?);
                let next = CompanionLease::new(runtime.path(), boot).acquire()?;
                Ok(vec![next.category()])
            }
            "handoff" => {
                let first = CompanionLease::new(runtime.path(), boot).acquire()?;
                let path = runtime.path().to_owned();
                let replacement = Uuid::new_v4();
                let (started, waiting) = mpsc::channel::<()>();
                let acquiring = std::thread::spawn(move || -> Result<&'static str, Failure> {
                    // Prove contention before signaling: the replacement
                    // must begin while the first lease is still held, so a
                    // broken `handoff` cannot pass by acquiring an
                    // already-free lock.
                    let probe = std::fs::OpenOptions::new()
                        .read(true)
                        .open(path.join("tray.lock"))?;
                    match probe.try_lock() {
                        Ok(()) => Err("the lease was not held when the replacement began".into()),
                        Err(std::fs::TryLockError::WouldBlock) => {
                            let _ = started.send(());
                            Ok(CompanionLease::new(&path, replacement)
                                .acquire()?
                                .category())
                        }
                        Err(std::fs::TryLockError::Error(cause)) => Err(cause.into()),
                    }
                });
                waiting.recv_timeout(LEASE_EVENT)?;
                drop(first);
                Ok(vec![
                    acquiring.join().map_err(|_| "lease thread panicked")??,
                ])
            }
            _ => Err("unknown lease scenario".into()),
        }
    }
}

/// The lease-file retention observation after a full acquire/release cycle.
pub trait LeaseFileObservation {
    /// Whether the lock file survives the release of its lease.
    fn kept(&self) -> Result<bool, Failure>;
}

/// A real runtime directory whose lease is acquired and released once.
pub struct LeaseRetention;

impl LeaseFileObservation for LeaseRetention {
    fn kept(&self) -> Result<bool, Failure> {
        let runtime = tempfile::tempdir()?;
        let lease = CompanionLease::new(runtime.path(), Uuid::new_v4());
        drop(lease.acquire()?);
        Ok(runtime.path().join("tray.lock").exists())
    }
}
