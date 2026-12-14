use super::{Evaluation, Model};
use crate::jobs::AdmissionError;
use crate::workload::ScalarObservation;
use aestra_core::{Carrier, LosBranch, LosDistance, LosGeometry, Propagation, UmaLos};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct LosInput {
    pub(super) schema_version: u32,
    pub(super) model: Model,
    carrier: Frequency,
    geometry: Geometry,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Frequency {
    value: f64,
    unit: FrequencyUnit,
}
#[derive(Deserialize)]
enum FrequencyUnit {
    Hz,
    GHz,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Geometry {
    distance_m: f64,
    representation: Representation,
    bs_height_m: f64,
    ut_height_m: f64,
}
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum Representation {
    Horizontal,
    Spatial,
}

pub(super) struct LosWorkload<'a> {
    input: &'a LosInput,
}
impl<'a> LosWorkload<'a> {
    pub(super) fn new(input: &'a LosInput) -> Self {
        Self { input }
    }
    fn path(&self) -> UmaLos {
        let g = &self.input.geometry;
        let distance = match g.representation {
            Representation::Horizontal => LosDistance::Horizontal(g.distance_m),
            Representation::Spatial => LosDistance::Spatial(g.distance_m),
        };
        let frequency = match self.input.carrier.unit {
            FrequencyUnit::Hz => Carrier::Hertz(self.input.carrier.value),
            FrequencyUnit::GHz => Carrier::Gigahertz(self.input.carrier.value),
        };
        UmaLos::new(
            LosGeometry::new(distance, g.bs_height_m, g.ut_height_m),
            frequency,
        )
    }
}
impl Evaluation for LosWorkload<'_> {
    fn resolved(&self) -> Result<Value, AdmissionError> {
        let g = &self.input.geometry;
        Ok(
            json!({"schema_version":1,"kind":"propagation.uma-los.evaluate",
            "model":{"id":"3gpp-uma-los","revision":"tr38901-19.1.0-uma-los-v1"},
            "carrier":{"value":self.input.carrier.value,"unit":match self.input.carrier.unit {FrequencyUnit::Hz=>"Hz",FrequencyUnit::GHz=>"GHz"}},
            "geometry":{"distance_m":g.distance_m,"representation":match g.representation {Representation::Horizontal=>"horizontal",Representation::Spatial=>"spatial"},
                "bs_height_m":g.bs_height_m,"ut_height_m":g.ut_height_m}}),
        )
    }

    fn provenance(&self) -> Result<Value, crate::Failure> {
        Ok(
            json!({"engine_version":env!("CARGO_PKG_VERSION"),"model_id":"3gpp-uma-los",
            "model_revision":"tr38901-19.1.0-uma-los-v1",
            "references":[{"document":"3GPP TR 38.901","version":"19.1.0","release":19,
                "clauses":["7.4.1 Table 7.4.1-1 UMa LOS; notes 1, 2, 6, 7"],"role":"baseline"}],
            "speed_of_light_m_per_s":300000000.0,"effective_environment_height_m":1.0,
            "propagation":"deterministic-outdoor-los","shadow_fading":"disabled",
            "support_contract":"uma-los-deterministic-low-ut-v1"}),
        )
    }
}

impl ScalarObservation for LosWorkload<'_> {
    fn observation(&self) -> Result<Value, crate::workload::EvaluationFailure> {
        let path = self.path();
        let loss = path.attenuation_db()?;
        let [horizontal, spatial] = path.distances_m()?;
        Ok(
            json!({"path_loss_db":loss,"horizontal_distance_m":horizontal,"spatial_distance_m":spatial,
            "breakpoint_m":path.breakpoint_m()?,"branch":match path.branch()? {
                LosBranch::BeforeOrAtBreakpoint=>"pl1",LosBranch::AfterBreakpoint=>"pl2"}}),
        )
    }
}
