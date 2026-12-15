//! Milestone acceptance: the committed 20 000-tick evaluation scenario through
//! the real executable, verified against the independent 70-digit reference.
use super::support::{Observation, Workflow};
use serde_json::json;

const INDEPENDENT: &str =
    include_str!("../../../../docs/science/reference/scenario/independent.json");
const TWO_UE_INDEPENDENT: &str =
    include_str!("../../../../docs/science/reference/two-ue/independent.json");
const EXPECTED_CSV_HEADER: &str = "tick [1],t_s [s],ue_id,direction,gnb_position_m_x [m],gnb_position_m_y [m],gnb_position_m_z [m],ue_position_m_x [m],ue_position_m_y [m],ue_position_m_z [m],gnb_orientation_bearing_deg [deg],gnb_orientation_downtilt_deg [deg],gnb_orientation_slant_deg [deg],ue_orientation_bearing_deg [deg],ue_orientation_downtilt_deg [deg],ue_orientation_slant_deg [deg],gnb_element_gain_dbi [dBi],gnb_array_power_gain_linear [1],gnb_total_gain_dbi [dBi],ue_element_gain_dbi [dBi],ue_array_power_gain_linear [1],ue_total_gain_dbi [dBi],propagation_path_loss_db [dB],propagation_horizontal_distance_m [m],propagation_spatial_distance_m [m],propagation_breakpoint_m [m],propagation_branch,received_signal_w [W],received_signal_dbm [dBm],noise_w [W],noise_dbm [dBm],snr_db [dB],signal_integration_bandwidth_hz [Hz],noise_equivalent_bandwidth_hz [Hz],phy_delivered [1],phy_errored [1],phy_bler [1],phy_offered_bits [bit],phy_goodput_bits [bit]";
const EXPECTED_COLUMNS: &[&str] = &[
    "direction",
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
    "phy_bler",
    "phy_delivered",
    "phy_errored",
    "phy_goodput_bits",
    "phy_offered_bits",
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
    "ue_id",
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
            "reported_rows": observed["reported_rows"], "total_points": observed["total_points"]}),
        json!({"launch_status": 202, "state": "succeeded", "reported_rows": 40000, "total_points": 20000}),
        "the scenario route must admit the job with 202 and report 20 000 ticks and 40 000 directional rows"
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
            "first": {"tick": 0.0, "t_s": 0.0, "ue_id": "ue", "ue_position_m": [100.0, 0.0, 1.5]},
            "last": {"tick": 19999.0, "t_s": 9.9995, "ue_id": "ue", "ue_position_m": [200.0, 0.0, 1.5]},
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
        let uplink = [
            physics["uplink_first"]["path_loss_db"]
                .as_f64()
                .expect("observed uplink start path loss"),
            physics["uplink_first"]["snr_db"]
                .as_f64()
                .expect("observed uplink start SNR"),
            physics["uplink_last"]["path_loss_db"]
                .as_f64()
                .expect("observed uplink end path loss"),
            physics["uplink_last"]["snr_db"]
                .as_f64()
                .expect("observed uplink end SNR"),
        ];
        let uplink_reference = |endpoint: &str, quantity: &str| {
            endpoints[endpoint]["uplink_expected"][quantity]
                .as_str()
                .expect("uplink reference quantity must be a decimal string")
                .parse::<f64>()
                .expect("uplink reference quantity must be numeric")
        };
        let expected_uplink = [
            uplink_reference("start", "path_loss_db"),
            uplink_reference("start", "snr_db"),
            uplink_reference("end", "path_loss_db"),
            uplink_reference("end", "snr_db"),
        ];
        let errors: Vec<f64> = observed
            .iter()
            .zip(expected)
            .chain(uplink.iter().zip(expected_uplink))
            .map(|(actual, reference)| (actual - reference).abs())
            .collect();
        assert!(
            errors.iter().all(|error| *error <= 1e-8),
            "expected both-direction start/end SNR and path loss within 1e-8 dB of the independent \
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
            "csv_rows": 40000,
            "table_rows": 40000,
            "csv_header": EXPECTED_CSV_HEADER,
            "columns": EXPECTED_COLUMNS,
        }),
        "the job-owned CSV must carry the expected columns and one row per (tick, ue_id, direction) observation"
    );
}

#[test]
fn completes_the_two_ue_scenario_with_eighty_thousand_rows_and_twenty_thousand_ticks() {
    let observed = Workflow {
        scenario: "evaluation-two-ue-csv",
        scenario_id: "two-ue",
    }
    .observe()
    .expect("run the committed two-UE scenario through the real executable");
    assert_eq!(
        json!({
            "launch_status": observed["launch_status"],
            "state": observed["state"],
            "reported_rows": observed["reported_rows"],
            "total_points": observed["total_points"],
            "csv_rows": observed["csv"]["rows"],
        }),
        json!({
            "launch_status": 202,
            "state": "succeeded",
            "reported_rows": 80000,
            "total_points": 20000,
            "csv_rows": 80000,
        }),
        "the two-UE scenario must complete 20 000 ticks and publish exactly 80 000 directional rows"
    );
}

