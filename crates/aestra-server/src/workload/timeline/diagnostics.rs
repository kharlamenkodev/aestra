//! Typed scenario-evaluation context: where a failure occurred and what
//! originally caused it, without parsing human-readable error text.

use aestra_core::{
    BudgetError, InvalidInput, InvalidInputReport, InvalidInputReporting, LinkDirection, LosError,
};
use serde_json::{Value, json};

/// The immutable configuration whose validity check failed.
#[derive(Debug)]
pub enum ConfigurationScope {
    /// The shared radio physics of the scenario.
    SharedRadio,
    /// One direction's transmit power or receive noise figure.
    DirectionRadio {
        /// The direction whose radio scope failed validation.
        direction: LinkDirection,
    },
    /// The antenna panel of the named node.
    Panel {
        /// The configured node owning the panel.
        node: String,
    },
    /// The element parameters of the named node.
    Element {
        /// The configured node owning the element parameters.
        node: String,
    },
}
impl std::fmt::Display for ConfigurationScope {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::SharedRadio => output.write_str("shared radio"),
            Self::DirectionRadio { direction } => write!(output, "{direction} radio"),
            Self::Panel { node } => write!(output, "panel of node {node}"),
            Self::Element { node } => write!(output, "element parameters of node {node}"),
        }
    }
}

/// Where one scenario evaluation failed.
#[derive(Debug)]
pub enum ScenarioLocation {
    /// Immutable configuration checked before any observation is emitted.
    Configuration {
        /// The catalog scenario being evaluated.
        scenario_id: String,
        /// The immutable configuration that failed its validity check.
        scope: ConfigurationScope,
    },
    /// One link observation at one tick.
    Link {
        /// The catalog scenario being evaluated.
        scenario_id: String,
        /// The zero-based tick index.
        tick: u64,
        /// The observation time in seconds.
        t_s: f64,
        /// The evaluated UE identity.
        ue_id: String,
        /// The evaluated link direction.
        direction: LinkDirection,
    },
}

/// The original typed scientific cause of a scenario failure.
#[derive(Debug)]
pub enum ScenarioCause {
    /// Aggregate budget failure of a link evaluation.
    Budget(BudgetError),
    /// Immutable antenna panel or element parameter failure.
    Antenna(InvalidInput),
}
impl std::error::Error for ScenarioCause {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(match self {
            Self::Budget(cause) => cause,
            Self::Antenna(cause) => cause,
        })
    }
}
impl std::fmt::Display for ScenarioCause {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Budget(cause) => std::fmt::Display::fmt(cause, output),
            Self::Antenna(cause) => std::fmt::Display::fmt(cause, output),
        }
    }
}

/// One owned scenario evaluation failure: typed location plus original cause.
#[derive(Debug)]
pub struct ScenarioEvaluationError {
    location: ScenarioLocation,
    cause: ScenarioCause,
}
impl ScenarioEvaluationError {
    /// Bind a configuration failure without inventing a tick or UE.
    pub fn configuration(
        scenario_id: &str,
        scope: ConfigurationScope,
        cause: ScenarioCause,
    ) -> Self {
        Self {
            location: ScenarioLocation::Configuration {
                scenario_id: scenario_id.to_owned(),
                scope,
            },
            cause,
        }
    }
    /// Bind a per-link failure at its chronological tick, lexical UE and direction.
    pub fn link(
        scenario_id: &str,
        tick: u64,
        t_s: f64,
        ue_id: &str,
        direction: LinkDirection,
        cause: ScenarioCause,
    ) -> Self {
        Self {
            location: ScenarioLocation::Link {
                scenario_id: scenario_id.to_owned(),
                tick,
                t_s,
                ue_id: ue_id.to_owned(),
                direction,
            },
            cause,
        }
    }
    /// The stable persisted failure code of the original scientific cause.
    pub(crate) fn category(&self) -> &'static str {
        match &self.cause {
            ScenarioCause::Budget(cause) => crate::workload::budget_code(cause),
            ScenarioCause::Antenna(..) => "invalid_link_budget_input",
        }
    }
}
impl std::fmt::Display for ScenarioEvaluationError {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.location {
            ScenarioLocation::Configuration { scenario_id, scope } => {
                write!(output, "scenario {scenario_id}, {scope}: {}", self.cause)
            }
            ScenarioLocation::Link {
                scenario_id,
                tick,
                t_s: _,
                ue_id,
                direction,
            } => {
                let link = match direction {
                    LinkDirection::Downlink => format!("gnb -> {ue_id}"),
                    LinkDirection::Uplink => format!("{ue_id} -> gnb"),
                };
                write!(
                    output,
                    "scenario {scenario_id}, tick {tick}, link {link}: {}",
                    self.cause
                )
            }
        }
    }
}
impl std::error::Error for ScenarioEvaluationError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.cause)
    }
}

/// Escape one path segment for the JSON-pointer `parameter` field.
fn pointer_segment(segment: &str) -> String {
    segment.replace('~', "~0").replace('/', "~1")
}

/// One structured field observation of a rejected immutable input.
struct FieldObservation {
    field: String,
    observed: String,
    expected: String,
}
/// Formats one rejected immutable input as safe diagnostic strings.
struct FieldReport;
impl InvalidInputReport for FieldReport {
    type Observation = FieldObservation;
    fn observation(
        &self,
        field: &str,
        value: f64,
        minimum: f64,
        maximum: f64,
    ) -> Self::Observation {
        FieldObservation {
            field: field.to_owned(),
            observed: value.to_string(),
            expected: format!("finite [{minimum}, {maximum}]"),
        }
    }
}

