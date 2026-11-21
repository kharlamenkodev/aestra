//! Deep discovery checks against controlled raw HTTP peers, including the existing one-second budget.
use serde_json::json;
use sls_server::{Discovery, Failure, LocalService, Registration, ServiceLocation, ServiceRecord};
use std::io::{BufRead, Write};
use std::sync::mpsc;
use std::time::Duration;

struct ProbeCase<'a> {
    response: &'a str,
}
impl<'a> ProbeCase<'a> {
    fn new(response: &'a str) -> Self {
        Self { response }
    }
}
trait Observation {
    fn outcome(&self) -> Result<serde_json::Value, Failure>;
}
impl Observation for ProbeCase<'_> {
    fn outcome(&self) -> Result<serde_json::Value, Failure> {
        let directory = tempfile::tempdir()?;
        let record_path = directory.path().join("server.json");
        let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
        listener.set_nonblocking(true)?;
        let record = ServiceRecord {
            api_major: 1,
            pid: None,
            server_id: uuid::Uuid::new_v4(),
            port: listener.local_addr()?.port(),
        };
        std::fs::write(&record_path, serde_json::to_vec(&record)?)?;
        let response = self.response.to_owned();
        let (release, receiver) = mpsc::channel();
        let thread = std::thread::spawn(move || -> Result<(), Failure> {
            for _ in 0..2 {
                let mut descriptors = [rustix::event::PollFd::new(
                    &listener,
                    rustix::event::PollFlags::IN,
                )];
                let deadline = rustix::event::Timespec {
                    tv_sec: 2,
                    tv_nsec: 0,
                };
                if rustix::event::poll(&mut descriptors, Some(&deadline))? == 0 {
                    return Err("probe fixture received no request".into());
                }
                let (mut stream, _) = listener.accept()?;
                stream.set_nonblocking(false)?;
                stream.set_read_timeout(Some(Duration::from_secs(30)))?;
                stream.set_write_timeout(Some(Duration::from_secs(30)))?;
                let mut reader = std::io::BufReader::new(stream.try_clone()?);
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line)?;
                    if line == "\r\n" {
                        break;
                    }
                    if line.is_empty() {
                        return Err("probe ended before its request headers".into());
                    }
                }
                if response == "timeout" {
                    let _ = receiver.recv_timeout(Duration::from_secs(30));
                } else if response == "protocol" {
                    stream.write_all(b"invalid HTTP\r\n\r\n")?;
                } else {
                    let (status, body) = match response.as_str() {
                        "busy" => (503, "{}"),
                        "json" => (200, "{"),
                        "shape" => (200, "{\"status\":\"ready\",\"server_id\":42}"),
                        _ => (
                            200,
                            "{\"status\":\"draining\",\"server_id\":\"7f568557-66b5-4d94-a577-0180998797b3\"}",
                        ),
                    };
                    write!(
                        stream,
                        "HTTP/1.1 {status} Response\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    )?;
                }
            }
            Ok(())
        });
        let _peer = Peer::new(release.clone(), Some(thread));
        let observed = Discovery::new(&record_path).live_record();
        let _ = release.send(());
        let (failed, caused) = match observed {
            Err(error) => (true, error.source().is_some()),
            Ok(_) => (false, false),
        };
        let replacement_failed =
            LocalService::new(directory.path(), &directory.path().join("must-not-spawn"))
                .connect()
                .is_err();
        let _ = release.send(());
        Ok(
            json!({"probe_failed":failed,"cause_retained":caused,"replacement_failed":replacement_failed,"startup_attempted":directory.path().join("server.log").exists()}),
        )
    }
}
struct Peer {
    release: mpsc::Sender<()>,
    thread: Option<std::thread::JoinHandle<Result<(), Failure>>>,
}
impl Peer {
    fn new(
        release: mpsc::Sender<()>,
        thread: Option<std::thread::JoinHandle<Result<(), Failure>>>,
    ) -> Self {
        Self { release, thread }
    }
}
impl Drop for Peer {
    fn drop(&mut self) {
        let _ = self.release.send(());
        let _ = self.release.send(());
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[test]
fn preserves_protocol_failures_without_replacement_startup() {
    assert_eq!(
        ProbeCase::new("protocol")
            .outcome()
            .expect("observe a controlled health failure"),
        json!({"probe_failed":true,"cause_retained":true,"replacement_failed":true,"startup_attempted":false}),
        "uncertain service ownership must preserve its failure instead of attempting a replacement"
    );
}
#[test]
fn preserves_malformed_health_json_without_replacement_startup() {
    assert_eq!(
        ProbeCase::new("json")
            .outcome()
            .expect("observe a controlled health failure"),
        json!({"probe_failed":true,"cause_retained":true,"replacement_failed":true,"startup_attempted":false}),
        "uncertain service ownership must preserve its failure instead of attempting a replacement"
    );
}
#[test]
fn preserves_invalid_health_shapes_without_replacement_startup() {
    assert_eq!(
        ProbeCase::new("shape")
            .outcome()
            .expect("observe a controlled health failure"),
        json!({"probe_failed":true,"cause_retained":true,"replacement_failed":true,"startup_attempted":false}),
        "uncertain service ownership must preserve its failure instead of attempting a replacement"
    );
}
#[test]
fn preserves_probe_timeouts_without_replacement_startup() {
    assert_eq!(
        ProbeCase::new("timeout")
            .outcome()
            .expect("observe a controlled health failure"),
        json!({"probe_failed":true,"cause_retained":true,"replacement_failed":true,"startup_attempted":false}),
        "uncertain service ownership must preserve its failure instead of attempting a replacement"
    );
}
#[test]
fn preserves_busy_health_status_without_replacement_startup() {
    assert_eq!(
        ProbeCase::new("busy")
            .outcome()
            .expect("observe a controlled health failure"),
        json!({"probe_failed":true,"cause_retained":false,"replacement_failed":true,"startup_attempted":false}),
        "uncertain service ownership must preserve its failure instead of attempting a replacement"
    );
}
#[test]
fn preserves_draining_health_state_without_replacement_startup() {
    assert_eq!(
        ProbeCase::new("draining")
            .outcome()
            .expect("observe a controlled health failure"),
        json!({"probe_failed":true,"cause_retained":false,"replacement_failed":true,"startup_attempted":false}),
        "uncertain service ownership must preserve its failure instead of attempting a replacement"
    );
}

#[path = "support/resources.rs"]
mod resources;
use resources::{Boot, OwnedServer, Readiness};
#[path = "e2e/distance.rs"]
mod distance;
#[path = "support/endpoints.rs"]
mod endpoints;

#[path = "support/space.rs"]
mod space;

#[path = "support/session.rs"]
mod session;

#[path = "e2e/persistence.rs"]
mod persistence;
