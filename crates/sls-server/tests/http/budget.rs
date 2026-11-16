use super::support::endpoints::{EndpointCase, EndpointObservation};
use serde_json::{Value, json};

struct Input {
    name: &'static str,
    change: Option<(&'static str, Value)>,
}
impl Input {
    fn new(name: &'static str, change: Option<(&'static str, Value)>) -> Self {
        Self { name, change }
    }
    fn case(&self) -> EndpointCase {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../docs/science/reference/link-budget/independent.json"
        ))
        .expect("independent reference file");
        let mut config = fixture["cases"]
            .as_array()
            .expect("reference cases")
            .iter()
            .find(|r| r["name"] == self.name)
            .expect("named budget reference")["configuration"]
            .clone();
        if let Some((field, value)) = &self.change {
            if let Some(target) = config.pointer_mut(field) {
                *target = value.clone();
            } else {
                let (parent, key) = field.rsplit_once('/').expect("fixture pointer");
                config.pointer_mut(parent).expect("fixture parent")[key] = value.clone();
            }
        }
        EndpointCase::new(config)
    }
    fn admission_status(&self) -> u16 {
        self.case().admission().expect("observe budget admission").0
    }
    fn field(&self, path: &str) -> Value {
        self.case()
            .result()
            .expect("successful real HTTP budget")
            .pointer(path)
            .expect("required budget result field")
            .clone()
    }
    fn agreement(&self, field: &str) -> Result<(), String> {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../docs/science/reference/link-budget/independent.json"
        ))
        .map_err(|e| e.to_string())?;
        let expected = fixture["cases"]
            .as_array()
            .ok_or("reference cases")?
            .iter()
            .find(|r| r["name"] == self.name)
            .ok_or("named reference")?["expected"][field]
            .as_str()
            .ok_or("decimal string")?
            .parse::<f64>()
            .map_err(|e| e.to_string())?;
        let result = self.field(&format!("/observation/{field}"));
        let observed = result.as_f64().ok_or("finite HTTP quantity")?;
        if (expected - observed).abs() <= 1e-8 {
            Ok(())
        } else {
            Err(format!(
                "{} {field}: expected {expected}, observed {observed}",
                self.name
            ))
        }
    }
}

#[test]
fn returns_reference_received_signal_dbm_through_http() {
    assert_eq!(
        Input::new("reference", None).agreement("received_signal_dbm"),
        Ok(()),
        "HTTP budget must match independent constants"
    );
}

#[test]
fn returns_reference_noise_dbm_through_http() {
    assert_eq!(
        Input::new("reference", None).agreement("noise_dbm"),
        Ok(()),
        "HTTP budget must match independent constants"
    );
}

#[test]
fn returns_reference_snr_db_through_http() {
    assert_eq!(
        Input::new("reference", None).agreement("snr_db"),
        Ok(()),
        "HTTP budget must match independent constants"
    );
}

#[test]
fn returns_power_plus3_received_signal_dbm_through_http() {
    assert_eq!(
        Input::new("power-plus3", None).agreement("received_signal_dbm"),
        Ok(()),
        "HTTP budget must match independent constants"
    );
}

#[test]
fn returns_double_bandwidth_noise_dbm_through_http() {
    assert_eq!(
        Input::new("double-bandwidth", None).agreement("noise_dbm"),
        Ok(()),
        "HTTP budget must match independent constants"
    );
}

#[test]
fn returns_double_temperature_noise_dbm_through_http() {
    assert_eq!(
        Input::new("double-temperature", None).agreement("noise_dbm"),
        Ok(()),
        "HTTP budget must match independent constants"
    );
}

#[test]
fn returns_nf10_noise_dbm_through_http() {
    assert_eq!(
        Input::new("nf10", None).agreement("noise_dbm"),
        Ok(()),
        "HTTP budget must match independent constants"
    );
}

#[test]
fn returns_distance_1000_received_signal_dbm_through_http() {
    assert_eq!(
        Input::new("distance-1000", None).agreement("received_signal_dbm"),
        Ok(()),
        "HTTP budget must match independent constants"
    );
}

