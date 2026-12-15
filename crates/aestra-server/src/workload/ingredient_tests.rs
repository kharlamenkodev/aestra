//! Internal scientific coverage of the seven ingredient workload stages,
//! admitted historically over HTTP and now exercised directly. Every case
//! keeps the reference and tolerance of the retired public HTTP suite; the
//! deep independent references remain in `crates/aestra-core/tests/`.
use super::{Configuration, CooperativeEvaluation, Evaluation, EvaluationFailure, Workload};
use serde_json::{Value, json};

/// A progress boundary that permits everything.
struct Permit;
impl crate::EvaluationProgress for Permit {
    fn checkpoint(&self, _: u64) -> Result<bool, crate::Failure> {
        Ok(true)
    }
}

/// A progress boundary that refuses after `permits` checkpoints.
struct CancelAfter {
    permits: u64,
}
impl CancelAfter {
    fn new(permits: u64) -> Self {
        Self { permits }
    }
}
impl crate::EvaluationProgress for CancelAfter {
    fn checkpoint(&self, completed: u64) -> Result<bool, crate::Failure> {
        Ok(completed < self.permits)
    }
}

/// One ingredient wire bound for direct behavioral observation: the only
/// behaviors are completing, cooperating, resolving, tracing provenance and
/// rejecting — the admission-time and evaluation-time contracts the retired
/// public route once exercised over HTTP.
struct StageCase {
    wire: Value,
}
impl StageCase {
    fn new(wire: Value) -> Self {
        Self { wire }
    }
    /// This case with one wire field replaced; the original stays unchanged.
    fn with(&self, pointer: &str, value: Value) -> Self {
        let mut wire = self.wire.clone();
        if let Some(slot) = wire.pointer_mut(pointer) {
            *slot = value;
        } else {
            let (parent, key) = pointer.rsplit_once('/').expect("fixture pointer");
            wire.pointer_mut(parent).expect("fixture parent")[key] = value;
        }
        Self::new(wire)
    }
    fn configuration(&self) -> Configuration {
        serde_json::from_value(self.wire.clone()).expect("valid ingredient wire")
    }
    /// The complete scientific observation of a permitted evaluation.
    fn complete(&self) -> Value {
        match Workload::new(self.configuration())
            .controlled(&Permit)
            .expect("ingredient evaluation")
        {
            crate::EvaluationOutcome::Complete(observation) => observation,
            crate::EvaluationOutcome::Cancelled => {
                panic!("a permitted ingredient must complete")
            }
        }
    }
    /// The classified verdict of a cooperative evaluation.
    fn verdict(&self, progress: &dyn crate::EvaluationProgress) -> String {
        match Workload::new(self.configuration()).controlled(progress) {
            Ok(crate::EvaluationOutcome::Complete(_)) => "complete".to_owned(),
            Ok(crate::EvaluationOutcome::Cancelled) => "cancelled".to_owned(),
            Err(error) => error.to_string(),
        }
    }
    /// The typed evaluation failure of a failing evaluation.
    fn failure(&self) -> EvaluationFailure {
        Workload::new(self.configuration())
            .controlled(&Permit)
            .expect_err("the ingredient evaluation must fail")
    }
    /// The resolved admission snapshot.
    fn resolve(&self) -> Value {
        Workload::new(self.configuration())
            .resolved()
            .expect("resolved ingredient snapshot")
    }
    /// The recorded scientific provenance.
    fn provenance(&self) -> Value {
        Workload::new(self.configuration())
            .provenance()
            .expect("the ingredient provenance")
    }
    /// The contract message rejecting an unsupported resolution.
    fn rejection(&self) -> String {
        Workload::new(self.configuration())
            .resolved()
            .expect_err("unsupported ingredient input must fail resolution")
            .to_string()
    }
}

