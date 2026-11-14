use super::support::{Observation, Workflow};
use serde_json::json;
macro_rules! assert_equivalent {
    ($workflow:expr) => {{
        let observation = $workflow
            .observe()
            .expect("complete actual array client workflow");
        assert_eq!(
            observation["observed"], observation["expected"],
            "actual client and HTTP array observations must agree: {observation}"
        );
    }};
}
#[test]
fn returns_array_results_identical_to_the_public_http_client() {
    assert_equivalent!(Workflow::new("array-http"));
}
#[test]
fn prints_the_admitted_array_job_identifier_when_detached() {
    assert_equivalent!(Workflow::new("array-detach"));
}
#[test]
fn preserves_array_configuration_after_the_toml_file_changes() {
    assert_equivalent!(Workflow::new("array-snapshot"));
}
#[test]
fn inspects_array_dimensions_steering_gain_and_local_pattern_in_the_monitor() {
    assert_eq!(
        Workflow::new("array-view")
            .observe()
            .expect("inspect actual array monitor"),
        json!(
            "gnb: 2x2; steering geometric; array power gain 4 linear; element gain 8 dBi at local zenith 90 deg, azimuth 0 deg"
        ),
        "the monitor must distinguish array power from scalar element gain and steering"
    );
}