#[test]
fn returns_off_steering_received_signal_dbm_through_http() {
    assert_eq!(
        Input::new("off-steering", None).agreement("received_signal_dbm"),
        Ok(()),
        "HTTP budget must match independent constants"
    );
}

#[test]
fn returns_ue_facing_received_signal_dbm_through_http() {
    assert_eq!(
        Input::new("ue-facing", None).agreement("received_signal_dbm"),
        Ok(()),
        "HTTP budget must match independent constants"
    );
}

#[test]
fn reports_common_signal_bandwidth() {
    assert_eq!(
        Input::new("reference", None).field("/observation/signal_integration_bandwidth_hz"),
        json!(20e6),
        "budget result must preserve the explicit common_signal_bandwidth"
    );
}

#[test]
fn reports_common_noise_bandwidth() {
    assert_eq!(
        Input::new("reference", None).field("/observation/noise_equivalent_bandwidth_hz"),
        json!(20e6),
        "budget result must preserve the explicit common_noise_bandwidth"
    );
}

#[test]
fn reports_explicit_ue_boresight() {
    assert_eq!(
        Input::new("reference", None).field("/configuration/ue/steering/mode"),
        json!("local-boresight"),
        "budget result must preserve the explicit explicit_ue_boresight"
    );
}

#[test]
fn reports_total_power() {
    assert_eq!(
        Input::new("reference", None).field("/configuration/radio/total_conducted_power_dbm"),
        json!(46.0),
        "budget result must preserve the explicit total_power"
    );
}

#[test]
fn reports_antenna_revision() {
    assert_eq!(
        Input::new("reference", None).field("/provenance/antenna/model_revision"),
        json!("tr38901-19.1.0-array-v1"),
        "budget result must preserve the explicit antenna_revision"
    );
}

#[test]
fn reports_propagation_revision() {
    assert_eq!(
        Input::new("reference", None).field("/provenance/propagation/model_revision"),
        json!("tr38901-19.1.0-uma-los-v1"),
        "budget result must preserve the explicit propagation_revision"
    );
}

#[test]
fn reports_exact_antenna_speed() {
    assert_eq!(
        Input::new("reference", None).field("/provenance/antenna/speed_of_light_m_per_s"),
        json!(299792458),
        "budget result must preserve the explicit exact_antenna_speed"
    );
}

#[test]
fn reports_rounded_uma_speed() {
    assert_eq!(
        Input::new("reference", None).field("/provenance/propagation/speed_of_light_m_per_s"),
        json!(300000000),
        "budget result must preserve the explicit rounded_uma_speed"
    );
}

#[test]
fn reports_boltzmann_constant() {
    assert_eq!(
        Input::new("reference", None).field("/provenance/boltzmann_j_per_k"),
        json!(1.380649e-23),
        "budget result must preserve the explicit boltzmann_constant"
    );
}

#[test]
fn reports_noise_reference() {
    assert_eq!(
        Input::new("reference", None).field("/provenance/noise_figure_reference_temperature_k"),
        json!(290),
        "budget result must preserve the explicit noise_reference"
    );
}

#[test]
fn reports_metadata_scs_role() {
    assert_eq!(
        Input::new("reference", None).field("/provenance/subcarrier_spacing_role"),
        json!("validated-metadata-only"),
        "budget result must preserve the explicit metadata_scs_role"
    );
}

#[test]
fn rejects_unknown_model_at_admission() {
    assert_eq!(
        Input::new("reference", Some(("/model/id", json!("unknown")))).admission_status(),
        422,
        "unsupported budget contract must fail admission"
    );
}

#[test]
fn rejects_future_revision_at_admission() {
    assert_eq!(
        Input::new("reference", Some(("/model/revision", json!("future")))).admission_status(),
        422,
        "unsupported budget contract must fail admission"
    );
}

#[test]
fn rejects_future_schema_at_admission() {
    assert_eq!(
        Input::new("reference", Some(("/schema_version", json!(2)))).admission_status(),
        422,
        "unsupported budget contract must fail admission"
    );
}

