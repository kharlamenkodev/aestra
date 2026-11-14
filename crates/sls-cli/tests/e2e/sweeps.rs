use super::support::{Observation, Workflow};
use serde_json::json;
macro_rules! assert_equivalent {
    ($case:expr) => {{
        let result = Workflow::new($case)
            .observe()
            .expect("complete actual sweep client workflow");
        assert_eq!(
            result["observed"], result["expected"],
            "actual sweep client must preserve the HTTP result: {result}"
        );
    }};
}
#[test]
fn returns_all_sweep_rows_identically_through_cli_wait_and_http() {
    assert_equivalent!("sweep-wait");
}
#[test]
fn prints_only_the_admitted_sweep_identifier_when_detached() {
    assert_equivalent!("sweep-detach");
}
#[test]
fn navigates_to_rows_beyond_the_first_monitor_screen() {
    assert_eq!(
        Workflow::new("sweep-next")
            .observe()
            .expect("navigate next result page"),
        json!(["15", "90.000000", "-1.875000"]),
        "actual monitor must expose the second page's retained final row"
    );
}
#[test]
fn returns_to_the_first_monitor_page_without_losing_rows() {
    assert_eq!(
        Workflow::new("sweep-previous")
            .observe()
            .expect("navigate previous result page"),
        json!(["0", "90.000000", "-30.000000"]),
        "previous navigation must restore the original first row"
    );
}
#[test]
fn retains_navigation_after_reaching_the_last_page_boundary() {
    assert_eq!(
        Workflow::new("sweep-last")
            .observe()
            .expect("navigate through complete result"),
        json!(["31", "90.000000", "28.125000"]),
        "navigation must clamp at the last page and permit immediate backward movement"
    );
}
