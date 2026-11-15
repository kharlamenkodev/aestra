mod array;
mod propagation;
use crate::jobs::AdmissionError;
use array::{
    ArrayInput, ArrayWorkload, BudgetInput, BudgetWorkload, DistanceInput, DistanceWorkload,
    SweepInput, SweepWorkload,
};
use propagation::{LosInput, LosWorkload};
use serde::Deserialize;
use serde_json::{Value, json};
use sls_core::{
    Antenna, Direction as Ray, Element, EndpointResponse, Orientation as Rotation, OrientedLink,
    Parameters, Response,
};

#[derive(Deserialize)]
#[serde(tag = "kind")]
pub(crate) enum Configuration {
    #[serde(rename = "link.uma-los.sweep")]
    Distance(DistanceInput),
    #[serde(rename = "link.uma-los.evaluate")]
    Budget(BudgetInput),
    #[serde(rename = "propagation.uma-los.evaluate")]
    Los(LosInput),
    #[serde(rename = "antenna.element.evaluate")]
    Element(ElementInput),
    #[serde(rename = "antenna.endpoints.evaluate")]
    Endpoints(EndpointInput),
    #[serde(rename = "antenna.array.evaluate")]
    Array(ArrayInput),
    #[serde(rename = "antenna.array.sweep")]
    Sweep(SweepInput),
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ElementInput {
    schema_version: u32,
    model: Model,
    direction: Direction,
    element_parameters: Option<ElementParameters>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EndpointInput {
    schema_version: u32,
    model: Model,
    direction: Direction,
    gnb: Endpoint,
    ue: Endpoint,
    polarization: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Model {
    id: String,
    revision: Option<String>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Direction {
    zenith_deg: f64,
    azimuth_deg: f64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Endpoint {
    orientation: Option<Orientation>,
    element_parameters: Option<ElementParameters>,
}
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Orientation {
    bearing_deg: f64,
    downtilt_deg: f64,
    slant_deg: f64,
}
#[derive(Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct ElementParameters {
    horizontal_3db_beamwidth_deg: f64,
    vertical_3db_beamwidth_deg: f64,
    peak_gain_dbi: f64,
    maximum_attenuation_db: f64,
    vertical_sidelobe_attenuation_db: f64,
}

pub(crate) trait Evaluation {
    fn resolved(&self) -> Result<Value, AdmissionError>;
    fn observation(&self) -> Result<Value, crate::workload::EvaluationFailure>;
    fn provenance(&self) -> Value;
}
pub(crate) struct Workload {
    input: Configuration,
}
impl Workload {
    pub(crate) fn new(input: Configuration) -> Self {
        Self { input }
    }

    fn selection(&self) -> (&Model, u32, &'static str, &'static str) {
        match &self.input {
            Configuration::Distance(input) => (
                &input.model,
                input.schema_version,
                "uma-los-link-budget",
                "uma-los-distance-v1",
            ),
            Configuration::Budget(input) => (
                &input.model,
                input.schema_version,
                "uma-los-link-budget",
                "uma-los-budget-v1",
            ),
            Configuration::Los(input) => (
                &input.model,
                input.schema_version,
                "3gpp-uma-los",
                "tr38901-19.1.0-uma-los-v1",
            ),
            Configuration::Sweep(input) => (
                &input.model,
                input.schema_version,
                "3gpp-array",
                "tr38901-19.1.0-array-v1",
            ),
            Configuration::Array(input) => (
                &input.model,
                input.schema_version,
                "3gpp-array",
                "tr38901-19.1.0-array-v1",
            ),
            Configuration::Element(input) => (
                &input.model,
                input.schema_version,
                "3gpp-element",
                "tr38901-19.1.0-v1",
            ),
            Configuration::Endpoints(input) => (
                &input.model,
                input.schema_version,
                "3gpp-element",
                "tr38901-19.1.0-orientation-v1",
            ),
        }
    }
}
impl Evaluation for Workload {
    fn resolved(&self) -> Result<Value, AdmissionError> {
        let (model, schema, id, revision) = self.selection();
        if schema != 1 {
            return Err(AdmissionError::Unsupported("supported schema_version: 1"));
        }
        if model.id != id
            || model
                .revision
                .as_deref()
                .is_some_and(|value| value != revision)
        {
            return Err(AdmissionError::Unsupported(
                "unsupported model/revision for selected workload",
            ));
        }
        let mut resolved = match &self.input {
            Configuration::Distance(input) => return DistanceWorkload::new(input).resolved(),
            Configuration::Budget(input) => return BudgetWorkload::new(input).resolved(),
            Configuration::Los(input) => return LosWorkload::new(input).resolved(),
            Configuration::Sweep(input) => return SweepWorkload::new(input).resolved(),
            Configuration::Array(input) => return ArrayWorkload::new(input).resolved(),
            Configuration::Element(input) => json!({"kind":"antenna.element.evaluate",
                "direction":{"zenith_deg":input.direction.zenith_deg,"azimuth_deg":input.direction.azimuth_deg},
                "element_parameters":Pattern::new(input.element_parameters.as_ref()).resolved()}),
            Configuration::Endpoints(input) => {
                if input
                    .polarization
                    .as_deref()
                    .is_some_and(|value| value != "matched-single")
                {
                    return Err(AdmissionError::Unsupported(
                        "supported polarization: matched-single",
                    ));
                }
                json!({"kind":"antenna.endpoints.evaluate","polarization":"matched-single",
                    "direction":{"zenith_deg":input.direction.zenith_deg,"azimuth_deg":input.direction.azimuth_deg},
                    "gnb":EndpointPattern::new(&input.gnb).resolved(),"ue":EndpointPattern::new(&input.ue).resolved()})
            }
        };
        resolved["schema_version"] = json!(1);
        resolved["model"] = json!({"id":"3gpp-element","revision":revision});
        Ok(resolved)
    }

    fn observation(&self) -> Result<Value, crate::workload::EvaluationFailure> {
        match &self.input {
            Configuration::Distance(input) => DistanceWorkload::new(input).observation(),
            Configuration::Budget(input) => BudgetWorkload::new(input).observation(),
            Configuration::Los(input) => LosWorkload::new(input).observation(),
            Configuration::Sweep(input) => SweepWorkload::new(input).observation(),
            Configuration::Array(input) => ArrayWorkload::new(input).observation(),
            Configuration::Element(input) => Ok(json!({
                "gain_dbi":Element::new(input.direction.zenith_deg,input.direction.azimuth_deg,Pattern::new(input.element_parameters.as_ref()).core()).gain_dbi()?,
                "zenith_deg":input.direction.zenith_deg,"azimuth_deg":input.direction.azimuth_deg})),
            Configuration::Endpoints(input) => {
                let [gnb, ue] = OrientedLink::new(
                    Ray::new(input.direction.zenith_deg, input.direction.azimuth_deg),
                    EndpointPattern::new(&input.gnb).antenna(),
                    EndpointPattern::new(&input.ue).antenna(),
                )
                .observations()?;
                Ok(
                    json!({"gnb":{"zenith_deg":gnb[0],"azimuth_deg":gnb[1],"gain_dbi":gnb[2]},
                    "ue":{"zenith_deg":ue[0],"azimuth_deg":ue[1],"gain_dbi":ue[2]},
                    "global_direction":{"zenith_deg":input.direction.zenith_deg,"azimuth_deg":input.direction.azimuth_deg},
                    "gnb_global_look_direction":{"zenith_deg":input.direction.zenith_deg,"azimuth_deg":input.direction.azimuth_deg},
                    "ue_global_look_direction":{"zenith_deg":180.0-input.direction.zenith_deg,
                        "azimuth_deg":if input.direction.azimuth_deg >= 0.0 { input.direction.azimuth_deg-180.0 } else { input.direction.azimuth_deg+180.0 }}}),
                )
            }
        }
    }

    fn provenance(&self) -> Value {
        if let Configuration::Distance(input) = &self.input {
            return DistanceWorkload::new(input).provenance();
        }
        if let Configuration::Budget(input) = &self.input {
            return BudgetWorkload::new(input).provenance();
        }
        if let Configuration::Los(input) = &self.input {
            return LosWorkload::new(input).provenance();
        }
        if let Configuration::Sweep(input) = &self.input {
            return SweepWorkload::new(input).provenance();
        }
        if let Configuration::Array(input) = &self.input {
            return ArrayWorkload::new(input).provenance();
        }
        let mut provenance = json!({"engine_version":env!("CARGO_PKG_VERSION"),
            "model_id":"3gpp-element","model_revision":self.selection().3,
            "references":[{"document":"3GPP TR 38.901","version":"19.1.0","release":19,
            "clauses":["7.1","7.3.0 Table 7.3-1"],"role":"baseline"}]});
        if matches!(self.input, Configuration::Endpoints(_)) {
            provenance["coordinate_convention"] = json!("right-handed-intrinsic-zyx-v1");
            provenance["references"][0]["clauses"] = json!([
                "7.1.1–7.1.3 equations (7.1-1)–(7.1-8)",
                "7.3.0 Table 7.3-1",
                "7.5 Step 1(c,e)"
            ]);
        }
        provenance
    }
}

trait PatternResponse {
    fn core(&self) -> Parameters;
    fn resolved(&self) -> Value;
}
struct Pattern<'a> {
    parameters: Option<&'a ElementParameters>,
}
impl<'a> Pattern<'a> {
    fn new(parameters: Option<&'a ElementParameters>) -> Self {
        Self { parameters }
    }
    fn values(&self) -> [f64; 5] {
        match self.parameters {
            Some(p) => [
                p.horizontal_3db_beamwidth_deg,
                p.vertical_3db_beamwidth_deg,
                p.peak_gain_dbi,
                p.maximum_attenuation_db,
                p.vertical_sidelobe_attenuation_db,
            ],
            None => [65.0, 65.0, 8.0, 30.0, 30.0],
        }
    }
}
impl PatternResponse for Pattern<'_> {
    fn core(&self) -> Parameters {
        let [h, v, p, m, s] = self.values();
        Parameters::new(h, v, p, m, s)
    }
    fn resolved(&self) -> Value {
        let [h, v, p, m, s] = self.values();
        json!({"horizontal_3db_beamwidth_deg":h,"vertical_3db_beamwidth_deg":v,"peak_gain_dbi":p,"maximum_attenuation_db":m,"vertical_sidelobe_attenuation_db":s})
    }
}
trait EndpointPatternResponse {
    fn antenna(&self) -> Antenna;
    fn resolved(&self) -> Value;
}
struct EndpointPattern<'a> {
    input: &'a Endpoint,
}
impl<'a> EndpointPattern<'a> {
    fn new(input: &'a Endpoint) -> Self {
        Self { input }
    }
    fn angles(&self) -> [f64; 3] {
        match &self.input.orientation {
            Some(o) => [o.bearing_deg, o.downtilt_deg, o.slant_deg],
            None => [0.0, 0.0, 0.0],
        }
    }
}
impl EndpointPatternResponse for EndpointPattern<'_> {
    fn antenna(&self) -> Antenna {
        let [a, b, c] = self.angles();
        Antenna::new(
            Rotation::new(a, b, c),
            Pattern::new(self.input.element_parameters.as_ref()).core(),
        )
    }
    fn resolved(&self) -> Value {
        let [a, b, c] = self.angles();
        json!({"orientation":{"bearing_deg":a,"downtilt_deg":b,"slant_deg":c},
            "element_parameters":Pattern::new(self.input.element_parameters.as_ref()).resolved()})
    }
}

#[derive(Debug)]
pub(crate) enum EvaluationFailure {
    Distance(sls_core::DistanceError),
    Budget(sls_core::BudgetError),
    Existing(crate::Failure),
    Propagation(sls_core::LosError),
}
impl From<sls_core::InvalidInput> for EvaluationFailure {
    fn from(error: sls_core::InvalidInput) -> Self {
        Self::Existing(error.into())
    }
}
impl From<sls_core::SweepError> for EvaluationFailure {
    fn from(error: sls_core::SweepError) -> Self {
        Self::Existing(error.into())
    }
}
impl From<sls_core::LosError> for EvaluationFailure {
    fn from(error: sls_core::LosError) -> Self {
        Self::Propagation(error)
    }
}
impl std::fmt::Display for EvaluationFailure {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Distance(error) => std::fmt::Display::fmt(error, output),
            Self::Budget(error) => std::fmt::Display::fmt(error, output),
            Self::Existing(error) => std::fmt::Display::fmt(error, output),
            Self::Propagation(error) => std::fmt::Display::fmt(error, output),
        }
    }
}
