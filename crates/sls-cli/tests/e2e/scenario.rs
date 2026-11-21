//! Milestone acceptance: the committed 20 000-tick evaluation scenario through
//! the real executable, verified against the independent 70-digit reference.
use super::support::{Observation, Workflow};
use serde_json::json;

const INDEPENDENT: &str =
    include_str!("../../../../docs/science/reference/scenario/independent.json");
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
        json!({"launch_status": observed["launch_status"], "state": observed["state"],
            "reported_ticks": observed["reported_ticks"], "total_points": observed["total_points"]}),
        json!({"launch_status": 202, "state": "succeeded", "reported_ticks": 20000, "total_points": 20000}),
        "the scenario route must admit the job with 202 and report exactly 20 000 ticks"
    );
}

#[test]
fn places_the_ue_at_both_trajectory_endpoints() {
    let observed = Workflow::new("evaluation-csv")
        .observe()
        .expect("run the committed evaluation scenario and read its CSV result");
    assert_eq!(
        observed["endpoints"],
        json!({
            "first": {"tick": 0.0, "t_s": 0.0, "ue_position_m": [100.0, 0.0, 1.5]},
            "last": {"tick": 19999.0, "t_s": 9.9995, "ue_position_m": [200.0, 0.0, 1.5]},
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
    let observed = Workflow::new("evaluation-csv")
        .observe()
        .expect("run the committed evaluation scenario and read its CSV result");
    let reference: serde_json::Value =
        serde_json::from_str(INDEPENDENT).expect("decode the independent reference");
    assert_independent_agreement!(observed, reference);
}

#[test]
fn writes_the_csv_with_the_expected_columns_and_every_tick_row() {
    let observed = Workflow::new("evaluation-csv")
        .observe()
        .expect("run the committed evaluation scenario and read its CSV result");
    assert_eq!(
        json!({
            "csv_rows": observed["csv"]["rows"],
            "table_rows": observed["csv_table"]["rows"],
            "csv_header": observed["csv"]["header"],
            "columns": observed["csv_table"]["columns"],
        }),
        json!({
            "csv_rows": 20000,
            "table_rows": 20000,
            "csv_header": EXPECTED_CSV_HEADER,
            "columns": EXPECTED_COLUMNS,
        }),
        "the job-owned CSV must carry the expected columns and one row per tick"
    );
}