impl StageCase {
    /// The reference element stage: default 3GPP pattern at 122.5/32.5.
    fn element_reference() -> Self {
        Self::new(json!({"schema_version":1,"kind":"antenna.element.evaluate",
            "model":{"id":"3gpp-element"},"direction":{"zenith_deg":122.5,"azimuth_deg":32.5}}))
    }
    /// The compound-endpoint stage: a rotated gNodeB against a level UE.
    fn endpoints_compound() -> Self {
        Self::new(
            json!({"schema_version":1,"kind":"antenna.endpoints.evaluate",
            "model":{"id":"3gpp-element"},"direction":{"zenith_deg":90.0,"azimuth_deg":0.0},
            "gnb":{"orientation":{"bearing_deg":30.0,"downtilt_deg":30.0,"slant_deg":30.0}},
            "ue":{"orientation":{"bearing_deg":0.0,"downtilt_deg":0.0,"slant_deg":0.0}}}),
        )
    }
    /// The reference endpoint defaults: empty endpoints resolve identically.
    fn endpoints_defaults() -> Self {
        Self::new(
            json!({"schema_version":1,"kind":"antenna.endpoints.evaluate","model":{"id":"3gpp-element"},
            "direction":{"zenith_deg":90,"azimuth_deg":0},"gnb":{},"ue":{"orientation":null}}),
        )
    }
    /// The reference array stage: 2x2 transmit panel at the exact carrier
    /// whose wavelength is the half-metre reference.
    fn array_reference() -> Self {
        Self::new(
            json!({"schema_version":1,"kind":"antenna.array.evaluate","model":{"id":"3gpp-array"},
            "carrier_hz":599584916.0,
            "gnb":{"position_m":[0.0,0.0,0.0],"orientation":{"bearing_deg":30.0,"downtilt_deg":30.0,"slant_deg":30.0},
                "panel":{"rows":2,"columns":2,"horizontal_spacing_wavelengths":0.4,"vertical_spacing_wavelengths":0.7}},
            "ue":{"position_m":[100.0,30.0,10.0],"steering":{"mode":"geometric"},
                "orientation":{"bearing_deg":150.0,"downtilt_deg":10.0,"slant_deg":-20.0},
                "panel":{"rows":1,"columns":1,"horizontal_spacing_wavelengths":0.8,"vertical_spacing_wavelengths":0.3}}}),
        )
    }
    /// The reference array stage with default panels and steering.
    fn array_defaults() -> Self {
        Self::new(
            json!({"schema_version":1,"kind":"antenna.array.evaluate","model":{"id":"3gpp-array"},
            "carrier_hz":3.5e9,"gnb":{"position_m":[0,0,0]},"ue":{"position_m":[100,0,0]}}),
        )
    }
    /// The reference array sweep: a 1x2 panel cut across -30..30 degrees.
    fn array_sweep() -> Self {
        Self::new(
            json!({"schema_version":1,"kind":"antenna.array.sweep","model":{"id":"3gpp-array"},
            "carrier_hz":599584916.0,"origin_m":[0.0,0.0,0.0],"distance_m":100.0,
            "grid":{"zenith":{"start_deg":90.0,"end_deg":90.0,"samples":1,"end":"included"},
                "azimuth":{"start_deg":-30.0,"end_deg":30.0,"samples":3,"end":"included"}},
            "gnb":{"panel":{"rows":1,"columns":2,"horizontal_spacing_wavelengths":0.5,"vertical_spacing_wavelengths":0.5},
                "steering":{"mode":"local-boresight"}},
            "ue":{"orientation":{"bearing_deg":180.0,"downtilt_deg":0.0,"slant_deg":0.0}}}),
        )
    }
    /// The same sweep with an excluded azimuth end.
    fn array_sweep_excluded() -> Self {
        Self::array_sweep().with("/grid/azimuth/end", json!("excluded"))
    }
    /// A propagation stage whose geometry exceeds the receiver-height domain.
    fn propagation_tall_receiver() -> Self {
        Self::propagation_reference().with("/geometry/ut_height_m", json!(13))
    }
    /// The reference propagation stage at 35 m horizontal, 3.5 GHz.
    fn propagation_reference() -> Self {
        Self::new(
            json!({"schema_version":1,"kind":"propagation.uma-los.evaluate",
            "model":{"id":"3gpp-uma-los"},"carrier":{"value":3.5,"unit":"GHz"},
            "geometry":{"representation":"horizontal","distance_m":35,"bs_height_m":25,"ut_height_m":1.5}}),
        )
    }
    /// The same propagation stage wired in hertz.
    fn propagation_hertz() -> Self {
        Self::propagation_reference()
            .with("/carrier/value", json!(3.5e9))
            .with("/carrier/unit", json!("Hz"))
    }
    /// The same propagation stage wired with a spatial distance.
    fn propagation_spatial() -> Self {
        Self::propagation_reference()
            .with("/geometry/representation", json!("spatial"))
            .with("/geometry/distance_m", json!(42.15744299646268))
    }
    /// The reference link budget of the independent 70-digit fixture.
    fn budget_reference() -> Self {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../docs/science/reference/link-budget/independent.json"
        ))
        .expect("independent reference file");
        let reference = fixture["cases"]
            .as_array()
            .expect("reference cases")
            .iter()
            .find(|case| case["name"] == "reference")
            .expect("named budget reference");
        Self::new(reference["configuration"].clone())
    }
    /// The reference distance sweep over a two-sample grid.
    fn distance_reference() -> Self {
        let mut configuration: Value = serde_json::from_str(include_str!(
            "../../../../docs/science/reference/distance/configuration.json"
        ))
        .expect("independent distance input");
        configuration["grid"]["samples"] = json!(2);
        Self::new(configuration)
    }
    /// The independent expected quantities of the reference budget case.
    fn budget_reference_expectations() -> Value {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../docs/science/reference/link-budget/independent.json"
        ))
        .expect("independent reference file");
        let reference = fixture["cases"]
            .as_array()
            .expect("reference cases")
            .iter()
            .find(|case| case["name"] == "reference")
            .expect("named budget reference");
        json!(
            ["path_loss_db", "received_signal_dbm", "noise_dbm", "snr_db"]
                .iter()
                .map(|field| {
                    reference["expected"][field]
                        .as_str()
                        .expect("decimal reference")
                        .parse::<f64>()
                        .expect("decimal reference parses")
                })
                .collect::<Vec<_>>()
        )
    }
    /// A timeline wire reaching the scalar workload boundary defensively.
    fn timeline_wire() -> Self {
        Self::new(json!({"schema_version":3,"kind":"link.uma-los.timeline",
            "model":{"id":"uma-los-link-budget"},"carrier_hz":3.5e9,
            "phy":{"downlink":{"channel":"pdsch","mcs":3,"tbs_bits":1024,"seed":42,
                "bitrate_bps":1000.0},"uplink":{"channel":"pusch","mcs":3,"tbs_bits":1024,"seed":42,
                "bitrate_bps":1000.0}},
            "nodes":{"gnb":{},"ue":{}}}))
    }
    /// The reference budget wire carrying an unsupported model.
    fn budget_wrong_model() -> Self {
        Self::budget_reference().with("/model/id", json!("other"))
    }
    /// The reference distance wire carrying an unsupported model.
    fn distance_wrong_model() -> Self {
        Self::distance_reference().with("/model/id", json!("other"))
    }
}

