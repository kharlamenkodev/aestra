use super::{
    AdmissionError, ElementParameters, Endpoint, EndpointPattern, EndpointPatternResponse,
    Evaluation, Model, Orientation, Pattern, PatternResponse,
};
use crate::workload::ScalarObservation;
use aestra_core::{
    ArrayLink, ArrayResponse, Direction, InputValidity, Panel, PositionedArray, Steering,
    SweepEndpoint,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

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
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct ArrayAntenna {
    orientation: Option<Orientation>,
    element_parameters: Option<ElementParameters>,
    panel: Option<PanelInput>,
    steering: Option<SteeringInput>,
}
impl ArrayEndpoint {
    fn antenna(&self) -> ArrayAntenna {
        ArrayAntenna {
            orientation: self.orientation.clone(),
            element_parameters: self.element_parameters.clone(),
            panel: self.panel.clone(),
            steering: self.steering.clone(),
        }
    }
    fn resolved(&self, dimension: u32, steering: &SteeringInput) -> Value {
        let mut endpoint = ArrayPattern::new(self.antenna(), dimension, steering).resolved();
        endpoint["position_m"] = json!(self.position_m);
        endpoint
    }
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(in crate::workload) struct PanelInput {
    rows: u32,
    columns: u32,
    horizontal_spacing_wavelengths: f64,
    vertical_spacing_wavelengths: f64,
}
impl PanelInput {
    /// The offending nonfinite spacing and its field, if either authored
    /// spacing is not a finite number.
    pub(in crate::workload) fn nonfinite_spacing(&self) -> Option<(&'static str, f64)> {
        if !self.horizontal_spacing_wavelengths.is_finite() {
            return Some((
                "horizontal_spacing_wavelengths",
                self.horizontal_spacing_wavelengths,
            ));
        }
        if !self.vertical_spacing_wavelengths.is_finite() {
            return Some((
                "vertical_spacing_wavelengths",
                self.vertical_spacing_wavelengths,
            ));
        }
        None
    }
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(tag = "mode", rename_all = "kebab-case", deny_unknown_fields)]
pub(in crate::workload) enum SteeringInput {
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
            "gnb":self.input.gnb.resolved(4,&SteeringInput::Geometric {}),
            "ue":self.input.ue.resolved(1,&SteeringInput::LocalBoresight {})}))
    }

    fn provenance(&self) -> Result<Value, crate::Failure> {
        Ok(ArrayReference::new("tr38901-19.1.0-array-v1").provenance())
    }
}
struct ArrayReference {
    revision: &'static str,
}
impl ArrayReference {
    fn new(revision: &'static str) -> Self {
        Self { revision }
    }
    fn provenance(&self) -> Value {
        json!({"engine_version":env!("CARGO_PKG_VERSION"),"model_id":"3gpp-array",
            "model_revision":self.revision,
            "coordinate_convention":"right-handed-intrinsic-zyx-v1",
            "array_convention":"centered-yz-row-major-unit-norm-v1",
            "phase_convention":"positive-time-negative-distance-v1",
            "speed_of_light_m_per_s":299792458,
            "references":[{"document":"3GPP TR 38.901","version":"19.1.0","release":19,
            "clauses":["7.1.1–7.1.3","7.3.0 Figure 7.3-1 Table 7.3-1","7.3.1 equation (7.3-1)","7.5 equation (7.5-29)"],"role":"baseline"}]})
    }
}

pub(in crate::workload) struct ArrayPattern<'a> {
    input: ArrayAntenna,
    dimension: u32,
    default_steering: &'a SteeringInput,
}
impl<'a> ArrayPattern<'a> {
    fn new(input: ArrayAntenna, dimension: u32, default_steering: &'a SteeringInput) -> Self {
        Self {
            input,
            dimension,
            default_steering,
        }
    }
    pub(in crate::workload) fn from_parts(
        orientation: Option<Orientation>,
        element_parameters: Option<ElementParameters>,
        panel: Option<PanelInput>,
        dimension: u32,
        default_steering: &'a SteeringInput,
    ) -> Self {
        Self::new(
            ArrayAntenna {
                orientation,
                element_parameters,
                panel,
                steering: None,
            },
            dimension,
            default_steering,
        )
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
    fn components(&self) -> (aestra_core::Antenna, Panel, Steering) {
        let p = self.dimensions();
        let steering = match self.steering() {
            SteeringInput::Geometric {} => Steering::Geometric,
            SteeringInput::LocalBoresight {} => Steering::LocalBoresight,
            SteeringInput::GlobalDirection {
                zenith_deg,
                azimuth_deg,
            } => Steering::GlobalDirection(Direction::new(*zenith_deg, *azimuth_deg)),
        };
        (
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
    pub(in crate::workload) fn core(&self, position: [f64; 3]) -> PositionedArray {
        let (antenna, panel, steering) = self.components();
        PositionedArray::new(position, antenna, panel, steering)
    }
    /// The panel configuration validity of this endpoint.
    pub(in crate::workload) fn panel_validity(&self) -> Result<(), aestra_core::InvalidInput> {
        let (_, panel, _) = self.components();
        panel.validity()
    }
    /// The element-parameter configuration validity of this endpoint.
    pub(in crate::workload) fn element_validity(&self) -> Result<(), aestra_core::InvalidInput> {
        Pattern::new(self.input.element_parameters.as_ref())
            .core()
            .validity()
    }
    fn sweep_endpoint(&self) -> SweepEndpoint {
        let (antenna, panel, steering) = self.components();
        SweepEndpoint::new(antenna, panel, steering)
    }
    fn resolved(&self) -> Value {
        let mut endpoint = EndpointPattern::new(&self.endpoint()).resolved();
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

mod sweep;
pub(super) use sweep::{SweepInput, SweepWorkload};

mod budget;
pub(super) use budget::{BudgetInput, BudgetWorkload, DistanceInput, DistanceWorkload};
pub(in crate::workload) use budget::{
    BudgetReference, JsonBudget, ResolvedTimelineRadio, TimelineRadio, TimelineRadioFiniteness,
    TimelineRadioInput,
};

impl ScalarObservation for ArrayWorkload<'_> {
    fn observation(&self) -> Result<Value, crate::workload::EvaluationFailure> {
        let gnb = ArrayPattern::new(self.input.gnb.antenna(), 4, &SteeringInput::Geometric {});
        let ue = ArrayPattern::new(
            self.input.ue.antenna(),
            1,
            &SteeringInput::LocalBoresight {},
        );
        let link = ArrayLink::new(
            self.input.carrier_hz,
            gnb.core(self.input.gnb.position_m),
            ue.core(self.input.ue.position_m),
        );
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
}
