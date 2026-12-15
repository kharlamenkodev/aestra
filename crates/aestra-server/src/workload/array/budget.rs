use super::super::NonfiniteValue;
use super::{ArrayEndpoint, ArrayPattern, ArrayReference, SteeringInput};
use crate::workload::ScalarObservation;
use crate::workload::{AdmissionError, Evaluation, EvaluationFailure, Model};
use aestra_core::{
    ArrayLink, BudgetEvaluation, BudgetReport, InputValidity, LinkBudget, LosBranch,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct BudgetInput {
    pub(in crate::workload) schema_version: u32,
    pub(in crate::workload) model: Model,
    carrier_hz: f64,
    gnb: ArrayEndpoint,
    ue: ArrayEndpoint,
    polarization: Option<String>,
    radio: Option<RadioInput>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::workload) struct RadioInput {
    total_conducted_power_dbm: Option<f64>,
    channel_bandwidth_hz: Option<f64>,
    subcarrier_spacing_hz: Option<f64>,
    source_temperature_k: Option<f64>,
    ue_noise_figure_db: Option<f64>,
}
pub(in crate::workload) struct Radio<'a> {
    input: Option<&'a RadioInput>,
}
impl<'a> Radio<'a> {
    pub(in crate::workload) fn new(input: Option<&'a RadioInput>) -> Self {
        Self { input }
    }
    pub(in crate::workload) fn resolved(&self) -> ResolvedRadio {
        ResolvedRadio {
            total_conducted_power_dbm: self
                .input
                .and_then(|r| r.total_conducted_power_dbm)
                .unwrap_or(46.0),
            channel_bandwidth_hz: self
                .input
                .and_then(|r| r.channel_bandwidth_hz)
                .unwrap_or(20e6),
            subcarrier_spacing_hz: self
                .input
                .and_then(|r| r.subcarrier_spacing_hz)
                .unwrap_or(30e3),
            source_temperature_k: self
                .input
                .and_then(|r| r.source_temperature_k)
                .unwrap_or(290.0),
            ue_noise_figure_db: self.input.and_then(|r| r.ue_noise_figure_db).unwrap_or(7.0),
        }
    }
}
#[derive(Serialize)]
pub(in crate::workload) struct ResolvedRadio {
    pub(in crate::workload) total_conducted_power_dbm: f64,
    pub(in crate::workload) channel_bandwidth_hz: f64,
    pub(in crate::workload) subcarrier_spacing_hz: f64,
    pub(in crate::workload) source_temperature_k: f64,
    pub(in crate::workload) ue_noise_figure_db: f64,
}
/// The authored timeline radio of schema v3: the shared passband, subcarrier
/// spacing and source temperature stay top-level while transmit power and
/// receive noise figure are scoped per direction.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::workload) struct TimelineRadioInput {
    channel_bandwidth_hz: Option<f64>,
    subcarrier_spacing_hz: Option<f64>,
    source_temperature_k: Option<f64>,
    downlink: Option<DirectionRadioInput>,
    uplink: Option<DirectionRadioInput>,
}
/// One direction's authored transmit power and receive noise figure.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::workload) struct DirectionRadioInput {
    tx_power_dbm: Option<f64>,
    rx_noise_figure_db: Option<f64>,
}
/// The boundary resolver filling schema-v3 radio defaults without evaluating.
pub(in crate::workload) struct TimelineRadio<'a> {
    input: Option<&'a TimelineRadioInput>,
}
impl<'a> TimelineRadio<'a> {
    /// Bind the optional authored radio section without resolving it.
    pub(in crate::workload) fn new(input: Option<&'a TimelineRadioInput>) -> Self {
        Self { input }
    }
    /// The fully defaulted, serializable timeline radio snapshot.
    pub(in crate::workload) fn resolved(&self) -> ResolvedTimelineRadio {
        let direction =
            |scope: Option<&'a DirectionRadioInput>, power: f64, nf: f64| ResolvedDirectionRadio {
                tx_power_dbm: scope.and_then(|d| d.tx_power_dbm).unwrap_or(power),
                rx_noise_figure_db: scope.and_then(|d| d.rx_noise_figure_db).unwrap_or(nf),
            };
        ResolvedTimelineRadio {
            channel_bandwidth_hz: self
                .input
                .and_then(|r| r.channel_bandwidth_hz)
                .unwrap_or(20e6),
            subcarrier_spacing_hz: self
                .input
                .and_then(|r| r.subcarrier_spacing_hz)
                .unwrap_or(30e3),
            source_temperature_k: self
                .input
                .and_then(|r| r.source_temperature_k)
                .unwrap_or(290.0),
            downlink: direction(self.input.and_then(|r| r.downlink.as_ref()), 46.0, 7.0),
            uplink: direction(self.input.and_then(|r| r.uplink.as_ref()), 23.0, 5.0),
        }
    }
}
/// The resolved schema-v3 timeline radio: shared physics plus the gNodeB
/// downlink (46 dBm / 7 dB) and UE uplink (23 dBm / 5 dB) direction scopes.
#[derive(Serialize)]
pub(in crate::workload) struct ResolvedTimelineRadio {
    pub(in crate::workload) channel_bandwidth_hz: f64,
    pub(in crate::workload) subcarrier_spacing_hz: f64,
    pub(in crate::workload) source_temperature_k: f64,
    pub(in crate::workload) downlink: ResolvedDirectionRadio,
    pub(in crate::workload) uplink: ResolvedDirectionRadio,
}
/// One resolved direction's transmit power and receive noise figure.
#[derive(Serialize)]
pub(in crate::workload) struct ResolvedDirectionRadio {
    pub(in crate::workload) tx_power_dbm: f64,
    pub(in crate::workload) rx_noise_figure_db: f64,
}
impl ResolvedTimelineRadio {
    /// The core link-budget radio of one direction, combining the shared
    /// physics with that direction's transmit power and receive noise figure.
    pub(in crate::workload) fn core(
        &self,
        direction: aestra_core::LinkDirection,
    ) -> aestra_core::Radio {
        let scope = match direction {
            aestra_core::LinkDirection::Downlink => &self.downlink,
            aestra_core::LinkDirection::Uplink => &self.uplink,
        };
        aestra_core::Radio::new(
            scope.tx_power_dbm,
            self.channel_bandwidth_hz,
            self.subcarrier_spacing_hz,
            self.source_temperature_k,
            scope.rx_noise_figure_db,
        )
    }
    /// Both directions' core radio envelopes checked through the one core
    /// validity contract before any row is written, attributing power/NF
    /// violations to their direction and shared-physics violations to the
    /// shared radio.
    pub(in crate::workload) fn validity(&self) -> Result<(), TimelineRadioError> {
        for direction in [
            aestra_core::LinkDirection::Downlink,
            aestra_core::LinkDirection::Uplink,
        ] {
            if let Err(cause) = self.core(direction).validity() {
                let scoped = matches!(
                    &cause,
                    aestra_core::BudgetError::Radio(invalid)
                        if aestra_core::InvalidInputReporting::report(invalid, &DirectionalField)
                );
                return Err(TimelineRadioError {
                    direction: scoped.then_some(direction),
                    cause,
                });
            }
        }
        Ok(())
    }
}
/// One resolved timeline-radio validity failure with its direction scope when
/// the offending parameter belongs to one direction rather than shared physics.
pub(in crate::workload) struct TimelineRadioError {
    pub(in crate::workload) direction: Option<aestra_core::LinkDirection>,
    pub(in crate::workload) cause: aestra_core::BudgetError,
}
/// Identifies whether a rejected core radio field is direction-scoped.
struct DirectionalField;
impl aestra_core::InvalidInputReport for DirectionalField {
    type Observation = bool;
    fn observation(&self, field: &str, _: f64, _: f64, _: f64) -> bool {
        matches!(field, "tx_power_dbm" | "rx_noise_figure_db")
    }
}
/// The JSON-boundary finiteness of the resolved timeline radio's seven
/// physical parameters; the numeric envelope stays in core `Radio::validity`.
pub(in crate::workload) struct TimelineRadioFiniteness<'a> {
    radio: &'a ResolvedTimelineRadio,
}
impl<'a> TimelineRadioFiniteness<'a> {
    /// Bind the resolved timeline radio without checking it.
    pub(in crate::workload) fn new(radio: &'a ResolvedTimelineRadio) -> Self {
        Self { radio }
    }
}
impl InputValidity for TimelineRadioFiniteness<'_> {
    type Error = NonfiniteValue;
    fn validity(&self) -> Result<(), Self::Error> {
        for (field, value) in [
            (
                "radio.channel_bandwidth_hz",
                self.radio.channel_bandwidth_hz,
            ),
            (
                "radio.subcarrier_spacing_hz",
                self.radio.subcarrier_spacing_hz,
            ),
            (
                "radio.source_temperature_k",
                self.radio.source_temperature_k,
            ),
            (
                "radio.downlink.tx_power_dbm",
                self.radio.downlink.tx_power_dbm,
            ),
            (
                "radio.downlink.rx_noise_figure_db",
                self.radio.downlink.rx_noise_figure_db,
            ),
            ("radio.uplink.tx_power_dbm", self.radio.uplink.tx_power_dbm),
            (
                "radio.uplink.rx_noise_figure_db",
                self.radio.uplink.rx_noise_figure_db,
            ),
        ] {
            if !value.is_finite() {
                return Err(NonfiniteValue::new(None, field, value));
            }
        }
        Ok(())
    }
}

