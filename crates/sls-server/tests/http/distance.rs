use super::support::endpoints::{EndpointCase, EndpointObservation};
use serde_json::{Value, json};

struct Input {
    change: Option<(&'static str, Value)>,
}
impl Input {
    fn new(change: Option<(&'static str, Value)>) -> Self {
        Self { change }
    }
    fn case(&self) -> EndpointCase {
        let mut configuration: Value = serde_json::from_str(include_str!(
            "../../../../docs/science/reference/distance/configuration.json"
        ))
        .expect("independent distance input");
        configuration["grid"]["samples"] = json!(2);
        if let Some((path, value)) = &self.change {
            *configuration
                .pointer_mut(path)
                .expect("fixture change path") = value.clone();
        }
        EndpointCase::new(configuration)
    }
    fn field(&self, path: &str) -> Value {
        self.case()
            .result()
            .expect("successful HTTP distance job")
            .pointer(path)
            .expect("distance result field")
            .clone()
    }
    fn admission(&self) -> u16 {
        self.case().admission().expect("HTTP admission").0
    }
    fn terminal(&self, path: &str) -> Value {
        self.case()
            .terminal()
            .expect("terminal distance job")
            .pointer(path)
            .expect("terminal field")
            .clone()
    }
    fn cause(&self, expected: &str) -> Result<(), String> {
        let actual = self.terminal("/error/cause/message");
        if actual
            .as_str()
            .is_some_and(|message| message.contains(expected))
        {
            Ok(())
        } else {
            Err(format!(
                "expected original cause naming {expected}, observed {actual}"
            ))
        }
    }
}
#[test]
fn freezes_fixed_ue_steering() {
    assert_eq!(
        Input::new(None).field("/configuration/ue/steering/mode"),
        json!("local-boresight"),
        "distance job must preserve its complete scientific snapshot or causal failure"
    );
}

#[test]
fn records_exact_antenna_speed() {
    assert_eq!(
        Input::new(None).field("/provenance/antenna/speed_of_light_m_per_s"),
        json!(299792458),
        "distance job must preserve its complete scientific snapshot or causal failure"
    );
}

#[test]
fn records_rounded_uma_speed() {
    assert_eq!(
        Input::new(None).field("/provenance/propagation/speed_of_light_m_per_s"),
        json!(300000000),
        "distance job must preserve its complete scientific snapshot or causal failure"
    );
}

#[test]
fn records_the_grid_revision() {
    assert_eq!(
        Input::new(None).field("/provenance/grid_convention"),
        json!("distance-count-inclusive-v1"),
        "distance job must preserve its complete scientific snapshot or causal failure"
    );
}

#[test]
fn records_the_geometry_revision() {
    assert_eq!(
        Input::new(None).field("/provenance/geometry_convention"),
        json!("fixed-height-radial-track-v1"),
        "distance job must preserve its complete scientific snapshot or causal failure"
    );
}

#[test]
fn classifies_failed_physical_points() {
    assert_eq!(
        Input::new(Some(("/track/ue_height_m", json!(13)))).terminal("/error/code"),
        json!("invalid_distance_point"),
        "distance job must preserve its complete scientific snapshot or causal failure"
    );
}

#[test]
fn counts_only_successful_points_before_failure() {
    assert_eq!(
        Input::new(Some(("/grid/end_m", json!(5001)))).terminal("/progress/completed_points"),
        json!(1),
        "one successful point must remain counted when the second physical sample fails"
    );
}

#[test]
fn rejects_oversized_grid() {
    assert_eq!(
        Input::new(Some(("/grid/samples", json!(257)))).admission(),
        422,
        "invalid distance configuration must fail admission"
    );
}

#[test]
fn rejects_zero_grid_count() {
    assert_eq!(
        Input::new(Some(("/grid/samples", json!(0)))).admission(),
        422,
        "invalid distance configuration must fail admission"
    );
}

#[test]
fn rejects_invalid_grid_order() {
    assert_eq!(
        Input::new(Some(("/grid/end_m", json!(34)))).admission(),
        422,
        "invalid distance configuration must fail admission"
    );
}

#[test]
fn rejects_unknown_revision() {
    assert_eq!(
        Input::new(Some(("/model/revision", json!("future")))).admission(),
        422,
        "invalid distance configuration must fail admission"
    );
}

#[test]
fn rejects_unknown_schema() {
    assert_eq!(
        Input::new(Some(("/schema_version", json!(2)))).admission(),
        422,
        "invalid distance configuration must fail admission"
    );
}

#[test]
fn rejects_unknown_model() {
    assert_eq!(
        Input::new(Some(("/model/id", json!("future")))).admission(),
        422,
        "invalid distance configuration must fail admission"
    );
}

#[test]
fn rejects_unknown_polarization() {
    assert_eq!(
        Input::new(Some(("/polarization", json!("cross")))).admission(),
        422,
        "invalid distance configuration must fail admission"
    );
}

#[test]
fn rejects_resolved_grid_tampering() {
    assert_eq!(
        Input::new(Some((
            "/grid",
            json!({"start_m":35,"end_m":1000,"samples":2,"resolved_distances_m":[35,999]})
        )))
        .admission(),
        422,
        "invalid distance configuration must fail admission"
    );
}

#[test]
fn rejects_unknown_grid_convention() {
    assert_eq!(
        Input::new(Some((
            "/grid",
            json!({"start_m":35,"end_m":1000,"samples":2,"convention":"future"})
        )))
        .admission(),
        422,
        "invalid distance configuration must fail admission"
    );
}

#[test]
fn rejects_nonfinite_json_grid_at_admission() {
    assert_eq!(
        Input::new(Some(("/grid/start_m", json!(f64::NAN)))).admission(),
        422,
        "nonfinite JSON cannot become a successful distance grid"
    );
}

#[test]
fn rejects_unknown_distance_radio_fields_at_admission() {
    assert_eq!(
        Input::new(Some(("/radio", json!({"allocation":1})))).admission(),
        422,
        "distance radio must retain the accepted aggregate schema"
    );
}

#[test]
fn preserves_the_failed_physical_field_in_the_original_cause() {
    assert_eq!(
        Input::new(Some(("/track/ue_height_m", json!(13)))).cause("ut_height_m"),
        Ok(()),
        "distance failure must retain the original scientific support rejection"
    );
}

#[test]
fn withholds_the_result_of_a_failed_distance_sweep() {
    let job = Input::new(Some(("/grid/end_m", json!(5001))))
        .case()
        .terminal()
        .expect("observe the failed job record");
    assert_eq!(
        json!({"state": job["state"], "result": job["result"].is_null()}),
        json!({"state": "failed", "result": true}),
        "a failed point must not publish a successful partial table"
    );
}
