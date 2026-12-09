//! The optional desktop companion launch composed with server startup.
//!
//! The shared service publishes its readiness announcement through the
//! writer handed to `Service::serve`. An eligible macOS desktop session
//! relays that announcement to an independently scheduled companion launch;
//! a headless session serves the service without touching any desktop work.
//! Desktop failures are diagnostics and never fail server startup, while
//! genuine server and stdout failures keep their existing fatal path.

use crate::output::Report;
use crate::readiness::{Announce, ReadinessRelay};
use sls_server::{Failure, Service, ServiceRecord};
use std::io::Write;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc;

/// The desktop behavior available to one served boot.
pub trait Desktop {
    /// Serve the shared service, forwarding the readiness announcement
    /// unchanged and scheduling the optional companion launch independently.
    fn serve(&self, service: &dyn Service, readiness: &mut dyn Write) -> Result<(), Failure>;
}

/// A session without a desktop: the service is served and no UI is touched.
pub struct Headless;

impl Desktop for Headless {
    fn serve(&self, service: &dyn Service, readiness: &mut dyn Write) -> Result<(), Failure> {
        service.serve(readiness)
    }
}

/// The eligibility query of the session hosting this process.
pub trait Eligibility {
    /// Answer whether a local graphical desktop session is present.
    fn eligible(&self) -> Result<bool, Failure>;
}

/// The macOS window-server session query: a current session dictionary
/// exists only inside a genuine graphical login session, so headless hosts
/// and remote shells without a window server are ineligible. Neither the
/// absence of `DISPLAY` nor a terminal variable decides this.
#[cfg(target_os = "macos")]
pub struct MacosSession;

#[cfg(target_os = "macos")]
impl Eligibility for MacosSession {
    fn eligible(&self) -> Result<bool, Failure> {
        Ok(objc2_core_graphics::CGSessionCopyCurrentDictionary().is_some())
    }
}

/// The companion-launch behavior for one announced boot record.
pub trait Launch {
    /// Launch the companion for the announced boot without waiting for its UI.
    fn launched(&self, announcement: &str) -> Result<(), Failure>;
}

/// The real companion launch: the installed executable's hidden command with
/// the announced boot identity and the selected runtime, detached from the
/// client's stdin and the server-readiness pipe. Diagnostics stay on the
/// inherited stderr stream, and the reaper thread only collects the child's
/// exit status; nothing waits for the companion's UI.
pub struct CompanionLaunch {
    runtime: PathBuf,
    executable: PathBuf,
}

impl CompanionLaunch {
    /// Bind the runtime location and executable path without launching.
    pub fn new(runtime: PathBuf, executable: PathBuf) -> Self {
        Self {
            runtime,
            executable,
        }
    }
}

impl Launch for CompanionLaunch {
    fn launched(&self, announcement: &str) -> Result<(), Failure> {
        let record: ServiceRecord = serde_json::from_str(announcement)?;
        let mut child = Command::new(&self.executable)
            .args(["server", "tray"])
            .arg(record.server_id.to_string())
            .env("SLS_RUNTIME_DIR", &self.runtime)
            .process_group(0)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|cause| -> Failure {
                format!("cannot launch the menu bar companion: {cause}").into()
            })?;
        std::thread::Builder::new()
            .name("sls-tray-reaper".to_owned())
            .spawn(move || {
                // Deliberate: reaping is best-effort cleanup of the detached
                // child; a wait failure leaves only a zombie, never a lie.
                let _ = child.wait();
            })
            .map_err(|cause| -> Failure {
                format!("cannot reap the menu bar companion: {cause}").into()
            })?;
        Ok(())
    }
}

/// An eligible desktop attachment: the readiness announcement is relayed to
/// one independently scheduled worker that performs the optional companion
/// launch after the service is already accepting requests.
pub struct Companion<S, L> {
    session: S,
    launch: Arc<L>,
    diagnostics: Box<dyn Report>,
}

impl<S, L> Companion<S, L> {
    /// Bind the session query, the launch behavior, and the diagnostics
    /// boundary without serving or launching anything.
    pub fn new(session: S, launch: L, diagnostics: Box<dyn Report>) -> Self {
        Self {
            session,
            launch: Arc::new(launch),
            diagnostics,
        }
    }
}