#[test]
fn rejects_unsupported_polarization_at_admission() {
    assert_eq!(
        Input::new("reference", Some(("/polarization", json!("dual")))).admission_status(),
        422,
        "unsupported budget contract must fail admission"
    );
}

#[test]
fn rejects_unknown_radio_field_at_admission() {
    assert_eq!(
        Input::new("reference", Some(("/radio", json!({"pdsch":true})))).admission_status(),
        422,
        "unsupported budget contract must fail admission"
    );
}

#[test]
fn preserves_unsupported_height_cause_through_http() {
    assert_eq!(
        Failure::new(Input::new(
            "reference",
            Some(("/ue/position_m/2", json!(13)))
        ))
        .cause("ut_height_m"),
        Ok(()),
        "structured budget failure must retain its original numerical cause"
    );
}

#[test]
fn preserves_invalid_array_cause_through_http() {
    assert_eq!(Failure::new(Input::new("reference",Some(("/gnb",json!({"position_m":[0,0,25],"panel":{"rows":0,"columns":4,"horizontal_spacing_wavelengths":0.5,"vertical_spacing_wavelengths":0.5}}))))).cause("rows"),Ok(()),"structured budget failure must retain its original numerical cause");
}

#[test]
fn preserves_invalid_power_cause_through_http() {
    assert_eq!(
        Failure::new(Input::new(
            "reference",
            Some(("/radio", json!({"total_conducted_power_dbm":101})))
        ))
        .cause("total_conducted_power_dbm"),
        Ok(()),
        "structured budget failure must retain its original numerical cause"
    );
}

#[test]
fn preserves_invalid_bandwidth_cause_through_http() {
    assert_eq!(
        Failure::new(Input::new(
            "reference",
            Some(("/radio", json!({"channel_bandwidth_hz":0})))
        ))
        .cause("channel_bandwidth_hz"),
        Ok(()),
        "structured budget failure must retain its original numerical cause"
    );
}

#[test]
fn preserves_invalid_scs_cause_through_http() {
    assert_eq!(
        Failure::new(Input::new(
            "reference",
            Some(("/radio", json!({"subcarrier_spacing_hz":45000})))
        ))
        .cause("subcarrier_spacing_hz"),
        Ok(()),
        "structured budget failure must retain its original numerical cause"
    );
}

#[test]
fn preserves_invalid_nf_cause_through_http() {
    assert_eq!(
        Failure::new(Input::new(
            "reference",
            Some(("/radio", json!({"ue_noise_figure_db":-1})))
        ))
        .cause("ue_noise_figure_db"),
        Ok(()),
        "structured budget failure must retain its original numerical cause"
    );
}

#[test]
fn preserves_invalid_temperature_cause_through_http() {
    assert_eq!(
        Failure::new(Input::new(
            "reference",
            Some(("/radio", json!({"source_temperature_k":0})))
        ))
        .cause("source_temperature_k"),
        Ok(()),
        "structured budget failure must retain its original numerical cause"
    );
}

struct Failure {
    input: Input,
}
impl Failure {
    fn new(input: Input) -> Self {
        Self { input }
    }
    fn cause(&self, field: &str) -> Result<(), String> {
        let job = self.input.case().terminal().map_err(|e| e.to_string())?;
        let observed = &job["error"];
        if observed["message"]
            .as_str()
            .is_some_and(|s| s.contains(field))
            && observed["code"]
                .as_str()
                .is_some_and(|s| s.ends_with("link_budget_input"))
        {
            Ok(())
        } else {
            Err(format!(
                "expected structured budget failure naming {field}, observed {job}"
            ))
        }
    }
}

#[test]
fn preserves_snapshot_of_budget_jobs() {
    Input::new("reference", None)
        .case()
        .replay("snapshot", |before, after| {
            assert_eq!(after, before, "budget must preserve snapshot")
        })
        .expect("observe both complete replay records");
}

#[test]
fn preserves_provenance_of_budget_jobs() {
    Input::new("reference", None)
        .case()
        .replay("provenance", |before, after| {
            assert_eq!(after, before, "budget must preserve provenance")
        })
        .expect("observe both complete replay records");
}

