use crate::Failure;
use crate::workload::{ScenarioParsing, ScenarioText, TickFrames, TimelineScenario};
use serde_json::Value;
use std::sync::Arc;

/// Metadata for one cataloged scenario, served by `GET /v1/scenarios`.
#[derive(serde::Serialize)]
pub(crate) struct ScenarioMetadata {
    id: &'static str,
    label: &'static str,
    description: &'static str,
    tags: Vec<&'static str>,
    trajectory: &'static str,
    tick_count: u64,
    ue_count: u64,
}

/// One cataloged scenario: its metadata and its parsed definition. The only
/// behaviors are producing its atomic admission record and serving its
/// validated tick frames one at a time; the state stays private.
pub(crate) struct Scenario {
    metadata: ScenarioMetadata,
    definition: TimelineScenario,
}
impl Scenario {
    /// The resolved admission record of this scenario: catalog identity plus
    /// the parsed definition's resolved configuration, provenance and known
    /// tick count, grouped for the admission boundary.
    pub(crate) fn admission(&self) -> ScenarioAdmission {
        ScenarioAdmission::new(self.metadata.id, self.metadata.label, &self.definition)
    }
}
impl TickFrames for Scenario {
    fn frames(&self) -> Result<Box<dyn Iterator<Item = Result<Value, Failure>> + '_>, Failure> {
        Ok(Box::new(self.definition.frames.iter().cloned().map(Ok)))
    }
    fn frame_failure(&self, cause: Failure) -> crate::workload::EvaluationFailure {
        crate::workload::EvaluationFailure::Frames(cause)
    }
}

/// The resolved scenario inputs admitted atomically by the launch route:
/// catalog identity plus the parsed definition's resolved values, grouped at
/// the admission boundary so admission never reaches into domain objects.
pub(crate) struct ScenarioAdmission {
    /// The catalog id recorded on the job.
    pub(crate) scenario_id: String,
    /// The human-readable catalog label recorded on the job.
    pub(crate) scenario_label: String,
    /// The resolved configuration; `tick_count` is added at admission.
    pub(crate) configuration: Value,
    /// The resolved scientific provenance.
    pub(crate) provenance: Value,
    /// The known number of validated tick frames.
    pub(crate) tick_count: u64,
    /// The number of UEs derived from the validated node roster.
    pub(crate) ue_count: u64,
}
impl ScenarioAdmission {
    /// Bind the resolved admission inputs without re-validating them; they
    /// were validated when the catalog TOML was parsed.
    pub(crate) fn new(
        scenario_id: &str,
        scenario_label: &str,
        definition: &TimelineScenario,
    ) -> Self {
        Self {
            scenario_id: scenario_id.to_owned(),
            scenario_label: scenario_label.to_owned(),
            configuration: definition.configuration.clone(),
            provenance: definition.provenance.clone(),
            tick_count: definition.tick_count,
            ue_count: definition.ue_count,
        }
    }
}

/// A static scenario definition: metadata plus the embedded TOML text.
/// The constructor only binds these values; parsing is explicit behavior.
struct ScenarioDefinition {
    id: &'static str,
    label: &'static str,
    description: &'static str,
    tags: Vec<&'static str>,
    trajectory: &'static str,
    text: &'static str,
}

impl ScenarioDefinition {
    /// Bind the static catalog fields with the parsed tick and UE counts.
    fn metadata(&self, definition: &TimelineScenario) -> ScenarioMetadata {
        ScenarioMetadata {
            id: self.id,
            label: self.label,
            description: self.description,
            tags: self.tags.clone(),
            trajectory: self.trajectory,
            tick_count: definition.tick_count,
            ue_count: definition.ue_count,
        }
    }
}

/// The server-owned catalog of bundled scenarios. The constructor binds the
/// two static definitions; `parse()` performs the actual TOML parsing.
pub(crate) struct ScenarioCatalog {
    definitions: Vec<ScenarioDefinition>,
}

/// The parsed scenario set, ready for listing, launch and evaluation. Shared
/// immutably by the routing layer and the worker.
pub(crate) struct ParsedScenarios {
    scenarios: Vec<Scenario>,
}

