use super::array::{BudgetReference, PanelInput, Radio, RadioInput};
use super::{
    AdmissionError, ElementParameters, Endpoint, EndpointPattern, EndpointPatternResponse,
    Evaluation, Model, Orientation, Pattern, PatternResponse,
};
use serde::Deserialize;
use serde_json::{Value, json};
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
}

#[cfg(test)]
#[path = "timeline_tests.rs"]
mod tests;
