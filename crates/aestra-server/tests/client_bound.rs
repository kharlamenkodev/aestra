//! Client deadline contracts for the first-party HTTP client.

use aestra_server::{HttpClient, Raw};
use std::net::TcpListener;
use std::thread::JoinHandle;
use std::time::Duration;

/// One HTTP responder whose single response lands after a fixed delay.
struct SlowResponder {
    delay: Duration,
}
impl SlowResponder {
    fn new(delay: Duration) -> Self {
        Self { delay }
    }
}

/// The owned responder thread; joining it is released on drop.
struct Responder {
    port: u16,
    handle: Option<JoinHandle<()>>,
}
impl Responder {
    fn port(&self) -> u16 {
        self.port
    }
}
impl Drop for Responder {
    fn drop(&mut self) {
        if let Some(handle) = self.handle.take()
            && handle.join().is_err()
        {
            panic!("responder thread panicked");
        }
    }
}

impl SlowResponder {
    fn respond(&self) -> Responder {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind the responder");
        let port = listener.local_addr().expect("responder address").port();
        let delay = self.delay;
        let handle = std::thread::spawn(move || {
            use std::io::{Read, Write};
            let (mut stream, _) = listener.accept().expect("accept one request");
            let mut buffer = [0_u8; 1024];
            let _ = stream.read(&mut buffer);
            std::thread::sleep(delay);
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok")
                .expect("write the delayed response");
        });
        Responder {
            port,
            handle: Some(handle),
        }
    }
    /// The raw observation against this responder, responder joined.
    fn observation(&self) -> (u16, Vec<u8>) {
        let responder = self.respond();
        HttpClient::new(responder.port())
            .raw("/v1/projects/project/jobs/job/result")
            .expect("raw response within its thirty-second bound")
    }
}

#[test]
fn raw_response_survives_a_response_past_the_interactive_bound() {
    assert_eq!(
        SlowResponder::new(Duration::from_secs(2)).observation(),
        (200, b"ok".to_vec()),
        "a slow raw response must complete within the extended bound"
    );
}

#[test]
fn names_the_unsupported_method_failure() {
    let unsupported = aestra_server::HttpFailure::UnsupportedMethod;
    assert_eq!(
        unsupported.to_string(),
        "client supports GET and POST only",
        "the unsupported-method failure must keep its contract message"
    );
}

#[test]
fn names_the_missing_body_failure() {
    let missing = aestra_server::HttpFailure::MissingBody;
    assert_eq!(
        missing.to_string(),
        "POST requires a JSON body",
        "the missing-body failure must keep its contract message"
    );
}
