use super::array::{
    ArrayPattern, BudgetReference, JsonBudget, PanelInput, ResolvedTimelineRadio, SteeringInput,
    TimelineRadio, TimelineRadioFiniteness, TimelineRadioInput,
};
use super::phy::{DirectionalPhyInput, DirectionalResolvedPhy, PdschCurves, PhyTickFailure};
use super::{
    AdmissionError, ElementParameters, Evaluation, EvaluationFailure, Model, NonfiniteValue,
    Orientation, Pattern, PatternResponse,
};
use crate::Failure;

use crate::result_writer::{Column, Reading, ResultSession, ResultWriter};
use aestra_core::{
    ArrayLink, BudgetEvaluation, BudgetReport, InputValidity, LinkBudget, LinkDirection, LosBranch,
    PositionedArray,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;

mod diagnostics;
pub use diagnostics::{
    ConfigurationScope, JobErrorContext, ScenarioCause, ScenarioContextReport,
    ScenarioEvaluationError, ScenarioLocation,
};

/// The JSON-boundary finiteness of one node's authored antenna
/// configuration: panel spacings and element parameters must be
/// representable in the persisted configuration. The accepted numeric
/// envelope remains the core panel/parameter validity contract checked by
/// the worker preflight and evaluation.
struct NodeConfigFiniteness<'a> {
    node: &'a str,
    config: &'a NodeConfig,
}
impl<'a> NodeConfigFiniteness<'a> {
    /// Bind the node identity and its authored configuration without checking.
    fn new(node: &'a str, config: &'a NodeConfig) -> Self {
        Self { node, config }
    }
}
impl InputValidity for NodeConfigFiniteness<'_> {
    type Error = NonfiniteValue;
    fn validity(&self) -> Result<(), Self::Error> {
        let node = || Some(self.node.to_owned());
        if let Some(panel) = &self.config.panel
            && let Some((field, value)) = panel.nonfinite_spacing()
        {
            return Err(NonfiniteValue::new(node(), field, value));
        }
        if let Some(parameters) = &self.config.element_parameters {
            for (field, value) in [
                (
                    "horizontal_3db_beamwidth_deg",
                    parameters.horizontal_3db_beamwidth_deg,
                ),
                (
                    "vertical_3db_beamwidth_deg",
                    parameters.vertical_3db_beamwidth_deg,
                ),
                ("peak_gain_dbi", parameters.peak_gain_dbi),
                ("maximum_attenuation_db", parameters.maximum_attenuation_db),
                (
                    "vertical_sidelobe_attenuation_db",
                    parameters.vertical_sidelobe_attenuation_db,
                ),
            ] {
                if !value.is_finite() {
                    return Err(NonfiniteValue::new(node(), field, value));
                }
            }
        }
        Ok(())
    }
}

/// Bind one node antenna configuration failure to its panel or element scope.
fn scope_configuration(
    scenario_id: &str,
    node: &str,
    cause: aestra_core::InvalidInput,
    panel: bool,
) -> EvaluationFailure {
    let scope = if panel {
        ConfigurationScope::Panel {
            node: node.to_owned(),
        }
    } else {
        ConfigurationScope::Element {
            node: node.to_owned(),
        }
    };
    EvaluationFailure::Scenario(ScenarioEvaluationError::configuration(
        scenario_id,
        scope,
        ScenarioCause::Antenna(cause),
    ))
}

