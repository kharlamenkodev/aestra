use super::array::{
    ArrayPattern, BudgetReference, JsonBudget, PanelInput, Radio, RadioInput, ResolvedRadio,
    SteeringInput,
};
use super::{
    AdmissionError, ElementParameters, Endpoint, EndpointPattern, EndpointPatternResponse,
    Evaluation, EvaluationFailure, Model, Orientation, Pattern, PatternResponse,
};
use crate::Failure;
use crate::result_writer::{Column, Reading, ResultWriter};
use serde::Deserialize;
use serde_json::{Value, json};
use sls_core::{
    ArrayLink, BudgetEvaluation, BudgetRadio, BudgetReport, LinkBudget, LosBranch, PositionedArray,
};
use std::collections::BTreeMap;
use std::path::Path;

const SUBCARRIER_SPACING_HZ: [f64; 5] = [15000.0, 30000.0, 60000.0, 120000.0, 240000.0];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TimelineInput {
    pub(in crate::workload) schema_version: u32,
    pub(in crate::workload) model: Model,
    carrier_hz: f64,
    polarization: Option<String>,
    radio: Option<RadioInput>,
    nodes: BTreeMap<String, NodeConfig>,
    #[serde(default)]
    ticks: Option<Vec<BTreeMap<String, TickState>>>,
    /// Recorded by the server when streamed ticks complete; never client-supplied.
    #[serde(default)]
    tick_count: Option<u64>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NodeConfig {
    position_m: Option<[f64; 3]>,
    orientation: Option<Orientation>,
    panel: Option<PanelInput>,
    element_parameters: Option<ElementParameters>,
}
#[derive(Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
struct TickState {
    position_m: [f64; 3],
    orientation: Orientation,
}

pub(crate) struct TimelineWorkload<'a> {
    input: &'a TimelineInput,
}
impl<'a> TimelineWorkload<'a> {
    pub(crate) fn new(input: &'a TimelineInput) -> Self {
        Self { input }
    }
}