impl<S, L> Desktop for Companion<S, L>
where
    S: Eligibility,
    L: Launch + Send + Sync + 'static,
{
    fn serve(&self, service: &dyn Service, readiness: &mut dyn Write) -> Result<(), Failure> {
        let eligible = match self.session.eligible() {
            Ok(eligible) => eligible,
            Err(cause) => {
                self.diagnose(&format!("sls tray: desktop session check failed: {cause}"));
                false
            }
        };
        if !eligible {
            return service.serve(readiness);
        }
        let (sender, receiver) = mpsc::sync_channel::<String>(1);
        let launch = Arc::clone(&self.launch);
        let worker = match std::thread::Builder::new()
            .name("sls-tray-launch".to_owned())
            .spawn(move || -> Result<(), Failure> {
                match receiver.recv() {
                    Ok(announcement) => launch.launched(&announcement),
                    // Startup ended before readiness; there is nothing to launch.
                    Err(_) => Ok(()),
                }
            }) {
            Ok(worker) => worker,
            Err(cause) => {
                // Scheduling the optional launch must never take the server
                // down: report best-effort and serve exactly headless.
                return self.serve_without_launch(
                    &format!("sls tray: cannot schedule the desktop launch: {cause}"),
                    service,
                    readiness,
                );
            }
        };
        let served = service.serve(&mut ReadinessRelay::new(readiness, Announced { sender }));
        // A panicked launch worker is a desktop-side failure: report it
        // best-effort and let the server's own result govern, never the
        // desktop's.
        let launched = match worker.join() {
            Ok(launched) => launched,
            Err(_) => {
                self.diagnose("sls tray: desktop launch worker panicked");
                Ok(())
            }
        };
        match (served, launched) {
            (Ok(()), Err(cause)) => {
                self.diagnose(&format!("sls tray: companion launch failed: {cause}"));
                Ok(())
            }
            (Err(cause), Err(launch)) => {
                self.diagnose(&format!("sls tray: companion launch failed: {launch}"));
                Err(cause)
            }
            (served, _) => served,
        }
    }
}

impl<S, L> Companion<S, L> {
    /// Report one best-effort diagnostic; a diagnostics-stream failure must
    /// never preempt or falsify the serve result.
    fn diagnose(&self, message: &str) {
        // Deliberate: the diagnostics boundary (stderr) is advisory only.
        let _ = self.diagnostics.report(message);
    }

    /// Serve after the desktop attachment could not be scheduled: the
    /// optional companion is abandoned with one diagnostic and the boot
    /// serves exactly as a headless session.
    fn serve_without_launch(
        &self,
        reason: &str,
        service: &dyn Service,
        readiness: &mut dyn Write,
    ) -> Result<(), Failure> {
        self.diagnose(reason);
        service.serve(readiness)
    }
}

/// The announcement listener handing each complete record to the launch
/// worker; the launch itself never runs on the serving thread.
struct Announced {
    sender: mpsc::SyncSender<String>,
}

impl Announce for Announced {
    fn announced(&self, record: &str) {
        // A full channel means the one launch is already scheduled; a closed
        // channel means the worker is gone, which the join reports.
        // Deliberate: notify-once signal; worker death surfaces at the join.
        let _ = self.sender.try_send(record.to_owned());
    }
}

#[cfg(test)]
mod tests {
    use super::{Companion, Desktop, Eligibility, Launch};
    use sls_server::{Failure, Service};
    use std::cell::RefCell;
    use std::io::Write;
    use std::rc::Rc;
    use std::sync::{Arc, Mutex};

    /// A session fixture answering a scripted eligibility outcome.
    struct ScriptedSession {
        answer: Result<bool, &'static str>,
    }

    impl Eligibility for ScriptedSession {
        fn eligible(&self) -> Result<bool, Failure> {
            self.answer.map_err(|cause| cause.into())
        }
    }

    /// A launch fixture answering a scripted outcome, counting the calls on
    /// a thread-safe counter the launch worker shares; `panic` models a
    /// regression exploding inside the worker.
    struct ScriptedLaunch {
        outcome: Result<(), &'static str>,
        panic: bool,
        launches: Arc<Mutex<usize>>,
    }

    impl Launch for ScriptedLaunch {
        fn launched(&self, _announcement: &str) -> Result<(), Failure> {
            *self
                .launches
                .lock()
                .map_err(|_| "launch counter poisoned")? += 1;
            if self.panic {
                panic!("desktop launch exploded");
            }
            self.outcome.map_err(|cause| cause.into())
        }
    }

    /// A service fixture recording the serve count and answering a scripted
    /// readiness announcement through the given writer.
    struct ScriptedService {
        outcome: Result<(), &'static str>,
        served: Rc<RefCell<usize>>,
    }

