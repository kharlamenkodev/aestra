use crate::Failure;
use crate::workload::{ScenarioParsing, ScenarioText, TickFrames, TimelineScenario};
use serde_json::Value;
use std::sync::Arc;

/// The fixed frame budget of one scenario preview: derivation downsamples
/// the tick axis to at most this many uniformly spaced frames.
const PREVIEW_FRAME_BUDGET: usize = 120;

/// Metadata for one cataloged scenario, served by `GET /v1/scenarios`.
#[derive(serde::Serialize)]
pub(crate) struct ScenarioMetadata {
    id: &'static str,
    label: &'static str,
    description: &'static str,
    tags: Vec<&'static str>,
    tick_count: u64,
    ue_count: u64,
    preview: ScenarioPreview,
}

/// The server-derived, bounded preview of one scenario's geometry: the fixed
/// node roster, the plan-view bounds and the uniformly downsampled frames
/// with every roster node's `[x, y, z]` position per frame.
#[derive(Clone, serde::Serialize)]
pub(crate) struct ScenarioPreview {
    nodes: Vec<PreviewNode>,
    bounds: PreviewBounds,
    frames: Vec<PreviewFrame>,
}

/// One roster entry of a scenario preview: the node id as declared in the
/// scenario and its plan-view role.
#[derive(Clone, serde::Serialize)]
struct PreviewNode {
    id: String,
    kind: &'static str,
}

/// The plan-view bounds of one scenario preview: the true minimum and
/// maximum over all sampled positions on each horizontal axis.
#[derive(Clone, serde::Serialize)]
struct PreviewBounds {
    x: [f64; 2],
    y: [f64; 2],
}

/// One sampled frame of a scenario preview: every roster node's position,
/// keyed by node id.
#[derive(Clone, serde::Serialize)]
struct PreviewFrame {
    nodes: serde_json::Map<String, Value>,
}

impl ScenarioPreview {
    /// Derive the bounded preview from one parsed scenario: the gnb-first
    /// node roster, the plan-view bounds and the uniformly downsampled
    /// frames, each carrying every roster node. The derivation runs once at
    /// catalog parse time from the same parsed scenario the server runs.
    fn derived(definition: &TimelineScenario) -> Result<Self, Failure> {
        let roster = Self::roster(definition)?;
        let indices = Self::sampled_indices(definition.frames.len(), PREVIEW_FRAME_BUDGET);
        let mut frames = Vec::with_capacity(indices.len());
        let mut bounds = PreviewBounds {
            x: [f64::INFINITY, f64::NEG_INFINITY],
            y: [f64::INFINITY, f64::NEG_INFINITY],
        };
        for index in indices {
            let tick = definition.frames.get(index).ok_or_else(|| -> Failure {
                format!("tick {index} missing from parsed scenario").into()
            })?;
            let table = tick
                .as_object()
                .ok_or_else(|| -> Failure { "parsed tick frame must be a node table".into() })?;
            let mut nodes = serde_json::Map::new();
            for node in &roster {
                let position = table
                    .get(&node.id)
                    .and_then(|pose| pose.get("position_m"))
                    .and_then(Value::as_array)
                    .filter(|coordinates| coordinates.len() == 3)
                    .ok_or_else(|| -> Failure {
                        format!("node '{}' misses its position in a sampled tick", node.id).into()
                    })?;
                let mut point = [0.0; 3];
                for (axis, coordinate) in position.iter().enumerate() {
                    point[axis] = coordinate.as_f64().ok_or_else(|| -> Failure {
                        format!("node '{}' has a non-numeric position coordinate", node.id).into()
                    })?;
                }
                bounds.x[0] = bounds.x[0].min(point[0]);
                bounds.x[1] = bounds.x[1].max(point[0]);
                bounds.y[0] = bounds.y[0].min(point[1]);
                bounds.y[1] = bounds.y[1].max(point[1]);
                nodes.insert(node.id.clone(), Value::Array(position.clone()));
            }
            frames.push(PreviewFrame { nodes });
        }
        Ok(Self {
            nodes: roster,
            bounds,
            frames,
        })
    }