/// The accepted finite ranges for any node state, static or per-tick.
pub(crate) struct NodeLimits {
    position_m: std::ops::RangeInclusive<f64>,
    orientation_deg: std::ops::RangeInclusive<f64>,
}
impl NodeLimits {
    pub(crate) fn accepted() -> Self {
        Self {
            position_m: -10000.0..=10000.0,
            orientation_deg: -180.0..=180.0,
        }
    }
    /// Check one position/orientation pair, returning the violated contract message.
    pub(crate) fn check(
        &self,
        position_m: &[f64; 3],
        orientation: &Orientation,
    ) -> Result<(), &'static str> {
        if !position_m
            .iter()
            .all(|value| self.position_m.contains(value))
        {
            return Err("position_m must be finite within [-10000,10000]");
        }
        let angles = [
            orientation.bearing_deg,
            orientation.downtilt_deg,
            orientation.slant_deg,
        ];
        if !angles
            .iter()
            .all(|value| self.orientation_deg.contains(value))
        {
            return Err("orientation must be finite within [-180,180]");
        }
        Ok(())
    }
}
impl Evaluation for TimelineWorkload<'_> {
    fn resolved(&self) -> Result<Value, AdmissionError> {
        let input = self.input;
        if input.schema_version != 1 {
            return Err(AdmissionError::Unsupported("supported schema_version: 1"));
        }
        if input.model.id != "uma-los-link-budget"
            || input
                .model
                .revision
                .as_deref()
                .is_some_and(|revision| revision != "uma-los-timeline-v1")
        {
            return Err(AdmissionError::Unsupported(
                "unsupported model/revision for the timeline workload",
            ));
        }
        if !input.carrier_hz.is_finite() || !(0.5e9..=100e9).contains(&input.carrier_hz) {
            return Err(AdmissionError::Unsupported(
                "supported carrier_hz: finite within [0.5e9, 100e9]",
            ));
        }
        if input
            .polarization
            .as_deref()
            .is_some_and(|polarization| polarization != "matched-single")
        {
            return Err(AdmissionError::Unsupported(
                "supported polarization: matched-single",
            ));
        }
        let radio = Radio::new(input.radio.as_ref()).resolved();
        if !SUBCARRIER_SPACING_HZ.contains(&radio.subcarrier_spacing_hz) {
            return Err(AdmissionError::Unsupported(
                "supported subcarrier_spacing_hz: 15000, 30000, 60000, 120000, 240000",
            ));
        }
        if !input.nodes.contains_key("gnb") {
            return Err(AdmissionError::Unsupported("nodes must contain a gnb node"));
        }
        if !input.nodes.contains_key("ue") {
            return Err(AdmissionError::Unsupported("nodes must contain a ue node"));
        }
        if input.nodes.len() != 2 {
            return Err(AdmissionError::Unsupported(
                "nodes must contain exactly the gnb and ue nodes",
            ));
        }
        if input.ticks.as_ref().is_some_and(|ticks| !ticks.is_empty()) {
            return Err(AdmissionError::Unsupported(
                "timeline ticks must be streamed through POST /v1/projects/{id}/jobs/{job}/ticks",
            ));
        }
        if input.tick_count.is_some() {
            return Err(AdmissionError::Unsupported(
                "tick_count is recorded when streamed ticks complete",
            ));
        }
        let limits = NodeLimits::accepted();
        for node in input.nodes.values() {
            if let (Some(position), Some(orientation)) = (&node.position_m, &node.orientation) {
                limits
                    .check(position, orientation)
                    .map_err(AdmissionError::Unsupported)?;
            } else if node.position_m.is_some() || node.orientation.is_some() {
                return Err(AdmissionError::Unsupported(
                    "each node must declare both position_m and orientation or neither",
                ));
            }
        }
        Ok(json!({"schema_version":1,"kind":"link.uma-los.timeline",
            "model":{"id":"uma-los-link-budget","revision":"uma-los-timeline-v1"},
            "carrier_hz":input.carrier_hz,"polarization":"matched-single",
            "radio":serde_json::to_value(&radio).map_err(AdmissionError::Configuration)?,
            "nodes":self.nodes()?}))
    }

    fn provenance(&self) -> Value {
        let mut provenance = BudgetReference::new("uma-los-timeline-v1").provenance();
        provenance["time_convention"] = json!("slot-aligned-ticks-v1");
        provenance
    }
}
impl TimelineWorkload<'_> {
    fn nodes(&self) -> Result<Value, AdmissionError> {
        let mut nodes = serde_json::Map::new();
        for (name, node) in &self.input.nodes {
            let mut entry = if let (Some(position), orientation) =
                (&node.position_m, &node.orientation)
            {
                let mut entry = EndpointPattern::new(&Endpoint {
                    orientation: orientation.clone(),
                    element_parameters: node.element_parameters.clone(),
                })
                .resolved();
                entry["position_m"] = json!(position);
                entry
            } else {
                json!({"element_parameters":Pattern::new(node.element_parameters.as_ref()).resolved()})
            };
            if let Some(panel) = &node.panel {
                entry["panel"] =
                    serde_json::to_value(panel).map_err(AdmissionError::Configuration)?;
            }
            nodes.insert(name.clone(), entry);
        }
        Ok(Value::Object(nodes))
    }
    fn state<'a>(
        &'a self,
        name: &str,
        frame: &'a BTreeMap<String, TickState>,
    ) -> Result<EndpointState<'a>, EvaluationFailure> {
        let node = self.input.nodes.get(name).ok_or_else(|| {
            EvaluationFailure::Runtime(
                format!("timeline node {name} missing from the validated scenario").into(),
            )
        })?;
        if let (Some(position), Some(orientation)) = (&node.position_m, &node.orientation) {
            Ok(EndpointState::new(
                position,
                orientation,
                &node.element_parameters,
                &node.panel,
            ))
        } else {
            let tick = frame.get(name).ok_or_else(|| {
                EvaluationFailure::Runtime(
                    format!(
                        "timeline frame for dynamic node {name} missing from the validated scenario"
                    )
                    .into(),
                )
            })?;
            Ok(EndpointState::new(
                &tick.position_m,
                &tick.orientation,
                &node.element_parameters,
                &node.panel,
            ))
        }
    }
    fn table(
        &self,
        ticks: &dyn TickFrames,
        writer: &dyn ResultWriter,
        path: &Path,
        provenance: &Value,
        configuration: &Value,
        progress: &dyn crate::EvaluationProgress,
    ) -> Result<Option<Value>, EvaluationFailure> {
        let radio = Radio::new(self.input.radio.as_ref()).resolved();
        let slot_s = 15.0 / radio.subcarrier_spacing_hz;
        let columns = timeline_columns();
        let mut session = writer
            .open(path, provenance, configuration, &columns)
            .map_err(EvaluationFailure::ResultStore)?;
        let mut count: u64 = 0;
        for line in ticks.frames().map_err(|cause| ticks.frame_failure(cause))? {
            let frame: BTreeMap<String, TickState> =
                serde_json::from_value(line.map_err(|cause| ticks.frame_failure(cause))?)
                    .map_err(|cause| ticks.frame_failure(cause.into()))?;
            let index = count;
            count += 1;
            // Tick counts have no admission cap; only u32 is exact in binary64, so the
            // derived tick time keeps full precision within that range.
            let order =
                u32::try_from(index).map_err(|cause| EvaluationFailure::Runtime(cause.into()))?;
            if !progress
                .checkpoint(index)
                .map_err(EvaluationFailure::Runtime)?
            {
                return Ok(None);
            }
            let gnb = self.state("gnb", &frame)?;
            let ue = self.state("ue", &frame)?;
            let link = ArrayLink::new(
                self.input.carrier_hz,
                gnb.positioned(4, &SteeringInput::Geometric {}),
                ue.positioned(1, &SteeringInput::LocalBoresight {}),
            );
            let row = LinkBudget::new(
                link,
                BudgetRadio::new(
                    radio.total_conducted_power_dbm,
                    radio.channel_bandwidth_hz,
                    radio.subcarrier_spacing_hz,
                    radio.source_temperature_k,
                    radio.ue_noise_figure_db,
                ),
            )
            .budget(&TimelineReport::new(
                &radio,
                index,
                slot_s * f64::from(order),
                [&gnb, &ue],
            ))
            .map_err(EvaluationFailure::Budget)?;
            let values = TimelineRow::new(&row)
                .values()
                .map_err(EvaluationFailure::ResultStore)?;
            session
                .row(&values)
                .map_err(EvaluationFailure::ResultStore)?;
        }
        if !progress
            .checkpoint(count)
            .map_err(EvaluationFailure::Runtime)?
        {
            return Ok(None);
        }
        session.finish().map_err(EvaluationFailure::ResultStore)?;
        Ok(Some(json!({"rows": count})))
    }
}
/// A source of tick frames read one at a time, in order.
pub(crate) trait TickFrames {
    /// Open an iterator over the ordered tick frames of this source.
    fn frames(&self) -> Result<Box<dyn Iterator<Item = Result<Value, Failure>> + '_>, Failure>;
    /// Classify one frame-level failure from this source, so a memory-source
    /// parse fault is never mislabeled as a tick store failure.
    fn frame_failure(&self, cause: Failure) -> EvaluationFailure;
}

