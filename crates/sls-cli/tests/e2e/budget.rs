use super::support::{Observation, Workflow};
use serde_json::json;
macro_rules! assert_equivalent {
    ($workflow:expr) => {{
        let observed = $workflow
            .observe()
            .expect("observe real complete budget client workflow");
        assert_eq!(
            observed["observed"], observed["expected"],
            "client must preserve the public budget contract: {observed}"
        );
    }};
}
#[test]
fn preserves_the_real_http_result_in_cli_wait_output() {
    assert_equivalent!(Workflow::new("budget-wait"));
}
#[test]
fn detaches_with_only_the_admitted_budget_identifier() {
    assert_equivalent!(Workflow::new("budget-detach"));
}
#[test]
fn preserves_submitted_radio_after_the_toml_file_changes() {
    assert_equivalent!(Workflow::new("budget-snapshot"));
}
#[test]
fn exposes_invalid_noise_figure_failures_in_cli_and_monitor() {
    assert_eq!(
        Workflow::new("budget-failed")
            .observe()
            .expect("observe failed budget job"),
        json!(1),
        "failed numerical jobs must produce nonzero CLI exit and structured monitor failure"
    );
}
#[test]
fn renders_complete_signal_noise_and_snr_budget_in_the_monitor() {
    assert_equivalent!(Workflow::new("budget-monitor"));
}