    /// The fixed preview roster of one parsed scenario: the gnb node first,
    /// then the UE nodes in catalog order.
    fn roster(definition: &TimelineScenario) -> Result<Vec<PreviewNode>, Failure> {
        let first = definition
            .frames
            .first()
            .and_then(Value::as_object)
            .ok_or_else(|| -> Failure { "parsed scenario has no tick frames".into() })?;
        let mut ids: Vec<&String> = first.keys().collect();
        ids.sort_by_key(|id| id.as_str() != "gnb");
        Ok(ids
            .into_iter()
            .map(|id| PreviewNode {
                id: id.clone(),
                kind: if id == "gnb" { "gnb" } else { "ue" },
            })
            .collect())
    }

    /// The sampled tick indices: a uniform stride over the tick axis with
    /// the first and last ticks always included; every tick when the count
    /// is within the frame budget.
    fn sampled_indices(tick_count: usize, budget: usize) -> Vec<usize> {
        let frame_count = tick_count.min(budget);
        let last = tick_count.saturating_sub(1);
        (0..frame_count)
            .map(|frame| {
                if frame_count <= 1 {
                    0
                } else {
                    ((frame * last) as f64 / (frame_count - 1) as f64).round() as usize
                }
            })
            .collect()
    }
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
    text: &'static str,
}

impl ScenarioDefinition {
    /// Bind the static catalog fields with the parsed tick and UE counts and
    /// the derived geometry preview.
    fn metadata(
        &self,
        definition: &TimelineScenario,
        preview: ScenarioPreview,
    ) -> ScenarioMetadata {
        ScenarioMetadata {
            id: self.id,
            label: self.label,
            description: self.description,
            tags: self.tags.clone(),
            tick_count: definition.tick_count,
            ue_count: definition.ue_count,
            preview,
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
                                   downlink and uplink SNR fall as distance grows.",
                    tags: vec!["timeline", "uma-los", "move-away", "uplink"],
                    text: include_str!("../../../docs/science/reference/scenario/evaluation.toml"),
                },
                ScenarioDefinition {
                    id: "perpendicular-crossing",
                    label: "Perpendicular Crossing",
                    description: "A UE crosses the gNodeB boresight perpendicularly along \
                                   the y-axis; downlink and uplink SNR peak at the closest approach.",
                    tags: vec!["timeline", "uma-los", "boresight-crossing", "uplink"],
                    text: include_str!(
                        "../../../docs/examples/boresight-crossing/boresight-crossing.toml"
                    ),
                },
                ScenarioDefinition {
                    id: "two-ue",
                    label: "Two UEs",
                    description: "One UE moves away from a fixed gNodeB while a second UE \
                                   stays stationary; each downlink and uplink link is evaluated \
                                   independently at full configured power.",
                    tags: vec!["timeline", "uma-los", "multi-ue", "uplink"],
                    text: include_str!("../../../docs/science/reference/two-ue/evaluation.toml"),
                },
                ScenarioDefinition {
                    id: "throughput-falloff",
                    label: "Throughput Falloff",
                    description: "A UE moves away from a fixed gNodeB under a full one-block-per-slot \
                                   downlink load; the uplink is configured at 1 Mbps, below one \
                                   whole block per slot, so no uplink blocks are offered while the \
                                   delivered downlink goodput falls from 6.1 Mbps to zero across \
                                   the MCS 28 BLER threshold.",
                    tags: vec!["timeline", "uma-los", "throughput", "pdsch", "uplink"],
                    text: include_str!(
                        "../../../docs/science/reference/throughput-falloff/evaluation.toml"
                    ),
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
                    let preview = ScenarioPreview::derived(&parsed)?;
                    Ok(Scenario {
                        metadata: definition.metadata(&parsed, preview),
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
                tick_count: scenario.metadata.tick_count,
                ue_count: scenario.metadata.ue_count,
                preview: scenario.metadata.preview.clone(),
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