    impl Service for ScriptedService {
        fn serve(&self, readiness: &mut dyn Write) -> Result<(), Failure> {
            *self.served.borrow_mut() += 1;
            readiness.write_all(b"{\"server_id\":\"7f3d\"}\n")?;
            readiness.flush()?;
            self.outcome.map_err(|cause| cause.into())
        }
    }

    /// A diagnostics recorder keeping every reported message.
    struct RecordedDiagnostics {
        messages: Rc<RefCell<Vec<String>>>,
    }

    impl crate::output::Report for RecordedDiagnostics {
        fn report(&self, text: &str) -> Result<(), Failure> {
            self.messages.borrow_mut().push(text.to_owned());
            Ok(())
        }
    }

    /// A diagnostics boundary failing on every report: no desktop
    /// diagnostic path may let this preempt or falsify the serve result.
    struct BrokenDiagnostics;

    impl crate::output::Report for BrokenDiagnostics {
        fn report(&self, _text: &str) -> Result<(), Failure> {
            Err("diagnostics stream broken".into())
        }
    }

    /// One owned desktop-composition fixture: an eligible or ineligible
    /// session, a scripted launch, and a recording diagnostics boundary
    /// sharing its log, launch count, and serve count with the test.
    struct Fixture {
        desktop: Companion<ScriptedSession, ScriptedLaunch>,
        messages: Rc<RefCell<Vec<String>>>,
        launches: Arc<Mutex<usize>>,
        served: Rc<RefCell<usize>>,
    }

    impl Fixture {
        /// An eligible fixture whose launch answers the scripted outcome.
        fn eligible(launch: Result<(), &'static str>) -> Self {
            Self::built(ScriptedSession { answer: Ok(true) }, launch, false)
        }

        /// An ineligible fixture: the session check fails before any launch.
        fn ineligible() -> Self {
            Self::built(
                ScriptedSession {
                    answer: Err("window server unreachable"),
                },
                Ok(()),
                false,
            )
        }

        /// An eligible fixture whose launch explodes inside the worker.
        fn panicking() -> Self {
            Self::built(ScriptedSession { answer: Ok(true) }, Ok(()), true)
        }

        fn built(session: ScriptedSession, launch: Result<(), &'static str>, panic: bool) -> Self {
            let messages = Rc::new(RefCell::new(Vec::new()));
            let launches = Arc::new(Mutex::new(0));
            let served = Rc::new(RefCell::new(0));
            let desktop = Companion::new(
                session,
                ScriptedLaunch {
                    outcome: launch,
                    panic,
                    launches: Arc::clone(&launches),
                },
                Box::new(RecordedDiagnostics {
                    messages: Rc::clone(&messages),
                }),
            );
            Self {
                desktop,
                messages,
                launches,
                served,
            }
        }

        /// Serve one scripted service outcome, mapping the failure to text.
        fn run(&self, service: Result<(), &'static str>) -> Result<(), String> {
            self.desktop
                .serve(
                    &ScriptedService {
                        outcome: service,
                        served: Rc::clone(&self.served),
                    },
                    &mut Vec::new(),
                )
                .map_err(|cause| cause.to_string())
        }
    }

    #[test]
    fn serves_headless_when_the_session_check_fails() {
        assert_eq!(
            Fixture::ineligible().run(Ok(())),
            Ok(()),
            "an eligibility failure must never fail or skip the serve"
        );
    }

    #[test]
    fn serves_exactly_once_when_the_session_check_fails() {
        let fixture = Fixture::ineligible();
        let _ = fixture.run(Ok(()));
        assert_eq!(
            *fixture.served.borrow(),
            1,
            "the headless fallback must serve exactly once"
        );
    }

    #[test]
    fn never_launches_when_ineligible() {
        let fixture = Fixture::ineligible();
        let _ = fixture.run(Ok(()));
        assert_eq!(
            *fixture.launches.lock().expect("launch counter readable"),
            0,
            "a failed session check must never reach the launch"
        );
    }

    #[test]
    fn diagnoses_the_session_check_failure() {
        let fixture = Fixture::ineligible();
        let _ = fixture.run(Ok(()));
        assert_eq!(
            fixture.messages.borrow().as_slice(),
            ["sls tray: desktop session check failed: window server unreachable"],
            "the eligibility failure must leave exactly one diagnostic"
        );
    }