impl ScenarioCatalog {
    /// Bind one committed-style definition for a test without parsing; the
    /// identity and text are supplied by the test fixture.
    #[cfg(test)]
    pub(crate) fn for_test(id: &'static str, text: &'static str) -> Self {
        Self {
            definitions: vec![ScenarioDefinition {
                id,
                label: "Test Definition",
                description: "A test-only catalog definition.",
                tags: vec!["test"],
                trajectory: "test",
                text,
            }],
        }
    }

    /// Bind the two committed scenario definitions without parsing.
    pub(crate) fn bundled() -> Self {
        Self {
            definitions: vec![
                ScenarioDefinition {
                    id: "move-away",
                    label: "Move Away",
                    description: "A UE moves away from a fixed gNodeB along the x-axis; \
                                   the SNR falls as distance grows.",
                    tags: vec!["timeline", "uma-los", "move-away"],
                    trajectory: "linear-x",
                    text: include_str!("../../../docs/science/reference/scenario/evaluation.toml"),
                },
                ScenarioDefinition {
                    id: "perpendicular-crossing",
                    label: "Perpendicular Crossing",
                    description: "A UE crosses the gNodeB boresight perpendicularly along \
                                   the y-axis; the SNR peaks at the closest approach.",
                    tags: vec!["timeline", "uma-los", "boresight-crossing"],
                    trajectory: "linear-y",
                    text: include_str!(
                        "../../../docs/examples/boresight-crossing/boresight-crossing.toml"
                    ),
                },
                ScenarioDefinition {
                    id: "two-ue",
                    label: "Two UEs",
                    description: "One UE moves away from a fixed gNodeB while a second UE \
                                   stays stationary; each link is evaluated independently \
                                   at full configured power.",
                    tags: vec!["timeline", "uma-los", "multi-ue"],
                    trajectory: "linear-x-plus-static",
                    text: include_str!("../../../docs/science/reference/two-ue/evaluation.toml"),
                },
            ],
        }
    }

    /// Parse each committed TOML into its resolved configuration and tick
    /// frames through the workload-owned parser. Returns an error naming the
    /// offending scenario on a malformed committed TOML so the server fails
    /// loudly before readiness without swallowing the original cause.
    pub(crate) fn parse(&self) -> Result<Arc<ParsedScenarios>, Failure> {
        let scenarios =
            self.definitions
                .iter()
                .map(|definition| {
                    let parsed = ScenarioText::new(definition.text).parsed().map_err(
                        |cause| -> Failure {
                            CatalogScenarioError::new(definition.id, cause).into()
                        },
                    )?;
                    Ok(Scenario {
                        metadata: definition.metadata(&parsed),
                        definition: parsed,
                    })
                })
                .collect::<Result<Vec<_>, Failure>>()?;
        Ok(Arc::new(ParsedScenarios { scenarios }))
    }
}

/// One malformed catalog definition: the scenario identity and the original
/// parse cause retained without string parsing; TOML syntax errors keep
/// their source line and column in their own display.
#[derive(Debug)]
struct CatalogScenarioError {
    id: &'static str,
    cause: Failure,
}
impl CatalogScenarioError {
    fn new(id: &'static str, cause: Failure) -> Self {
        Self { id, cause }
    }
}
impl std::fmt::Display for CatalogScenarioError {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            output,
            "scenario '{}' is invalid in its catalog definition: {}",
            self.id, self.cause
        )
    }
}
impl std::error::Error for CatalogScenarioError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(self.cause.as_ref())
    }
}

impl ParsedScenarios {
    /// Metadata for each cataloged scenario, in catalog order.
    pub(crate) fn list(&self) -> Vec<ScenarioMetadata> {
        self.scenarios
            .iter()
            .map(|scenario| ScenarioMetadata {
                id: scenario.metadata.id,
                label: scenario.metadata.label,
                description: scenario.metadata.description,
                tags: scenario.metadata.tags.clone(),
                trajectory: scenario.metadata.trajectory,
                tick_count: scenario.metadata.tick_count,
                ue_count: scenario.metadata.ue_count,
            })
            .collect()
    }

    /// The parsed scenario for one id, if cataloged.
    pub(crate) fn definition(&self, id: &str) -> Option<&Scenario> {
        self.scenarios
            .iter()
            .find(|scenario| scenario.metadata.id == id)
    }
}

#[cfg(test)]
#[path = "scenario_tests.rs"]
mod tests;
