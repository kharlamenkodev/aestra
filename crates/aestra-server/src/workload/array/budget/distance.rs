use super::super::{ArrayAntenna, ArrayPattern, SteeringInput};
use super::{BudgetReference, JsonBudget, Radio, RadioInput, ResolvedRadio};
use crate::workload::CooperativeEvaluation;
use crate::workload::{AdmissionError, Evaluation, EvaluationFailure, Model};
use aestra_core::{
    BudgetRadio, BudgetReport, DistanceEvaluation, DistanceGrid, DistanceReport,
    DistanceResolution, DistanceSweep, DistanceTrack, LosBranch,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct DistanceInput {
    pub(in crate::workload) schema_version: u32,
    pub(in crate::workload) model: Model,
    carrier_hz: f64,
    track: TrackInput,
    grid: GridInput,
    gnb: ArrayAntenna,
    ue: ArrayAntenna,
    radio: Option<RadioInput>,
    polarization: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct TrackInput {
    gnb_position_m: [f64; 3],
    ue_height_m: f64,
    azimuth_deg: f64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GridInput {
    start_m: f64,
    end_m: f64,
    samples: u32,
    convention: Option<String>,
    resolved_distances_m: Option<Vec<f64>>,
}
impl GridInput {
    fn core(&self) -> DistanceGrid {
        DistanceGrid::new(self.start_m, self.end_m, self.samples)
    }
}
pub(in crate::workload) struct DistanceWorkload<'a> {
    input: &'a DistanceInput,
}
impl<'a> DistanceWorkload<'a> {
    pub(in crate::workload) fn new(input: &'a DistanceInput) -> Self {
        Self { input }
    }
}
impl Evaluation for DistanceWorkload<'_> {
    fn resolved(&self) -> Result<Value, AdmissionError> {
        let grid = &self.input.grid;
        let distances = grid.core().distances_m().map_err(AdmissionError::Grid)?;
        if grid
            .convention
            .as_deref()
            .is_some_and(|v| v != "distance-count-inclusive-v1")
            || grid
                .resolved_distances_m
                .as_ref()
                .is_some_and(|v| *v != distances)
        {
            return Err(AdmissionError::Unsupported(
                "inconsistent resolved distance grid",
            ));
        }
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
        let gnb =
            ArrayPattern::new(self.input.gnb.clone(), 4, &SteeringInput::Geometric {}).resolved();
        let ue = ArrayPattern::new(self.input.ue.clone(), 1, &SteeringInput::LocalBoresight {})
            .resolved();
        let mut entries = u64::from(grid.samples);
        for endpoint in [&gnb, &ue] {
            for axis in ["rows", "columns"] {
                entries = entries.saturating_mul(
                    endpoint["panel"][axis]
                        .as_u64()
                        .ok_or(AdmissionError::Unsupported("invalid panel size"))?,
                );
            }
        }
        if entries > 65536 {
            return Err(AdmissionError::Unsupported(
                "sweep exceeds 65536 direct-path phase entries",
            ));
        }
        Ok(json!({"schema_version":1,"kind":"link.uma-los.sweep",
            "model":{"id":"uma-los-link-budget","revision":"uma-los-distance-v1"},
            "carrier_hz":self.input.carrier_hz,"track":self.input.track,
            "grid":{"start_m":grid.start_m,"end_m":grid.end_m,"samples":grid.samples,
                "convention":"distance-count-inclusive-v1","resolved_distances_m":distances},
            "gnb":gnb,"ue":ue,"polarization":"matched-single",
            "radio":Radio::new(self.input.radio.as_ref()).resolved()}))
    }

    fn provenance(&self) -> Result<Value, crate::Failure> {
        let mut provenance = BudgetReference::new("uma-los-distance-v1").provenance();
        provenance["grid_convention"] = json!("distance-count-inclusive-v1");
        provenance["geometry_convention"] = json!("fixed-height-radial-track-v1");
        Ok(provenance)
    }
}
impl DistanceWorkload<'_> {
    fn table(
        &self,
        progress: &dyn crate::EvaluationProgress,
    ) -> Result<Option<Value>, EvaluationFailure> {
        let radio = Radio::new(self.input.radio.as_ref()).resolved();
        let track = &self.input.track;
        let sweep = DistanceSweep::new(
            self.input.grid.core(),
            DistanceTrack::new(track.gnb_position_m, track.ue_height_m, track.azimuth_deg),
            self.input.carrier_hz,
            [
                ArrayPattern::new(self.input.gnb.clone(), 4, &SteeringInput::Geometric {})
                    .sweep_endpoint(),
                ArrayPattern::new(self.input.ue.clone(), 1, &SteeringInput::LocalBoresight {})
                    .sweep_endpoint(),
            ],
            BudgetRadio::new(
                radio.total_conducted_power_dbm,
                radio.channel_bandwidth_hz,
                radio.subcarrier_spacing_hz,
                radio.source_temperature_k,
                radio.ue_noise_figure_db,
            ),
        );
        let count = self
            .input
            .grid
            .core()
            .distances_m()
            .map_err(|cause| EvaluationFailure::Distance(aestra_core::DistanceError::Grid(cause)))?
            .len();
        let mut rows = Vec::new();
        for index in 0..count {
            if !progress
                .checkpoint(
                    u64::try_from(index)
                        .map_err(|cause| EvaluationFailure::Runtime(cause.into()))?,
                )
                .map_err(EvaluationFailure::Runtime)?
            {
                return Ok(None);
            }
            rows.push(
                sweep
                    .row(index, &JsonDistance::new(&radio))
                    .map_err(EvaluationFailure::Distance)?,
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
        Ok(Some(json!({"rows":rows})))
    }
}

struct JsonDistance<'a> {
    radio: &'a ResolvedRadio,
}
impl<'a> JsonDistance<'a> {
    fn new(radio: &'a ResolvedRadio) -> Self {
        Self { radio }
    }
}
impl BudgetReport for JsonDistance<'_> {
    type Observation = Value;
    fn observation(
        &self,
        gains: [[f64; 3]; 2],
        propagation: ([f64; 4], LosBranch),
        powers: [[f64; 2]; 2],
        snr: f64,
    ) -> Value {
        JsonBudget::new(self.radio).observation(gains, propagation, powers, snr)
    }
}
impl DistanceReport for JsonDistance<'_> {
    fn row(
        &self,
        index: usize,
        distance: f64,
        positions: [[f64; 3]; 2],
        global: [f64; 2],
        local: [[f64; 3]; 2],
        mut budget: Value,
    ) -> Value {
        budget["index"] = json!(index);
        budget["sample_distance_m"] = json!(distance);
        budget["gnb_position_m"] = json!(positions[0]);
        budget["ue_position_m"] = json!(positions[1]);
        budget["global_direction"] = json!({"zenith_deg":global[0], "azimuth_deg":global[1]});
        for (name, [theta, phi, _]) in ["gnb", "ue"].into_iter().zip(local) {
            budget[name]["zenith_deg"] = json!(theta);
            budget[name]["azimuth_deg"] = json!(phi);
        }
        budget
    }
}

impl CooperativeEvaluation for DistanceWorkload<'_> {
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
