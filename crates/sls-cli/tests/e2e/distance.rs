use super::support::{Observation, Workflow};
use serde_json::json;
struct Agreement {
    scenario: &'static str,
}
impl Agreement {
    fn new(scenario: &'static str) -> Self {
        Self { scenario }
    }
    fn agreement(&self) -> Result<(), String> {
        let result = Workflow::new(self.scenario)
            .observe()
            .map_err(|e| e.to_string())?;
        if result["observed"] == result["expected"] {
            Ok(())
        } else {
            Err(format!(
                "expected {}, observed {}",
                result["expected"], result["observed"]
            ))
        }
    }
}
#[test]
fn returns_the_complete_http_distance_result_in_cli_wait_output() {
    assert_eq!(
        Agreement::new("distance-wait").agreement(),
        Ok(()),
        "CLI wait must preserve the full public HTTP sweep"
    );
}
#[test]
fn detaches_with_only_the_distance_job_identifier() {
    assert_eq!(
        Agreement::new("distance-detach").agreement(),
        Ok(()),
        "CLI detach must return the same admitted job identifier"
    );
}
#[test]
fn preserves_the_distance_snapshot_after_the_toml_file_changes() {
    assert_eq!(
        Agreement::new("distance-snapshot").agreement(),
        Ok(()),
        "submitted geometry and radio must be independent of later edits"
    );
}
#[test]
fn reports_failed_physical_points_in_cli_and_monitor() {
    assert_eq!(
        Workflow::new("distance-failed")
            .observe()
            .expect("failed distance workflow"),
        json!(1),
        "CLI must report the failed numerical job and monitor must display its classification"
    );
}
#[test]
fn navigates_the_complete_distance_table_and_clamps_both_boundaries() {
    assert_eq!(
        Workflow::new("distance-navigation")
            .observe()
            .expect("navigate actual monitor"),
        json!(
            "ROW 193 horizontal sample 1000.000000000 m; gNodeB [0.0, 0.0, 25.0] m; UE [1000.0, 0.0, 1.5] m"
        ),
        "every distance page must remain ordered and reachable through next/previous input"
    );
}