/// Execution of an admitted timeline scenario from a source of tick frames.
pub(crate) trait TimelineEvaluation {
    /// Evaluate one tick at a time from the frame source, writing each flattened
    /// result row to the job-owned CSV result and cooperating at each tick boundary.
    /// A missing or damaged source fails this job without terminating the worker.
    fn controlled(
        &self,
        ticks: &dyn TickFrames,
        writer: &dyn ResultWriter,
        path: &Path,
        provenance: &Value,
        configuration: &Value,
        progress: &dyn crate::EvaluationProgress,
    ) -> Result<crate::EvaluationOutcome, EvaluationFailure>;
}
impl TimelineEvaluation for TimelineWorkload<'_> {
    fn controlled(
        &self,
        ticks: &dyn TickFrames,
        writer: &dyn ResultWriter,
        path: &Path,
        provenance: &Value,
        configuration: &Value,
        progress: &dyn crate::EvaluationProgress,
    ) -> Result<crate::EvaluationOutcome, EvaluationFailure> {
        self.table(ticks, writer, path, provenance, configuration, progress)
            .map(|result| match result {
                Some(result) => crate::EvaluationOutcome::Complete(result),
                None => crate::EvaluationOutcome::Cancelled,
            })
    }
}
struct EndpointState<'a> {
    position: [f64; 3],
    orientation: &'a Orientation,
    element_parameters: Option<&'a ElementParameters>,
    panel: Option<&'a PanelInput>,
}
impl<'a> EndpointState<'a> {
    fn new(
        position: &'a [f64; 3],
        orientation: &'a Orientation,
        element_parameters: &'a Option<ElementParameters>,
        panel: &'a Option<PanelInput>,
    ) -> Self {
        Self {
            position: *position,
            orientation,
            element_parameters: element_parameters.as_ref(),
            panel: panel.as_ref(),
        }
    }
    fn positioned(&self, dimension: u32, steering: &SteeringInput) -> PositionedArray {
        ArrayPattern::from_parts(
            Some(self.orientation.clone()),
            self.element_parameters.cloned(),
            self.panel.cloned(),
            dimension,
            steering,
        )
        .core(self.position)
    }
    fn resolved(&self) -> Value {
        json!({"position_m":self.position,"orientation":{
            "bearing_deg":self.orientation.bearing_deg,
            "downtilt_deg":self.orientation.downtilt_deg,
            "slant_deg":self.orientation.slant_deg}})
    }
}
struct TimelineReport<'a> {
    radio: &'a ResolvedRadio,
    tick: u64,
    t_s: f64,
    endpoints: [&'a EndpointState<'a>; 2],
}
impl<'a> TimelineReport<'a> {
    fn new(
        radio: &'a ResolvedRadio,
        tick: u64,
        t_s: f64,
        endpoints: [&'a EndpointState<'a>; 2],
    ) -> Self {
        Self {
            radio,
            tick,
            t_s,
            endpoints,
        }
    }
}
impl BudgetReport for TimelineReport<'_> {
    type Observation = Value;
    fn observation(
        &self,
        endpoint_gains: [[f64; 3]; 2],
        propagation: ([f64; 4], LosBranch),
        powers: [[f64; 2]; 2],
        snr_db: f64,
    ) -> Value {
        let mut row =
            JsonBudget::new(self.radio).observation(endpoint_gains, propagation, powers, snr_db);
        row["tick"] = json!(self.tick);
        row["t_s"] = json!(self.t_s);
        for (name, endpoint) in ["gnb", "ue"].into_iter().zip(self.endpoints) {
            let geometry = endpoint.resolved();
            let position = format!("{name}_position_m");
            let orientation = format!("{name}_orientation");
            row[position.as_str()] = geometry["position_m"].clone();
            row[orientation.as_str()] = geometry["orientation"].clone();
        }
        row
    }
}

