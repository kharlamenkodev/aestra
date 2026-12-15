pub(in crate::workload) mod array;
#[cfg(test)]
#[path = "workload/ingredient_tests.rs"]
mod ingredient_tests;
mod phy;
mod propagation;
mod timeline;
use crate::jobs::AdmissionError;
use aestra_core::{
    Antenna, Direction as Ray, Element, EndpointResponse, Orientation as Rotation, OrientedLink,
    Parameters, Response,
};
use array::{
    ArrayInput, ArrayWorkload, BudgetInput, BudgetWorkload, DistanceInput, DistanceWorkload,
    SweepInput, SweepWorkload,
};
use propagation::{LosInput, LosWorkload};
use serde::Deserialize;
use serde_json::{Value, json};
pub use timeline::{
    ConfigurationScope, JobErrorContext, ScenarioCause, ScenarioContextReport,
    ScenarioEvaluationError, ScenarioLocation,
};
pub(crate) use timeline::{
    ObservationLayout, ScenarioParsing, ScenarioText, TickFrames, TimelineEvaluation,
    TimelineExecution, TimelineInput, TimelineLayout, TimelineScenario, TimelineWorkload,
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
    #[serde(rename = "link.uma-los.timeline")]
    Timeline(TimelineInput),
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
#[derive(Clone, Deserialize, serde::Serialize)]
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
    /// The recorded scientific provenance of this workload. Reading it may
    /// load committed reference data, so an unreadable artifact is a
    /// recoverable failure rather than a panic.
    fn provenance(&self) -> Result<Value, crate::Failure>;
}

/// The stable persisted failure code of one aggregate budget cause, shared
/// by the raw budget and the contextual scenario classification.
pub(crate) fn budget_code(cause: &aestra_core::BudgetError) -> &'static str {
    match cause {
        aestra_core::BudgetError::Propagation(aestra_core::LosError::Unsupported(..)) => {
            "unsupported_link_budget_input"
        }
        aestra_core::BudgetError::ZeroResponse(..) => "zero_array_response",
        aestra_core::BudgetError::UnresolvedResponse(..) => "unresolved_array_response",
        aestra_core::BudgetError::Representation(..) => "unrepresentable_link_budget",
        _ => "invalid_link_budget_input",
    }
}

