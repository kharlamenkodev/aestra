use super::support::endpoints::{EndpointCase, EndpointObservation};
use serde_json::{Value, json};
use sls_core::{
    Antenna, ArrayLink, ArrayResponse, Orientation, Panel, Parameters, PositionedArray, Steering,
};

struct Input {
    dimensions: [[u32; 2]; 2],
    carrier: f64,
}
impl Input {
    fn new(dimensions: [[u32; 2]; 2], carrier: f64) -> Self {
        Self {
            dimensions,
            carrier,
        }
    }
    fn configuration(&self) -> Value {
        json!({"schema_version":1,"kind":"antenna.array.evaluate","model":{"id":"3gpp-array"},
            "carrier_hz":self.carrier,"gnb":{"position_m":[0,0,0],
                "orientation":{"bearing_deg":30,"downtilt_deg":30,"slant_deg":30},
                "panel":{"rows":self.dimensions[0][0],"columns":self.dimensions[0][1],"horizontal_spacing_wavelengths":0.4,"vertical_spacing_wavelengths":0.7}},
            "ue":{"position_m":[100,30,10],"steering":{"mode":"geometric"},
                "orientation":{"bearing_deg":150,"downtilt_deg":10,"slant_deg":-20},
                "panel":{"rows":self.dimensions[1][0],"columns":self.dimensions[1][1],"horizontal_spacing_wavelengths":0.8,"vertical_spacing_wavelengths":0.3}}})
    }
    fn core(&self) -> ArrayLink {
        ArrayLink::new(
            self.carrier,
            PositionedArray::new(
                [0.0; 3],
                Antenna::new(
                    Orientation::new(30.0, 30.0, 30.0),
                    Parameters::new(65.0, 65.0, 8.0, 30.0, 30.0),
                ),
                Panel::new(self.dimensions[0][0], self.dimensions[0][1], 0.4, 0.7),
                Steering::Geometric,
            ),
            PositionedArray::new(
                [100.0, 30.0, 10.0],
                Antenna::new(
                    Orientation::new(150.0, 10.0, -20.0),
                    Parameters::new(65.0, 65.0, 8.0, 30.0, 30.0),
                ),
                Panel::new(self.dimensions[1][0], self.dimensions[1][1], 0.8, 0.3),
                Steering::Geometric,
            ),
        )
    }
}
macro_rules! assert_core_equivalent {
    ($case:expr,$path:expr,$expected:expr) => {{
        let input = $case;
        let expected = $expected(&input);
        let result = EndpointCase::new(input.configuration())
            .result()
            .expect("complete real array HTTP job");
        let actual = result["observation"]
            .pointer($path)
            .expect("array observation field missing");
        assert_eq!(
            *actual, expected,
            "HTTP array field {} must match standalone public core; result {result}",
            $path
        );
    }};
}
#[test]
fn returns_core_array_factors_through_http() {
    assert_core_equivalent!(
        Input::new([[4, 4], [2, 3]], 3.5e9),
        "/gnb/array_factor",
        Input::factor
    );
}
#[test]
fn returns_core_direct_path_phases_through_http() {
    assert_core_equivalent!(
        Input::new([[2, 3], [3, 2]], 599584916.0),
        "/direct_path_phases_rad",
        Input::phases
    );
}
#[test]
fn returns_core_antenna_coefficient_through_http() {
    assert_core_equivalent!(
        Input::new([[1, 1], [1, 1]], 100e9),
        "/coefficient",
        Input::coefficient
    );
}
#[test]
fn freezes_complete_panel_dimensions_and_spacing() {
    assert_eq!(
        EndpointCase::new(Input::new([[2, 3], [3, 2]], 3.5e9).configuration())
            .result()
            .expect("retrieve resolved arrays")["configuration"]["ue"]["panel"],
        json!({"rows":3,"columns":2,"horizontal_spacing_wavelengths":0.8,"vertical_spacing_wavelengths":0.3}),
        "receive panel must retain its own dimensions and spacing"
    );
}
#[test]
fn resolves_reference_transmit_panel_defaults() {
    assert_eq!(EndpointCase::new(json!({"schema_version":1,"kind":"antenna.array.evaluate","model":{"id":"3gpp-array"},"carrier_hz":3.5e9,"gnb":{"position_m":[0,0,0]},"ue":{"position_m":[100,0,0]}})).result().expect("resolve reference panels")["configuration"]["gnb"]["panel"],json!({"rows":4,"columns":4,"horizontal_spacing_wavelengths":0.5,"vertical_spacing_wavelengths":0.5}),"reference gNodeB must resolve to 4x4 half-wave panel");
}
#[test]
fn resolves_reference_receiver_without_automatic_steering() {
    assert_eq!(EndpointCase::new(json!({"schema_version":1,"kind":"antenna.array.evaluate","model":{"id":"3gpp-array"},"carrier_hz":3.5e9,"gnb":{"position_m":[0,0,0]},"ue":{"position_m":[100,0,0]}})).result().expect("resolve receiver steering")["configuration"]["ue"]["steering"],json!({"mode":"local-boresight"}),"default UE combining must remain independent of link geometry");
}
#[test]
fn records_the_array_phase_convention() {
    assert_eq!(
        EndpointCase::new(Input::new([[2, 2], [1, 1]], 3.5e9).configuration())
            .result()
            .expect("retrieve phase provenance")["provenance"]["phase_convention"],
        "positive-time-negative-distance-v1",
        "phase must retain its reproducible convention"
    );
}
#[test]
fn resolves_wavelength_dependent_physical_spacing() {
    assert_eq!(
        EndpointCase::new(Input::new([[2, 2], [1, 1]], 599584916.0).configuration())
            .result()
            .expect("retrieve physical spacing")["observation"]["gnb_spacing_m"],
        json!({"horizontal":0.2,"vertical":0.35}),
        "spacing must use SI wavelength rather than a fixed reference carrier"
    );
}

