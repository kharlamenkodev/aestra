//! Public rendering of received sweep envelopes, independent of simulation internals.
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
        let mut result = json!({"configuration":{"kind":"antenna.array.sweep","grid":{"resolved_directions_deg":[[90,30]]}},
            "provenance":{"model_revision":"tr38901-19.1.0-array-v1"},
            "observation":{"rows":[{"index":0,"global_direction":{"zenith_deg":90,"azimuth_deg":30},"gnb":{"element":{"gain_dbi":5.443786982},"array_power_gain":1},"ue":{"element":{"gain_dbi":5.443786982},"array_power_gain":1},"coefficient":{"real":3.5,"imaginary":-1.25}}]}});
        if let Some((path, value)) = &self.change {
            *result.pointer_mut(path).ok_or("fixture field missing")? = value.clone();
        }
        ResultTable::new(&result).text()
    }
}
#[test]
fn renders_a_received_sweep_row_with_explicit_units() {
    assert_eq!(
        ReceivedTable::new(None).text().expect("render sweep"),
        "antenna sweep tr38901-19.1.0-array-v1; rows 0-0 of 1; page 1/1\nROW  ZENITH deg  AZIMUTH deg  gNB dBi  UE dBi  gNB/UE array power linear  coefficient real/imag\n0  90.000000  30.000000  5.443787  5.443787  1.000000/1.000000  3.500000/-1.250000\n",
        "monitor rows must label geometry, gain, normalized power and complex amplitude"
    );
}
macro_rules! rejects {
    ($name:ident,$field:expr,$value:expr,$reason:expr) => {
        #[test]
        fn $name() {
            assert!(
                ReceivedTable::new(Some(($field, $value)))
                    .text()
                    .expect_err("reject corrupt sweep table")
                    .to_string()
                    .contains($reason),
                "corrupt sweep must expose {}",
                $reason
            );
        }
    };
}
rejects!(
    rejects_empty_received_sweep_results,
    "/observation/rows",
    json!([]),
    "sweep table is empty, incomplete or out of order"
);
rejects!(
    rejects_silently_truncated_received_results,
    "/configuration/grid/resolved_directions_deg",
    json!([[90, 30], [90, 45]]),
    "sweep table is empty, incomplete or out of order"
);
rejects!(
    rejects_reordered_received_rows,
    "/observation/rows/0/index",
    json!(1),
    "sweep table is empty, incomplete or out of order"
);
rejects!(
    rejects_malformed_received_sweep_rows,
    "/observation/rows",
    json!("bad"),
    "invalid type"
);
rejects!(
    rejects_missing_resolved_sweep_geometry,
    "/configuration/grid/resolved_directions_deg",
    Value::Null,
    "resolved sweep directions missing"
);
rejects!(
    rejects_unversioned_sweep_tables,
    "/provenance/model_revision",
    Value::Null,
    "sweep model revision missing"
);