/// The streamed-frame admission contract derived from an admitted scenario's nodes.
pub(crate) struct FrameContract {
    dynamic: Vec<String>,
}
impl FrameContract {
    /// Bind the dynamic node names of a resolved scenario without validating frames.
    pub(crate) fn new(nodes: &Value) -> Self {
        Self {
            dynamic: nodes
                .as_object()
                .map(|nodes| {
                    nodes
                        .iter()
                        .filter(|(_, node)| node.get("position_m").is_none())
                        .map(|(name, _)| name.clone())
                        .collect()
                })
                .unwrap_or_default(),
        }
    }
    /// Validate one streamed tick frame and return its canonical storage form.
    pub(crate) fn frame(&self, line: Value) -> Result<Value, crate::Failure> {
        let frame: BTreeMap<String, TickState> = serde_json::from_value(line)?;
        if frame.len() != self.dynamic.len()
            || self.dynamic.iter().any(|name| !frame.contains_key(name))
        {
            return Err("each tick must contain exactly the dynamic nodes".into());
        }
        let limits = NodeLimits::accepted();
        for state in frame.values() {
            limits
                .check(&state.position_m, &state.orientation)
                .map_err(|message| -> crate::Failure { message.into() })?;
        }
        serde_json::to_value(frame).map_err(|cause| cause.into())
    }
}

