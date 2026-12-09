//! The portable companion session: one sequential observation worker handing
//! each immutable observation to a presentation boundary.

use crate::presence::{Observation, Observe};
use sls_server::Failure;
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

/// One companion session bound to its observation and presentation
/// collaborators.
pub struct Session<Server, Presenter> {
    server: Server,
    presenter: Presenter,
    pause: Duration,
}

impl<Server, Presenter> Session<Server, Presenter> {
    /// Bind the observation source, the presentation boundary, and the pause
    /// between completed observations without starting work.
    pub fn new(server: Server, presenter: Presenter, pause: Duration) -> Self {
        Self {
            server,
            presenter,
            pause,
        }
    }
}

impl<Server, Presenter> Run for Session<Server, Presenter>
where
    Server: Observe,
    Presenter: Present,
{
    fn run(&self) -> Result<(), Failure> {
        loop {
            let observation = self.server.observe();
            let stopped = matches!(observation, Observation::Stopped);
            self.presenter.present(&observation);
            if stopped {
                return Ok(());
            }
            std::thread::sleep(self.pause);
        }
    }
}
