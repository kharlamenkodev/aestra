//! The portable companion session: one sequential observation worker handing
//! each immutable observation to a presentation boundary, with bounded
//! freshness invalidation between observations.

use crate::presence::{Cause, Observation, Observe};
use sls_server::Failure;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::time::Duration;

/// The presentation boundary of the companion session.
pub trait Present {
    /// Present one complete observation; a stopped observation releases the
    /// presented surface.
    fn present(&self, observation: &Observation);
}

/// The long-running behavior of the companion session.
pub trait Run {
    /// Run until the observed boot is confirmed stopped.
    fn run(&self) -> Result<(), Failure>;
}

/// The cancellable long-running behavior of the companion session.
pub trait RunUntil {
    /// Run until the observed boot is confirmed stopped or the cancellation
    /// is signalled.
    fn run_until(&self, cancellation: &Cancellation) -> Result<(), Failure>;
}

/// An explicit cancellation signal shared between the session and its owner.
#[derive(Clone, Default)]
pub struct Cancellation {
    cancelled: Arc<AtomicBool>,
}

/// The cancellation contract of a running session's owner.
pub trait Cancel {
    /// Signal the cancellation; the session completes without a stop
    /// decision and releases its worker.
    fn cancel(&self);
}

impl Cancel for Cancellation {
    fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }
}

impl Cancellation {
    /// Bind an un-signalled cancellation.
    pub fn new() -> Self {
        Self::default()
    }

    fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }
}

/// One companion session bound to its observation and presentation
/// collaborators.
pub struct Session<Server, Presenter> {
    server: Server,
    presenter: Presenter,
    pause: Duration,
    fresh: Duration,
}

impl<Server, Presenter> Session<Server, Presenter> {
    /// Bind the observation source, the presentation boundary, the pause
    /// after each completed observation, and the maximum age of a verified
    /// presentation without starting work.
    pub fn new(server: Server, presenter: Presenter, pause: Duration, fresh: Duration) -> Self {
        Self {
            server,
            presenter,
            pause,
            fresh,
        }
    }
}

impl<Server, Presenter> Run for Session<Server, Presenter>
where
    Server: Observe + Sync,
    Presenter: Present,
{
    fn run(&self) -> Result<(), Failure> {
        self.run_until(&Cancellation::new())
    }
}

impl<Server, Presenter> RunUntil for Session<Server, Presenter>
where
    Server: Observe + Sync,
    Presenter: Present,
{
    fn run_until(&self, cancellation: &Cancellation) -> Result<(), Failure> {
        let (sender, receiver) = mpsc::channel::<(u64, Observation)>();
        let cancelled = cancellation.clone();
        let internal = Cancellation::new();
        let producer_stop = internal.clone();
        let server = &self.server;
        let pause = self.pause;
        std::thread::scope(|scope| {
            scope.spawn(move || {
                let mut sequence: u64 = 0;
                loop {
                    if cancelled.cancelled() || producer_stop.cancelled() {
                        return;
                    }
                    let observation = server.observe();
                    sequence += 1;
                    let stopped = matches!(observation, Observation::Stopped);
                    if sender.send((sequence, observation)).is_err() || stopped {
                        return;
                    }
                    let pause_end = std::time::Instant::now() + pause;
                    while !cancelled.cancelled()
                        && !producer_stop.cancelled()
                        && std::time::Instant::now() < pause_end
                    {
                        std::thread::sleep(Duration::from_millis(5));
                    }
                }
            });
            let mut last_delivered = 0_u64;
            let mut presented: Option<Observation> = None;
            let result = loop {
                match receiver.recv_timeout(self.fresh) {
                    Ok((sequence, observation)) => {
                        if sequence <= last_delivered {
                            continue;
                        }
                        last_delivered = sequence;
                        if matches!(observation, Observation::Stopped) {
                            self.presenter.present(&observation);
                            break Ok(());
                        }
                        if presented.as_ref() != Some(&observation) {
                            self.presenter.present(&observation);
                            presented = Some(observation);
                        }
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        let stale = Observation::Unknown {
                            cause: Cause::Freshness,
                            detail: "no complete verified observation within the freshness window"
                                .to_owned(),
                        };
                        if presented.as_ref() != Some(&stale) {
                            self.presenter.present(&stale);
                            presented = Some(stale);
                        }
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => {
                        if cancellation.cancelled() {
                            break Ok(());
                        }
                        break Err("observation worker ended without a stop decision".into());
                    }
                }
            };
            internal.cancel();
            result
        })
    }
}
