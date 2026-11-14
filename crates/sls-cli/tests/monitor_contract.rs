//! Rendering contracts use received HTTP pages without creating production jobs.
use serde_json::{Value, json};
use sls_cli::{JobTable, Table};
use sls_server::{Exchange, Failure, HttpClient};

struct RemotePage {
    body: Value,
}
impl RemotePage {
    fn new(body: Value) -> Self {
        Self { body }
    }
}
trait RemoteTable {
    fn text(&self) -> Result<String, Failure>;
}
impl RemoteTable for RemotePage {
    fn text(&self) -> Result<String, Failure> {
        let server = tiny_http::Server::http("127.0.0.1:0")?;
        let port = server.server_addr().to_ip().ok_or("TCP endpoint")?.port();
        let server = std::sync::Arc::new(server);
        let peer = server.clone();
        let body = serde_json::to_string(&self.body)?;
        let thread = std::thread::spawn(move || -> Result<(), Failure> {
            peer.recv()?
                .respond(tiny_http::Response::from_string(body))?;
            Ok(())
        });
        let _endpoint = Endpoint::new(server, Some(thread));
        let (_, page) = HttpClient::new(port).exchange("GET", "/v1/projects/fixture/jobs", None)?;
        JobTable::new(&page).text()
    }
}
struct Endpoint {
    server: std::sync::Arc<tiny_http::Server>,
    thread: Option<std::thread::JoinHandle<Result<(), Failure>>>,
}
impl Endpoint {
    fn new(
        server: std::sync::Arc<tiny_http::Server>,
        thread: Option<std::thread::JoinHandle<Result<(), Failure>>>,
    ) -> Self {
        Self { server, thread }
    }
}
impl Drop for Endpoint {
    fn drop(&mut self) {
        self.server.unblock();
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

#[test]
fn renders_received_job_identity_state_and_progress() {
    assert_eq!(RemotePage::new(json!({"items":[{"id":"af064edd-bd94-4249-91ec-77f94747717d","state":"running","progress":{"completed_points":2,"total_points":7}}],"next_cursor":null})).text().expect("render the external page"), "ID  STATE  PROGRESS\naf064edd-bd94-4249-91ec-77f94747717d  running  2/7\n", "a monitor row must come from the received payload");
}
#[test]
fn renders_a_genuinely_empty_collection() {
    assert_eq!(
        RemotePage::new(json!({"items":[],"next_cursor":null}))
            .text()
            .expect("render empty page"),
        "ID  STATE  PROGRESS\nNo jobs\n",
        "No jobs is valid only for an empty items array"
    );
}
#[test]
fn rejects_non_array_job_collections() {
    assert!(
        RemotePage::new(json!({"items":{},"next_cursor":null}))
            .text()
            .is_err(),
        "an invalid items value must not render as No jobs"
    );
}
#[test]
fn rejects_missing_job_collections() {
    assert!(
        RemotePage::new(json!({"next_cursor":null})).text().is_err(),
        "a missing collection must not become a successful empty table"
    );
}
#[test]
fn rejects_missing_page_cursors() {
    assert!(
        RemotePage::new(json!({"items":[]})).text().is_err(),
        "a truncated page must retain its malformed-response failure"
    );
}
#[test]
fn rejects_invalid_job_identifiers() {
    assert!(RemotePage::new(json!({"items":[{"id":"not-a-uuid","state":"queued","progress":{"completed_points":0,"total_points":3}}],"next_cursor":null})).text().is_err(), "a malformed job identity must not be displayed as a legitimate row");
}
#[test]
fn rejects_impossible_progress_counts() {
    assert!(RemotePage::new(json!({"items":[{"id":"f0306acb-2cee-4811-b5de-81cd40ae1a96","state":"running","progress":{"completed_points":4,"total_points":3}}],"next_cursor":null})).text().is_err(), "completed points must not exceed total points");
}
#[test]
fn explains_that_a_received_cursor_limits_the_visible_page() {
    assert_eq!(
        RemotePage::new(json!({"items":[],"next_cursor":"additional"}))
            .text()
            .expect("render paginated page"),
        "ID  STATE  PROGRESS\nNo jobs\nMore jobs are available; showing the first page.\n",
        "pagination must not silently claim all jobs are displayed"
    );
}

#[test]
fn renders_received_queued_state() {
    assert_eq!(RemotePage::new(json!({"items":[{"id":"eeb0789d-97ad-4f3c-a5b6-40d90001a100","state":"queued","progress":{"completed_points":0,"total_points":2}}],"next_cursor":null})).text().expect("render a contracted state"), "ID  STATE  PROGRESS\neeb0789d-97ad-4f3c-a5b6-40d90001a100  queued  0/2\n", "the table must retain the received job state");
}

#[test]
fn renders_received_succeeded_state() {
    assert_eq!(RemotePage::new(json!({"items":[{"id":"eeb0789d-97ad-4f3c-a5b6-40d90001a101","state":"succeeded","progress":{"completed_points":0,"total_points":2}}],"next_cursor":null})).text().expect("render a contracted state"), "ID  STATE  PROGRESS\neeb0789d-97ad-4f3c-a5b6-40d90001a101  succeeded  0/2\n", "the table must retain the received job state");
}

#[test]
fn renders_received_failed_state() {
    assert_eq!(RemotePage::new(json!({"items":[{"id":"eeb0789d-97ad-4f3c-a5b6-40d90001a102","state":"failed","progress":{"completed_points":0,"total_points":2}}],"next_cursor":null})).text().expect("render a contracted state"), "ID  STATE  PROGRESS\neeb0789d-97ad-4f3c-a5b6-40d90001a102  failed  0/2\n", "the table must retain the received job state");
}

#[test]
fn renders_received_cancelled_state() {
    assert_eq!(RemotePage::new(json!({"items":[{"id":"eeb0789d-97ad-4f3c-a5b6-40d90001a103","state":"cancelled","progress":{"completed_points":0,"total_points":2}}],"next_cursor":null})).text().expect("render a contracted state"), "ID  STATE  PROGRESS\neeb0789d-97ad-4f3c-a5b6-40d90001a103  cancelled  0/2\n", "the table must retain the received job state");
}

#[test]
fn rejects_unrecognized_job_states() {
    assert!(RemotePage::new(json!({"items":[{"id":"8cf9b310-c71b-46bb-815a-7031dd33837e","state":"pretend","progress":{"completed_points":0,"total_points":3}}],"next_cursor":null})).text().is_err(), "an undefined state must fail validation instead of becoming a plausible monitor row");
}

#[test]
fn renders_oriented_endpoint_geometry_with_units() {
    assert_eq!(sls_cli::ResultTable::new(&json!({"configuration":{"kind":"antenna.endpoints.evaluate"},"observation":{"global_direction":{"zenith_deg":90,"azimuth_deg":0},"gnb":{"zenith_deg":90,"azimuth_deg":-32.5,"gain_dbi":5},"ue":{"zenith_deg":90,"azimuth_deg":0,"gain_dbi":8}}})).text().expect("render oriented result"),
        "global gNodeB -> UE zenith 90 deg, azimuth 0 deg; matched single polarization\ngNodeB: gain 5 dBi at local zenith 90 deg, azimuth -32.5 deg\nUE (looks toward gNodeB): gain 8 dBi at local zenith 90 deg, azimuth 0 deg\n",
        "monitor must distinguish global propagation and local endpoint angles");
}
#[test]
fn rejects_an_endpoint_result_without_receiver_gain() {
    assert!(sls_cli::ResultTable::new(&json!({"configuration":{"kind":"antenna.endpoints.evaluate"},"observation":{"global_direction":{"zenith_deg":90,"azimuth_deg":0},"gnb":{"zenith_deg":90,"azimuth_deg":0,"gain_dbi":8},"ue":{"zenith_deg":90,"azimuth_deg":0}}})).text().is_err(),
        "missing receiver gain must fail instead of displaying a plausible result");
}
#[test]
fn rejects_an_endpoint_result_without_global_geometry() {
    assert!(
        sls_cli::ResultTable::new(
            &json!({"configuration":{"kind":"antenna.endpoints.evaluate"},"observation":{}})
        )
        .text()
        .is_err(),
        "missing global geometry must prevent endpoint interpretation"
    );
}
