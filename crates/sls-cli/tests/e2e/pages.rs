use super::monitor::{MonitorObservation, RemoteMonitor};
use serde_json::json;

#[test]
fn retrieves_a_job_from_the_next_http_page() {
    assert_eq!(RemoteMonitor::with_next(json!({"items":[],"next_cursor":"first"}),Some((200,json!({"items":[{"id":"3250b235-98d5-4090-9d2e-25f0d937b4e1","state":"running","progress":{"completed_points":0,"total_points":33}}],"next_cursor":null})))).row().expect("inspect second job page"),Some("3250b235-98d5-4090-9d2e-25f0d937b4e1  running  0/33".to_owned()),"monitor must traverse collection pages before rendering all jobs");
}
#[test]
fn rejects_a_repeated_job_cursor_instead_of_looping_forever() {
    assert_eq!(
        RemoteMonitor::with_next(
            json!({"items":[],"next_cursor":"first"}),
            Some((200, json!({"items":[],"next_cursor":"first"})))
        )
        .exit()
        .expect("observe cursor-cycle failure"),
        1,
        "repeated collection cursors must be a visible bounded failure"
    );
}
#[test]
fn reports_a_failed_followup_job_page() {
    assert_eq!(
        RemoteMonitor::with_next(
            json!({"items":[],"next_cursor":"first"}),
            Some((503, json!({"code":"unavailable"})))
        )
        .exit()
        .expect("observe page retrieval failure"),
        1,
        "failed collection traversal must not fabricate a truncated job list"
    );
}
