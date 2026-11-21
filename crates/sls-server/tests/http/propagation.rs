use super::support::endpoints::{EndpointCase, EndpointObservation};
use serde_json::{Value, json};
use sls_core::{Carrier, LosDistance, LosGeometry, Propagation, UmaLos};

struct Input {
    change: Option<(&'static str, Value)>,
}
impl Input {
    fn new(change: Option<(&'static str, Value)>) -> Self {
        Self { change }
    }
    fn case(&self) -> EndpointCase {
        let mut input = json!({"schema_version":1,"kind":"propagation.uma-los.evaluate",
            "model":{"id":"3gpp-uma-los"},"carrier":{"value":3.5,"unit":"GHz"},
            "geometry":{"representation":"horizontal","distance_m":35,"bs_height_m":25,"ut_height_m":1.5}});
        if let Some((field, value)) = &self.change {
            *input.pointer_mut(field).expect("fixture field") = value.clone();
        }
        EndpointCase::new(input)
    }
    fn field(&self, path: &str) -> Value {
        self.case()
            .result()
            .expect("completed HTTP LOS job")
            .pointer(path)
            .expect("required LOS result field")
            .clone()
    }
}
macro_rules! assert_admission {
    ($case:expr) => {
        assert_eq!(
            $case.admission().expect("inspect rejected wire input").0,
            422,
            "unsupported wire input must fail admission"
        );
    };
}
macro_rules! assert_failure {
    ($case:expr, $code:expr) => {
        assert_eq!(
            $case.terminal().expect("inspect failed LOS job")["error"]["code"],
            $code,
            "failure must preserve physical versus unsupported category"
        );
    };
}
macro_rules! assert_core_loss {
    ($observed:expr, $path:expr) => {{
        let observed = $observed;
        let expected = json!($path.attenuation_db().expect("public core attenuation"));
        assert_eq!(
            observed, expected,
            "HTTP must preserve public core attenuation exactly"
        );
    }};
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
fn matches_the_public_core_attenuation_through_real_http() {
    assert_core_loss!(
        Input::new(None).field("/observation/path_loss_db"),
        UmaLos::new(
            LosGeometry::new(LosDistance::Horizontal(35.0), 25.0, 1.5),
            Carrier::Gigahertz(3.5)
        )
    );
}
#[test]
fn converts_hertz_without_changing_the_public_result() {
    assert_eq!(
        Input::new(Some(("/carrier", json!({"value":3.5e9,"unit":"Hz"})))).field("/observation"),
        Input::new(None).field("/observation"),
        "Hz and GHz submissions must agree"
    );
}
#[test]
fn converts_spatial_geometry_without_substituting_horizontal_distance() {
    assert_eq!(Input::new(Some(("/geometry",json!({"representation":"spatial","distance_m":42.15744299646268,"bs_height_m":25,"ut_height_m":1.5})))).field("/observation/path_loss_db"),Input::new(None).field("/observation/path_loss_db"),"3D input must evaluate the same physical path");
}
#[test]
fn retains_explicit_frequency_units_in_the_snapshot() {
    assert_eq!(
        Input::new(None).field("/configuration/carrier"),
        json!({"value":3.5,"unit":"GHz"}),
        "resolved input must retain explicit submitted frequency units"
    );
}
#[test]
fn retains_the_exact_pinned_model_revision() {
    assert_eq!(
        Input::new(None).field("/configuration/model"),
        json!({"id":"3gpp-uma-los","revision":"tr38901-19.1.0-uma-los-v1"}),
        "job must retain model identity and revision"
    );
}
#[test]
fn retains_the_rounded_source_speed_convention() {
    assert_eq!(
        Input::new(None).field("/provenance/speed_of_light_m_per_s"),
        json!(300000000.0),
        "empirical breakpoint must expose its rounded source constant"
    );
}
#[test]
fn retains_the_deterministic_effective_height() {
    assert_eq!(
        Input::new(None).field("/provenance/effective_environment_height_m"),
        json!(1.0),
        "supported low UT domain has deterministic environment height"
    );
}
#[test]
fn records_disabled_shadow_fading_explicitly() {
    assert_eq!(
        Input::new(None).field("/provenance/shadow_fading"),
        "disabled",
        "LOS attenuation must have no stochastic shadow loss"
    );
}

#[test]
fn reports_unsupported_height_without_a_plausible_result() {
    assert_failure!(
        Input::new(Some(("/geometry/ut_height_m", json!(13)))).case(),
        "unsupported_propagation_input"
    );
}
#[test]
fn reports_invalid_spatial_geometry_with_a_typed_failure() {
    assert_failure!(
        Input::new(Some((
            "/geometry",
            json!({"distance_m":20,"representation":"spatial","bs_height_m":25,"ut_height_m":1.5})
        )))
        .case(),
        "invalid_propagation_input"
    );
}
#[test]
fn reports_unsupported_frequency_as_a_failed_job() {
    assert_failure!(
        Input::new(Some(("/carrier/value", json!(0.5)))).case(),
        "unsupported_propagation_input"
    );
}
#[test]
fn reports_nonpositive_carrier_as_invalid() {
    assert_failure!(
        Input::new(Some(("/carrier/value", json!(-1)))).case(),
        "invalid_propagation_input"
    );
}
#[test]
fn withholds_invalid_propagation_results() {
    let job = Input::new(Some(("/geometry/distance_m", json!(0))))
        .case()
        .terminal()
        .expect("observe the failed job record");
    assert_eq!(
        json!({"state": job["state"], "result": job["result"].is_null()}),
        json!({"state": "failed", "result": true}),
        "invalid geometry must never return plausible attenuation"
    );
}
#[test]
fn preserves_the_numerical_failure_cause() {
    assert_contains!(
        Input::new(Some(("/geometry/ut_height_m", json!(13))))
            .case()
            .terminal()
            .expect("failed height")["error"]["message"]
            .as_str()
            .expect("causal failure")
            .to_owned(),
        "unsupported ut_height_m: observed 13; expected 1.5 <= UT height < 13 m; deterministic environment"
    );
}
#[test]
fn rejects_unknown_frequency_units() {
    assert_admission!(Input::new(Some(("/carrier/unit", json!("MHz")))).case());
}
#[test]
fn rejects_unimplemented_propagation_models() {
    assert_admission!(Input::new(Some(("/model/id", json!("free-space")))).case());
}
#[test]
fn rejects_unknown_revisions() {
    assert_admission!(
        Input::new(Some((
            "/model",
            json!({"id":"3gpp-uma-los","revision":"future"})
        )))
        .case()
    );
}
#[test]
fn rejects_future_schemas() {
    assert_admission!(Input::new(Some(("/schema_version", json!(2)))).case());
}
#[test]
fn rejects_nonfinite_json_inputs() {
    assert_admission!(Input::new(Some(("/carrier/value", Value::Null))).case());
}
#[test]
fn rejects_antenna_input_in_attenuation_only_workloads() {
    assert_admission!(
        Input::new(Some((
            "/model",
            json!({"id":"3gpp-uma-los","antenna_gain_dbi":8})
        )))
        .case()
    );
}
#[test]
fn freezes_original_inputs_during_execution() {
    Input::new(None)
        .case()
        .replay("snapshot", |before, after| {
            assert_eq!(after, before, "LOS must preserve snapshot")
        })
        .expect("observe both complete replay records");
}
#[test]
fn freezes_model_provenance_during_execution() {
    Input::new(None)
        .case()
        .replay("provenance", |before, after| {
            assert_eq!(after, before, "LOS must preserve provenance")
        })
        .expect("observe both complete replay records");
}
#[test]
fn replays_a_snapshot_without_numerical_drift() {
    Input::new(None)
        .case()
        .replay("replayed_result", |before, after| {
            assert_eq!(after, before, "LOS must preserve replayed_result")
        })
        .expect("observe both complete replay records");
}
#[test]
fn replays_the_pinned_provenance() {
    Input::new(None)
        .case()
        .replay("replayed_provenance", |before, after| {
            assert_eq!(after, before, "LOS must preserve replayed_provenance")
        })
        .expect("observe both complete replay records");
}

#[test]
fn rejects_shadow_fading_configuration_in_the_deterministic_slice() {
    assert_eq!(Input::new(Some(("/geometry",json!({"representation":"horizontal","distance_m":35,"bs_height_m":25,"ut_height_m":1.5,"shadow_fading":true})))).case().admission().expect("reject unsupported stochastic input").1["code"],"invalid_configuration","unimplemented shadow fading must receive a structured admission failure");
}

use super::stored::{Damage, DamagedObservation, PersistedObservation};
#[test]
fn rejects_unknown_path_loss_branches_in_stored_results() {
    assert_eq!(
        DamagedObservation::new(
            Input::new(None).case(),
            "/result/branch",
            Damage::Replace(json!("pl9"))
        )
        .rejection()
        .expect("validate stored LOS branch"),
        "persisted result violates enum",
        "stored results cannot advertise an unknown scientific equation branch"
    );
}
