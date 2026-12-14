use super::{ArrayLink, GridError, SweepEndpoint};
use crate::{ArrayResponse, BudgetError, BudgetEvaluation, BudgetRadio, BudgetReport, LinkBudget};

/// A bounded, inclusive horizontal count grid in metres.
#[derive(Clone)]
pub struct DistanceGrid {
    start: f64,
    end: f64,
    samples: u32,
}
impl DistanceGrid {
    /// Bind the endpoints and count; resolution validates them.
    pub fn new(start: f64, end: f64, samples: u32) -> Self {
        Self {
            start,
            end,
            samples,
        }
    }
}
/// Deterministic distance-grid resolution, independent of physical applicability.
pub trait DistanceResolution {
    /// Return at most 256 strictly ascending values, with exact included endpoints.
    fn distances_m(&self) -> Result<Vec<f64>, GridError>;
}
impl DistanceResolution for DistanceGrid {
    fn distances_m(&self) -> Result<Vec<f64>, GridError> {
        if !self.start.is_finite()
            || !self.end.is_finite()
            || self.start < 0.0
            || self.end < 0.0
            || !(1..=256).contains(&self.samples)
            || (self.samples == 1 && self.start != self.end)
            || (self.samples > 1 && self.start >= self.end)
        {
            return Err(GridError::new(
                "distance grid requires finite nonnegative bounds, 1..256 samples, equal singleton or increasing interval",
            ));
        }
        let mut values = Vec::new();
        for i in 0..self.samples {
            let value = if i == 0 {
                self.start
            } else if i == self.samples - 1 {
                self.end
            } else {
                self.start + (self.end - self.start) * (f64::from(i) / f64::from(self.samples - 1))
            };
            if !value.is_finite() || values.last().is_some_and(|previous| value <= *previous) {
                return Err(GridError::new("distance samples collapse or overflow"));
            }
            values.push(value);
        }
        Ok(values)
    }
}
/// A flat-ground radial track; endpoints keep their mechanical orientations.
#[derive(Clone)]
pub struct DistanceTrack {
    origin: [f64; 3],
    height: f64,
    azimuth: f64,
}
impl DistanceTrack {
    /// Bind gNodeB center metres, fixed UE height metres and global azimuth degrees.
    pub fn new(origin: [f64; 3], height: f64, azimuth: f64) -> Self {
        Self {
            origin,
            height,
            azimuth,
        }
    }
    fn positions(&self, distance: f64) -> Result<[[f64; 3]; 2], BudgetError> {
        if !self.azimuth.is_finite() || !(-180.0..180.0).contains(&self.azimuth) {
            return Err(BudgetError::Antenna(crate::InvalidInput {
                field: "track_azimuth_deg",
                value: self.azimuth,
                minimum: -180.0,
                maximum: 180.0_f64.next_down(),
            }));
        }
        let (s, c) = self.azimuth.to_radians().sin_cos();
        Ok([
            self.origin,
            [
                self.origin[0] + distance * c,
                self.origin[1] + distance * s,
                self.height,
            ],
        ])
    }
}
/// Caller-owned row representation composed with the accepted budget report.
pub trait DistanceReport: BudgetReport {
    /// Represent the zero-based index and horizontal sample in metres.
    /// Centers are `[gNodeB, UE][x,y,z]` metres; global is departure `[zenith,azimuth]`
    /// degrees; local is `[gNodeB, UE][zenith degrees,azimuth degrees,element dBi]`.
    /// The budget is the caller representation supplied by the accepted budget report.
    fn row(
        &self,
        index: usize,
        distance_m: f64,
        positions_m: [[f64; 3]; 2],
        global: [f64; 2],
        local: [[f64; 3]; 2],
        budget: Self::Observation,
    ) -> Self::Observation;
}
/// One static scenario evaluated independently at every track distance.
pub struct DistanceSweep {
    grid: DistanceGrid,
    track: DistanceTrack,
    carrier: f64,
    endpoints: [SweepEndpoint; 2],
    radio: BudgetRadio,
}
impl DistanceSweep {
    /// Bind grid, track, carrier Hz, `[gNodeB, UE]` antennas and aggregate radio assumptions.
    pub fn new(
        grid: DistanceGrid,
        track: DistanceTrack,
        carrier: f64,
        endpoints: [SweepEndpoint; 2],
        radio: BudgetRadio,
    ) -> Self {
        Self {
            grid,
            track,
            carrier,
            endpoints,
            radio,
        }
    }
}
/// Complete ordered distance-budget evaluation.
pub trait DistanceEvaluation {
    /// Return the complete bounded table or an indexed causal error, never partial success.
    fn rows<R: DistanceReport>(&self, report: &R) -> Result<Vec<R::Observation>, DistanceError>;
    /// Evaluate an indexed row, preserving the complete grid and size contract.
    fn row<R: DistanceReport>(
        &self,
        index: usize,
        report: &R,
    ) -> Result<R::Observation, DistanceError>;
}
impl DistanceEvaluation for DistanceSweep {
    fn rows<R: DistanceReport>(&self, report: &R) -> Result<Vec<R::Observation>, DistanceError> {
        let distances = self.grid.distances_m().map_err(DistanceError::Grid)?;
        let entries =
            self.endpoints
                .iter()
                .fold(u64::from(self.grid.samples), |count, endpoint| {
                    count
                        .saturating_mul(u64::from(endpoint.panel.rows))
                        .saturating_mul(u64::from(endpoint.panel.columns))
                });
        if entries > 65536 {
            return Err(DistanceError::Grid(GridError::new(
                "sweep exceeds 65536 direct-path phase entries",
            )));
        }
        (0..distances.len())
            .map(|index| self.row(index, report))
            .collect()
    }
    fn row<R: DistanceReport>(
        &self,
        index: usize,
        report: &R,
    ) -> Result<R::Observation, DistanceError> {
        let distances = self.grid.distances_m().map_err(DistanceError::Grid)?;
        let distance = *distances
            .get(index)
            .ok_or_else(|| DistanceError::Grid(GridError::new("row index exceeds grid")))?;
        let entries =
            self.endpoints
                .iter()
                .fold(u64::from(self.grid.samples), |count, endpoint| {
                    count
                        .saturating_mul(u64::from(endpoint.panel.rows))
                        .saturating_mul(u64::from(endpoint.panel.columns))
                });
        if entries > 65536 {
            return Err(DistanceError::Grid(GridError::new(
                "sweep exceeds 65536 direct-path phase entries",
            )));
        }
        let positions = self
            .track
            .positions(distance)
            .map_err(|cause| DistanceError::Point { index, cause })?;
        let link = ArrayLink::new(
            self.carrier,
            self.endpoints[0].positioned(positions[0]),
            self.endpoints[1].positioned(positions[1]),
        );
        let local = link
            .element_observations()
            .map_err(|cause| DistanceError::Point {
                index,
                cause: BudgetError::Antenna(cause),
            })?;
        let budget = LinkBudget::new(link, self.radio.clone())
            .budget(report)
            .map_err(|cause| DistanceError::Point { index, cause })?;
        let delta: [f64; 3] = std::array::from_fn(|i| positions[1][i] - positions[0][i]);
        let global = [
            delta[0].hypot(delta[1]).atan2(delta[2]).to_degrees(),
            delta[1].atan2(delta[0]).to_degrees(),
        ];
        Ok(report.row(index, distance, positions, global, local, budget))
    }
}
/// Grid rejection or a physical point failure retaining its original budget cause.
#[derive(Debug)]
pub enum DistanceError {
    /// Invalid sampling or bounded workload size.
    Grid(GridError),
    /// Failed point; no rows are published.
    Point {
        /// Zero-based sample index.
        index: usize,
        /// Original numerical rejection.
        cause: BudgetError,
    },
}
impl std::fmt::Display for DistanceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Grid(error) => write!(f, "invalid distance grid: {error}"),
            Self::Point { index, cause } => write!(f, "distance row {index}: {cause}"),
        }
    }
}
impl std::error::Error for DistanceError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(match self {
            Self::Grid(error) => error,
            Self::Point { cause, .. } => cause,
        })
    }
}