#[test]
fn places_both_ue_identities_at_their_sampled_trajectory_points() {
    let observed = Workflow {
        scenario: "evaluation-two-ue-csv",
        scenario_id: "two-ue",
    }
    .observe()
    .expect("run the committed two-UE scenario and read its CSV result");
    assert_eq!(
        observed["samples"],
        json!([
            {"ue_id": "ue_1", "tick": 0.0, "t_s": 0.0,
             "ue_position_m": [100.0, 0.0, 1.5], "path_loss_db": observed["samples"][0]["path_loss_db"],
             "snr_db": observed["samples"][0]["snr_db"]},
            {"ue_id": "ue_2", "tick": 0.0, "t_s": 0.0,
             "ue_position_m": [150.0, 100.0, 1.5], "path_loss_db": observed["samples"][1]["path_loss_db"],
             "snr_db": observed["samples"][1]["snr_db"]},
            {"ue_id": "ue_1", "tick": 10000.0, "t_s": 5.0,
             "ue_position_m": [150.0, 0.0, 1.5], "path_loss_db": observed["samples"][2]["path_loss_db"],
             "snr_db": observed["samples"][2]["snr_db"]},
            {"ue_id": "ue_2", "tick": 10000.0, "t_s": 5.0,
             "ue_position_m": [150.0, 100.0, 1.5], "path_loss_db": observed["samples"][3]["path_loss_db"],
             "snr_db": observed["samples"][3]["snr_db"]},
            {"ue_id": "ue_1", "tick": 19999.0, "t_s": 9.9995,
             "ue_position_m": [199.995, 0.0, 1.5], "path_loss_db": observed["samples"][4]["path_loss_db"],
             "snr_db": observed["samples"][4]["snr_db"]},
            {"ue_id": "ue_2", "tick": 19999.0, "t_s": 9.9995,
             "ue_position_m": [150.0, 100.0, 1.5], "path_loss_db": observed["samples"][5]["path_loss_db"],
             "snr_db": observed["samples"][5]["snr_db"]},
        ]),
        "the sampled times and UE positions must follow the explicit trajectories, \
         ending at x = 199.995 m and t = 9.9995 s"
    );
}

/// The per-sample maximum absolute dB errors of one real two-UE run against
/// the committed independent reference, one entry per sampled (tick, UE).
struct TwoUeSampleErrors {
    errors: Vec<f64>,
}
impl TwoUeSampleErrors {
    fn observed() -> Self {
        let observed = Workflow {
            scenario: "evaluation-two-ue-csv",
            scenario_id: "two-ue",
        }
        .observe()
        .expect("run the committed two-UE scenario and read its CSV result");
        let reference: serde_json::Value = serde_json::from_str(TWO_UE_INDEPENDENT)
            .expect("decode the two-UE independent reference");
        let observations = reference["observations"]
            .as_array()
            .expect("reference observations");
        let errors = observed["samples"]
            .as_array()
            .expect("observed samples")
            .iter()
            .map(|sample| {
                let reference = observations
                    .iter()
                    .find(|candidate| {
                        candidate["ue_id"] == sample["ue_id"]
                            && candidate["tick"].as_f64() == sample["tick"].as_f64()
                    })
                    .expect("matching committed reference observation");
                let observed = [
                    sample["path_loss_db"].as_f64().expect("observed path loss"),
                    sample["snr_db"].as_f64().expect("observed snr"),
                ];
                let expected = [
                    reference["expected"]["path_loss_db"]
                        .as_str()
                        .expect("reference path loss")
                        .parse::<f64>()
                        .expect("reference path loss decimal"),
                    reference["expected"]["snr_db"]
                        .as_str()
                        .expect("reference snr")
                        .parse::<f64>()
                        .expect("reference snr decimal"),
                ];
                observed
                    .iter()
                    .zip(expected)
                    .map(|(actual, reference)| (actual - reference).abs())
                    .fold(0.0, f64::max)
            })
            .collect();
        Self { errors }
    }
}

#[test]
fn matches_the_committed_two_ue_independent_reference_samples() {
    let errors = TwoUeSampleErrors::observed().errors;
    assert!(
        errors.iter().all(|error| *error <= 1e-8),
        "all six committed two-UE reference samples must agree within 1e-8 dB; \
         observed absolute errors {errors:?} dB"
    );
}