#[test]
fn evaluates_the_reference_element_gain() {
    assert_eq!(
        StageCase::element_reference().complete()["gain_dbi"],
        json!(2.0),
        "the default 3GPP element pattern must keep its pinned reference gain"
    );
}

#[test]
fn evaluates_compound_endpoint_geometry() {
    let observation = StageCase::endpoints_compound().complete();
    let expected = [51.31781254651056, -16.102113751986015, 3.0137097463608246];
    let tolerances = [1e-10, 1e-10, 1e-9];
    let observed = &observation["gnb"];
    assert!(
        ["zenith_deg", "azimuth_deg", "gain_dbi"]
            .iter()
            .zip(expected)
            .zip(tolerances)
            .all(|((field, expected), tolerance)| observed[field]
                .as_f64()
                .is_some_and(|value| (value - expected).abs() <= tolerance)),
        "expected gnb [zenith deg, azimuth deg, gain dBi] {expected:?}, observed {observed}"
    );
}

#[test]
fn evaluates_the_reference_array_link() {
    let observation = StageCase::array_reference().complete();
    let link = aestra_core::ArrayLink::new(
        599584916.0,
        aestra_core::PositionedArray::new(
            [0.0; 3],
            aestra_core::Antenna::new(
                aestra_core::Orientation::new(30.0, 30.0, 30.0),
                aestra_core::Parameters::new(65.0, 65.0, 8.0, 30.0, 30.0),
            ),
            aestra_core::Panel::new(2, 2, 0.4, 0.7),
            aestra_core::Steering::Geometric,
        ),
        aestra_core::PositionedArray::new(
            [100.0, 30.0, 10.0],
            aestra_core::Antenna::new(
                aestra_core::Orientation::new(150.0, 10.0, -20.0),
                aestra_core::Parameters::new(65.0, 65.0, 8.0, 30.0, 30.0),
            ),
            aestra_core::Panel::new(1, 1, 0.8, 0.3),
            aestra_core::Steering::Geometric,
        ),
    );
    use aestra_core::ArrayResponse;
    let [re, im] = link.coefficient().expect("direct scalar coefficient");
    assert_eq!(
        json!({
            "wavelength_m": observation["wavelength_m"],
            "gnb_spacing_m": observation["gnb_spacing_m"],
            "coefficient": observation["coefficient"],
        }),
        json!({
            "wavelength_m": 0.5,
            "gnb_spacing_m": {"horizontal":0.2,"vertical":0.35},
            "coefficient": {"real":re,"imaginary":im},
        }),
        "the array stage must keep its SI spacing and equal the standalone public core"
    );
}

