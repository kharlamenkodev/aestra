use super::support::{Observation, Workflow};
use serde_json::json;
macro_rules! assert_equivalent {
    ($workflow:expr) => {{
        let observed = $workflow
            .observe()
            .expect("observe real scalar LOS client workflow");
        assert_eq!(
            observed["observed"], observed["expected"],
            "client must preserve the public LOS contract: {observed}"
        );
    }};
}
#[test]
fn preserves_the_real_http_result_in_cli_wait_output() {
    assert_equivalent!(Workflow::new("los-wait"));
}
#[test]
fn detaches_with_only_the_admitted_los_identifier() {
    assert_equivalent!(Workflow::new("los-detach"));
}
#[test]
fn preserves_submitted_geometry_after_the_toml_file_changes() {
    assert_equivalent!(Workflow::new("los-snapshot"));
}
#[test]
fn exposes_unsupported_height_failures_in_cli_and_monitor() {
    assert_eq!(
        Workflow::new("los-failed")
            .observe()
            .expect("observe failed LOS job"),
        json!(1),
        "failed numerical jobs must produce nonzero CLI exit and structured monitor failure"
    );
}
#[test]
fn renders_scalar_propagation_attenuation_and_geometry_in_the_monitor() {
    assert_eq!(
        Workflow::new("los-monitor")
            .observe()
            .expect("inspect LOS monitor"),
        json!(74.62859463890854),
        "monitor must display the completed unit-labelled scalar attenuation"
    );
}
