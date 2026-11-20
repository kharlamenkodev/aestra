use crate::Failure;
use crate::workload::TimelineScenario;

/// Metadata for one cataloged scenario, served by `GET /v1/scenarios`.
#[derive(serde::Serialize)]
pub(crate) struct ScenarioMetadata {
    id: &'static str,
    label: &'static str,
    description: &'static str,
    tags: Vec<&'static str>,
    trajectory: &'static str,
    tick_count: u64,
}

/// One cataloged scenario: its metadata and its parsed definition.
pub(crate) struct Scenario {
    pub(in crate::scenario) metadata: ScenarioMetadata,
    #[allow(dead_code)] // consumed by the launch route (ticket 03)
    pub(in crate::scenario) definition: TimelineScenario,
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

/// The server-owned catalog of bundled scenarios. The constructor binds the
/// two static definitions; `parse()` performs the actual TOML parsing.
pub(crate) struct ScenarioCatalog {
    definitions: Vec<ScenarioDefinition>,
}

/// The parsed scenario set, ready for listing and launch.
pub(crate) struct ParsedScenarios {
    scenarios: Vec<Scenario>,
}

impl ScenarioCatalog {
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
            ],
        }
    }

    /// Parse each committed TOML into its resolved configuration and tick
    /// frames. Returns an error on a malformed committed TOML so the server
    /// fails loudly before readiness.
    pub(crate) fn parse(&self) -> Result<ParsedScenarios, Failure> {
        let scenarios = self
            .definitions
            .iter()
            .map(|definition| {
                let text = ScenarioText {
                    text: definition.text,
                };
                let parsed = text.parse()?;
                let tick_count = parsed.tick_count;
                Ok(Scenario {
                    metadata: ScenarioMetadata {
                        id: definition.id,
                        label: definition.label,
                        description: definition.description,
                        tags: definition.tags.clone(),
                        trajectory: definition.trajectory,
                        tick_count,
                    },
                    definition: parsed,
                })
            })
            .collect::<Result<Vec<_>, Failure>>()?;
        Ok(ParsedScenarios { scenarios })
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
            })
            .collect()
    }

    /// The parsed scenario for one id, if cataloged.
    #[allow(dead_code)] // consumed by the launch route (ticket 03)
    pub(crate) fn definition(&self, id: &str) -> Option<&Scenario> {
        self.scenarios
            .iter()
            .find(|scenario| scenario.metadata.id == id)
    }
}

/// One TOML scenario document, held as text, parsed via explicit behavior.
struct ScenarioText {
    text: &'static str,
}

impl ScenarioText {
    /// Parse the TOML document into its resolved configuration and tick frames.
    fn parse(&self) -> Result<TimelineScenario, Failure> {
        TimelineScenario::parse(self.text)
    }
}

#[cfg(test)]
#[path = "scenario_tests.rs"]
mod tests;