pub(in crate::workload) struct BudgetWorkload<'a> {
    input: &'a BudgetInput,
}
impl<'a> BudgetWorkload<'a> {
    pub(in crate::workload) fn new(input: &'a BudgetInput) -> Self {
        Self { input }
    }
}
impl Evaluation for BudgetWorkload<'_> {
    fn resolved(&self) -> Result<Value, AdmissionError> {
        if self
            .input
            .polarization
            .as_deref()
            .is_some_and(|p| p != "matched-single")
        {
            return Err(AdmissionError::Unsupported(
                "supported polarization: matched-single",
            ));
        }
        Ok(json!({"schema_version":1,"kind":"link.uma-los.evaluate",
            "model":{"id":"uma-los-link-budget","revision":"uma-los-budget-v1"},
            "carrier_hz":self.input.carrier_hz,"polarization":"matched-single",
            "gnb":self.input.gnb.resolved(4,&SteeringInput::Geometric {}),
            "ue":self.input.ue.resolved(1,&SteeringInput::LocalBoresight {}),
            "radio":Radio::new(self.input.radio.as_ref()).resolved()}))
    }

    fn provenance(&self) -> Result<Value, crate::Failure> {
        Ok(BudgetReference::new("uma-los-budget-v1").provenance())
    }
}
pub(in crate::workload) struct BudgetReference {
    revision: &'static str,
}
impl BudgetReference {
    pub(in crate::workload) fn new(revision: &'static str) -> Self {
        Self { revision }
    }
    pub(in crate::workload) fn provenance(&self) -> Value {
        json!({"engine_version":env!("CARGO_PKG_VERSION"),"model_id":"uma-los-link-budget",
            "model_revision":self.revision,
            "antenna":ArrayReference::new("tr38901-19.1.0-array-v1").provenance(),
            "propagation":{"model_revision":"tr38901-19.1.0-uma-los-v1",
                "speed_of_light_m_per_s":300000000,"effective_environment_height_m":1,
                "reference":"3GPP TR 38.901 V19.1.0 Table 7.4.1-1 notes 1,2,6,7",
                "shadow_fading":"disabled","support_contract":"uma-los-deterministic-low-ut-v1"},
            "boltzmann_j_per_k":1.380649e-23,"noise_figure_reference_temperature_k":290,
            "power_convention":"total-conducted-unit-norm-v1",
            "bandwidth_convention":"matched-rectangular-channel-v1",
            "noise_convention":"source-plus-fixed-receiver-temperature-v1",
            "subcarrier_spacing_role":"validated-metadata-only",
            "references":["BIPM SI defining constants (2019 SI)",
                "Analog Devices System Noise-Figure Analysis for Modern Radio Receivers 2013-06-14",
                "3GPP TS 38.104 V19.4.0 5.3.1/5.3.2 (bandwidth distinction only)",
                "3GPP TS 38.211 V19.3.0 4.2/4.4.4.1 (SCS metadata; no allocation)"]})
    }
}
pub(in crate::workload) struct JsonBudget {
    channel_bandwidth_hz: f64,
    direction: aestra_core::LinkDirection,
}
impl JsonBudget {
    pub(in crate::workload) fn new(radio: &ResolvedRadio) -> Self {
        Self::with_bandwidth(radio.channel_bandwidth_hz)
    }
    /// Bind only the common passband when the direction-scoped radio already
    /// validated its own envelope; endpoints default to downlink order.
    pub(in crate::workload) fn with_bandwidth(channel_bandwidth_hz: f64) -> Self {
        Self {
            channel_bandwidth_hz,
            direction: aestra_core::LinkDirection::Downlink,
        }
    }
    /// Bind the link direction so positional tx/rx gains map back to the
    /// physical `gnb` and `ue` node identities.
    pub(in crate::workload) fn in_direction(
        mut self,
        direction: aestra_core::LinkDirection,
    ) -> Self {
        self.direction = direction;
        self
    }
}
impl BudgetReport for JsonBudget {
    type Observation = Value;
    fn observation(
        &self,
        [tx, rx]: [[f64; 3]; 2],
        ([loss, horizontal, spatial, breakpoint], branch): ([f64; 4], LosBranch),
        [[signal_w, signal_dbm], [noise_w, noise_dbm]]: [[f64; 2]; 2],
        snr_db: f64,
    ) -> Value {
        let [first, second] = [
            EndpointBudget::new(tx).json(),
            EndpointBudget::new(rx).json(),
        ];
        let [gnb, ue] = match self.direction {
            aestra_core::LinkDirection::Downlink => [first, second],
            aestra_core::LinkDirection::Uplink => [second, first],
        };
        json!({"gnb":gnb,"ue":ue,
            "propagation":{"path_loss_db":loss,"horizontal_distance_m":horizontal,
                "spatial_distance_m":spatial,"breakpoint_m":breakpoint,
                "branch":match branch { LosBranch::BeforeOrAtBreakpoint=>"pl1",LosBranch::AfterBreakpoint=>"pl2" }},
            "received_signal_w":signal_w,"received_signal_dbm":signal_dbm,
            "noise_w":noise_w,"noise_dbm":noise_dbm,"snr_db":snr_db,
            "signal_integration_bandwidth_hz":self.channel_bandwidth_hz,
            "noise_equivalent_bandwidth_hz":self.channel_bandwidth_hz,
            "bandwidth_convention":"matched-rectangular-channel-v1",
            "noise_convention":"source-plus-fixed-receiver-temperature-v1"})
    }
}
struct EndpointBudget {
    gains: [f64; 3],
}
impl EndpointBudget {
    fn new(gains: [f64; 3]) -> Self {
        Self { gains }
    }
    fn json(&self) -> Value {
        let [element, array, total] = self.gains;
        json!({"element_gain_dbi":element,"array_power_gain_linear":array,"total_gain_dbi":total})
    }
}

mod distance;
pub(in crate::workload) use distance::{DistanceInput, DistanceWorkload};

impl ScalarObservation for BudgetWorkload<'_> {
    fn observation(&self) -> Result<Value, EvaluationFailure> {
        let gnb = ArrayPattern::new(self.input.gnb.antenna(), 4, &SteeringInput::Geometric {});
        let ue = ArrayPattern::new(
            self.input.ue.antenna(),
            1,
            &SteeringInput::LocalBoresight {},
        );
        let link = ArrayLink::new(
            self.input.carrier_hz,
            gnb.core(self.input.gnb.position_m),
            ue.core(self.input.ue.position_m),
        );
        let radio = Radio::new(self.input.radio.as_ref()).resolved();
        LinkBudget::new(
            link,
            aestra_core::Radio::new(
                radio.total_conducted_power_dbm,
                radio.channel_bandwidth_hz,
                radio.subcarrier_spacing_hz,
                radio.source_temperature_k,
                radio.ue_noise_figure_db,
            ),
        )
        .budget(&JsonBudget::new(&radio))
        .map_err(EvaluationFailure::Budget)
    }
}