#[test]
fn evaluates_the_reference_uma_los_attenuation() {
    let observation = StageCase::propagation_reference().complete();
    use aestra_core::Propagation;
    let expected = aestra_core::UmaLos::new(
        aestra_core::LosGeometry::new(aestra_core::LosDistance::Horizontal(35.0), 25.0, 1.5),
        aestra_core::Carrier::Gigahertz(3.5),
    )
    .attenuation_db()
    .expect("reference attenuation");
    assert_eq!(
        observation["path_loss_db"],
        json!(expected),
        "the ingredient stage must equal the standalone public core attenuation"
    );
}

#[test]
fn evaluates_the_reference_link_budget() {
    let observation = StageCase::budget_reference().complete();
    let observed: Vec<Option<f64>> = [
        "/propagation/path_loss_db",
        "/received_signal_dbm",
        "/noise_dbm",
        "/snr_db",
    ]
    .iter()
    .map(|path| observation.pointer(path).and_then(Value::as_f64))
    .collect();
    let expected: Vec<f64> = serde_json::from_value(StageCase::budget_reference_expectations())
        .expect("decimal expectations");
    assert!(
        observed
            .iter()
            .zip(&expected)
            .all(|(observed, expected)| observed
                .is_some_and(|observed| (observed - expected).abs() <= 1e-8)),
        "reference budget must meet the 1e-8 tolerance; expected {expected:?}, observed {observed:?}"
    );
}

#[test]
fn evaluates_the_reference_array_sweep_cut() {
    let observation = StageCase::array_sweep().complete();
    let powers: Vec<f64> = observation["rows"]
        .as_array()
        .expect("sweep rows")
        .iter()
        .map(|row| {
            row["gnb"]["array_power_gain"]
                .as_f64()
                .expect("array power")
        })
        .collect();
    let expected = [1.0, 2.0, 1.0];
    assert!(
        powers.len() == expected.len()
            && powers
                .iter()
                .zip(expected)
                .all(|(actual, expected)| (actual - expected).abs() <= 1e-9),
        "expected ordered powers {expected:?}, observed {powers:?}; tolerance 1e-9 linear"
    );
}

#[test]
fn evaluates_the_reference_distance_sweep() {
    let observation = StageCase::distance_reference().complete();
    let fixture: Value = serde_json::from_str(include_str!(
        "../../../../docs/science/reference/distance/independent.json"
    ))
    .expect("independent distance reference");
    let expected: f64 = fixture["rows"][0]["expected"]["path_loss_db"]
        .as_str()
        .expect("decimal reference")
        .parse()
        .expect("decimal reference parses");
    let rows = observation["rows"].as_array().expect("distance rows");
    let observed = rows
        .first()
        .and_then(|row| row["propagation"]["path_loss_db"].as_f64());
    assert!(
        rows.len() == 2 && observed.is_some_and(|observed| (observed - expected).abs() <= 1e-8),
        "two rows expected, first path loss {expected} within 1e-8; \
         observed {} rows and {observed:?}",
        rows.len(),
    );
}

#[test]
fn resolves_reference_array_panels_and_steering_defaults() {
    let snapshot = StageCase::array_defaults().resolve();
    assert_eq!(
        json!({
            "gnb_panel": snapshot["gnb"]["panel"],
            "ue_steering": snapshot["ue"]["steering"],
        }),
        json!({
            "gnb_panel":{"rows":4,"columns":4,"horizontal_spacing_wavelengths":0.5,"vertical_spacing_wavelengths":0.5},
            "ue_steering":{"mode":"local-boresight"},
        }),
        "the reference panels and independent receiver steering must resolve"
    );
}