const SUBCARRIER_SPACING_HZ: [f64; 5] = [15000.0, 30000.0, 60000.0, 120000.0, 240000.0];

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct TimelineInput {
    pub(in crate::workload) schema_version: u32,
    pub(in crate::workload) model: Model,
    carrier_hz: f64,
    polarization: Option<String>,
    radio: Option<TimelineRadioInput>,
    phy: DirectionalPhyInput,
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
/// One rejected pose component: the offending coordinate or angle, its
/// observed value and the accepted finite inclusive bounds.
#[derive(Debug)]
pub(crate) struct PoseViolation {
    component: String,
    value: f64,
    minimum: f64,
    maximum: f64,
}
impl std::fmt::Display for PoseViolation {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            output,
            "{} is {}, expected finite within [{}, {}]",
            self.component, self.value, self.minimum, self.maximum
        )
    }
}
impl NodeLimits {
    pub(crate) fn accepted() -> Self {
        Self {
            position_m: -10000.0..=10000.0,
            orientation_deg: -180.0..=180.0,
        }
    }
    /// Check one position/orientation pair, returning the offending
    /// component, value and bounds instead of a generic message.
    pub(crate) fn check(
        &self,
        position_m: &[f64; 3],
        orientation: &Orientation,
    ) -> Result<(), PoseViolation> {
        for (axis, value) in position_m.iter().enumerate() {
            if !value.is_finite() || !self.position_m.contains(value) {
                return Err(PoseViolation {
                    component: format!("position_m[{axis}]"),
                    value: *value,
                    minimum: *self.position_m.start(),
                    maximum: *self.position_m.end(),
                });
            }
        }
        for (component, value) in [
            ("bearing_deg", orientation.bearing_deg),
            ("downtilt_deg", orientation.downtilt_deg),
            ("slant_deg", orientation.slant_deg),
        ] {
            if !value.is_finite() || !self.orientation_deg.contains(&value) {
                return Err(PoseViolation {
                    component: component.to_owned(),
                    value,
                    minimum: *self.orientation_deg.start(),
                    maximum: *self.orientation_deg.end(),
                });
            }
        }
        Ok(())
    }
}
impl Evaluation for TimelineWorkload<'_> {
    fn resolved(&self) -> Result<Value, AdmissionError> {
        let input = self.input;
        if input.schema_version != 3 {
            return Err(AdmissionError::Unsupported("supported schema_version: 3"));
        }
        if input.model.id != "uma-los-link-budget"
            || input
                .model
                .revision
                .as_deref()
                .is_some_and(|revision| revision != "uma-los-timeline-v4")
        {
            return Err(AdmissionError::Unsupported(
                "unsupported model/revision for the timeline workload",
            ));
        }
        if aestra_core::Carrier::Hertz(input.carrier_hz)
            .validity()
            .is_err()
        {
            return Err(AdmissionError::Unsupported(
                "supported carrier_hz: finite strictly inside (0.5e9, 100e9)",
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
        let radio = TimelineRadio::new(input.radio.as_ref()).resolved();
        TimelineRadioFiniteness::new(&radio)
            .validity()
            .map_err(AdmissionError::Nonfinite)?;
        let curves = PdschCurves::load().map_err(AdmissionError::Curves)?;
        let phy = DirectionalResolvedPhy::admitted(&input.phy, &curves)?;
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
        Ok(json!({"schema_version":3,"kind":"link.uma-los.timeline",
            "model":{"id":"uma-los-link-budget","revision":"uma-los-timeline-v4"},
            "carrier_hz":input.carrier_hz,"polarization":"matched-single",
            "radio":serde_json::to_value(&radio).map_err(AdmissionError::Configuration)?,
            "phy":phy.resolved(),
            "nodes":self.nodes()?}))
    }

    fn provenance(&self) -> Result<Value, Failure> {
        let radio = TimelineRadio::new(self.input.radio.as_ref()).resolved();
        let mut provenance = BudgetReference::new("uma-los-timeline-v4").provenance();
        provenance["time_convention"] = json!("slot-aligned-ticks-v1");
        provenance["link_interpretation"] = json!("independent-full-power-links-v1");
        provenance["uplink_radio"] = json!({
            "convention":"open-loop-full-power-uplink-v1",
            "ue_conducted_power_dbm":radio.uplink.tx_power_dbm,
            "gnb_noise_figure_db":radio.uplink.rx_noise_figure_db,
            "reference":"3GPP TS 38.101-1 UE power class 3 (23 dBm default); open-loop gNodeB NF (5 dB default)",
        });
        provenance["bler_curves"] = PdschCurves::load()?.provenance()?;
        Ok(provenance)
    }
}
impl TimelineWorkload<'_> {
    /// The immutable configuration preflight of one admitted scenario: both
    /// direction radios (reporting a direction-scoped power/NF failure at its
    /// own scope), gNB antenna, then each UE antenna in lexicographic order;
    /// panel then element parameters for each antenna. No pose, tick or link
    /// is invented: only the configured values are checked.
    fn preflight(
        &self,
        scenario_id: &str,
        radio: &ResolvedTimelineRadio,
    ) -> Result<(), EvaluationFailure> {
        radio.validity().map_err(|failure| {
            let scope = match failure.direction {
                Some(direction) => ConfigurationScope::DirectionRadio { direction },
                None => ConfigurationScope::SharedRadio,
            };
            EvaluationFailure::Scenario(ScenarioEvaluationError::configuration(
                scenario_id,
                scope,
                ScenarioCause::Budget(failure.cause),
            ))
        })?;
        self.node_validity(scenario_id, "gnb", 4)?;
        for ue_id in self.ue_ids() {
            self.node_validity(scenario_id, ue_id, 1)?;
        }
        Ok(())
    }
    /// The panel-then-element configuration validity of one roster node.
    fn node_validity(
        &self,
        scenario_id: &str,
        node: &str,
        dimension: u32,
    ) -> Result<(), EvaluationFailure> {
        let config = self.input.nodes.get(node).ok_or_else(|| {
            EvaluationFailure::Runtime(
                format!("preflight node {node} missing from the validated scenario").into(),
            )
        })?;
        let pattern = ArrayPattern::from_parts(
            None,
            config.element_parameters.as_ref().cloned(),
            config.panel.as_ref().cloned(),
            dimension,
            &SteeringInput::Geometric {},
        );
        pattern
            .panel_validity()
            .map_err(|cause| scope_configuration(scenario_id, node, cause, true))?;
        pattern
            .element_validity()
            .map_err(|cause| scope_configuration(scenario_id, node, cause, false))
    }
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
            NodeConfigFiniteness::new(name, node)
                .validity()
                .map_err(AdmissionError::Nonfinite)?;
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
        execution: &TimelineExecution<'_>,
        ticks: &dyn TickFrames,
        progress: &dyn crate::EvaluationProgress,
    ) -> Result<Option<Value>, EvaluationFailure> {
        let radio = TimelineRadio::new(self.input.radio.as_ref()).resolved();
        let slot_s = 15.0 / radio.subcarrier_spacing_hz;
        let layout = TimelineLayout::new();
        let expected = ExpectedObservations::admitted(execution.configuration);
        // The observation budget is checked before the result is opened, so a
        // forged or overflowing admitted count fails before any row is written.
        expected.budget()?;
        // Every immutable configuration is checked before the result session
        // opens: both direction radios first, then the gNB antenna, then each
        // UE antenna in lexicographic order, panel before element parameters.
        self.preflight(execution.scenario_id, &radio)?;
        let mut session = execution
            .writer
            .open(
                execution.path,
                execution.provenance,
                execution.configuration,
                &layout.columns(),
            )
            .map_err(EvaluationFailure::ResultStore)?;
        let ue_ids = self.ue_ids();
        // The full-duplex PHY ensemble is built once per job: one immutable
        // curve repository shared by every node, the gNodeB with its downlink
        // PDSCH load and one per-link uplink receive stream per UE, and one
        // full-duplex node per UE with its uplink PUSCH load and downlink
        // receive stream.
        let curves = PdschCurves::load().map_err(EvaluationFailure::Runtime)?;
        let phy = DirectionalResolvedPhy::admitted(&self.input.phy, &curves)
            .map_err(|cause| EvaluationFailure::Runtime(cause.to_string().into()))?;
        let mut drive = phy
            .drive(&curves, slot_s, &ue_ids)
            .map_err(EvaluationFailure::Runtime)?;
        let mut completed_ticks: u64 = 0;
        let mut written_rows: u64 = 0;
        for line in ticks.frames().map_err(|cause| ticks.frame_failure(cause))? {
            let frame: BTreeMap<String, TickState> =
                serde_json::from_value(line.map_err(|cause| ticks.frame_failure(cause))?)
                    .map_err(|cause| ticks.frame_failure(cause.into()))?;
            let gnb = self.state("gnb", &frame)?;
            let time = SlotTime::new(completed_ticks, slot_s).seconds()?;
            // The gNodeB ticks its downlink load once per tick before any UE
            // evaluation: the transmit half only binds the link and never
            // evaluates geometry, so its tick clock advances once per tick.
            let first_ue = *ue_ids.first().ok_or_else(|| -> EvaluationFailure {
                EvaluationFailure::Runtime("timeline roster has no UE".into())
            })?;
            let first_ue_state = self.state(first_ue, &frame)?;
            let downlink_blocks = DirectionalPair {
                carrier_hz: self.input.carrier_hz,
                radio: &radio,
                tick: completed_ticks,
                time,
                ue_id: first_ue,
                endpoints: [&gnb, &first_ue_state],
                frame: &frame,
            }
            .emit_downlink(&mut drive, execution.scenario_id)?;
            for ue_id in &ue_ids {
                // Cancellation is cooperative between UE evaluations: the
                // checkpoint runs immediately before each UE evaluation with
                // the count of fully completed ticks, so repeated equal
                // counts are valid polls within one tick. A refusal prevents
                // the next UE observation; a UE already permitted may finish.
                if !progress
                    .checkpoint(completed_ticks)
                    .map_err(EvaluationFailure::Runtime)?
                {
                    return Ok(None);
                }
                let ue = self.state(ue_id, &frame)?;
                let pair = DirectionalPair {
                    carrier_hz: self.input.carrier_hz,
                    radio: &radio,
                    tick: completed_ticks,
                    time,
                    ue_id,
                    endpoints: [&gnb, &ue],
                    frame: &frame,
                };
                pair.write_downlink(
                    &downlink_blocks,
                    &layout,
                    &mut drive,
                    session.as_mut(),
                    execution.scenario_id,
                )?;
                pair.write_uplink(&layout, &mut drive, session.as_mut(), execution.scenario_id)?;
                written_rows = written_rows.checked_add(2).ok_or_else(|| {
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

/// The admitted timeline job's publication context: the catalog identity
/// bound to every failure plus the result destination and frozen metadata.
/// The constructor only binds these values.
pub(crate) struct TimelineExecution<'a> {
    scenario_id: &'a str,
    writer: &'a dyn ResultWriter,
    path: &'a Path,
    provenance: &'a Value,
    configuration: &'a Value,
}
impl<'a> TimelineExecution<'a> {
    /// Bind the scenario identity and publication values without evaluation.
    pub(crate) fn new(
        scenario_id: &'a str,
        writer: &'a dyn ResultWriter,
        path: &'a Path,
        provenance: &'a Value,
        configuration: &'a Value,
    ) -> Self {
        Self {
            scenario_id,
            writer,
            path,
            provenance,
            configuration,
        }
    }
}

/// Execution of an admitted timeline scenario from a source of tick frames.
pub(crate) trait TimelineEvaluation {
    /// Evaluate one tick at a time from the frame source, writing each flattened
    /// result row to the job-owned CSV result and cooperating before each UE
    /// evaluation and once after the final tick.
    /// A missing or damaged source fails this job without terminating the worker.
    /// The bound execution context supplies the catalog identity for failures.
    fn controlled(
        &self,
        execution: &TimelineExecution<'_>,
        ticks: &dyn TickFrames,
        progress: &dyn crate::EvaluationProgress,
    ) -> Result<crate::EvaluationOutcome, EvaluationFailure>;
}
impl TimelineEvaluation for TimelineWorkload<'_> {
    fn controlled(
        &self,
        execution: &TimelineExecution<'_>,
        ticks: &dyn TickFrames,
        progress: &dyn crate::EvaluationProgress,
    ) -> Result<crate::EvaluationOutcome, EvaluationFailure> {
        self.table(execution, ticks, progress)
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
/// One evaluated link observation: the decorated budget row plus the link's
/// budget SNR, surfaced so the workload can drive the PHY receive half
/// against it after the immutable report has completed.
struct LinkObservation {
    row: Value,
    snr_db: f64,
}

struct TimelineReport<'a> {
    radio: &'a ResolvedTimelineRadio,
    direction: LinkDirection,
    tick: u64,
    t_s: f64,
    ue_id: &'a str,
    endpoints: [&'a EndpointState<'a>; 2],
}
impl<'a> TimelineReport<'a> {
    fn new(
        radio: &'a ResolvedTimelineRadio,
        direction: LinkDirection,
        tick: u64,
        t_s: f64,
        ue_id: &'a str,
        endpoints: [&'a EndpointState<'a>; 2],
    ) -> Self {
        Self {
            radio,
            direction,
            tick,
            t_s,
            ue_id,
            endpoints,
        }
    }
}
impl BudgetReport for TimelineReport<'_> {
    type Observation = LinkObservation;
    fn observation(
        &self,
        endpoint_gains: [[f64; 3]; 2],
        propagation: ([f64; 4], LosBranch),
        powers: [[f64; 2]; 2],
        snr_db: f64,
    ) -> Self::Observation {
        let mut row = JsonBudget::with_bandwidth(self.radio.channel_bandwidth_hz)
            .in_direction(self.direction)
            .observation(endpoint_gains, propagation, powers, snr_db);
        row["tick"] = json!(self.tick);
        row["t_s"] = json!(self.t_s);
        row["ue_id"] = json!(self.ue_id);
        row["direction"] = json!(self.direction.to_string());
        for (name, endpoint) in ["gnb", "ue"].into_iter().zip(self.endpoints) {
            let geometry = endpoint.resolved();
            let position = format!("{name}_position_m");
            let orientation = format!("{name}_orientation");
            row[position.as_str()] = geometry["position_m"].clone();
            row[orientation.as_str()] = geometry["orientation"].clone();
        }
        LinkObservation { row, snr_db }
    }
}

/// One (tick, UE) geometry bound for its two full-duplex exchanges: the
/// downlink transmits gNodeB-to-UE while the uplink transmits UE-to-gNodeB,
/// with the gNodeB geometrically steering its panel toward this UE in both
/// directions and the direction-scoped radio supplying power and noise figure.
struct DirectionalPair<'a> {
    carrier_hz: f64,
    radio: &'a ResolvedTimelineRadio,
    tick: u64,
    time: f64,
    ue_id: &'a str,
    endpoints: [&'a EndpointState<'a>; 2],
    frame: &'a BTreeMap<String, TickState>,
}
impl DirectionalPair<'_> {
    /// Run the gNodeB tick once for this tick's downlink emission.
    fn emit_downlink(
        &self,
        drive: &mut super::phy::PhyDrive,
        scenario_id: &str,
    ) -> Result<Vec<aestra_core::PhyMessage>, EvaluationFailure> {
        drive
            .dl_tick(self.frame, &self.budget(LinkDirection::Downlink))
            .map_err(|cause| self.phy_failure(LinkDirection::Downlink, scenario_id, cause))
    }
    /// Evaluate the downlink budget and UE receive half on the tick's already
    /// emitted blocks, then append the downlink row.
    fn write_downlink(
        &self,
        blocks: &[aestra_core::PhyMessage],
        layout: &TimelineLayout,
        drive: &mut super::phy::PhyDrive,
        session: &mut dyn ResultSession,
        scenario_id: &str,
    ) -> Result<(), EvaluationFailure> {
        let budget = self.budget(LinkDirection::Downlink);
        let observation = budget
            .budget(&self.report(LinkDirection::Downlink))
            .map_err(|cause| self.budget_failure(LinkDirection::Downlink, scenario_id, cause))?;
        let phy = drive
            .receive(self.ue_id, blocks, observation.snr_db)
            .map_err(|cause| self.phy_failure(LinkDirection::Downlink, scenario_id, cause))?;
        self.append(layout, session, observation, phy)
    }
    /// Evaluate the uplink link budget, this UE's own PUSCH emission and the
    /// gNodeB's per-link receive half for this UE, then append the uplink row.
    fn write_uplink(
        &self,
        layout: &TimelineLayout,
        drive: &mut super::phy::PhyDrive,
        session: &mut dyn ResultSession,
        scenario_id: &str,
    ) -> Result<(), EvaluationFailure> {
        let budget = self.budget(LinkDirection::Uplink);
        let blocks = drive
            .ul_tick(self.ue_id, self.frame, &budget)
            .map_err(|cause| self.phy_failure(LinkDirection::Uplink, scenario_id, cause))?;
        let observation = budget
            .budget(&self.report(LinkDirection::Uplink))
            .map_err(|cause| self.budget_failure(LinkDirection::Uplink, scenario_id, cause))?;
        let phy = drive
            .receive_ul(self.ue_id, &blocks, observation.snr_db)
            .map_err(|cause| self.phy_failure(LinkDirection::Uplink, scenario_id, cause))?;
        self.append(layout, session, observation, phy)
    }
    /// Build the direction's per-tick `ArrayLink` + `LinkBudget`.
    fn budget(&self, direction: LinkDirection) -> LinkBudget {
        let [gnb, ue] = self.endpoints;
        let link = match direction {
            LinkDirection::Downlink => ArrayLink::new(
                self.carrier_hz,
                gnb.positioned(4, &SteeringInput::Geometric {}),
                ue.positioned(1, &SteeringInput::LocalBoresight {}),
            ),
            LinkDirection::Uplink => ArrayLink::uplink(
                self.carrier_hz,
                ue.positioned(1, &SteeringInput::LocalBoresight {}),
                gnb.positioned(4, &SteeringInput::Geometric {}),
            ),
        };
        LinkBudget::new(link, self.radio.core(direction))
    }
    fn phy_failure(
        &self,
        direction: LinkDirection,
        scenario_id: &str,
        cause: crate::Failure,
    ) -> EvaluationFailure {
        EvaluationFailure::Runtime(
            PhyTickFailure::new(scenario_id, self.tick, self.ue_id, direction, cause).into(),
        )
    }
    fn budget_failure(
        &self,
        direction: LinkDirection,
        scenario_id: &str,
        cause: aestra_core::BudgetError,
    ) -> EvaluationFailure {
        EvaluationFailure::Scenario(ScenarioEvaluationError::link(
            scenario_id,
            self.tick,
            self.time,
            self.ue_id,
            direction,
            ScenarioCause::Budget(cause),
        ))
    }
    /// Decorate one evaluated observation with its PHY verdicts and append it.
    fn append(
        &self,
        layout: &TimelineLayout,
        session: &mut dyn ResultSession,
        observation: LinkObservation,
        phy: super::phy::PhyObservation,
    ) -> Result<(), EvaluationFailure> {
        let mut row = observation.row;
        phy.decorate(&mut row);
        let values = layout
            .values(&row)
            .map_err(EvaluationFailure::ResultStore)?;
        session.row(&values).map_err(EvaluationFailure::ResultStore)
    }
    /// The budget report bound to one direction of this (tick, UE) pair.
    fn report(&self, direction: LinkDirection) -> TimelineReport<'_> {
        TimelineReport::new(
            self.radio,
            direction,
            self.tick,
            self.time,
            self.ue_id,
            self.endpoints,
        )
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

/// One raw TOML tick frame at its known index, decoded with tick, node and
/// component context before any canonical JSON conversion. The constructor
/// binds the frame and the declared roster; `decoded()` performs the work.
struct RawFrame<'a> {
    index: usize,
    frame: &'a toml::Value,
    nodes: &'a [&'a str],
}
impl<'a> RawFrame<'a> {
    /// Bind one raw frame and the declared node roster without validating.
    fn new(index: usize, frame: &'a toml::Value, nodes: &'a [&'a str]) -> Self {
        Self {
            index,
            frame,
            nodes,
        }
    }
    fn failure(&self, node: &str, component: &str, cause: &str) -> crate::Failure {
        format!(
            "tick {}, node '{}', {}: {}",
            self.index, node, component, cause
        )
        .into()
    }
    /// The finite numeric value of one raw TOML number.
    fn number(&self, node: &str, component: &str, value: &toml::Value) -> Result<f64, Failure> {
        match value
            .as_float()
            .or_else(|| value.as_integer().map(|v| v as f64))
        {
            Some(number) if number.is_finite() => Ok(number),
            Some(number) => Err(self.failure(
                node,
                component,
                &format!("observed non-finite value {number}; expected a finite number"),
            )),
            None => Err(self.failure(node, component, "expected a finite number")),
        }
    }
    /// Decode this frame into its canonical JSON form, validating field
    /// presence, shape and numeric bounds per named node in the authored
    /// frame order (a TOML table iterates in key order, and membership is
    /// checked against the declared roster before decoding poses).
    fn decoded(&self) -> Result<Value, Failure> {
        let Some(table) = self.frame.as_table() else {
            return Err(format!("tick {} frame must be a table of node poses", self.index).into());
        };
        for name in self.nodes {
            if !table.contains_key(*name) {
                return Err(format!("tick {} frame is missing node '{}'", self.index, name).into());
            }
        }
        for name in table.keys() {
            if !self.nodes.contains(&name.as_str()) {
                return Err(format!(
                    "tick {} frame has unexpected node '{}'; expected the declared nodes {:?}",
                    self.index, name, self.nodes
                )
                .into());
            }
        }
        let limits = NodeLimits::accepted();
        let mut states = std::collections::BTreeMap::new();
        for name in self.nodes {
            let pose = table
                .get(*name)
                .and_then(toml::Value::as_table)
                .ok_or_else(|| {
                    self.failure(
                        name,
                        "pose",
                        "expected a table of position_m and orientation",
                    )
                })?;
            if !pose.contains_key("position_m") {
                return Err(self.failure(name, "position_m", "missing required field"));
            }
            if !pose.contains_key("orientation") {
                return Err(self.failure(name, "orientation", "missing required field"));
            }
            if pose.len() != 2 {
                return Err(self.failure(
                    name,
                    "pose",
                    "unexpected field; supported: position_m, orientation",
                ));
            }
            let coordinates = pose["position_m"]
                .as_array()
                .filter(|array| array.len() == 3)
                .ok_or_else(|| {
                    self.failure(
                        name,
                        "position_m",
                        "expected an array of exactly three numbers",
                    )
                })?;
            let mut position_m = [0.0; 3];
            for (axis, raw) in coordinates.iter().enumerate() {
                position_m[axis] = self.number(name, &format!("position_m[{axis}]"), raw)?;
            }
            let orientation = pose["orientation"]
                .as_table()
                .filter(|table| table.len() == 3)
                .ok_or_else(|| {
                    self.failure(
                        name,
                        "orientation",
                        "expected bearing_deg, downtilt_deg and slant_deg",
                    )
                })?;
            let mut angles = [0.0; 3];
            for (slot, field) in ["bearing_deg", "downtilt_deg", "slant_deg"]
                .into_iter()
                .enumerate()
            {
                let raw = orientation.get(field).ok_or_else(|| {
                    self.failure(name, field, "missing required orientation angle")
                })?;
                angles[slot] = self.number(name, field, raw)?;
            }
            let state = TickState {
                position_m,
                orientation: Orientation {
                    bearing_deg: angles[0],
                    downtilt_deg: angles[1],
                    slant_deg: angles[2],
                },
            };
            limits
                .check(&state.position_m, &state.orientation)
                .map_err(|violation: PoseViolation| {
                    self.failure(name, &violation.component, &violation.to_string())
                })?;
            states.insert((*name).to_owned(), state);
        }
        serde_json::to_value(states).map_err(|cause| cause.into())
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
    /// and validated tick frames. TOML syntax is parsed first; the raw tick
    /// array is then separated from the static configuration and each raw
    /// frame is traversed in authored order, decoding every named node's
    /// pose with tick/node/component context before any canonical JSON
    /// conversion, so a nonfinite TOML float never passes through
    /// `serde_json::Value` and loses its original value.
    fn parsed(&self) -> Result<TimelineScenario, crate::Failure>;
}
impl ScenarioParsing for ScenarioText<'_> {
    fn parsed(&self) -> Result<TimelineScenario, crate::Failure> {
        let mut raw: toml::Table = self.text.parse()?;
        let kind = raw
            .get("kind")
            .and_then(toml::Value::as_str)
            .ok_or_else(|| -> crate::Failure { "scenario TOML must declare a kind".into() })?;
        if kind != "link.uma-los.timeline" {
            return Err(format!("unsupported scenario kind: {kind}").into());
        }
        raw.remove("kind");
        let ticks = raw
            .remove("ticks")
            .and_then(|value| value.as_array().cloned())
            .filter(|frames| !frames.is_empty())
            .ok_or_else(|| -> crate::Failure {
                "scenario TOML must declare at least one tick".into()
            })?;
        let input: TimelineInput = toml::Value::Table(raw)
            .try_into()
            .map_err(|cause: toml::de::Error| -> crate::Failure { cause.to_string().into() })?;
        // Topology and frame validation precede the shared-selector checks,
        // preserving structural-before-selector traversal: every raw frame is
        // decoded in authored order with tick/node/component context before
        // the static configuration is resolved.
        let nodes: Vec<&str> = input.nodes.keys().map(String::as_str).collect();
        let mut frames = Vec::with_capacity(ticks.len());
        for (index, raw_frame) in ticks.iter().enumerate() {
            frames.push(RawFrame::new(index, raw_frame, &nodes).decoded()?);
        }
        let workload = TimelineWorkload::new(&input);
        let configuration = workload
            .resolved()
            .map_err(|error| -> crate::Failure { error.to_string().into() })?;
        let provenance = workload.provenance()?;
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
/// time, the UE identity, the `direction` dimension, both endpoint poses, the
/// complete directional link budget and the per-direction PHY columns,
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
            TimelineField::text(
                "direction",
                Box::new(|row| Reading::new(&row["direction"], "direction").string()),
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
    /// The ordered flattened PHY and traffic fields appended after the
    /// budget columns: the per-direction verdict sums and the offered and
    /// delivered bits of that direction's constant-bitrate load.
    fn phy_fields(&self) -> Vec<TimelineField> {
        vec![
            TimelineField::number(
                "phy_delivered",
                "1",
                Box::new(|row| Reading::new(&row["phy_delivered"], "phy_delivered").number()),
            ),
            TimelineField::number(
                "phy_errored",
                "1",
                Box::new(|row| Reading::new(&row["phy_errored"], "phy_errored").number()),
            ),
            TimelineField::number(
                "phy_bler",
                "1",
                Box::new(|row| Reading::new(&row["phy_bler"], "phy_bler").number()),
            ),
            TimelineField::number(
                "phy_offered_bits",
                "bit",
                Box::new(|row| Reading::new(&row["phy_offered_bits"], "phy_offered_bits").number()),
            ),
            TimelineField::number(
                "phy_goodput_bits",
                "bit",
                Box::new(|row| Reading::new(&row["phy_goodput_bits"], "phy_goodput_bits").number()),
            ),
        ]
    }
}
impl ObservationLayout for TimelineLayout {
    fn columns(&self) -> Vec<Column> {
        let mut columns: Vec<Column> = self.fields().iter().map(TimelineField::column).collect();
        columns.extend(self.budget.columns());
        columns.extend(self.phy_fields().iter().map(TimelineField::column));
        columns
    }
    fn values(&self, row: &Value) -> Result<Vec<Value>, Failure> {
        let mut values: Vec<Value> = self
            .fields()
            .iter()
            .map(|field| field.value(row))
            .collect::<Result<Vec<Value>, Failure>>()?;
        values.extend(self.budget.values(row)?);
        values.extend(
            self.phy_fields()
                .iter()
                .map(|field| field.value(row))
                .collect::<Result<Vec<Value>, Failure>>()?,
        );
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
    /// The tick-times-UE-times-direction observation count of the admitted
    /// configuration, rejecting overflow instead of silently wrapping.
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
        ticks
            .checked_mul(ue_count)
            .and_then(|pairs| pairs.checked_mul(2))
            .ok_or_else(|| {
                EvaluationFailure::Runtime(
                    "admitted tick_count times ue_count overflows u64".into(),
                )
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