/// One parsed timeline scenario: the explicit resolved-value record produced
/// at the parse boundary — the resolved static configuration, the ordered
/// tick frames, the tick count and the provenance, ready for server-side
/// admission and evaluation.
pub(crate) struct TimelineScenario {
    pub(crate) configuration: Value,
    pub(crate) frames: Vec<Value>,
    pub(crate) tick_count: u64,
    pub(crate) provenance: Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScenarioDocument {
    kind: String,
    #[serde(flatten)]
    input: TimelineInput,
}

impl TimelineScenario {
    /// Parse a TOML scenario document into its resolved configuration and tick frames.
    pub(crate) fn parse(text: &str) -> Result<Self, crate::Failure> {
        let document: ScenarioDocument = toml::from_str(text)?;
        if document.kind != "link.uma-los.timeline" {
            return Err(format!("unsupported scenario kind: {}", document.kind).into());
        }
        let mut input = document.input;
        let ticks = input
            .ticks
            .take()
            .filter(|ticks| !ticks.is_empty())
            .ok_or_else(|| -> crate::Failure {
                "scenario TOML must declare at least one tick".into()
            })?;
        let workload = TimelineWorkload::new(&input);
        let configuration = workload
            .resolved()
            .map_err(|error| -> crate::Failure { error.to_string().into() })?;
        let provenance = workload.provenance();
        let contract = FrameContract::new(&configuration["nodes"]);
        let mut frames = Vec::with_capacity(ticks.len());
        for tick in &ticks {
            let frame = serde_json::to_value(tick)?;
            frames.push(contract.frame(frame)?);
        }
        let tick_count = frames.len() as u64;
        Ok(Self {
            configuration,
            frames,
            tick_count,
            provenance,
        })
    }
}

#[cfg(test)]
#[path = "timeline_tests.rs"]
mod tests;

/// One computed timeline row bound for flattening against the timeline columns.
pub(crate) struct TimelineRow<'a> {
    row: &'a Value,
}
impl<'a> TimelineRow<'a> {
    /// Bind one computed row without validating it.
    pub(crate) fn new(row: &'a Value) -> Self {
        Self { row }
    }
    /// Align this row with the flattened timeline columns.
    pub(crate) fn values(&self) -> Result<Vec<Value>, Failure> {
        let row = self.row;
        let mut values = vec![
            Reading::new(&row["tick"], "tick").number()?,
            Reading::new(&row["t_s"], "t_s").number()?,
        ];
        for position in ["gnb_position_m", "ue_position_m"] {
            let vector = Reading::new(&row[position], position).vector()?;
            if vector.len() != 3 {
                return Err(format!("{position} must contain three components").into());
            }
            for (axis, value) in ["x", "y", "z"].into_iter().zip(vector) {
                values.push(Reading::new(value, &format!("{position}_{axis}")).number()?);
            }
        }
        for orientation in ["gnb_orientation", "ue_orientation"] {
            for field in ["bearing_deg", "downtilt_deg", "slant_deg"] {
                let name = format!("{orientation}_{field}");
                values.push(Reading::new(&row[orientation][field], &name).number()?);
            }
        }
        values.extend(BudgetObservation::new(row).values()?);
        Ok(values)
    }
}

/// The ordered flattened columns of one timeline CSV result.
fn timeline_columns() -> Vec<Column> {
    let mut columns = vec![Column::number("tick", "1"), Column::number("t_s", "s")];
    for position in ["gnb_position_m", "ue_position_m"] {
        for axis in ["x", "y", "z"] {
            columns.push(Column::number(format!("{position}_{axis}"), "m"));
        }
    }
    for orientation in ["gnb_orientation", "ue_orientation"] {
        for field in ["bearing_deg", "downtilt_deg", "slant_deg"] {
            columns.push(Column::number(format!("{orientation}_{field}"), "deg"));
        }
    }
    columns.extend(BudgetColumns::new().columns());
    columns
}

struct PropagationColumns<'a> {
    prefix: &'a str,
}
impl<'a> PropagationColumns<'a> {
    fn new(prefix: &'a str) -> Self {
        Self { prefix }
    }
    fn columns(&self) -> Vec<Column> {
        let key = |name: &str| {
            if self.prefix.is_empty() {
                name.to_owned()
            } else {
                format!("{}_{name}", self.prefix)
            }
        };
        vec![
            Column::number(key("path_loss_db"), "dB"),
            Column::number(key("horizontal_distance_m"), "m"),
            Column::number(key("spatial_distance_m"), "m"),
            Column::number(key("breakpoint_m"), "m"),
            Column::string(key("branch")),
        ]
    }
}