#[test]
fn resolves_endpoint_identity_and_matched_polarization_defaults() {
    let snapshot = StageCase::endpoints_defaults().resolve();
    assert_eq!(
        json!({
            "model": snapshot["model"],
            "polarization": snapshot["polarization"],
        }),
        json!({
            "model":{"id":"3gpp-element","revision":"tr38901-19.1.0-orientation-v1"},
            "polarization":"matched-single",
        }),
        "endpoint resolution must pin the orientation revision and matched polarization"
    );
}

macro_rules! assert_stage_identity {
    ($name:ident, $case:expr, $kind:expr, $model:expr) => {
        #[test]
        fn $name() {
            let case: StageCase = $case;
            let snapshot = case.resolve();
            let provenance = case.provenance();
            assert_eq!(
                json!({
                    "kind": snapshot["kind"],
                    "model_id": snapshot["model"]["id"],
                    "provenance_model_id": provenance["model_id"],
                    "engine_recorded": provenance["engine_version"]
                        .as_str()
                        .is_some_and(|version| !version.is_empty()),
                }),
                json!({
                    "kind": $kind,
                    "model_id": $model,
                    "provenance_model_id": $model,
                    "engine_recorded": true,
                }),
                "the stage must resolve its kind and trace its provenance"
            );
        }
    };
}

assert_stage_identity!(
    resolves_the_element_stage_identity,
    StageCase::element_reference(),
    "antenna.element.evaluate",
    "3gpp-element"
);
assert_stage_identity!(
    resolves_the_endpoint_stage_identity,
    StageCase::endpoints_compound(),
    "antenna.endpoints.evaluate",
    "3gpp-element"
);
assert_stage_identity!(
    resolves_the_array_stage_identity,
    StageCase::array_defaults(),
    "antenna.array.evaluate",
    "3gpp-array"
);
assert_stage_identity!(
    resolves_the_array_sweep_stage_identity,
    StageCase::array_sweep(),
    "antenna.array.sweep",
    "3gpp-array"
);
assert_stage_identity!(
    resolves_the_propagation_stage_identity,
    StageCase::propagation_reference(),
    "propagation.uma-los.evaluate",
    "3gpp-uma-los"
);
assert_stage_identity!(
    resolves_the_budget_stage_identity,
    StageCase::budget_reference(),
    "link.uma-los.evaluate",
    "uma-los-link-budget"
);
assert_stage_identity!(
    resolves_the_distance_stage_identity,
    StageCase::distance_reference(),
    "link.uma-los.sweep",
    "uma-los-link-budget"
);

#[test]
fn converts_propagation_wire_variants_without_changing_attenuation() {
    let hertz = StageCase::propagation_hertz().complete();
    let spatial = StageCase::propagation_spatial().complete();
    let horizontal = StageCase::propagation_reference().complete();
    assert_eq!(
        json!({
            "hertz_path_loss_db": hertz["path_loss_db"],
            "spatial_path_loss_db": spatial["path_loss_db"],
        }),
        json!({
            "hertz_path_loss_db": horizontal["path_loss_db"],
            "spatial_path_loss_db": horizontal["path_loss_db"],
        }),
        "hertz and spatial wires must evaluate to the reference attenuation"
    );
}

#[test]
fn rejects_invalid_sweep_options() {
    let outcomes = json!([
        StageCase::array_sweep()
            .with("/grid/convention", json!("unknown-grid"))
            .rejection(),
        StageCase::array_sweep()
            .with("/polarization", json!("cross"))
            .rejection(),
        StageCase::array_sweep()
            .with("/grid/resolved_directions_deg", json!([[90.0, -30.0]]))
            .rejection(),
        StageCase::array_sweep()
            .with("/grid/azimuth/samples", json!(256))
            .with(
                "/gnb/panel",
                json!({"rows":4,"columns":4,
                "horizontal_spacing_wavelengths":0.5,"vertical_spacing_wavelengths":0.5})
            )
            .with(
                "/ue/panel",
                json!({"rows":8,"columns":8,
                "horizontal_spacing_wavelengths":0.5,"vertical_spacing_wavelengths":0.5})
            )
            .rejection(),
    ]);
    assert_eq!(
        outcomes,
        json!([
            "inconsistent resolved angular grid",
            "supported polarization: matched-single",
            "inconsistent resolved angular grid",
            "sweep exceeds 65536 direct-path phase entries",
        ]),
        "every invalid sweep option must keep its admission contract message"
    );
}

