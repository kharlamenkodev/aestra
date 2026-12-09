//! Owned local fixtures for public companion-session behavior: a scripted
//! loopback server, an empty runtime, and a recording presentation adapter.

use serde_json::json;
use sls_server::{Failure, ServiceRecord};
use sls_tray::{Activation, CompanionLease, Observation, Presence, Present, Run, Session};
use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::{self, Receiver};
use std::thread::JoinHandle;
use std::time::Duration;
use uuid::Uuid;

/// The pause between completed observations inside an exercised session.
const PAUSE: Duration = Duration::from_millis(10);
/// The bound on waiting for a fixture event before the exercise fails.
const EVENT_TIMEOUT: Duration = Duration::from_secs(5);

/// One public session exercise's witness: the complete recorded presentation
/// sequence and whether a registration appeared in the runtime.
pub struct Witnessed {
    /// Every observation delivered to the presentation boundary, in order.
    pub presentations: Vec<Observation>,
    /// Whether a `server.json` registration exists in the exercised runtime.
    pub registration_created: bool,
}

/// The exercised-session contract observed by the tests.
pub trait Exercise {
    /// Run one complete companion session against the fixture and report
    /// what the presentation boundary received.
    fn observed(&self) -> Result<Witnessed, Failure>;
}

/// A recording presentation adapter sharing its log with the test.
#[derive(Clone)]
pub struct Recorder {
    recorded: Rc<RefCell<Vec<Observation>>>,
    closed: Rc<Receiver<()>>,
}

impl Recorder {
    /// Bind an empty recording log that waits for the fixture's closure
    /// event on each presentation, so a following probe is ordered after it.
    pub fn synchronized(closed: Receiver<()>) -> Self {
        Self {
            recorded: Rc::new(RefCell::new(Vec::new())),
            closed: Rc::new(closed),
        }
    }

    /// The observations recorded so far, in delivery order.
    pub fn observed(&self) -> Vec<Observation> {
        self.recorded.borrow().clone()
    }
}

impl Present for Recorder {
    fn present(&self, observation: &Observation) {
        self.recorded.borrow_mut().push(observation.clone());
        let _ = self.closed.recv_timeout(EVENT_TIMEOUT);
    }
}

/// One scripted loopback boot: the identities its registration, health, and
/// server-information replies carry, and how many requests it serves before
/// it stops.
pub struct ScriptedBoot {
    server_id: Uuid,
    info_server_id: Uuid,
    version: &'static str,
    replies: usize,
}

impl ScriptedBoot {
    /// Bind a boot whose health and server information agree on its identity.
    pub fn ready(server_id: Uuid, version: &'static str, replies: usize) -> Self {
        Self::mismatched_info(server_id, server_id, version, replies)
    }

    /// Bind a boot whose server information names a different identity.
    pub fn mismatched_info(
        server_id: Uuid,
        info_server_id: Uuid,
        version: &'static str,
        replies: usize,
    ) -> Self {
        Self {
            server_id,
            info_server_id,
            version,
            replies,
        }
    }
}

/// One launched fixture: the owned runtime, the event fired after the
/// listener closes, and the serving thread.
pub struct RunningBoot {
    /// The owned private runtime directory holding the registration.
    pub runtime: tempfile::TempDir,
    /// Fires once the scripted listener has closed.
    pub closed: Receiver<()>,
    /// The serving thread, joined at the end of the exercise.
    pub serving: JoinHandle<Result<(), Failure>>,
}

/// The launch contract of a session fixture.
pub trait Launch {
    /// Acquire the fixture's resources and start serving.
    fn launch(&self) -> Result<RunningBoot, Failure>;
}

impl Launch for ScriptedBoot {
    fn launch(&self) -> Result<RunningBoot, Failure> {
        let runtime = tempfile::tempdir()?;
        let listener = tiny_http::Server::http("127.0.0.1:0")?;
        let port = listener.server_addr().to_ip().ok_or("TCP listener")?.port();
        std::fs::write(
            runtime.path().join("server.json"),
            serde_json::to_vec(&ServiceRecord {
                api_major: 1,
                pid: None,
                port,
                server_id: self.server_id,
            })?,
        )?;
        let (server_id, info_server_id, version, replies) = (
            self.server_id,
            self.info_server_id,
            self.version,
            self.replies,
        );
        let (sender, closed) = std::sync::mpsc::channel();
        let serving = std::thread::spawn(move || -> Result<(), Failure> {
            for request in listener.incoming_requests().take(replies) {
                let body = if request.url() == "/v1/health" {
                    json!({"status":"ready","server_id":server_id})
                } else {
                    json!({
                        "server_id": info_server_id,
                        "server_version": version,
                        "api_major": 1,
                        "state": "ready",
                    })
                };
                request.respond(
                    tiny_http::Response::from_string(serde_json::to_string(&body)?)
                        .with_status_code(200),
                )?;
            }
            drop(listener);
            let _ = sender.send(());
            Ok(())
        });
        Ok(RunningBoot {
            runtime,
            closed,
            serving,
        })
    }
}

/// A runtime without any registration or listener. It owns no service and
/// no launch path, so a service start is structurally impossible here: the
/// absent-server tests prove what the companion presents and writes, not a
/// start attempt the fixture could never observe.
pub struct AbsentRuntime;

impl Launch for AbsentRuntime {
    fn launch(&self) -> Result<RunningBoot, Failure> {
        let runtime = tempfile::tempdir()?;
        let (sender, closed) = std::sync::mpsc::channel();
        let _ = sender.send(());
        Ok(RunningBoot {
            runtime,
            closed,
            serving: std::thread::spawn(|| Ok(())),
        })
    }
}

/// One complete companion session against a launched fixture boot.
pub struct CompanionRun<Boot> {
    boot: Boot,
    expected: Uuid,
}

impl<Boot> CompanionRun<Boot> {
    /// Bind the fixture and the boot identity the companion expects.
    pub fn new(boot: Boot, expected: Uuid) -> Self {
        Self { boot, expected }
    }
}

impl<Boot: Launch> Exercise for CompanionRun<Boot> {
    fn observed(&self) -> Result<Witnessed, Failure> {
        let RunningBoot {
            runtime,
            closed,
            serving,
        } = self.boot.launch()?;
        let recorder = Recorder::synchronized(closed);
        let session = Session::new(
            Presence::new(runtime.path(), self.expected),
            recorder.clone(),
            PAUSE,
        );
        session.run()?;
        drop(session);
        serving.join().map_err(|_| "fixture server panicked")??;
        let registration_created = runtime.path().join("server.json").exists();
        Ok(Witnessed {
            presentations: recorder.observed(),
            registration_created,
        })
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
