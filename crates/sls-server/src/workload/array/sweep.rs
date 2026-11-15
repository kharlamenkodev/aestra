use super::{
    AdmissionError, ArrayAntenna, ArrayObservation, ArrayPattern, ArrayReference, Evaluation,
    Model, SteeringInput,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sls_core::{
    AngularAxis, AngularGrid, AngularSweep, AxisEnd, GridResolution, PointResponse, SweepResponse,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct SweepInput {
    pub(in crate::workload) schema_version: u32,
    pub(in crate::workload) model: Model,
    carrier_hz: f64,
    origin_m: [f64; 3],
    distance_m: f64,
    grid: GridInput,
    gnb: ArrayAntenna,
    ue: ArrayAntenna,
    polarization: Option<String>,
}
#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct AxisInput {
    start_deg: f64,
    end_deg: f64,
    samples: u32,
    end: EndInput,
}
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "kebab-case")]
enum EndInput {
    Included,
    Excluded,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct GridInput {
    zenith: AxisInput,
    azimuth: AxisInput,
    convention: Option<String>,
    resolved_directions_deg: Option<Vec<[f64; 2]>>,
}
impl AxisInput {
    fn core(&self) -> AngularAxis {
        AngularAxis::new(
            self.start_deg,
            self.end_deg,
            self.samples,
            match self.end {
                EndInput::Included => AxisEnd::Included,
                EndInput::Excluded => AxisEnd::Excluded,
            },
        )
    }
}
impl GridInput {
    fn core(&self) -> AngularGrid {
        AngularGrid::new(self.zenith.core(), self.azimuth.core())
    }
}
pub(in crate::workload) struct SweepWorkload<'a> {
    input: &'a SweepInput,
}
impl<'a> SweepWorkload<'a> {
    pub(in crate::workload) fn new(input: &'a SweepInput) -> Self {
        Self { input }
    }
}
impl Evaluation for SweepWorkload<'_> {
    fn resolved(&self) -> Result<Value, AdmissionError> {
        let grid = &self.input.grid;
        let directions = grid.core().directions().map_err(AdmissionError::Grid)?;
        if grid
            .convention
            .as_deref()
            .is_some_and(|c| c != "angular-count-grid-v1")
            || grid
                .resolved_directions_deg
                .as_ref()
                .is_some_and(|resolved| *resolved != directions)
        {
            return Err(AdmissionError::Unsupported(
                "inconsistent resolved angular grid",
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
        let mut scalar = json!({"schema_version":1,"model":{"id":"3gpp-array","revision":"tr38901-19.1.0-array-v1"},
            "carrier_hz":self.input.carrier_hz,"polarization":"matched-single",
            "gnb":ArrayPattern::new(self.input.gnb.clone(),4,&SteeringInput::Geometric {}).resolved(),
            "ue":ArrayPattern::new(self.input.ue.clone(),1,&SteeringInput::LocalBoresight {}).resolved()});
        let mut entries =
            u64::try_from(directions.len()).map_err(|e| AdmissionError::Storage(e.into()))?;
        for endpoint in ["gnb", "ue"] {
            for axis in ["rows", "columns"] {
                entries = entries.saturating_mul(
                    scalar[endpoint]["panel"][axis]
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
        scalar["kind"] = json!("antenna.array.sweep");
        scalar["origin_m"] = json!(self.input.origin_m);
        scalar["distance_m"] = json!(self.input.distance_m);
        scalar["grid"] = json!({"convention":"angular-count-grid-v1", "zenith":grid.zenith,
            "azimuth":grid.azimuth,"resolved_directions_deg":directions});
        Ok(scalar)
    }
    fn observation(&self) -> Result<Value, crate::workload::EvaluationFailure> {
        let points = AngularSweep::new(
            self.input.grid.core(),
            self.input.carrier_hz,
            self.input.origin_m,
            self.input.distance_m,
            ArrayPattern::new(self.input.gnb.clone(), 4, &SteeringInput::Geometric {})
                .sweep_endpoint(),
            ArrayPattern::new(self.input.ue.clone(), 1, &SteeringInput::LocalBoresight {})
                .sweep_endpoint(),
        )
        .points()?;
        let mut rows = Vec::new();
        for (index, point) in points.iter().enumerate() {
            let ([zenith, azimuth], [gnb, ue]) = point.geometry();
            let [gt, gr] = point.element_observations()?;
            let [at, ar] = point.array_factors()?;
            let ([real, imaginary], phases) = point.wave_response()?;
            rows.push(
                json!({"index":index,"global_direction":{"zenith_deg":zenith,"azimuth_deg":azimuth},
                "gnb_position_m":gnb,"ue_position_m":ue,
                "gnb":ArrayObservation::new(gt,at).json(),"ue":ArrayObservation::new(gr,ar).json(),
                "coefficient":{"real":real,"imaginary":imaginary},"direct_path_phases_rad":phases}),
            );
        }
        let wavelength = 299792458.0 / self.input.carrier_hz;
        Ok(json!({"rows":rows,"wavelength_m":wavelength,
            "gnb_spacing_m":ArrayPattern::new(self.input.gnb.clone(),4,&SteeringInput::Geometric {}).spacing(wavelength),
            "ue_spacing_m":ArrayPattern::new(self.input.ue.clone(),1,&SteeringInput::LocalBoresight {}).spacing(wavelength)}))
    }
    fn provenance(&self) -> Value {
        let mut provenance = ArrayReference::new("tr38901-19.1.0-array-v1").provenance();
        provenance["grid_convention"] = json!("angular-count-grid-v1");
        provenance
    }
}