    #[test]
    fn reports_a_launch_failure() {
        let fixture = Fixture::eligible(Err("companion launch denied by the fixture"));
        let _ = fixture.run(Ok(()));
        assert_eq!(
            fixture.messages.borrow().as_slice(),
            ["sls tray: companion launch failed: companion launch denied by the fixture"],
            "the launch failure must be reported exactly once"
        );
    }

    #[test]
    fn keeps_a_successful_serve_on_launch_failure() {
        assert_eq!(
            Fixture::eligible(Err("companion launch denied by the fixture")).run(Ok(())),
            Ok(()),
            "a desktop launch failure after a successful serve must stay a diagnostic"
        );
    }

    #[test]
    fn returns_the_server_failure() {
        assert_eq!(
            Fixture::eligible(Err("companion launch denied by the fixture"))
                .run(Err("server failed")),
            Err("server failed".to_owned()),
            "the returned failure must be the server's, never the desktop's"
        );
    }

    #[test]
    fn still_reports_the_launch_failure() {
        let fixture = Fixture::eligible(Err("companion launch denied by the fixture"));
        let _ = fixture.run(Err("server failed"));
        assert_eq!(
            fixture.messages.borrow().as_slice(),
            ["sls tray: companion launch failed: companion launch denied by the fixture"],
            "the launch failure must still be diagnosed when the server also fails"
        );
    }

    #[test]
    fn reports_a_panicked_launch_worker() {
        let fixture = Fixture::panicking();
        let _ = fixture.run(Ok(()));
        assert_eq!(
            fixture.messages.borrow().as_slice(),
            ["sls tray: desktop launch worker panicked"],
            "the worker panic must be diagnosed exactly once"
        );
    }

    #[test]
    fn keeps_the_serve_result_on_worker_panic() {
        assert_eq!(
            Fixture::panicking().run(Ok(())),
            Ok(()),
            "a panicked launch worker is a desktop-side failure and must not fail the serve"
        );
    }

    #[test]
    fn serves_headless_when_the_launch_cannot_be_scheduled() {
        let fixture = Fixture::eligible(Ok(()));
        // std thread-spawn failure cannot be forced deterministically; this
        // pins the composition the spawn-failure arm of `serve` delegates
        // to, not a live spawn failure.
        assert_eq!(
            fixture
                .desktop
                .serve_without_launch(
                    "sls tray: cannot schedule the desktop launch: resource unavailable",
                    &ScriptedService {
                        outcome: Ok(()),
                        served: Rc::clone(&fixture.served),
                    },
                    &mut Vec::new(),
                )
                .map_err(|cause| cause.to_string()),
            Ok(()),
            "a scheduling failure must fall back to a headless serve"
        );
    }

    #[test]
    fn serves_exactly_once_when_the_launch_cannot_be_scheduled() {
        let fixture = Fixture::eligible(Ok(()));
        let _ = fixture.desktop.serve_without_launch(
            "sls tray: cannot schedule the desktop launch: resource unavailable",
            &ScriptedService {
                outcome: Ok(()),
                served: Rc::clone(&fixture.served),
            },
            &mut Vec::new(),
        );
        assert_eq!(
            *fixture.served.borrow(),
            1,
            "the scheduling fallback must serve exactly once"
        );
    }

    #[test]
    fn diagnoses_the_scheduling_failure() {
        let fixture = Fixture::eligible(Ok(()));
        let _ = fixture.desktop.serve_without_launch(
            "sls tray: cannot schedule the desktop launch: resource unavailable",
            &ScriptedService {
                outcome: Ok(()),
                served: Rc::clone(&fixture.served),
            },
            &mut Vec::new(),
        );
        assert_eq!(
            fixture.messages.borrow().as_slice(),
            ["sls tray: cannot schedule the desktop launch: resource unavailable"],
            "the scheduling failure must leave exactly one diagnostic"
        );
    }

    #[test]
    fn never_lets_a_diagnostics_failure_preempt_or_falsify_the_serve() {
        let desktop = Companion::new(
            ScriptedSession {
                answer: Err("window server unreachable"),
            },
            ScriptedLaunch {
                outcome: Err("companion launch denied by the fixture"),
                panic: false,
                launches: Arc::new(Mutex::new(0)),
            },
            Box::new(BrokenDiagnostics),
        );
        assert_eq!(
            desktop
                .serve(
                    &ScriptedService {
                        outcome: Ok(()),
                        served: Rc::new(RefCell::new(0)),
                    },
                    &mut Vec::new(),
                )
                .map_err(|cause| cause.to_string()),
            Ok(()),
            "a broken diagnostics stream must never change the serve result"
        );
    }
}
