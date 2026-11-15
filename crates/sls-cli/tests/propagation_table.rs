//! Unit-labelled rendering of the scalar public result envelope.
use serde_json::json;
use sls_cli::{ResultTable, Table};
struct Received {
    remove: Option<&'static str>,
}
impl Received {
    fn new(remove: Option<&'static str>) -> Self {
        Self { remove }
    }
    fn text(&self) -> Result<String, sls_server::Failure> {
        let mut observation = json!({"path_loss_db":74.62859463890854,"horizontal_distance_m":35.0,"spatial_distance_m":42.15744299646268,"breakpoint_m":560.0,"branch":"pl1"});
        if let Some(field) = self.remove {
            observation
                .as_object_mut()
                .expect("fixture record")
                .remove(field);
        }
        ResultTable::new(&json!({"configuration":{"kind":"propagation.uma-los.evaluate"},"observation":observation})).text()
    }
}
macro_rules! assert_contains {
    ($observed:expr, $expected:expr) => {{
        let observed = $observed;
        let expected = $expected;
        assert!(
            observed.contains(expected),
            "expected substring {expected:?}, observed {observed:?}"
        );
    }};
}
#[test]
fn labels_propagation_attenuation_separately_from_antenna_gains() {
    assert_eq!(
        Received::new(None)
            .text()
            .expect("render scalar LOS result"),
        "UMa outdoor LOS propagation attenuation 74.628594639 dB; horizontal 35.000000000 m; 3D 42.157442996 m; breakpoint 560.000000000 m (PL1); no shadow fading; antenna gains separate\n",
        "monitor must label attenuation, geometry and deterministic assumptions"
    );
}
#[test]
fn rejects_a_received_result_without_attenuation() {
    assert!(
        Received::new(Some("path_loss_db")).text().is_err(),
        "malformed result must not fabricate path loss"
    );
}
#[test]
fn renders_the_second_breakpoint_branch() {
    assert_contains!(ResultTable::new(&json!({"configuration":{"kind":"propagation.uma-los.evaluate"},"observation":{"path_loss_db":109.411894774695,"horizontal_distance_m":1000.0,"spatial_distance_m":1000.2760868880151,"breakpoint_m":560.0,"branch":"pl2"}})).text().expect("render PL2"), "(PL2)");
}