struct ChangedInput {
    field: &'static str,
    value: Value,
}
impl ChangedInput {
    fn new(field: &'static str, value: Value) -> Self {
        Self { field, value }
    }
    fn configuration(&self) -> Value {
        let mut input = Input::new([[2, 2], [1, 1]], 3.5e9).configuration();
        *input
            .pointer_mut(self.field)
            .expect("fixture field must exist") = self.value.clone();
        input
    }
}
macro_rules! rejects_admission {
    ($name:ident,$field:expr,$value:expr) => {
        #[test]
        fn $name() {
            assert_eq!(
                EndpointCase::new(ChangedInput::new($field, $value).configuration())
                    .admission()
                    .expect("inspect rejected array submission")
                    .0,
                422,
                "malformed or unsupported arrays must fail before admission"
            );
        }
    };
}
rejects_admission!(
    rejects_unsupported_array_model,
    "/model/id",
    json!("3gpp-element")
);
rejects_admission!(
    rejects_unsupported_array_schema,
    "/schema_version",
    json!(2)
);
rejects_admission!(
    rejects_fractional_panel_dimensions,
    "/gnb/panel/rows",
    json!(1.5)
);
rejects_admission!(
    rejects_negative_panel_dimensions,
    "/ue/panel/columns",
    json!(-1)
);
rejects_admission!(
    rejects_nonfinite_array_wire_coordinates,
    "/gnb/position_m",
    json!([null, 0, 0])
);
rejects_admission!(
    rejects_unknown_array_steering_modes,
    "/ue/steering",
    json!({"mode":"automatic"})
);
rejects_admission!(
    rejects_incomplete_explicit_array_steering,
    "/ue/steering",
    json!({"mode":"global-direction","zenith_deg":90})
);
rejects_admission!(
    rejects_array_steering_with_unrelated_angles,
    "/ue/steering",
    json!({"mode":"geometric","zenith_deg":90})
);
rejects_admission!(
    rejects_unsupported_array_revision,
    "/model",
    json!({"id":"3gpp-array","revision":"future"})
);
macro_rules! rejects_execution {
    ($name:ident,$field:expr,$value:expr,$output:expr,$expected:expr) => {
        #[test]
        fn $name() {
            assert_eq!(
                EndpointCase::new(ChangedInput::new($field, $value).configuration())
                    .terminal()
                    .expect("inspect invalid numerical array")
                    .pointer($output),
                $expected,
                "invalid array geometry must preserve structured failure without invented response"
            );
        }
    };
}
rejects_execution!(
    reports_array_numerical_failure_code,
    "/carrier_hz",
    json!(0),
    "/error/code",
    Some(&json!("invalid_array_input"))
);
rejects_execution!(
    marks_invalid_array_jobs_failed,
    "/gnb/panel/rows",
    json!(0),
    "/state",
    Some(&json!("failed"))
);
rejects_execution!(
    omits_numerical_results_for_invalid_arrays,
    "/ue/position_m",
    json!([0, 0, 0]),
    "/result",
    None
);
#[test]
fn admits_matched_scalar_array_polarization_only() {
    assert_eq!(EndpointCase::new(json!({"schema_version":1,"kind":"antenna.array.evaluate","model":{"id":"3gpp-array"},"carrier_hz":3.5e9,"gnb":{"position_m":[0,0,0]},"ue":{"position_m":[100,0,0]},"polarization":"cross"})).admission().expect("reject unsupported polarization").0,422,"array polarization must not imply an unsupported field model");
}
macro_rules! assert_explicit_steering {
    ($input:expr) => {{
        let result=EndpointCase::new($input).result().expect("evaluate explicit steering");
        assert_eq!(result["configuration"]["ue"]["steering"],
            json!({"mode":"global-direction","zenith_deg":90.0,"azimuth_deg":180.0}),
            "explicit global steering angles must survive resolution");
    }};
}
#[test]
fn evaluates_explicit_global_array_steering() {
    assert_explicit_steering!(
        ChangedInput::new(
            "/ue/steering",
            json!({"mode":"global-direction","zenith_deg":90,"azimuth_deg":180})
        )
        .configuration()
    );
}

