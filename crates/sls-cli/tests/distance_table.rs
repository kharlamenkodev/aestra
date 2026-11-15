//! Mechanical received-table validation, separate from scientific oracles.
use serde_json::{Value, json};
use sls_cli::{ResultTable, Table};
use sls_server::Failure;
struct ReceivedTable {
    change: Option<(&'static str, Value)>,
}
impl ReceivedTable {
    fn new(change: Option<(&'static str, Value)>) -> Self {
        Self { change }
    }
    fn text(&self) -> Result<String, Failure> {
        let mut result = json!({"configuration":{"kind":"link.uma-los.sweep","grid":{"resolved_distances_m":[35]}},
            "provenance":{"model_revision":"uma-los-distance-v1"},
            "observation":{"rows":[{"index":0,"sample_distance_m":35,
                "gnb_position_m":[0,0,25],"ue_position_m":[35,0,1.5],
                "global_direction":{"zenith_deg":124,"azimuth_deg":0},
                "gnb":{"zenith_deg":124,"azimuth_deg":0,"element_gain_dbi":5,"array_power_gain_linear":16,"total_gain_dbi":17},
                "ue":{"zenith_deg":56,"azimuth_deg":-180,"element_gain_dbi":-22,"array_power_gain_linear":1,"total_gain_dbi":-22},
                "propagation":{"path_loss_db":75,"horizontal_distance_m":35,"spatial_distance_m":42,"breakpoint_m":560,"branch":"pl1"},
                "received_signal_dbm":-34,"received_signal_w":3.98e-7,"noise_dbm":-94,"noise_w":3.98e-13,"snr_db":60,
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
                "expected table rejection {expected}, observed {observed:?}"
            )),
        }
    }
    fn line(&self, prefix: &str) -> String {
        self.text()
            .expect("valid received table")
            .lines()
            .find(|s| s.starts_with(prefix))
            .expect("required table line")
            .to_owned()
    }
}
#[test]
fn renders_the_distance_geometry_with_explicit_units() {
    assert_eq!(
        ReceivedTable::new(None).line("ROW"),
        "ROW 0 horizontal sample 35.000000000 m; gNodeB [0.0, 0.0, 25.0] m; UE [35.0, 0.0, 1.5] m",
        "distance inspection must label actual centers and horizontal sample"
    );
}
#[test]
fn renders_component_gains_without_losing_the_budget() {
    assert_eq!(
        ReceivedTable::new(None).line("gNodeB element"),
        "gNodeB element 5.000000000 dBi, array 16.000000000 linear, total 17.000000000 dBi",
        "component gains must remain separately inspectable"
    );
}

#[test]
fn rejects_empty_table() {
    assert_eq!(
        ReceivedTable::new(Some(("/observation/rows", json!([])))).rejection("empty"),
        Ok(()),
        "malformed distance tables must fail explicitly"
    );
}

#[test]
fn rejects_missing_rows() {
    assert_eq!(
        ReceivedTable::new(Some(("/observation/rows", Value::Null))).rejection("rows missing"),
        Ok(()),
        "malformed distance tables must fail explicitly"
    );
}

#[test]
fn rejects_missing_grid() {
    assert_eq!(
        ReceivedTable::new(Some((
            "/configuration/grid/resolved_distances_m",
            Value::Null
        )))
        .rejection("invalid type"),
        Ok(()),
        "malformed distance tables must fail explicitly"
    );
}

#[test]
fn rejects_incomplete_table() {
    assert_eq!(
        ReceivedTable::new(Some((
            "/configuration/grid/resolved_distances_m",
            json!([35, 1000])
        )))
        .rejection("incomplete"),
        Ok(()),
        "malformed distance tables must fail explicitly"
    );
}

#[test]
fn rejects_wrong_row_order() {
    assert_eq!(
        ReceivedTable::new(Some(("/observation/rows/0/index", json!(1)))).rejection("out of order"),
        Ok(()),
        "malformed distance tables must fail explicitly"
    );
}

#[test]
fn rejects_wrong_sample_distance() {
    assert_eq!(
        ReceivedTable::new(Some(("/observation/rows/0/sample_distance_m", json!(36))))
            .rejection("resolved grid"),
        Ok(()),
        "malformed distance tables must fail explicitly"
    );
}

#[test]
fn rejects_missing_budget_component() {
    assert_eq!(
        ReceivedTable::new(Some(("/observation/rows/0/noise_w", Value::Null)))
            .rejection("invalid type"),
        Ok(()),
        "malformed distance tables must fail explicitly"
    );
}

#[test]
fn rejects_missing_local_direction() {
    assert_eq!(
        ReceivedTable::new(Some(("/observation/rows/0/gnb/zenith_deg", Value::Null)))
            .rejection("invalid type"),
        Ok(()),
        "malformed distance tables must fail explicitly"
    );
}
