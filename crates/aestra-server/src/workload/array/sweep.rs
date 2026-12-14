use super::{
    AdmissionError, ArrayAntenna, ArrayObservation, ArrayPattern, ArrayReference, Evaluation,
    Model, SteeringInput,
};
use crate::workload::CooperativeEvaluation;
use aestra_core::{
    AngularAxis, AngularGrid, AngularSweep, AxisEnd, GridResolution, PointResponse, SweepResponse,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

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

    fn provenance(&self) -> Result<Value, crate::Failure> {
        let mut provenance = ArrayReference::new("tr38901-19.1.0-array-v1").provenance();
        provenance["grid_convention"] = json!("angular-count-grid-v1");
        Ok(provenance)
    }
}
impl SweepWorkload<'_> {
    fn table(
        &self,
        progress: &dyn crate::EvaluationProgress,
    ) -> Result<Option<Value>, crate::EvaluationFailure> {
        let directions = self
            .input
            .grid
            .core()
            .directions()
            .map_err(aestra_core::SweepError::Grid)?;
        let count = directions.len();
        let mut rows = Vec::new();
        for (index, direction) in directions.into_iter().enumerate() {
            if !progress
                .checkpoint(
                    u64::try_from(index)
                        .map_err(|cause| crate::EvaluationFailure::Runtime(cause.into()))?,
                )
                .map_err(crate::EvaluationFailure::Runtime)?
            {
                return Ok(None);
            }
            let [theta, phi] = direction;
            let point = AngularSweep::new(
                AngularGrid::new(
                    AngularAxis::new(theta, theta, 1, AxisEnd::Included),
                    AngularAxis::new(phi, phi, 1, AxisEnd::Included),
                ),
                self.input.carrier_hz,
                self.input.origin_m,
                self.input.distance_m,
                ArrayPattern::new(self.input.gnb.clone(), 4, &SteeringInput::Geometric {})
                    .sweep_endpoint(),
                ArrayPattern::new(self.input.ue.clone(), 1, &SteeringInput::LocalBoresight {})
                    .sweep_endpoint(),
            )
            .points()
            .map_err(|error| match error {
                aestra_core::SweepError::Point { cause, .. } => {
                    aestra_core::SweepError::Point { index, cause }
                }
                grid => grid,
            })?
            .into_iter()
            .next()
            .ok_or_else(|| {
                crate::EvaluationFailure::Runtime("singleton sweep returned no point".into())
            })?;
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
        if !progress
            .checkpoint(
                u64::try_from(count)
                    .map_err(|cause| crate::EvaluationFailure::Runtime(cause.into()))?,
            )
            .map_err(crate::EvaluationFailure::Runtime)?
        {
            return Ok(None);
        }
        let wavelength = 299792458.0 / self.input.carrier_hz;
        Ok(Some(json!({"rows":rows,"wavelength_m":wavelength,
            "gnb_spacing_m":ArrayPattern::new(self.input.gnb.clone(),4,&SteeringInput::Geometric {}).spacing(wavelength),
            "ue_spacing_m":ArrayPattern::new(self.input.ue.clone(),1,&SteeringInput::LocalBoresight {}).spacing(wavelength)})))
    }
}

impl CooperativeEvaluation for SweepWorkload<'_> {
    fn controlled(
        &self,
        progress: &dyn crate::EvaluationProgress,
    ) -> Result<crate::EvaluationOutcome, crate::EvaluationFailure> {
        self.table(progress).map(|result| match result {
            Some(result) => crate::EvaluationOutcome::Complete(result),
            None => crate::EvaluationOutcome::Cancelled,
        })
    }
}
