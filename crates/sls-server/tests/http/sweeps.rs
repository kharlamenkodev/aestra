use super::support::endpoints::{EndpointCase, EndpointObservation};
use serde_json::{Value, json};

struct Input {
    count: u32,
    change: Option<(&'static str, Value)>,
}
impl Input {
    fn new(count: u32, change: Option<(&'static str, Value)>) -> Self {
        Self { count, change }
    }
    fn configuration(&self) -> Value {
        let mut input = json!({"schema_version":1,"kind":"antenna.array.sweep","model":{"id":"3gpp-array"},
            "carrier_hz":599584916.0,"origin_m":[0.0,0.0,0.0],"distance_m":100.0,
            "grid":{"zenith":{"start_deg":90.0,"end_deg":90.0,"samples":1,"end":"included"},
                "azimuth":{"start_deg":-30.0,"end_deg":30.0,"samples":self.count,"end":"included"}},
            "gnb":{"panel":{"rows":1,"columns":2,"horizontal_spacing_wavelengths":0.5,"vertical_spacing_wavelengths":0.5},"steering":{"mode":"local-boresight"}},
            "ue":{"orientation":{"bearing_deg":180.0,"downtilt_deg":0.0,"slant_deg":0.0}}});
        if let Some((field, value)) = &self.change {
            *input.pointer_mut(field).expect("fixture field") = value.clone();
        }
        input
    }
    fn case(&self) -> EndpointCase {
        EndpointCase::new(self.configuration())
    }
    fn envelope_fields(&self) -> Vec<String> {
        self.case()
            .result()
            .expect("complete sweep HTTP job")
            .as_object()
            .expect("result envelope")
            .keys()
            .cloned()
            .collect()
    }
    fn field(&self, path: &str) -> Value {
        self.case()
            .result()
            .expect("complete sweep HTTP job")
            .pointer(path)
            .expect("sweep result field")
            .clone()
    }
    fn powers(&self) -> Vec<f64> {
        self.field("/observation/rows")
            .as_array()
            .expect("rows")
            .iter()
            .map(|row| {
                row["gnb"]["array_power_gain"]
                    .as_f64()
                    .expect("array power")
            })
            .collect()
    }
}
macro_rules! assert_powers {
    ($actual:expr,$expected:expr) => {{
        let actual = $actual;
        let expected = $expected;
        assert!(
            actual.len() == expected.len()
                && actual
                    .iter()
                    .zip(expected)
                    .all(|(a, e)| (a - e).abs() <= 1e-9),
            "expected HTTP powers {expected:?}, observed {actual:?}; tolerance 1e-9 linear"
        );
    }};
}
#[test]
fn preserves_the_complete_success_result_envelope() {
    assert_eq!(
        Input::new(3, None).envelope_fields(),
        ["configuration", "job_id", "observation", "provenance"],
        "success projection must retain exactly the four public result-envelope fields"
    );
}
#[test]
fn returns_independent_analytic_array_beam_powers_in_order() {
    assert_powers!(Input::new(3, None).powers(), [1.0, 2.0, 1.0]);
}
#[test]
fn retains_every_row_beyond_a_terminal_screen() {
    assert_eq!(
        Input::new(65, None)
            .field("/observation/rows")
            .as_array()
            .expect("rows")
            .len(),
        65,
        "HTTP must retain all bounded rows without silent truncation"
    );
}
#[test]
fn retains_the_last_row_index_and_direction() {
    assert_eq!(
        Input::new(65, None).field("/observation/rows/64/global_direction"),
        json!({"zenith_deg":90.0,"azimuth_deg":30.0}),
        "last ordered row must remain retrievable"
    );
}
#[test]
fn freezes_the_exact_resolved_grid() {
    assert_eq!(
        Input::new(3, None).field("/configuration/grid/resolved_directions_deg"),
        json!([[90.0, -30.0], [90.0, 0.0], [90.0, 30.0]]),
        "snapshot must retain exact indexed directions"
    );
}
#[test]
fn preserves_actual_binary64_point_positions_in_metres() {
    assert_eq!(
        Input::new(3, None).field("/observation/rows/1/ue_position_m"),
        json!([100.0, 0.0, 0.0]),
        "row must preserve the actual endpoint center used by scalar evaluation"
    );
}
#[test]
fn retains_model_and_grid_provenance() {
    assert_eq!(
        Input::new(3, None).field("/provenance/grid_convention"),
        "angular-count-grid-v1",
        "grid convention must accompany unchanged versioned array model provenance"
    );
}
#[test]
fn retains_reference_wavelength_units() {
    assert_eq!(
        Input::new(3, None).field("/observation/wavelength_m"),
        0.5,
        "sweep wavelength must retain the scalar SI convention"
    );
}
#[test]
fn completes_the_full_point_count() {
    assert_eq!(
        Input::new(33, None)
            .case()
            .terminal()
            .expect("terminal job")["progress"],
        json!({"completed_points":33,"total_points":33}),
        "completed publication must account for every row"
    );
}
#[test]
fn resolves_the_default_ue_combining_independently_of_geometry() {
    assert_eq!(
        Input::new(3, None).field("/configuration/ue/steering"),
        json!({"mode":"local-boresight"}),
        "sweeps must preserve explicit UE steering policy"
    );
}
macro_rules! rejects {
    ($name:ident,$field:expr,$value:expr) => {
        #[test]
        fn $name() {
            assert_eq!(
                Input::new(3, Some(($field, $value)))
                    .case()
                    .admission()
                    .expect("invalid grid admission")
                    .0,
                422,
                "invalid or unsupported sweeps must fail before admission"
            );
        }
    };
}
rejects!(rejects_empty_sweep_grids, "/grid/azimuth/samples", json!(0));
rejects!(
    rejects_oversized_sweep_grids,
    "/grid/azimuth/samples",
    json!(257)
);
rejects!(
    rejects_unsupported_step_size_grids,
    "/grid",
    json!({"step_deg":1})
);
rejects!(
    rejects_inconsistent_resolved_directions,
    "/grid",
    json!({"zenith":{"start_deg":90,"end_deg":90,"samples":1,"end":"included"},"azimuth":{"start_deg":0,"end_deg":1,"samples":2,"end":"included"},"resolved_directions_deg":[[90,50]]})
);
rejects!(
    rejects_unknown_sweep_grid_conventions,
    "/grid",
    json!({"zenith":{"start_deg":90,"end_deg":90,"samples":1,"end":"included"},"azimuth":{"start_deg":0,"end_deg":1,"samples":2,"end":"included"},"convention":"future"})
);
rejects!(
    rejects_sweeps_with_an_incompatible_model,
    "/model/id",
    json!("3gpp-element")
);
rejects!(
    rejects_nonfinite_sweep_json_bounds,
    "/grid/azimuth/start_deg",
    Value::Null
);
rejects!(
    rejects_excessive_sweep_phase_storage,
    "/gnb/panel",
    json!({"rows":65536,"columns":65536,"horizontal_spacing_wavelengths":0.5,"vertical_spacing_wavelengths":0.5})
);
rejects!(
    rejects_unsupported_sweep_polarization,
    "/ue",
    json!({"polarization":"cross"})
);
#[test]
fn reports_the_failing_row_and_preserved_numerical_cause() {
    assert!(
        Input::new(5, Some(("/origin_m", json!([0, 9990, 0]))))
            .case()
            .terminal()
            .expect("failed sweep")["error"]["message"]
            .as_str()
            .expect("cause")
            .starts_with("sweep row 3: ue.position.y_m"),
        "physical failure must identify its exact row and cause"
    );
}
#[test]
fn publishes_a_structured_sweep_failure() {
    assert_eq!(
        Input::new(5, Some(("/distance_m", json!(-10))))
            .case()
            .terminal()
            .expect("failed job")["error"]["code"],
        "invalid_sweep_input",
        "failed numerical sweeps must remain distinguishable from scalar failures"
    );
}
#[test]
fn withholds_partial_tables_after_a_late_point_failure() {
    let job = Input::new(5, Some(("/origin_m", json!([0, 9990, 0]))))
        .case()
        .terminal()
        .expect("observe the failed job record");
    assert_eq!(
        json!({"state": job["state"], "result": job["result"].is_null()}),
        json!({"state": "failed", "result": true}),
        "a failed sweep must expose no plausible partial success table"
    );
}
#[test]
fn reproduces_all_rows_from_the_frozen_sweep_snapshot() {
    Input::new(33, None)
        .case()
        .replay("replayed_result", |before, after| {
            assert_eq!(after, before, "angular sweep must preserve replayed_result")
        })
        .expect("observe both complete replay records");
}
#[test]
fn preserves_the_sweep_snapshot_across_execution() {
    Input::new(33, None)
        .case()
        .replay("snapshot", |before, after| {
            assert_eq!(after, before, "angular sweep must preserve snapshot")
        })
        .expect("observe both complete replay records");
}
#[test]
fn preserves_the_exact_model_provenance_across_replay() {
    Input::new(33, None)
        .case()
        .replay("replayed_provenance", |before, after| {
            assert_eq!(
                after, before,
                "angular sweep must preserve replayed_provenance"
            )
        })
        .expect("observe both complete replay records");
}

use super::stored::{Damage, DamagedObservation, PersistedObservation};
#[test]
fn rejects_missing_rows_in_a_versioned_stored_sweep() {
    assert_eq!(
        DamagedObservation::new(
            Input::new(3, None).case(),
            "/result/rows",
            Damage::Replace(Value::Null)
        )
        .rejection()
        .expect("validate corrupt stored sweep"),
        "persisted result requires array",
        "a historical table must retain its complete typed row array"
    );
}
#[test]
fn rejects_truncated_rows_in_a_versioned_stored_sweep() {
    assert_eq!(
        DamagedObservation::new(Input::new(3, None).case(), "/result/rows", Damage::DropLast)
            .rejection()
            .expect("validate truncated stored sweep"),
        "persisted result row count differs from snapshot",
        "a historical table cannot silently lose its last row"
    );
}
#[test]
fn rejects_misordered_indices_in_a_versioned_stored_sweep() {
    assert_eq!(
        DamagedObservation::new(
            Input::new(3, None).case(),
            "/result/rows/1/index",
            Damage::Replace(json!(0))
        )
        .rejection()
        .expect("validate indexed stored sweep"),
        "persisted result row index mismatch",
        "stored evaluation order must match the immutable resolved grid"
    );
}
#[test]
fn rejects_nonfinite_encodings_in_a_stored_phase_matrix() {
    assert_eq!(
        DamagedObservation::new(
            Input::new(3, None).case(),
            "/result/rows/0/direct_path_phases_rad/0/0",
            Damage::Replace(json!("NaN"))
        )
        .rejection()
        .expect("validate stored phase types"),
        "persisted result requires number",
        "phase entries must remain finite numeric values rather than strings"
    );
}
#[test]
fn rejects_empty_phase_matrices_in_a_stored_observation() {
    assert_eq!(
        DamagedObservation::new(
            Input::new(3, None).case(),
            "/result/rows/0/direct_path_phases_rad",
            Damage::Replace(json!([]))
        )
        .rejection()
        .expect("validate stored phase dimensions"),
        "persisted result array length violates schema",
        "a stored matrix cannot lose required endpoint dimensions"
    );
}
