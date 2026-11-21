//! Loopback service, discovery and HTTP client boundary; independent of the numerical engine.

mod archive;
mod discovery;
mod evaluation;
mod executor;
mod export;
mod fs;
mod jobs;
mod port;
mod project;
mod record;
mod record_schema;
mod result_store;
mod result_writer;
mod run_record;
mod scenario;
mod service;
mod tick_store;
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

/// Requests with a body produced incrementally, such as streamed scenario ticks.
pub trait Streaming {
    /// Perform a bounded HTTP POST whose body is read incrementally from the
    /// supplied lines without an application-level size cap or total-time deadline,
    /// declaring the number of lines as `X-Tick-Count`; return status and JSON.
    fn stream(
        &self,
        path: &str,
        declared: u64,
        lines: &mut dyn Iterator<Item = String>,
    ) -> Result<(u16, Value), HttpFailure>;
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

    fn agent(global_deadline: Option<Duration>, per_read: Option<Duration>) -> ureq::Agent {
        let mut builder = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .timeout_global(global_deadline)
            .http_status_as_error(false);
        if let Some(per_read) = per_read {
            builder = builder.timeout_per_read(Some(per_read));
        }
        builder.build().new_agent()
    }
}

impl Exchange for HttpClient {
    fn exchange(
        &self,
        method: &str,
        path: &str,
        body: Option<&Value>,
    ) -> Result<(u16, Value), HttpFailure> {
        let agent = Self::agent(Some(Duration::from_secs(1)), None);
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
        // Export payloads stream every stored result row, so they legitimately
        // exceed the interactive one-second exchange budget.
        let agent = Self::agent(Some(Duration::from_secs(30)), None);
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

impl Streaming for HttpClient {
    fn stream(
        &self,
        path: &str,
        declared: u64,
        lines: &mut dyn Iterator<Item = String>,
    ) -> Result<(u16, Value), HttpFailure> {
        // No total-time deadline: only per-operation stalls are bounded, so a large
        // scenario is not capped by a fixed transfer window.
        let agent = Self::agent(None, Some(Duration::from_secs(30)));
        let url = format!("http://127.0.0.1:{}{path}", self.port);
        let mut body = StreamedLines::new(lines);
        let mut response = agent
            .post(url)
            .header("X-Tick-Count", &declared.to_string())
            .content_type("application/x-ndjson")
            .send(ureq::SendBody::from_reader(&mut body))
            .map_err(HttpFailure::Transport)?;
        Ok((
            response.status().as_u16(),
            response
                .body_mut()
                .read_json()
                .map_err(HttpFailure::Transport)?,
        ))
    }
}

/// A request body read incrementally from a line iterator, coalescing lines into
/// bounded chunks without ever buffering the whole stream.
struct StreamedLines<'a> {
    lines: &'a mut dyn Iterator<Item = String>,
    pending: Vec<u8>,
    offset: usize,
}

impl<'a> StreamedLines<'a> {
    fn new(lines: &'a mut dyn Iterator<Item = String>) -> Self {
        Self {
            lines,
            pending: Vec::new(),
            offset: 0,
        }
    }
}

impl std::io::Read for StreamedLines<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        if self.offset == self.pending.len() {
            self.pending.clear();
            self.offset = 0;
            while self.pending.len() < 8192
                && let Some(line) = self.lines.next()
            {
                self.pending.extend_from_slice(line.as_bytes());
                self.pending.push(b'\n');
            }
            if self.pending.is_empty() {
                return Ok(0);
            }
        }
        let count = buffer.len().min(self.pending.len() - self.offset);
        buffer[..count].copy_from_slice(&self.pending[self.offset..self.offset + count]);
        self.offset += count;
        Ok(count)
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
