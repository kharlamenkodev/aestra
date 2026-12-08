//! Bounded read-only loopback probing of one SLS server port.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

const EXCHANGE_TIMEOUT: Duration = Duration::from_secs(1);

/// One raw bounded probe outcome; the watchdog owns stop policy.
#[derive(Debug, PartialEq, Eq)]
pub enum Probe {
    Ready { version: String },
    Refused,
    Failed { reason: String },
}

pub trait Observe {
    fn probe(&self) -> Probe;
}

pub struct LoopbackObservation {
    port: u16,
}

impl LoopbackObservation {
    pub fn new(port: u16) -> Self {
        Self { port }
    }

    fn body(&self, path: &str) -> Result<String, Probe> {
        let address = SocketAddr::from(([127, 0, 0, 1], self.port));
        let mut stream =
            TcpStream::connect_timeout(&address, EXCHANGE_TIMEOUT).map_err(|error| {
                if error.kind() == std::io::ErrorKind::ConnectionRefused {
                    Probe::Refused
                } else {
                    Probe::Failed {
                        reason: format!("connect: {error}"),
                    }
                }
            })?;
        stream
            .set_read_timeout(Some(EXCHANGE_TIMEOUT))
            .map_err(|error| Probe::Failed {
                reason: format!("read timeout: {error}"),
            })?;
        let request =
            format!("GET {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n");
        stream
            .write_all(request.as_bytes())
            .map_err(|error| Probe::Failed {
                reason: format!("write: {error}"),
            })?;
        let mut body = String::new();
        stream
            .read_to_string(&mut body)
            .map_err(|error| Probe::Failed {
                reason: format!("read: {error}"),
            })?;
        Ok(body)
    }

    fn quoted(body: &str, key: &str) -> Option<String> {
        let marker = format!("\"{key}\":\"");
        let start = body.find(&marker)? + marker.len();
        let rest = &body[start..];
        let end = rest.find('"')?;
        Some(rest[..end].to_owned())
    }
}

impl Observe for LoopbackObservation {
    fn probe(&self) -> Probe {
        let health = match self.body("/v1/health") {
            Ok(body) => body,
            Err(probe) => return probe,
        };
        if !health.contains("\"status\":\"ready\"") {
            return Probe::Failed {
                reason: "health did not report ready".to_owned(),
            };
        }
        match self.body("/v1/server") {
            Ok(body) => match Self::quoted(&body, "server_version") {
                Some(version) => Probe::Ready { version },
                None => Probe::Failed {
                    reason: "server information carried no version".to_owned(),
                },
            },
            Err(probe) => probe,
        }
    }
}
