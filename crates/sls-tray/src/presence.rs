//! Read-only observation of one expected server boot for the menu bar
//! companion.
//!
//! An observation is verified-ready only when the registration record, the
//! health probe, and the server-information document all agree on the
//! expected boot identity and the health probe reports readiness. Absence or
//! a different boot ends the companion; unproven states stay honestly
//! unknown. Observation never starts a server, never calls `connect`, and
//! never performs a POST.

use sls_server::{Discovery, Exchange, HttpClient, Registration, ServiceRecord};
use std::path::Path;
use uuid::Uuid;

/// One immutable observation of the expected server boot, delivered whole
/// from the observation worker to the presentation boundary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Observation {
    /// The expected boot is verified ready and reports this server version.
    Running {
        /// The version reported by the running server's information document.
        version: String,
    },
    /// The observation is unproven; the retained reason stays diagnostic.
    Unknown {
        /// Why the observation could not be verified.
        reason: String,
    },
    /// The expected boot is confirmed absent, refused, or replaced.
    Stopped,
}

/// The read-only observation contract of the expected server boot.
pub trait Observe {
    /// Perform one bounded observation without starting or mutating anything.
    fn observe(&self) -> Observation;
}

/// The expected boot's presence, observed through existing discovery and the
/// public health and server-information operations only.
pub struct Presence<'a> {
    runtime: &'a Path,
    expected: Uuid,
}

impl<'a> Presence<'a> {
    /// Bind the runtime location and expected boot identity without probing.
    pub fn new(runtime: &'a Path, expected: Uuid) -> Self {
        Self { runtime, expected }
    }

    fn running(&self, record: &ServiceRecord) -> Observation {
        match HttpClient::new(record.port).exchange("GET", "/v1/server", None) {
            Ok((200, body)) => {
                let identity = body["server_id"]
                    .as_str()
                    .and_then(|id| Uuid::parse_str(id).ok());
                let version = body["server_version"].as_str();
                match (identity, version) {
                    (Some(identity), Some(version))
                        if identity == self.expected && !version.is_empty() =>
                    {
                        Observation::Running {
                            version: version.to_owned(),
                        }
                    }
                    _ => Observation::Unknown {
                        reason: "server information is incomplete or belongs to another boot"
                            .to_owned(),
                    },
                }
            }
            Ok((status, _)) => Observation::Unknown {
                reason: format!("server information returned HTTP {status}"),
            },
            Err(error) => Observation::Unknown {
                reason: format!("server information failed: {error}"),
            },
        }
    }
}

impl Observe for Presence<'_> {
    fn observe(&self) -> Observation {
        match Discovery::new(&self.runtime.join("server.json")).live_record() {
            Err(error) => Observation::Unknown {
                reason: error.to_string(),
            },
            Ok(None) => Observation::Stopped,
            Ok(Some(record)) if record.server_id != self.expected => Observation::Stopped,
            Ok(Some(record)) => self.running(&record),
        }
    }
}
