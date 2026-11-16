//! Loopback service, discovery and HTTP client boundary; independent of the numerical engine.

mod archive;
mod discovery;
mod evaluation;
mod executor;
mod export;
mod jobs;
mod project;
mod record;
mod record_schema;
mod run_record;
mod service;
mod workload;

pub use discovery::{
    Discovery, LocalService, RecordError, Registration, RuntimeLocation, ServiceLocation,
    ServiceRecord, UserRuntime,
};
pub use evaluation::{EvaluationOutcome, EvaluationProgress, JobEvaluation, NumericalEvaluation};
pub use project::{Directory, ProjectDirectory};
pub use record::{LocalRecord, Publish};
pub use run_record::{RunRecord, RunRecordError, RunValidity};
pub use service::{HttpService, Service};
pub use workload::EvaluationFailure;

use serde_json::Value;
use std::time::Duration;

/// An observable boundary failure, retaining its underlying cause.
pub type Failure = Box<dyn std::error::Error + Send + Sync>;

/// Requests to the public JSON service.
pub trait Exchange {
    /// Perform a bounded HTTP operation, returning status and JSON even for problem responses.
    fn exchange(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
    ) -> Result<(u16, Value), HttpFailure>;
}

/// Requests whose response body is not JSON, such as a CSV export.
pub trait Raw {
    /// Perform a bounded GET and return its status and exact response bytes.
    fn raw(&self, path: &str) -> Result<(u16, Vec<u8>), HttpFailure>;
}

/// A client bound to a discovered loopback port.
pub struct HttpClient {
    port: u16,
}

impl HttpClient {
    /// Bind the listener port without contacting it.
    pub fn new(port: u16) -> Self {
        Self { port }
    }
}

impl Exchange for HttpClient {
    fn exchange(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
    ) -> Result<(u16, Value), HttpFailure> {
        let agent = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(1)))
            .http_status_as_error(false)
            .build()
            .new_agent();
        let url = format!("http://127.0.0.1:{}{path}", self.port);
        let mut response = match method {
            "GET" => agent.get(url).call().map_err(HttpFailure::Transport)?,
            "POST" => agent
                .post(url)
                .send_json(body.ok_or(HttpFailure::MissingBody)?)
                .map_err(HttpFailure::Transport)?,
            _ => return Err(HttpFailure::UnsupportedMethod),
        };
        Ok((
            response.status().as_u16(),
            response
                .body_mut()
                .read_json()
                .map_err(HttpFailure::Transport)?,
        ))
    }
}

impl Raw for HttpClient {
    fn raw(&self, path: &str) -> Result<(u16, Vec<u8>), HttpFailure> {
        let agent = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(1)))
            .http_status_as_error(false)
            .build()
            .new_agent();
        let url = format!("http://127.0.0.1:{}{path}", self.port);
        let mut response = agent.get(url).call().map_err(HttpFailure::Transport)?;
        let status = response.status().as_u16();
        let body = response
            .body_mut()
            .read_to_vec()
            .map_err(HttpFailure::Transport)?;
        Ok((status, body))
    }
}

/// Classified client boundary failures; transport causes remain available without downcasting.
#[derive(Debug)]
pub enum HttpFailure {
    /// A typed HTTP, protocol, JSON-body or operating-system transport cause.
    Transport(ureq::Error),
    /// POST requires its explicit JSON payload.
    MissingBody,
    /// This client implements the first-party GET/POST operations only.
    UnsupportedMethod,
}
impl std::fmt::Display for HttpFailure {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Transport(error) => write!(output, "HTTP exchange failed: {error}"),
            Self::MissingBody => output.write_str("POST requires a JSON body"),
            Self::UnsupportedMethod => output.write_str("client supports GET and POST only"),
        }
    }
}
impl std::error::Error for HttpFailure {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Transport(error) => Some(error),
            _ => None,
        }
    }
}
