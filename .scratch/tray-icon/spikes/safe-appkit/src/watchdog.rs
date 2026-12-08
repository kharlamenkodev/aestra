//! The worker loop and its stop policy: repeated bounded probes, honest
//! mapping of each probe to a presentation observation, and termination
//! after a verified server stop (two consecutive connection refusals).

use std::thread;
use std::time::Duration;

use crate::delivery::Deliver;
use crate::observation::{Observe, Probe};

const OBSERVATION_PAUSE: Duration = Duration::from_secs(1);
const VERIFIED_STOP_REFUSALS: u8 = 2;

/// Immutable observation handed from the worker to the main thread.
#[derive(Debug)]
pub enum Observation {
    Running { version: String },
    Unknown { reason: String },
    Stopped,
}

pub trait Watch {
    fn watch(&self);
}

pub struct Watchdog<Server, Delivery> {
    server: Server,
    delivery: Delivery,
}

impl<Server, Delivery> Watchdog<Server, Delivery> {
    pub fn new(server: Server, delivery: Delivery) -> Self {
        Self { server, delivery }
    }

    fn observation(probe: Probe, refusals: u8) -> Observation {
        match probe {
            Probe::Ready { version } => Observation::Running { version },
            Probe::Refused if refusals >= VERIFIED_STOP_REFUSALS => Observation::Stopped,
            Probe::Refused => Observation::Unknown {
                reason: "connection refused".to_owned(),
            },
            Probe::Failed { reason } => Observation::Unknown { reason },
        }
    }
}

impl<Server, Delivery> Watch for Watchdog<Server, Delivery>
where
    Server: Observe,
    Delivery: Deliver,
{
    fn watch(&self) {
        let mut refusals = 0_u8;
        loop {
            let probe = self.server.probe();
            refusals = match probe {
                Probe::Refused => refusals.saturating_add(1),
                _ => 0,
            };
            let observation = Self::observation(probe, refusals);
            let stopped = matches!(observation, Observation::Stopped);
            self.delivery.deliver(observation);
            if stopped {
                return;
            }
            thread::sleep(OBSERVATION_PAUSE);
        }
    }
}
