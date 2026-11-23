use super::array::{
    ArrayPattern, BudgetReference, JsonBudget, PanelInput, Radio, RadioInput, ResolvedRadio,
    SteeringInput,
};
use super::{
    AdmissionError, ElementParameters, Evaluation, EvaluationFailure, Model, Orientation, Pattern,
    PatternResponse,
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
    /// Recorded by the server at scenario admission; never client-supplied.
    #[serde(default)]
    tick_count: Option<u64>,
    /// Recorded by the server at scenario admission; never client-supplied.
    #[serde(default)]
    ue_count: Option<u64>,
}
/// Static per-node configuration: antenna parameters only. Node poses belong
/// exclusively to tick frames; authored pose fields are rejected here.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NodeConfig {
    panel: Option<PanelInput>,
    element_parameters: Option<ElementParameters>,
}
#[derive(Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub(in crate::workload) struct TickState {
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
        if input.schema_version != 2 {
            return Err(AdmissionError::Unsupported("supported schema_version: 2"));
        }
        if input.model.id != "uma-los-link-budget"
            || input
                .model
                .revision
                .as_deref()
                .is_some_and(|revision| revision != "uma-los-timeline-v3")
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
        if input.nodes.keys().any(|name| name.is_empty()) {
            return Err(AdmissionError::Unsupported("node ids must be nonempty"));
        }
        if !input.nodes.keys().any(|name| name != "gnb") {
            return Err(AdmissionError::Unsupported("nodes must contain a ue node"));
        }
        if input.ticks.as_ref().is_some_and(|ticks| !ticks.is_empty()) {
            return Err(AdmissionError::Unsupported(
                "timeline ticks come from the server-owned scenario catalog",
            ));
        }
        if input.tick_count.is_some() {
            return Err(AdmissionError::Unsupported(
                "tick_count is recorded by the server at scenario admission",
            ));
        }
        if input.ue_count.is_some() {
            return Err(AdmissionError::Unsupported(
                "ue_count is recorded by the server at scenario admission",
            ));
        }
        Ok(json!({"schema_version":2,"kind":"link.uma-los.timeline",
            "model":{"id":"uma-los-link-budget","revision":"uma-los-timeline-v3"},
            "carrier_hz":input.carrier_hz,"polarization":"matched-single",
            "radio":serde_json::to_value(&radio).map_err(AdmissionError::Configuration)?,
            "nodes":self.nodes()?}))
    }

    fn provenance(&self) -> Value {
        let mut provenance = BudgetReference::new("uma-los-timeline-v3").provenance();
        provenance["time_convention"] = json!("slot-aligned-ticks-v1");
        provenance["link_interpretation"] = json!("independent-full-power-links-v1");
        provenance
    }
}
impl TimelineWorkload<'_> {
    /// The UE identities of the validated roster in lexicographic order;
    /// `BTreeMap` iteration is string-ordered and never declaration-ordered.
    fn ue_ids(&self) -> Vec<&str> {
        self.input
            .nodes
            .keys()
            .map(String::as_str)
            .filter(|name| *name != "gnb")
            .collect()
    }
    fn nodes(&self) -> Result<Value, AdmissionError> {
        let mut nodes = serde_json::Map::new();
        for (name, node) in &self.input.nodes {
            let mut entry = json!({"element_parameters":Pattern::new(node.element_parameters.as_ref()).resolved()});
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
        let tick = frame.get(name).ok_or_else(|| {
            EvaluationFailure::Runtime(
                format!("timeline frame for node {name} missing from the validated scenario")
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
        let layout = TimelineLayout::new();
        let expected = ExpectedObservations::admitted(configuration);
        // The observation budget is checked before the result is opened, so a
        // forged or overflowing admitted count fails before any row is written.
        expected.budget()?;
        let mut session = writer
            .open(path, provenance, configuration, &layout.columns())
            .map_err(EvaluationFailure::ResultStore)?;
        let ue_ids = self.ue_ids();
        let mut completed_ticks: u64 = 0;
        let mut written_rows: u64 = 0;
        for line in ticks.frames().map_err(|cause| ticks.frame_failure(cause))? {
            let frame: BTreeMap<String, TickState> =
                serde_json::from_value(line.map_err(|cause| ticks.frame_failure(cause))?)
                    .map_err(|cause| ticks.frame_failure(cause.into()))?;
            if !progress
                .checkpoint(completed_ticks)
                .map_err(EvaluationFailure::Runtime)?
            {
                return Ok(None);
            }
            let gnb = self.state("gnb", &frame)?;
            let time = SlotTime::new(completed_ticks, slot_s).seconds()?;
            for ue_id in &ue_ids {
                let ue = self.state(ue_id, &frame)?;
                // Every UE gets a freshly positioned and steered link: the gNB
                // tracks this UE geometrically and no steering state is shared.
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
                    completed_ticks,
                    time,
                    ue_id,
                    [&gnb, &ue],
                ))
                .map_err(EvaluationFailure::Budget)?;
                let values = layout
                    .values(&row)
                    .map_err(EvaluationFailure::ResultStore)?;
                session
                    .row(&values)
                    .map_err(EvaluationFailure::ResultStore)?;
                written_rows = written_rows.checked_add(1).ok_or_else(|| {
                    EvaluationFailure::Runtime("timeline row count overflow".into())
                })?;
            }
            completed_ticks = completed_ticks
                .checked_add(1)
                .ok_or_else(|| EvaluationFailure::Runtime("timeline tick count overflow".into()))?;
        }
        expected.reconcile(written_rows)?;
        if !progress
            .checkpoint(completed_ticks)
            .map_err(EvaluationFailure::Runtime)?
        {
            return Ok(None);
        }
        session.finish().map_err(EvaluationFailure::ResultStore)?;
        Ok(Some(json!({"rows": written_rows})))
    }
}
/// A source of tick frames read one at a time, in order.
pub(crate) trait TickFrames {
    /// Open an iterator over the ordered tick frames of this source.
    fn frames(&self) -> Result<Box<dyn Iterator<Item = Result<Value, Failure>> + '_>, Failure>;
    /// Classify one frame-level failure from this source, so a memory-source
    /// parse fault is never mislabeled as a store failure.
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
    ue_id: &'a str,
    endpoints: [&'a EndpointState<'a>; 2],
}
impl<'a> TimelineReport<'a> {
    fn new(
        radio: &'a ResolvedRadio,
        tick: u64,
        t_s: f64,
        ue_id: &'a str,
        endpoints: [&'a EndpointState<'a>; 2],
    ) -> Self {
        Self {
            radio,
            tick,
            t_s,
            ue_id,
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
        row["ue_id"] = json!(self.ue_id);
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

/// Slot-aligned observation time of one tick: the tick index times the slot
/// duration. Integers through 2^53 are exact in binary64; larger indices are
/// an explicit representation failure, never a silent precision loss and not
/// a physical UE-count or tick-count limit.
struct SlotTime {
    index: u64,
    slot_s: f64,
}
impl SlotTime {
    /// Bind the tick index and the resolved slot duration without conversion.
    fn new(index: u64, slot_s: f64) -> Self {
        Self { index, slot_s }
    }
}
/// The derived observation time in seconds of one slot-aligned tick.
trait TickSeconds {
    fn seconds(&self) -> Result<f64, EvaluationFailure>;
}
impl TickSeconds for SlotTime {
    fn seconds(&self) -> Result<f64, EvaluationFailure> {
        const TWO_POW_32: f64 = 4_294_967_296.0;
        const EXACT_LIMIT: u64 = 1 << 53;
        if self.index > EXACT_LIMIT {
            return Err(EvaluationFailure::Runtime(
                format!(
                    "tick index {} exceeds the 2^53 binary64-exact representation limit",
                    self.index
                )
                .into(),
            ));
        }
        let high = u32::try_from(self.index >> 32)
            .map_err(|cause| EvaluationFailure::Runtime(cause.into()))?;
        let low = u32::try_from(self.index & 0xffff_ffff)
            .map_err(|cause| EvaluationFailure::Runtime(cause.into()))?;
        Ok(self.slot_s * (f64::from(high) * TWO_POW_32 + f64::from(low)))
    }
}

/// The frame admission contract derived from a parsed scenario's resolved
/// node roster: every tick frame must carry the complete pose of every
/// declared node. The constructor only binds the resolved nodes.
pub(crate) struct FrameContract<'a> {
    nodes: &'a Value,
}
/// Validation of typed scenario tick frames against the declared node roster.
pub(crate) trait FrameValidation {
    /// Validate one parsed tick frame and return its canonical storage form.
    /// Validating the typed TOML decode directly avoids an intermediate JSON
    /// decoding step per frame.
    fn validated(&self, frame: &BTreeMap<String, TickState>) -> Result<Value, crate::Failure>;
}
impl<'a> FrameContract<'a> {
    /// Bind the declared node names of a resolved scenario without validating frames.
    pub(crate) fn new(nodes: &'a Value) -> Self {
        Self { nodes }
    }
}
impl FrameValidation for FrameContract<'_> {
    fn validated(&self, frame: &BTreeMap<String, TickState>) -> Result<Value, crate::Failure> {
        let nodes = self
            .nodes
            .as_object()
            .ok_or("scenario nodes must be a resolved object")?;
        if frame.len() != nodes.len() || nodes.keys().any(|name| !frame.contains_key(name)) {
            return Err("each tick frame must contain exactly the declared nodes".into());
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
#[derive(Debug)]
pub(crate) struct TimelineScenario {
    pub(crate) configuration: Value,
    pub(crate) frames: Vec<Value>,
    pub(crate) tick_count: u64,
    pub(crate) ue_count: u64,
    pub(crate) provenance: Value,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ScenarioDocument {
    kind: String,
    #[serde(flatten)]
    input: TimelineInput,
}

/// One TOML scenario document, held as text; parsing is explicit behavior
/// owned by the workload module, where `TimelineInput` is visible.
pub(crate) struct ScenarioText<'a> {
    text: &'a str,
}
impl<'a> ScenarioText<'a> {
    /// Bind the document text without parsing it.
    pub(crate) fn new(text: &'a str) -> Self {
        Self { text }
    }
}
/// Parsing of one bound scenario document into its resolved boundary record.
pub(crate) trait ScenarioParsing {
    /// Parse the TOML document into its resolved configuration, provenance
    /// and validated tick frames.
    fn parsed(&self) -> Result<TimelineScenario, crate::Failure>;
}
impl ScenarioParsing for ScenarioText<'_> {
    fn parsed(&self) -> Result<TimelineScenario, crate::Failure> {
        let document: ScenarioDocument = toml::from_str(self.text)?;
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
        for frame in &ticks {
            frames.push(contract.validated(frame)?);
        }
        let tick_count = u64::try_from(frames.len())
            .map_err(|cause| -> crate::Failure { cause.to_string().into() })?;
        let ue_count = u64::try_from(input.nodes.keys().filter(|name| *name != "gnb").count())
            .map_err(|cause| -> crate::Failure { cause.to_string().into() })?;
        Ok(TimelineScenario {
            configuration,
            frames,
            tick_count,
            ue_count,
            provenance,
        })
    }
}

#[cfg(test)]
#[path = "timeline_tests.rs"]
mod tests;

/// The shared behavioral contract between header generation, row flattening
/// and stored-result validation of one flattened observation table: one
/// object answers both the ordered unit-bearing columns and the aligned row
/// values, so the written header and the flattened rows can never drift apart.
pub(crate) trait ObservationLayout {
    /// The ordered unit-bearing columns of one flattened observation.
    fn columns(&self) -> Vec<Column>;
    /// Align one computed observation row with these columns.
    fn values(&self, row: &Value) -> Result<Vec<Value>, Failure>;
}

/// One flattened field of the timeline observation layout: a single ordered
/// descriptor supplies both the unit-bearing column and the value reading of
/// one row, so the written header and the flattened rows can never drift apart.
struct TimelineField {
    column: Column,
    reading: RowReading,
}
/// The row-reading behavior bound to one timeline field.
type RowReading = Box<dyn Fn(&Value) -> Result<Value, Failure>>;
impl TimelineField {
    /// Bind one numeric field and its row reading without evaluating anything.
    fn number(key: &str, unit: &str, reading: RowReading) -> Self {
        Self {
            column: Column::number(key, unit),
            reading,
        }
    }
    /// Bind one textual field and its row reading without evaluating anything.
    fn text(key: &str, reading: RowReading) -> Self {
        Self {
            column: Column::string(key),
            reading,
        }
    }
    /// The unit-bearing header cell of this field.
    fn column(&self) -> Column {
        self.column.clone()
    }
    /// This field's cell of one computed observation row.
    fn value(&self, row: &Value) -> Result<Value, Failure> {
        (self.reading)(row)
    }
}

/// The canonical flattened observation layout of the timeline CSV: tick,
/// time, the UE identity, both endpoint poses and the complete link budget,
/// decorating the shared budget-column description.
pub(crate) struct TimelineLayout {
    budget: BudgetColumns,
}
impl TimelineLayout {
    /// Bind the budget-column description this layout decorates.
    pub(crate) fn new() -> Self {
        Self {
            budget: BudgetColumns::new(),
        }
    }
    /// The ordered flattened fields preceding the budget columns: the single
    /// source from which both the header columns and the row flattening derive.
    fn fields(&self) -> Vec<TimelineField> {
        let mut fields = vec![
            TimelineField::number(
                "tick",
                "1",
                Box::new(|row| Reading::new(&row["tick"], "tick").number()),
            ),
            TimelineField::number(
                "t_s",
                "s",
                Box::new(|row| Reading::new(&row["t_s"], "t_s").number()),
            ),
            TimelineField::text(
                "ue_id",
                Box::new(|row| Reading::new(&row["ue_id"], "ue_id").string()),
            ),
        ];
        for position in ["gnb_position_m", "ue_position_m"] {
            for (axis, index) in [("x", 0), ("y", 1), ("z", 2)] {
                let base = position.to_owned();
                let key_owned = format!("{position}_{axis}");
                let key = key_owned.clone();
                fields.push(TimelineField::number(
                    &key_owned,
                    "m",
                    Box::new(move |row| {
                        let vector = Reading::new(&row[base.as_str()], &base).vector()?;
                        if vector.len() != 3 {
                            return Err(format!("{base} must contain three components").into());
                        }
                        Reading::new(&vector[index], &key).number()
                    }),
                ));
            }
        }
        for orientation in ["gnb_orientation", "ue_orientation"] {
            for field in ["bearing_deg", "downtilt_deg", "slant_deg"] {
                let key_owned = format!("{orientation}_{field}");
                let base = orientation.to_owned();
                let component = field.to_owned();
                let key = key_owned.clone();
                fields.push(TimelineField::number(
                    &key_owned,
                    "deg",
                    Box::new(move |row| {
                        Reading::new(&row[base.as_str()][component.as_str()], &key).number()
                    }),
                ));
            }
        }
        fields
    }
}
impl ObservationLayout for TimelineLayout {
    fn columns(&self) -> Vec<Column> {
        let mut columns: Vec<Column> = self.fields().iter().map(TimelineField::column).collect();
        columns.extend(self.budget.columns());
        columns
    }
    fn values(&self, row: &Value) -> Result<Vec<Value>, Failure> {
        let mut values: Vec<Value> = self
            .fields()
            .iter()
            .map(|field| field.value(row))
            .collect::<Result<Vec<Value>, Failure>>()?;
        values.extend(self.budget.values(row)?);
        Ok(values)
    }
}

/// The checked observation-count contract of an admitted timeline job: binds
/// the admitted configuration at construction; the count arithmetic itself is
/// explicit behavior, performed before any row is written and reconciled
/// against the written rows before completion.
struct ExpectedObservations<'a> {
    configuration: &'a Value,
}
impl<'a> ExpectedObservations<'a> {
    /// Bind the admitted configuration without extracting or validating its counts.
    fn admitted(configuration: &'a Value) -> Self {
        Self { configuration }
    }
}
/// The observation-budget arithmetic and reconciliation of one admitted job.
trait ObservationBudget {
    /// The tick-times-UE observation count of the admitted configuration,
    /// rejecting overflow instead of silently wrapping.
    fn budget(&self) -> Result<u64, EvaluationFailure>;
    /// Verify a written row count against the admitted observation budget.
    fn reconcile(&self, written_rows: u64) -> Result<(), EvaluationFailure>;
}
impl ObservationBudget for ExpectedObservations<'_> {
    fn budget(&self) -> Result<u64, EvaluationFailure> {
        let ticks = self.configuration["tick_count"].as_u64().ok_or_else(|| {
            EvaluationFailure::Runtime("admitted configuration has no tick_count".into())
        })?;
        let ue_count = self.configuration["ue_count"].as_u64().ok_or_else(|| {
            EvaluationFailure::Runtime("admitted configuration has no ue_count".into())
        })?;
        ticks.checked_mul(ue_count).ok_or_else(|| {
            EvaluationFailure::Runtime("admitted tick_count times ue_count overflows u64".into())
        })
    }
    fn reconcile(&self, written_rows: u64) -> Result<(), EvaluationFailure> {
        let expected = self.budget()?;
        if written_rows != expected {
            return Err(EvaluationFailure::Runtime(
                format!(
                    "written {written_rows} rows differ from the admitted {expected} observations"
                )
                .into(),
            ));
        }
        Ok(())
    }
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
}
impl ObservationLayout for BudgetColumns {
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
    fn values(&self, row: &Value) -> Result<Vec<Value>, Failure> {
        let mut values = BudgetEndpoint::new(&row["gnb"]).values()?;
        values.extend(BudgetEndpoint::new(&row["ue"]).values()?);
        values.extend(PropagationObservation::new("propagation", &row["propagation"]).values()?);
        for key in [
            "received_signal_w",
            "received_signal_dbm",
            "noise_w",
            "noise_dbm",
            "snr_db",
            "signal_integration_bandwidth_hz",
            "noise_equivalent_bandwidth_hz",
        ] {
            values.push(Reading::new(&row[key], key).number()?);
        }
        Ok(values)
    }
}
