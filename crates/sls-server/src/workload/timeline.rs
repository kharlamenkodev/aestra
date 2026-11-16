use super::array::{
    ArrayPattern, BudgetReference, JsonBudget, PanelInput, Radio, RadioInput, ResolvedRadio,
    SteeringInput,
};
use super::{
    AdmissionError, CooperativeEvaluation, ElementParameters, Endpoint, EndpointPattern,
    EndpointPatternResponse, Evaluation, EvaluationFailure, Model, Orientation, Pattern,
    PatternResponse,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sls_core::{
    ArrayLink, BudgetEvaluation, BudgetRadio, BudgetReport, LinkBudget, LosBranch, PositionedArray,
};
use std::collections::BTreeMap;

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
    ticks: Vec<BTreeMap<String, TickState>>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NodeConfig {
    position_m: Option<[f64; 3]>,
    orientation: Option<Orientation>,
    panel: Option<PanelInput>,
    element_parameters: Option<ElementParameters>,
}
#[derive(Deserialize)]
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
        for (name, node) in &input.nodes {
            match (&node.position_m, &node.orientation) {
                (Some(position), Some(orientation)) => {
                    if !position
                        .iter()
                        .all(|value| value.is_finite() && (-10000.0..=10000.0).contains(value))
                    {
                        return Err(AdmissionError::Unsupported(
                            "position_m must be finite within [-10000,10000]",
                        ));
                    }
                    let angles = [
                        orientation.bearing_deg,
                        orientation.downtilt_deg,
                        orientation.slant_deg,
                    ];
                    if !angles
                        .iter()
                        .all(|value| value.is_finite() && (-180.0..=180.0).contains(value))
                    {
                        return Err(AdmissionError::Unsupported(
                            "orientation must be finite within [-180,180]",
                        ));
                    }
                    if input.ticks.iter().any(|tick| tick.contains_key(name)) {
                        return Err(AdmissionError::Unsupported(
                            "static nodes must not appear in ticks",
                        ));
                    }
                }
                (None, None) => {
                    if input.ticks.iter().any(|tick| !tick.contains_key(name)) {
                        return Err(AdmissionError::Unsupported(
                            "dynamic nodes must appear in every tick",
                        ));
                    }
                }
                _ => {
                    return Err(AdmissionError::Unsupported(
                        "each node must declare both position_m and orientation or neither",
                    ));
                }
            }
        }
        let dynamic: Vec<&str> = input
            .nodes
            .iter()
            .filter(|(_, node)| node.position_m.is_none())
            .map(|(name, _)| name.as_str())
            .collect();
        for tick in &input.ticks {
            if tick.len() != dynamic.len() || dynamic.iter().any(|name| !tick.contains_key(*name)) {
                return Err(AdmissionError::Unsupported(
                    "each tick must contain exactly the dynamic nodes",
                ));
            }
            for state in tick.values() {
                if !state
                    .position_m
                    .iter()
                    .all(|value| value.is_finite() && (-10000.0..=10000.0).contains(value))
                {
                    return Err(AdmissionError::Unsupported(
                        "position_m must be finite within [-10000,10000]",
                    ));
                }
                let angles = [
                    state.orientation.bearing_deg,
                    state.orientation.downtilt_deg,
                    state.orientation.slant_deg,
                ];
                if !angles
                    .iter()
                    .all(|value| value.is_finite() && (-180.0..=180.0).contains(value))
                {
                    return Err(AdmissionError::Unsupported(
                        "orientation must be finite within [-180,180]",
                    ));
                }
            }
        }
        if input.ticks.is_empty() {
            return Err(AdmissionError::Unsupported("ticks must not be empty"));
        }
        Ok(json!({"schema_version":1,"kind":"link.uma-los.timeline",
            "model":{"id":"uma-los-link-budget","revision":"uma-los-timeline-v1"},
            "carrier_hz":input.carrier_hz,"polarization":"matched-single",
            "radio":serde_json::to_value(&radio).map_err(AdmissionError::Configuration)?,
            "nodes":self.nodes()?, "ticks":self.ticks()}))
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
    fn ticks(&self) -> Value {
        let ticks = self
            .input
            .ticks
            .iter()
            .map(|tick| {
                let mut frame = serde_json::Map::new();
                for (name, state) in tick {
                    frame.insert(
                        name.clone(),
                        json!({"position_m":state.position_m,"orientation":{
                            "bearing_deg":state.orientation.bearing_deg,
                            "downtilt_deg":state.orientation.downtilt_deg,
                            "slant_deg":state.orientation.slant_deg}}),
                    );
                }
                Value::Object(frame)
            })
            .collect::<Vec<_>>();
        Value::Array(ticks)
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
        progress: &dyn crate::EvaluationProgress,
    ) -> Result<Option<Value>, EvaluationFailure> {
        let radio = Radio::new(self.input.radio.as_ref()).resolved();
        let slot_s = 15.0 / radio.subcarrier_spacing_hz;
        let count = self.input.ticks.len();
        let mut rows = Vec::with_capacity(count);
        for (tick, frame) in self.input.ticks.iter().enumerate() {
            let index =
                u64::try_from(tick).map_err(|cause| EvaluationFailure::Runtime(cause.into()))?;
            // Tick counts are bounded far below u32 by the admission request cap; every
            // u32 is exact in binary64, so the derived tick time keeps full precision.
            let order =
                u32::try_from(index).map_err(|cause| EvaluationFailure::Runtime(cause.into()))?;
            if !progress
                .checkpoint(index)
                .map_err(EvaluationFailure::Runtime)?
            {
                return Ok(None);
            }
            let gnb = self.state("gnb", frame)?;
            let ue = self.state("ue", frame)?;
            let link = ArrayLink::new(
                self.input.carrier_hz,
                gnb.positioned(4, &SteeringInput::Geometric {}),
                ue.positioned(1, &SteeringInput::LocalBoresight {}),
            );
            rows.push(
                LinkBudget::new(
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
                .map_err(EvaluationFailure::Budget)?,
            );
        }
        if !progress
            .checkpoint(
                u64::try_from(count).map_err(|cause| EvaluationFailure::Runtime(cause.into()))?,
            )
            .map_err(EvaluationFailure::Runtime)?
        {
            return Ok(None);
        }
        Ok(Some(json!({"rows": rows})))
    }
}
impl CooperativeEvaluation for TimelineWorkload<'_> {
    fn controlled(
        &self,
        progress: &dyn crate::EvaluationProgress,
    ) -> Result<crate::EvaluationOutcome, EvaluationFailure> {
        self.table(progress).map(|result| match result {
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

#[cfg(test)]
#[path = "timeline_tests.rs"]
mod tests;