#[test]
fn preserves_replayed_configuration_of_budget_jobs() {
    Input::new("reference", None)
        .case()
        .replay("replayed_configuration", |before, after| {
            assert_eq!(after, before, "budget must preserve replayed_configuration")
        })
        .expect("observe both complete replay records");
}

#[test]
fn preserves_replayed_provenance_of_budget_jobs() {
    Input::new("reference", None)
        .case()
        .replay("replayed_provenance", |before, after| {
            assert_eq!(after, before, "budget must preserve replayed_provenance")
        })
        .expect("observe both complete replay records");
}

#[test]
fn preserves_replayed_result_of_budget_jobs() {
    Input::new("reference", None)
        .case()
        .replay("replayed_result", |before, after| {
            assert_eq!(after, before, "budget must preserve replayed_result")
        })
        .expect("observe both complete replay records");
}

#[test]
fn reports_an_exact_numeric_null_as_structured_absence() {
    assert_eq!(Input::new("reference",Some(("/gnb",json!({"position_m":[25,0,25],"panel":{"rows":2,"columns":2,"horizontal_spacing_wavelengths":0.5,"vertical_spacing_wavelengths":0.5},"steering":{"mode":"global-direction","zenith_deg":90,"azimuth_deg":-90}})))).case().terminal().expect("observe numeric null")["error"]["code"],json!("zero_array_response"),"a numeric zero beam must fail explicitly without nonfinite JSON");
}

#[test]
fn preserves_the_original_unsupported_propagation_error_category() {
    assert_eq!(
        Input::new("reference", Some(("/ue/position_m/2", json!(13))))
            .case()
            .terminal()
            .expect("observe unsupported geometry")["error"]["code"],
        json!("unsupported_link_budget_input"),
        "preserve the unsupported model-domain category"
    );
}

#[test]
fn preserves_the_nested_original_radio_error_cause() {
    assert_eq!(
        Input::new(
            "reference",
            Some(("/radio", json!({"source_temperature_k":0})))
        )
        .case()
        .terminal()
        .expect("observe invalid source")["error"]["cause"]["message"],
        json!("source_temperature_k: observed 0, expected finite [1, 2000]"),
        "the public failure must retain the original radio cause"
    );
}

#[test]
fn reports_unresolved_null_residuals_without_fabricating_json_power() {
    assert_eq!(Input::new("reference",Some(("/gnb",json!({"position_m":[0,0,25],"panel":{"rows":2,"columns":2,"horizontal_spacing_wavelengths":0.5,"vertical_spacing_wavelengths":0.5},"steering":{"mode":"global-direction","zenith_deg":90,"azimuth_deg":-90}})))).case().terminal().expect("observe unresolved null")["error"]["code"],json!("unresolved_array_response"),"analytic cancellation residuals must be identified as unresolved");
}

use super::stored::{Damage, DamagedObservation, PersistedObservation};
#[test]
fn rejects_changed_bandwidth_conventions_in_stored_budgets() {
    assert_eq!(
        DamagedObservation::new(
            Input::new("reference", None).case(),
            "/result/bandwidth_convention",
            Damage::Replace(json!("other"))
        )
        .rejection()
        .expect("validate stored budget convention"),
        "persisted result violates constant",
        "a historical budget must retain its accepted power and bandwidth interpretation"
    );
}

#[test]
fn rejects_zero_array_power_in_stored_budgets() {
    assert_eq!(
        DamagedObservation::new(
            Input::new("reference", None).case(),
            "/result/gnb/array_power_gain_linear",
            Damage::Replace(json!(0))
        )
        .rejection()
        .expect("validate stored budget array power"),
        "persisted result number violates schema",
        "zero array power must violate the published exclusive lower bound"
    );
}

#[test]
fn rejects_negative_array_power_in_stored_budgets() {
    assert_eq!(
        DamagedObservation::new(
            Input::new("reference", None).case(),
            "/result/ue/array_power_gain_linear",
            Damage::Replace(json!(-1))
        )
        .rejection()
        .expect("validate stored budget array power"),
        "persisted result number violates schema",
        "negative array power must violate the published exclusive lower bound"
    );
}