/// Maps one core endpoint label to the evaluated node identity of the link.
fn endpoint_node(endpoint: &str, ue_id: &str) -> String {
    if endpoint == "ue" {
        ue_id.to_owned()
    } else {
        endpoint.to_owned()
    }
}

/// Observation of one scenario failure as the persisted error context object.
pub trait ScenarioContextReport {
    /// The caller's representation, independent of the error type.
    type Observation;
    /// Represent the scenario location and the offending field, if known.
    fn observation(&self, error: &ScenarioEvaluationError) -> Self::Observation;
}

/// Renders the persisted JSON context object of one scenario failure.
pub struct JobErrorContext;
impl ScenarioContextReport for JobErrorContext {
    type Observation = Value;
    fn observation(&self, error: &ScenarioEvaluationError) -> Self::Observation {
        let mut context = serde_json::Map::new();
        let (scope_node, parameter_prefix, link_ue) = match &error.location {
            ScenarioLocation::Configuration { scenario_id, scope } => {
                context.insert("scenario_id".into(), json!(scenario_id));
                match scope {
                    ConfigurationScope::SharedRadio => (None, "/radio".to_owned(), String::new()),
                    ConfigurationScope::DirectionRadio { direction } => {
                        (None, format!("/radio/{direction}"), String::new())
                    }
                    ConfigurationScope::Panel { node } => (
                        Some(node.clone()),
                        format!("/nodes/{}/panel", pointer_segment(node)),
                        String::new(),
                    ),
                    ConfigurationScope::Element { node } => (
                        Some(node.clone()),
                        format!("/nodes/{}/element_parameters", pointer_segment(node)),
                        String::new(),
                    ),
                }
            }
            ScenarioLocation::Link {
                scenario_id,
                tick,
                t_s,
                ue_id,
                direction,
            } => {
                context.insert("scenario_id".into(), json!(scenario_id));
                context.insert("tick".into(), json!(tick));
                context.insert("t_s".into(), json!(t_s));
                context.insert("ue_id".into(), json!(ue_id));
                context.insert("direction".into(), json!(direction.to_string()));
                (
                    None,
                    format!("/links/{}/{}/", pointer_segment(ue_id), direction),
                    ue_id.clone(),
                )
            }
        };
        let link_parameter = |name: &str| format!("{parameter_prefix}{name}");
        match &error.cause {
            ScenarioCause::Antenna(invalid)
            | ScenarioCause::Budget(BudgetError::Antenna(invalid)) => {
                let observation = invalid.report(&FieldReport);
                if let Some(node) = scope_node {
                    context.insert("node_id".into(), json!(node));
                }
                context.insert(
                    "parameter".into(),
                    json!(format!("{parameter_prefix}/{}", observation.field)),
                );
                context.insert("observed".into(), json!(observation.observed));
                context.insert("expected".into(), json!(observation.expected));
            }
            ScenarioCause::Budget(BudgetError::Radio(invalid)) => {
                let observation = invalid.report(&FieldReport);
                context.insert(
                    "parameter".into(),
                    json!(format!("{parameter_prefix}/{}", observation.field)),
                );
                context.insert("observed".into(), json!(observation.observed));
                context.insert("expected".into(), json!(observation.expected));
            }
            ScenarioCause::Budget(BudgetError::SubcarrierSpacing(value)) => {
                context.insert("parameter".into(), json!("/radio/subcarrier_spacing_hz"));
                context.insert("observed".into(), json!(value.to_string()));
                context.insert(
                    "expected".into(),
                    json!("one of 15000, 30000, 60000, 120000, 240000"),
                );
            }
            ScenarioCause::Budget(BudgetError::Propagation(LosError::Invalid(
                field,
                value,
                requirement,
            )))
            | ScenarioCause::Budget(BudgetError::Propagation(LosError::Unsupported(
                field,
                value,
                requirement,
            ))) => {
                context.insert("parameter".into(), json!(link_parameter(field)));
                context.insert("observed".into(), json!(value.to_string()));
                context.insert("expected".into(), json!(requirement));
            }
            ScenarioCause::Budget(BudgetError::ZeroResponse(endpoint)) => {
                context.insert("node_id".into(), json!(endpoint_node(endpoint, &link_ue)));
                context.insert("parameter".into(), json!(link_parameter("array_power")));
                context.insert("observed".into(), json!("0"));
                context.insert(
                    "expected".into(),
                    json!("positive array power for finite logarithmic gain"),
                );
            }
            ScenarioCause::Budget(BudgetError::UnresolvedResponse(endpoint, residual)) => {
                context.insert("node_id".into(), json!(endpoint_node(endpoint, &link_ue)));
                context.insert("parameter".into(), json!(link_parameter("array_power")));
                context.insert("observed".into(), json!(residual.to_string()));
                context.insert(
                    "expected".into(),
                    json!("array power above 1e-22 for resolved logarithmic gain"),
                );
            }
            ScenarioCause::Budget(BudgetError::Representation(endpoint, value))
                if endpoint == &"gnb" || endpoint == &"ue" =>
            {
                context.insert("node_id".into(), json!(endpoint_node(endpoint, &link_ue)));
                context.insert("parameter".into(), json!(link_parameter("array_power")));
                context.insert("observed".into(), json!(value.to_string()));
                context.insert("expected".into(), json!("finite array power response"));
            }
            ScenarioCause::Budget(BudgetError::Representation(field, value)) => {
                context.insert("parameter".into(), json!(link_parameter(field)));
                context.insert("observed".into(), json!(value.to_string()));
                context.insert("expected".into(), json!("finite positive normal binary64"));
            }
        }
        Value::Object(context)
    }
}