/// One nonfinite authored configuration value at the persisted-JSON
/// boundary: JSON cannot represent it, so it is rejected with its node,
/// field and original value instead of being silently converted to null
/// and defaulted. The accepted numeric envelope remains the single
/// responsibility of the core validity contract and the worker preflight.
#[derive(Debug)]
pub(crate) struct NonfiniteValue {
    node: Option<String>,
    field: &'static str,
    value: f64,
}
impl NonfiniteValue {
    /// Bind the offending node (when named), field and observed value.
    pub(crate) fn new(node: Option<String>, field: &'static str, value: f64) -> Self {
        Self { node, field, value }
    }
}
impl std::fmt::Display for NonfiniteValue {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.node {
            Some(node) => write!(
                output,
                "node '{node}', {}: observed {}, expected a finite number",
                self.field, self.value
            ),
            None => write!(
                output,
                "{}: observed {}, expected a finite number",
                self.field, self.value
            ),
        }
    }
}
impl std::error::Error for NonfiniteValue {}
pub(crate) trait ScalarObservation {
    fn observation(&self) -> Result<Value, EvaluationFailure>;
}
pub(crate) trait CooperativeEvaluation {
    /// Execute with cooperation at each point boundary.
    fn controlled(
        &self,
        progress: &dyn crate::EvaluationProgress,
    ) -> Result<crate::EvaluationOutcome, EvaluationFailure>;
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
            Configuration::Timeline(input) => (
                &input.model,
                input.schema_version,
                "uma-los-link-budget",
                "uma-los-timeline-v4",
            ),
        }
    }
}
impl Evaluation for Workload {
    fn resolved(&self) -> Result<Value, AdmissionError> {
        let (model, schema, id, revision) = self.selection();
        // The timeline workload owns its schema-3 identity check; dispatch it
        // before the generic schema-1 ingredient guard so stored records and
        // direct catalog parsing reach the same timeline resolver.
        if let Configuration::Timeline(input) = &self.input {
            return TimelineWorkload::new(input).resolved();
        }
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
            Configuration::Timeline(input) => return TimelineWorkload::new(input).resolved(),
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

    fn provenance(&self) -> Result<Value, crate::Failure> {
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
        if let Configuration::Timeline(input) = &self.input {
            return TimelineWorkload::new(input).provenance();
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
        Ok(provenance)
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

/// Numerical or runtime evaluation failure retaining the original typed cause.
#[derive(Debug)]
pub enum EvaluationFailure {
    /// An evaluator unwound; its panic hook retains the original diagnostic.
    Panicked,
    /// Runtime, collaborator or serialization failure retaining the original cause.
    Runtime(crate::Failure),
    /// An in-memory tick frame is malformed or inconsistent with the validated scenario.
    Frames(crate::Failure),
    /// The job-owned result store cannot be written, synchronized or read.
    ResultStore(crate::Failure),
    /// Indexed distance evaluation failure.
    Distance(aestra_core::DistanceError),
    /// Aggregate budget failure.
    Budget(aestra_core::BudgetError),
    /// A scenario evaluation failure with typed location and original cause.
    Scenario(ScenarioEvaluationError),
    /// Existing antenna or angular failure with its original cause.
    Existing(crate::Failure),
    /// Scalar propagation failure.
    Propagation(aestra_core::LosError),
}
impl From<aestra_core::InvalidInput> for EvaluationFailure {
    fn from(error: aestra_core::InvalidInput) -> Self {
        Self::Existing(error.into())
    }
}
impl From<aestra_core::SweepError> for EvaluationFailure {
    fn from(error: aestra_core::SweepError) -> Self {
        Self::Existing(error.into())
    }
}
impl From<aestra_core::LosError> for EvaluationFailure {
    fn from(error: aestra_core::LosError) -> Self {
        Self::Propagation(error)
    }
}
impl std::fmt::Display for EvaluationFailure {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Panicked => output.write_str("evaluator panicked; see server diagnostics"),
            Self::Runtime(error) => std::fmt::Display::fmt(error, output),
            Self::Frames(error) => write!(output, "tick frame failure: {error}"),
            Self::ResultStore(error) => write!(output, "result store failure: {error}"),
            Self::Distance(error) => std::fmt::Display::fmt(error, output),
            Self::Budget(error) => std::fmt::Display::fmt(error, output),
            Self::Scenario(error) => std::fmt::Display::fmt(error, output),
            Self::Existing(error) => std::fmt::Display::fmt(error, output),
            Self::Propagation(error) => std::fmt::Display::fmt(error, output),
        }
    }
}

impl std::error::Error for EvaluationFailure {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(match self {
            Self::Panicked => return None,
            Self::Runtime(error)
            | Self::Frames(error)
            | Self::ResultStore(error)
            | Self::Existing(error) => error.as_ref(),
            Self::Distance(error) => error,
            Self::Budget(error) => error,
            Self::Scenario(error) => error,
            Self::Propagation(error) => error,
        })
    }
}

impl CooperativeEvaluation for Workload {
    fn controlled(
        &self,
        progress: &dyn crate::EvaluationProgress,
    ) -> Result<crate::EvaluationOutcome, EvaluationFailure> {
        let scalar: Box<dyn ScalarObservation + '_> = match &self.input {
            Configuration::Timeline(_) => {
                return Err(EvaluationFailure::Runtime(
                    "timeline execution requires a server-owned scenario identity".into(),
                ));
            }
            Configuration::Distance(input) => {
                return DistanceWorkload::new(input).controlled(progress);
            }
            Configuration::Sweep(input) => {
                return SweepWorkload::new(input).controlled(progress);
            }
            Configuration::Budget(input) => Box::new(BudgetWorkload::new(input)),
            Configuration::Los(input) => Box::new(LosWorkload::new(input)),
            Configuration::Array(input) => Box::new(ArrayWorkload::new(input)),
            Configuration::Element(input) => Box::new(ElementWorkload::new(input)),
            Configuration::Endpoints(input) => Box::new(EndpointWorkload::new(input)),
        };
        if !progress.checkpoint(0).map_err(EvaluationFailure::Runtime)? {
            return Ok(crate::EvaluationOutcome::Cancelled);
        }
        let result = scalar.observation()?;
        if !progress.checkpoint(1).map_err(EvaluationFailure::Runtime)? {
            return Ok(crate::EvaluationOutcome::Cancelled);
        }
        Ok(crate::EvaluationOutcome::Complete(result))
    }
}
struct ElementWorkload<'a> {
    input: &'a ElementInput,
}
impl<'a> ElementWorkload<'a> {
    fn new(input: &'a ElementInput) -> Self {
        Self { input }
    }
}
impl ScalarObservation for ElementWorkload<'_> {
    fn observation(&self) -> Result<Value, EvaluationFailure> {
        let input = self.input;
        Ok(
            json!({"gain_dbi":Element::new(input.direction.zenith_deg,input.direction.azimuth_deg,Pattern::new(input.element_parameters.as_ref()).core()).gain_dbi()?,
            "zenith_deg":input.direction.zenith_deg,"azimuth_deg":input.direction.azimuth_deg}),
        )
    }
}
struct EndpointWorkload<'a> {
    input: &'a EndpointInput,
}
impl<'a> EndpointWorkload<'a> {
    fn new(input: &'a EndpointInput) -> Self {
        Self { input }
    }
}
impl ScalarObservation for EndpointWorkload<'_> {
    fn observation(&self) -> Result<Value, EvaluationFailure> {
        let input = self.input;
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
            "azimuth_deg":if input.direction.azimuth_deg>=0.0 {input.direction.azimuth_deg-180.0} else {input.direction.azimuth_deg+180.0}}}),
        )
    }
}
