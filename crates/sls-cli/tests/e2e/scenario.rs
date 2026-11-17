//! Milestone acceptance: the committed 20 000-tick evaluation scenario through
//! the real executable, verified against the independent 70-digit reference.
use super::support::{Observation, Workflow};
use serde_json::json;

const INDEPENDENT: &str =
    include_str!("../../../../docs/science/reference/scenario/independent.json");
// Derived from measurement, not arbitrary: the streamed 20 000-tick run peaks
// at about 10.5 MiB of service RSS, so 64 MiB keeps roughly sixfold headroom.
// An implementation that materialized every tick frame and/or result row in
// memory would hold the ~22 MB of stored JSON as parsed values (an order of
// magnitude larger) on top of the baseline and exceed this bound.
// Linux-only: the observation reads /proc/<pid>/status (procfs), which does
// not exist on macOS; macOS CI compiles the test out instead of skipping it.
#[cfg(target_os = "linux")]
const MEMORY_BOUND_KIB: u64 = 65536;
const EXPECTED_CSV_HEADER: &str = "tick [1],t_s [s],gnb_position_m_x [m],gnb_position_m_y [m],gnb_position_m_z [m],ue_position_m_x [m],ue_position_m_y [m],ue_position_m_z [m],gnb_orientation_bearing_deg [deg],gnb_orientation_downtilt_deg [deg],gnb_orientation_slant_deg [deg],ue_orientation_bearing_deg [deg],ue_orientation_downtilt_deg [deg],ue_orientation_slant_deg [deg],gnb_element_gain_dbi [dBi],gnb_array_power_gain_linear [1],gnb_total_gain_dbi [dBi],ue_element_gain_dbi [dBi],ue_array_power_gain_linear [1],ue_total_gain_dbi [dBi],propagation_path_loss_db [dB],propagation_horizontal_distance_m [m],propagation_spatial_distance_m [m],propagation_breakpoint_m [m],propagation_branch,received_signal_w [W],received_signal_dbm [dBm],noise_w [W],noise_dbm [dBm],snr_db [dB],signal_integration_bandwidth_hz [Hz],noise_equivalent_bandwidth_hz [Hz]";
const EXPECTED_COLUMNS: &[&str] = &[
    "gnb_array_power_gain_linear",
    "gnb_element_gain_dbi",
    "gnb_orientation_bearing_deg",
    "gnb_orientation_downtilt_deg",
    "gnb_orientation_slant_deg",
    "gnb_position_m_x",
    "gnb_position_m_y",
    "gnb_position_m_z",
    "gnb_total_gain_dbi",
    "noise_dbm",
    "noise_equivalent_bandwidth_hz",
    "noise_w",
    "propagation_branch",
    "propagation_breakpoint_m",
    "propagation_horizontal_distance_m",
    "propagation_path_loss_db",
    "propagation_spatial_distance_m",
    "received_signal_dbm",
    "received_signal_w",
    "signal_integration_bandwidth_hz",
    "snr_db",
    "t_s",
    "tick",
    "ue_array_power_gain_linear",
    "ue_element_gain_dbi",
    "ue_orientation_bearing_deg",
    "ue_orientation_downtilt_deg",
    "ue_orientation_slant_deg",
    "ue_position_m_x",
    "ue_position_m_y",
    "ue_position_m_z",
    "ue_total_gain_dbi",
];

#[test]
fn completes_and_reports_twenty_thousand_ticks() {
    let observed = Workflow::new("evaluation-run")
        .observe()
        .expect("run the committed evaluation scenario through the real executable");
    assert_eq!(
        json!({"exit": observed["exit"], "state": observed["state"],
            "reported_ticks": observed["reported_ticks"], "total_points": observed["total_points"]}),
        json!({"exit": 0, "state": "succeeded", "reported_ticks": 20000, "total_points": 20000}),
        "the evaluation run must succeed and report exactly 20 000 ticks"
    );
}

#[cfg(target_os = "linux")]
#[test]
fn stays_memory_bounded_while_streaming_the_evaluation_scenario() {
    let observed = Workflow::new("evaluation-run")
        .observe()
        .expect("run the committed evaluation scenario through the real executable");
    let peak = observed["peak_rss_kib"]
        .as_u64()
        .expect("the service peak RSS must be observable from /proc");
    assert!(
        peak <= MEMORY_BOUND_KIB,
        "expected service peak RSS <= {MEMORY_BOUND_KIB} KiB (sixfold headroom over the \
         measured ≈10.5 MiB), observed {peak} KiB; buffering every tick frame and result \
         row would exceed the bound"
    );
}

#[test]
fn places_the_ue_at_both_trajectory_endpoints() {
    let observed = Workflow::new("evaluation-export")
        .observe()
        .expect("run and export the committed evaluation scenario");
    assert_eq!(
        observed["endpoints"],
        json!({
            "first": {"tick": 0, "t_s": 0.0, "ue_position_m": [100.0, 0.0, 1.5]},
            "last": {"tick": 19999, "t_s": 9.9995, "ue_position_m": [200.0, 0.0, 1.5]},
        }),
        "the first tick must place the UE at [100,0,1.5] m and the last at [200,0,1.5] m"
    );
}

macro_rules! assert_independent_agreement {
    ($observed:expr, $reference:expr) => {{
        let physics = &$observed["physics"];
        let endpoints = &$reference["endpoints"];
        let observed = [
            physics["first"]["path_loss_db"]
                .as_f64()
                .expect("observed start path loss"),
            physics["first"]["snr_db"]
                .as_f64()
                .expect("observed start SNR"),
            physics["last"]["path_loss_db"]
                .as_f64()
                .expect("observed end path loss"),
            physics["last"]["snr_db"]
                .as_f64()
                .expect("observed end SNR"),
        ];
        let reference = |endpoint: &str, quantity: &str| {
            endpoints[endpoint]["expected"][quantity]
                .as_str()
                .expect("reference quantity must be a decimal string")
                .parse::<f64>()
                .expect("reference quantity must be numeric")
        };
        let expected = [
            reference("start", "path_loss_db"),
            reference("start", "snr_db"),
            reference("end", "path_loss_db"),
            reference("end", "snr_db"),
        ];
        let errors: Vec<f64> = observed
            .iter()
            .zip(expected)
            .map(|(actual, reference)| (actual - reference).abs())
            .collect();
        assert!(
            errors.iter().all(|error| *error <= 1e-8),
            "expected start/end SNR and path loss within 1e-8 dB of the independent \
             reference, observed absolute errors {errors:?} dB"
        );
    }};
}

#[test]
fn matches_the_independent_start_and_end_snr_and_path_loss() {
    let observed = Workflow::new("evaluation-export")
        .observe()
        .expect("run and export the committed evaluation scenario");
    let reference: serde_json::Value =
        serde_json::from_str(INDEPENDENT).expect("decode the independent reference");
    assert_independent_agreement!(observed, reference);
}

#[test]
fn exports_json_and_csv_with_the_expected_columns() {
    let observed = Workflow::new("evaluation-export")
        .observe()
        .expect("run and export the committed evaluation scenario");
    assert_eq!(
        json!({
            "csv_rows": observed["csv"]["rows"],
            "json_rows": observed["json"]["rows"],
            "csv_header": observed["csv"]["header"],
            "json_columns": observed["json"]["columns"],
        }),
        json!({
            "csv_rows": 20000,
            "json_rows": 20000,
            "csv_header": EXPECTED_CSV_HEADER,
            "json_columns": EXPECTED_COLUMNS,
        }),
        "JSON/CSV export must succeed with the expected columns and every tick row"
    );
}
