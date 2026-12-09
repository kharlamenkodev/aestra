//! Read-only observation of one expected server boot for the menu bar
//! companion.
//!
//! An observation is verified-ready only when the registration record, the
//! health probe, and the server-information document all agree on the
//! expected boot identity, the health probe reports readiness, and the
//! server-information document is complete and compatible. Absence, an
//! explicit listener refusal, or a registration identifying another boot
//! ends the companion; unproven states stay honestly unknown with their
//! cause retained. Observation never starts a server, never calls
//! `connect`, and never performs a POST.

use serde::Deserialize;
use sls_server::{Discovery, Exchange, HttpClient, HttpFailure, RecordError, Registration};
use std::path::PathBuf;
use uuid::Uuid;

/// Why an observation could not be verified, retained as a semantic
/// diagnostic category.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cause {
    /// The registration record is unreadable, malformed, or incompatible.
    Registration,
    /// The health probe failed, timed out, was not ready, or was malformed.
    Health,
    /// The server-information document failed or was malformed/incompatible.
    Information,
    /// Health or server information disagreed with the registration's boot
    /// identity while the registration still names the expected boot.
    Identity,
    /// No complete verified observation arrived within the freshness window.
    Freshness,
}

/// One immutable observation of the expected server boot, delivered whole
/// from the observation worker to the presentation boundary.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Observation {
    /// The expected boot is verified ready and reports this server version.
    Running {
        /// The version reported by the running server's information document.
        version: String,
    },
    /// The observation is unproven; the cause category stays diagnostic.
    Unknown {
        /// The semantic category of the failure.
        cause: Cause,
        /// The retained failure detail for diagnostics.
        detail: String,
    },
    /// The expected boot is confirmed absent, refused, or replaced.
    Stopped,
}

/// The read-only observation contract of the expected server boot.
pub trait Observe {
    /// Perform one bounded observation without starting or mutating anything.
    fn observe(&self) -> Observation;
}

/// The raw health document at the wire seam; it carries no behavior.
#[derive(Deserialize)]
struct HealthWire {
    status: String,
    server_id: Uuid,
}

/// The raw server-information document at the wire seam; the real document
/// carries additional fields which are not behavior-bearing here.
#[derive(Deserialize)]
struct InformationWire {
    server_id: Uuid,
    server_version: String,
    api_major: u8,
    state: String,
}

/// The current registration during one observation, distinguishing the
/// expected boot, a replacement boot or absence, and unreadable input.
enum RegistrationNow {
    Expected(u16),
    Replaced,
    Unreadable(String),
}

/// The expected boot's presence, observed through existing discovery and the
/// public health and server-information operations only.
pub struct Presence {
    runtime: PathBuf,
    expected: Uuid,
}

impl Presence {
    /// Bind the runtime location and expected boot identity without probing.
    pub fn new(runtime: impl Into<PathBuf>, expected: Uuid) -> Self {
        Self {
            runtime: runtime.into(),
            expected,
        }
    }

    fn registration_now(&self) -> RegistrationNow {
        match Discovery::new(&self.runtime.join("server.json")).record() {
            Ok(record) if record.server_id == self.expected => {
                RegistrationNow::Expected(record.port)
            }
            Ok(_) => RegistrationNow::Replaced,
            Err(RecordError::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {
                RegistrationNow::Replaced
            }
            Err(error) => RegistrationNow::Unreadable(error.to_string()),
        }
    }

    /// Distinguish a confirmed replacement (or absence) from an unresolved
    /// transient identity race by re-reading the current registration.
    fn disagreement(&self) -> Observation {
        match self.registration_now() {
            RegistrationNow::Expected(_) => Observation::Unknown {
                cause: Cause::Identity,
                detail: "health or server information names a different boot than the registration"
                    .to_owned(),
            },
            RegistrationNow::Replaced => Observation::Stopped,
            RegistrationNow::Unreadable(detail) => Observation::Unknown {
                cause: Cause::Registration,
                detail,
            },
        }
    }
}

impl Observe for Presence {
    fn observe(&self) -> Observation {
        let port = match Discovery::new(&self.runtime.join("server.json")).record() {
            Err(RecordError::Io(error)) if error.kind() == std::io::ErrorKind::NotFound => {
                return Observation::Stopped;
            }
            Err(error) => {
                return Observation::Unknown {
                    cause: Cause::Registration,
                    detail: error.to_string(),
                };
            }
            Ok(record) if record.server_id != self.expected => return Observation::Stopped,
            Ok(record) => record.port,
        };
        let (status, body) = match HttpClient::new(port).exchange("GET", "/v1/health", None) {
            Err(HttpFailure::Transport(ureq::Error::Io(error)))
                if error.kind() == std::io::ErrorKind::ConnectionRefused =>
            {
                return Observation::Stopped;
            }
            Err(error) => {
                return Observation::Unknown {
                    cause: Cause::Health,
                    detail: error.to_string(),
                };
            }
            Ok(response) => response,
        };
        if status != 200 {
            return Observation::Unknown {
                cause: Cause::Health,
                detail: format!("health probe returned HTTP {status}"),
            };
        }
        let health: HealthWire = match serde_json::from_value(body) {
            Ok(health) => health,
            Err(error) => {
                return Observation::Unknown {
                    cause: Cause::Health,
                    detail: format!("health document is malformed: {error}"),
                };
            }
        };
        if health.server_id != self.expected {
            return self.disagreement();
        }
        if health.status != "ready" {
            return Observation::Unknown {
                cause: Cause::Health,
                detail: format!("health probe is not ready: {}", health.status),
            };
        }
        match self.registration_now() {
            RegistrationNow::Replaced => return Observation::Stopped,
            RegistrationNow::Unreadable(detail) => {
                return Observation::Unknown {
                    cause: Cause::Registration,
                    detail,
                };
            }
            RegistrationNow::Expected(current) if current == port => {}
            RegistrationNow::Expected(_) => return self.disagreement(),
        }
        let (status, body) = match HttpClient::new(port).exchange("GET", "/v1/server", None) {
            Err(error) => {
                return Observation::Unknown {
                    cause: Cause::Information,
                    detail: error.to_string(),
                };
            }
            Ok(response) => response,
        };
        if status != 200 {
            return Observation::Unknown {
                cause: Cause::Information,
                detail: format!("server information returned HTTP {status}"),
            };
        }
        let information: InformationWire = match serde_json::from_value(body) {
            Ok(information) => information,
            Err(error) => {
                return Observation::Unknown {
                    cause: Cause::Information,
                    detail: format!("server information is malformed: {error}"),
                };
            }
        };
        if information.server_id != self.expected {
            return self.disagreement();
        }
        if information.api_major != 1 {
            return Observation::Unknown {
                cause: Cause::Information,
                detail: format!(
                    "unsupported server information API {}",
                    information.api_major
                ),
            };
        }
        if information.state != "ready" {
            return Observation::Unknown {
                cause: Cause::Information,
                detail: format!("server state is not ready: {}", information.state),
            };
        }
        if information.server_version.is_empty() {
            return Observation::Unknown {
                cause: Cause::Information,
                detail: "server information carries no version".to_owned(),
            };
        }
        match self.registration_now() {
            RegistrationNow::Expected(current) if current == port => Observation::Running {
                version: information.server_version,
            },
            RegistrationNow::Expected(_) => self.disagreement(),
            RegistrationNow::Replaced => Observation::Stopped,
            RegistrationNow::Unreadable(detail) => Observation::Unknown {
                cause: Cause::Registration,
                detail,
            },
        }
    }
}
