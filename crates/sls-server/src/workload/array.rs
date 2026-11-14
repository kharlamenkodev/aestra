use super::{
    AdmissionError, ElementParameters, Endpoint, EndpointPattern, EndpointPatternResponse,
    Evaluation, Model, Orientation,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sls_core::{
    ArrayLink, ArrayResponse, Direction, InvalidInput, Panel, PositionedArray, Steering,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ArrayInput {
    pub(super) schema_version: u32,
    pub(super) model: Model,
    carrier_hz: f64,
    gnb: ArrayEndpoint,
    ue: ArrayEndpoint,
    polarization: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ArrayEndpoint {
    position_m: [f64; 3],
    orientation: Option<Orientation>,
    element_parameters: Option<ElementParameters>,
    panel: Option<PanelInput>,
    steering: Option<SteeringInput>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct PanelInput {
    rows: u32,
    columns: u32,
    horizontal_spacing_wavelengths: f64,
    vertical_spacing_wavelengths: f64,
}
#[derive(Deserialize, Serialize)]
#[serde(tag = "mode", rename_all = "kebab-case", deny_unknown_fields)]
enum SteeringInput {
    Geometric {},
    LocalBoresight {},
    GlobalDirection { zenith_deg: f64, azimuth_deg: f64 },
}

pub(super) struct ArrayWorkload<'a> {
    input: &'a ArrayInput,
}
impl<'a> ArrayWorkload<'a> {
    pub(super) fn new(input: &'a ArrayInput) -> Self {
        Self { input }
    }
}
impl Evaluation for ArrayWorkload<'_> {
    fn resolved(&self) -> Result<Value, AdmissionError> {
        if self
            .input
            .polarization
            .as_deref()
            .is_some_and(|p| p != "matched-single")
        {
            return Err(AdmissionError::Unsupported(
                "supported polarization: matched-single",
            ));
        }
        Ok(json!({"schema_version":1,"kind":"antenna.array.evaluate",
            "model":{"id":"3gpp-array","revision":"tr38901-19.1.0-array-v1"},
            "carrier_hz":self.input.carrier_hz,"polarization":"matched-single",
            "gnb":ArrayPattern::new(&self.input.gnb,4,&SteeringInput::Geometric {}).resolved(),
            "ue":ArrayPattern::new(&self.input.ue,1,&SteeringInput::LocalBoresight {}).resolved()}))
    }
    fn observation(&self) -> Result<Value, InvalidInput> {
        let gnb = ArrayPattern::new(&self.input.gnb, 4, &SteeringInput::Geometric {});
        let ue = ArrayPattern::new(&self.input.ue, 1, &SteeringInput::LocalBoresight {});
        let link = ArrayLink::new(self.input.carrier_hz, gnb.core(), ue.core());
        let [gt, gr] = link.element_observations()?;
        let [at, ar] = link.array_factors()?;
        let [re, im] = link.coefficient()?;
        let phases = link.direct_path_phases()?;
        let wavelength = 299792458.0 / self.input.carrier_hz;
        Ok(
            json!({"gnb":ArrayObservation::new(gt,at).json(),"ue":ArrayObservation::new(gr,ar).json(),
            "wavelength_m":wavelength,
            "gnb_spacing_m":gnb.spacing(wavelength),"ue_spacing_m":ue.spacing(wavelength),
            "direct_path_phases_rad":phases,"coefficient":{"real":re,"imaginary":im}}),
        )
    }
    fn provenance(&self) -> Value {
        json!({"engine_version":env!("CARGO_PKG_VERSION"),"model_id":"3gpp-array",
            "model_revision":"tr38901-19.1.0-array-v1",
            "coordinate_convention":"right-handed-intrinsic-zyx-v1",
            "array_convention":"centered-yz-row-major-unit-norm-v1",
            "phase_convention":"positive-time-negative-distance-v1",
            "speed_of_light_m_per_s":299792458,
            "references":[{"document":"3GPP TR 38.901","version":"19.1.0","release":19,
            "clauses":["7.1.1–7.1.3","7.3.0 Figure 7.3-1 Table 7.3-1","7.3.1 equation (7.3-1)","7.5 equation (7.5-29)"],"role":"baseline"}]})
    }
}

struct ArrayPattern<'a> {
    input: &'a ArrayEndpoint,
    dimension: u32,
    default_steering: &'a SteeringInput,
}
impl<'a> ArrayPattern<'a> {
    fn new(input: &'a ArrayEndpoint, dimension: u32, default_steering: &'a SteeringInput) -> Self {
        Self {
            input,
            dimension,
            default_steering,
        }
    }
    fn endpoint(&self) -> Endpoint {
        Endpoint {
            orientation: self.input.orientation.clone(),
            element_parameters: self.input.element_parameters.clone(),
        }
    }
    fn dimensions(&self) -> PanelInput {
        match &self.input.panel {
            Some(p) => PanelInput {
                rows: p.rows,
                columns: p.columns,
                horizontal_spacing_wavelengths: p.horizontal_spacing_wavelengths,
                vertical_spacing_wavelengths: p.vertical_spacing_wavelengths,
            },
            None => PanelInput {
                rows: self.dimension,
                columns: self.dimension,
                horizontal_spacing_wavelengths: 0.5,
                vertical_spacing_wavelengths: 0.5,
            },
        }
    }
    fn steering(&self) -> &SteeringInput {
        self.input
            .steering
            .as_ref()
            .unwrap_or(self.default_steering)
    }
    fn core(&self) -> PositionedArray {
        let p = self.dimensions();
        let steering = match self.steering() {
            SteeringInput::Geometric {} => Steering::Geometric,
            SteeringInput::LocalBoresight {} => Steering::LocalBoresight,
            SteeringInput::GlobalDirection {
                zenith_deg,
                azimuth_deg,
            } => Steering::GlobalDirection(Direction::new(*zenith_deg, *azimuth_deg)),
        };
        PositionedArray::new(
            self.input.position_m,
            EndpointPattern::new(&self.endpoint()).antenna(),
            Panel::new(
                p.rows,
                p.columns,
                p.horizontal_spacing_wavelengths,
                p.vertical_spacing_wavelengths,
            ),
            steering,
        )
    }
    fn resolved(&self) -> Value {
        let mut endpoint = EndpointPattern::new(&self.endpoint()).resolved();
        endpoint["position_m"] = json!(self.input.position_m);
        endpoint["panel"] = json!(self.dimensions());
        endpoint["steering"] = json!(self.steering());
        endpoint
    }
    fn spacing(&self, wavelength: f64) -> Value {
        let p = self.dimensions();
        json!({"horizontal":p.horizontal_spacing_wavelengths*wavelength,"vertical":p.vertical_spacing_wavelengths*wavelength})
    }
}

struct ArrayObservation {
    element: [f64; 3],
    factor: [f64; 2],
}
impl ArrayObservation {
    fn new(element: [f64; 3], factor: [f64; 2]) -> Self {
        Self { element, factor }
    }
    fn json(&self) -> Value {
        let [theta, phi, gain] = self.element;
        let [re, im] = self.factor;
        json!({"element":{"zenith_deg":theta,"azimuth_deg":phi,"gain_dbi":gain},
            "array_factor":{"real":re,"imaginary":im},"array_power_gain":re*re+im*im})
    }
}