#[test]
fn rejects_unsupported_ingredient_models() {
    let outcomes = json!([
        StageCase::element_reference()
            .with("/model/id", json!("other"))
            .rejection(),
        StageCase::element_reference()
            .with("/schema_version", json!(2))
            .rejection(),
        StageCase::endpoints_defaults()
            .with("/polarization", json!("cross"))
            .rejection(),
        StageCase::propagation_reference()
            .with("/model/id", json!("other"))
            .rejection(),
        StageCase::budget_wrong_model().rejection(),
        StageCase::distance_wrong_model().rejection(),
    ]);
    assert_eq!(
        outcomes,
        json!([
            "unsupported model/revision for selected workload",
            "supported schema_version: 1",
            "supported polarization: matched-single",
            "unsupported model/revision for selected workload",
            "unsupported model/revision for selected workload",
            "unsupported model/revision for selected workload",
        ]),
        "every unsupported ingredient input must keep its admission contract message"
    );
}

#[test]
fn rejects_unknown_ingredient_kinds_at_decode() {
    let decoded = serde_json::from_value::<Configuration>(json!({"schema_version":1,
        "kind":"antenna.element.sweep","model":{"id":"3gpp-element"},
        "direction":{"zenith_deg":90,"azimuth_deg":0}}));
    assert!(
        decoded.is_err(),
        "an unknown ingredient kind must fail wire decode, not evaluation"
    );
}

#[test]
fn cooperates_at_the_sweep_point_boundaries() {
    let sweep = StageCase::array_sweep();
    assert_eq!(
        json!({
            "refused_first": sweep.verdict(&CancelAfter::new(0)),
            "permitted": sweep.verdict(&Permit),
            "refused_final": StageCase::array_sweep_excluded().verdict(&CancelAfter::new(3)),
            "excluded_end_completes": StageCase::array_sweep_excluded().verdict(&Permit),
        }),
        json!({
            "refused_first": "cancelled",
            "permitted": "complete",
            "refused_final": "cancelled",
            "excluded_end_completes": "complete",
        }),
        "the sweep must cooperate at each point boundary and honor its end conventions"
    );
}

#[test]
fn validates_distance_options_and_cancels_at_its_boundaries() {
    let distance = StageCase::distance_reference();
    assert_eq!(
        json!({
            "convention": distance
                .with("/grid/convention", json!("unknown-grid"))
                .rejection(),
            "polarization": distance
                .with("/polarization", json!("cross"))
                .rejection(),
            "refused_first": distance.verdict(&CancelAfter::new(0)),
            "refused_final": distance.verdict(&CancelAfter::new(2)),
        }),
        json!({
            "convention": "inconsistent resolved distance grid",
            "polarization": "supported polarization: matched-single",
            "refused_first": "cancelled",
            "refused_final": "cancelled",
        }),
        "the distance stage must keep its validation contracts and cooperate"
    );
}

/// The preserved ingredient stages retain their typed failure surfaces: an
/// out-of-range element direction and an unsupported receiver height keep
/// their original causes through the evaluation boundary.
#[test]
fn classifies_ingredient_stage_failures_with_their_original_cause() {
    let element = StageCase::element_reference()
        .with("/direction/zenith_deg", json!(-1.0))
        .failure();
    let propagation = StageCase::propagation_tall_receiver().failure();
    assert_eq!(
        json!({
            "element": {
                "existing": matches!(element, EvaluationFailure::Existing(_)),
                "names_field": element.to_string().contains("zenith_deg"),
                "has_source": std::error::Error::source(&element).is_some(),
            },
            "propagation": {
                "propagation": matches!(propagation, EvaluationFailure::Propagation(_)),
                "names_field": propagation.to_string().contains("ut_height_m"),
            },
        }),
        json!({
            "element": {"existing": true, "names_field": true, "has_source": true},
            "propagation": {"propagation": true, "names_field": true},
        }),
        "the ingredient failures must keep their typed causes and field names"
    );
}

#[test]
fn rejects_a_timeline_wire_at_the_scalar_workload_boundary() {
    let verdict = StageCase::timeline_wire().verdict(&Permit);
    assert!(
        verdict.contains("server-owned scenario identity"),
        "the scalar workload boundary must reject a timeline wire defensively; observed {verdict}"
    );
}