struct Replay {
    input: Input,
    field: &'static str,
}
impl Replay {
    fn new(input: Input, field: &'static str) -> Self {
        Self { input, field }
    }
    fn observation(&self) -> Result<[Value; 2], sls_server::Failure> {
        let original = EndpointCase::new(self.input.configuration()).result()?;
        let repeated = EndpointCase::new(original["configuration"].clone()).result()?;
        Ok([original[self.field].clone(), repeated[self.field].clone()])
    }
}
macro_rules! assert_replay {
    ($field:expr) => {{
        let [original, repeated] = Replay::new(Input::new([[2, 3], [3, 2]], 3.5e9), $field)
            .observation()
            .expect("replay fully resolved array configuration");
        assert_eq!(
            repeated, original,
            "replaying a frozen array must preserve {}",
            $field
        );
    }};
}
#[test]
fn preserves_resolved_array_configuration_on_replay() {
    assert_replay!("configuration");
}
#[test]
fn preserves_array_model_provenance_on_replay() {
    assert_replay!("provenance");
}
#[test]
fn reproduces_array_observations_from_the_resolved_snapshot() {
    assert_replay!("observation");
}

trait CoreObservation {
    fn factor(&self) -> Value;
    fn phases(&self) -> Value;
    fn coefficient(&self) -> Value;
}
impl CoreObservation for Input {
    fn factor(&self) -> Value {
        let [real, imaginary] = self.core().array_factors().expect("evaluate public core")[0];
        json!({"real":real,"imaginary":imaginary})
    }
    fn phases(&self) -> Value {
        json!(
            self.core()
                .direct_path_phases()
                .expect("evaluate public core")
        )
    }
    fn coefficient(&self) -> Value {
        let [real, imaginary] = self.core().coefficient().expect("evaluate public core");
        json!({"real":real,"imaginary":imaginary})
    }
}