struct PropagationObservation<'a> {
    prefix: &'a str,
    observation: &'a Value,
}
impl<'a> PropagationObservation<'a> {
    fn new(prefix: &'a str, observation: &'a Value) -> Self {
        Self {
            prefix,
            observation,
        }
    }
    fn values(&self) -> Result<Vec<Value>, Failure> {
        let key = |name: &str| {
            if self.prefix.is_empty() {
                name.to_owned()
            } else {
                format!("{}_{name}", self.prefix)
            }
        };
        Ok(vec![
            Reading::new(&self.observation["path_loss_db"], &key("path_loss_db")).number()?,
            Reading::new(
                &self.observation["horizontal_distance_m"],
                &key("horizontal_distance_m"),
            )
            .number()?,
            Reading::new(
                &self.observation["spatial_distance_m"],
                &key("spatial_distance_m"),
            )
            .number()?,
            Reading::new(&self.observation["breakpoint_m"], &key("breakpoint_m")).number()?,
            Reading::new(&self.observation["branch"], &key("branch")).string()?,
        ])
    }
}

struct BudgetEndpointColumns<'a> {
    name: &'a str,
}
impl<'a> BudgetEndpointColumns<'a> {
    fn new(name: &'a str) -> Self {
        Self { name }
    }
    fn columns(&self) -> Vec<Column> {
        let prefix = self.name;
        vec![
            Column::number(format!("{prefix}_element_gain_dbi"), "dBi"),
            Column::number(format!("{prefix}_array_power_gain_linear"), "1"),
            Column::number(format!("{prefix}_total_gain_dbi"), "dBi"),
        ]
    }
}

struct BudgetEndpoint<'a> {
    observation: &'a Value,
}
impl<'a> BudgetEndpoint<'a> {
    fn new(observation: &'a Value) -> Self {
        Self { observation }
    }
    fn values(&self) -> Result<Vec<Value>, Failure> {
        Ok(vec![
            Reading::new(&self.observation["element_gain_dbi"], "element_gain_dbi").number()?,
            Reading::new(
                &self.observation["array_power_gain_linear"],
                "array_power_gain_linear",
            )
            .number()?,
            Reading::new(&self.observation["total_gain_dbi"], "total_gain_dbi").number()?,
        ])
    }
}

struct BudgetColumns;
impl BudgetColumns {
    fn new() -> Self {
        Self
    }
    fn columns(&self) -> Vec<Column> {
        let mut columns = BudgetEndpointColumns::new("gnb").columns();
        columns.extend(BudgetEndpointColumns::new("ue").columns());
        columns.extend(PropagationColumns::new("propagation").columns());
        for key in [
            "received_signal_w",
            "received_signal_dbm",
            "noise_w",
            "noise_dbm",
            "snr_db",
            "signal_integration_bandwidth_hz",
            "noise_equivalent_bandwidth_hz",
        ] {
            let unit = match key {
                "received_signal_w" | "noise_w" => "W",
                "received_signal_dbm" | "noise_dbm" => "dBm",
                "snr_db" => "dB",
                _ => "Hz",
            };
            columns.push(Column::number(key, unit));
        }
        columns
    }
}

struct BudgetObservation<'a> {
    observation: &'a Value,
}
impl<'a> BudgetObservation<'a> {
    fn new(observation: &'a Value) -> Self {
        Self { observation }
    }
    fn values(&self) -> Result<Vec<Value>, Failure> {
        let mut values = BudgetEndpoint::new(&self.observation["gnb"]).values()?;
        values.extend(BudgetEndpoint::new(&self.observation["ue"]).values()?);
        values.extend(
            PropagationObservation::new("propagation", &self.observation["propagation"])
                .values()?,
        );
        for key in [
            "received_signal_w",
            "received_signal_dbm",
            "noise_w",
            "noise_dbm",
            "snr_db",
            "signal_integration_bandwidth_hz",
            "noise_equivalent_bandwidth_hz",
        ] {
            values.push(Reading::new(&self.observation[key], key).number()?);
        }
        Ok(values)
    }
}
