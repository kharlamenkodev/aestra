//! Mechanical timeline-table validation, separate from scientific oracles.
use serde_json::{Value, json};
use sls_cli::{ResultTable, Table};
use sls_server::Failure;
struct ReceivedTimeline {
    change: Option<(&'static str, Value)>,
}
impl ReceivedTimeline {
    fn new(change: Option<(&'static str, Value)>) -> Self {
        Self { change }
    }
    fn text(&self) -> Result<String, Failure> {
        let mut result = json!({"configuration":{"kind":"link.uma-los.timeline",
            "ticks":[{"ue":{"position_m":[100,0,1.5],"orientation":{"bearing_deg":180,"downtilt_deg":0,"slant_deg":0}}},
                {"ue":{"position_m":[100.005,0,1.5],"orientation":{"bearing_deg":180,"downtilt_deg":0,"slant_deg":0}}}]},
            "provenance":{"model_revision":"uma-los-timeline-v1"},
            "observation":{"rows":[
                {"tick":0,"t_s":0.0,"gnb_position_m":[0,0,25],"ue_position_m":[100,0,1.5],
                 "gnb_orientation":{"bearing_deg":0,"downtilt_deg":0,"slant_deg":0},
                 "ue_orientation":{"bearing_deg":180,"downtilt_deg":0,"slant_deg":0},
                 "gnb":{"element_gain_dbi":5,"array_power_gain_linear":16,"total_gain_dbi":17},
                 "ue":{"element_gain_dbi":-22,"array_power_gain_linear":1,"total_gain_dbi":-22},
                 "propagation":{"path_loss_db":75,"horizontal_distance_m":100,"spatial_distance_m":102,"breakpoint_m":560,"branch":"pl1"},
                 "received_signal_w":1e-9,"received_signal_dbm":-30,"noise_w":1e-13,"noise_dbm":-90,"snr_db":60,
                 "signal_integration_bandwidth_hz":20e6,"noise_equivalent_bandwidth_hz":20e6,
                 "bandwidth_convention":"matched-rectangular-channel-v1","noise_convention":"source-plus-fixed-receiver-temperature-v1"},
                {"tick":1,"t_s":0.0005,"gnb_position_m":[0,0,25],"ue_position_m":[100.005,0,1.5],
                 "gnb_orientation":{"bearing_deg":0,"downtilt_deg":0,"slant_deg":0},
                 "ue_orientation":{"bearing_deg":180,"downtilt_deg":0,"slant_deg":0},
                 "gnb":{"element_gain_dbi":5,"array_power_gain_linear":16,"total_gain_dbi":17},
                 "ue":{"element_gain_dbi":-22,"array_power_gain_linear":1,"total_gain_dbi":-22},
                 "propagation":{"path_loss_db":75,"horizontal_distance_m":100.005,"spatial_distance_m":102,"breakpoint_m":560,"branch":"pl1"},
                 "received_signal_w":1e-9,"received_signal_dbm":-30,"noise_w":1e-13,"noise_dbm":-90,"snr_db":60,
                 "signal_integration_bandwidth_hz":20e6,"noise_equivalent_bandwidth_hz":20e6,
                 "bandwidth_convention":"matched-rectangular-channel-v1","noise_convention":"source-plus-fixed-receiver-temperature-v1"}]}});
        if let Some((path, value)) = &self.change {
            *result.pointer_mut(path).ok_or("fixture path")? = value.clone();
        }
        ResultTable::new(&result).text()
    }
    fn rejection(&self, expected: &str) -> Result<(), String> {
        match self.text() {
            Err(error) if error.to_string().contains(expected) => Ok(()),
            observed => Err(format!(
                "expected timeline rejection {expected}, observed {observed:?}"
            )),
        }
    }
    fn line(&self, prefix: &str) -> String {
        self.text()
            .expect("valid received timeline")
            .lines()
            .find(|line| line.starts_with(prefix))
            .expect("required timeline line")
            .to_owned()
    }
}
#[test]
fn renders_the_tick_identity_times_and_positions_with_units() {
    assert_eq!(
        ReceivedTimeline::new(None).line("TICK 1"),
        "TICK 1 t_s 0.000500000 s; gNodeB [0.0, 0.0, 25.0] m; UE [100.005, 0.0, 1.5] m; gNB orientation 0.000000000/0.000000000/0.000000000 deg; UE orientation 180.000000000/0.000000000/0.000000000 deg",
        "timeline inspection must label tick, derived time, centers and orientations"
    );
}
#[test]
fn renders_component_gains_without_losing_the_budget() {
    assert_eq!(
        ReceivedTimeline::new(None).line("gNodeB element"),
        "gNodeB element 5.000000000 dBi, array 16.000000000 linear, total 17.000000000 dBi",
        "component gains must remain separately inspectable per tick"
    );
}
#[test]
fn pages_the_timeline_table() {
    assert!(
        ReceivedTimeline::new(None)
            .text()
            .expect("valid received timeline")
            .contains("rows 0-1 of 2; page 1/1"),
        "the timeline table must report its display window and page count"
    );
}
#[test]
fn rejects_empty_table() {
    assert_eq!(
        ReceivedTimeline::new(Some(("/observation/rows", json!([])))).rejection("empty"),
        Ok(()),
        "malformed timeline tables must fail explicitly"
    );
}
#[test]
fn rejects_missing_rows() {
    assert_eq!(
        ReceivedTimeline::new(Some(("/observation/rows", Value::Null))).rejection("rows missing"),
        Ok(()),
        "malformed timeline tables must fail explicitly"
    );
}
#[test]
fn rejects_missing_ticks() {
    assert_eq!(
        ReceivedTimeline::new(Some(("/configuration/ticks", Value::Null))).rejection("ticks"),
        Ok(()),
        "malformed timeline tables must fail explicitly"
    );
}
#[test]
fn rejects_incomplete_table() {
    assert_eq!(
        ReceivedTimeline::new(Some((
            "/configuration/ticks",
            json!([{"ue":{"position_m":[100,0,1.5],"orientation":{"bearing_deg":180,"downtilt_deg":0,"slant_deg":0}}}])
        )))
        .rejection("incomplete"),
        Ok(()),
        "malformed timeline tables must fail explicitly"
    );
}
#[test]
fn rejects_wrong_row_order() {
    assert_eq!(
        ReceivedTimeline::new(Some(("/observation/rows/0/tick", json!(1))))
            .rejection("out of order"),
        Ok(()),
        "malformed timeline tables must fail explicitly"
    );
}
#[test]
fn rejects_missing_budget_component() {
    assert_eq!(
        ReceivedTimeline::new(Some(("/observation/rows/0/noise_w", Value::Null)))
            .rejection("invalid type"),
        Ok(()),
        "malformed timeline tables must fail explicitly"
    );
}
#[test]
fn rejects_missing_orientation() {
    assert_eq!(
        ReceivedTimeline::new(Some((
            "/observation/rows/0/ue_orientation/bearing_deg",
            Value::Null
        )))
        .rejection("invalid type"),
        Ok(()),
        "malformed timeline tables must fail explicitly"
    );
}
