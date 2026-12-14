use super::{ArrayLink, ArrayResponse, Panel, PositionedArray, Steering};
use crate::{Antenna, InvalidInput};

/// Whether the upper bound is sampled.
#[derive(Clone, Copy)]
pub enum AxisEnd {
    /// Include the exact upper bound.
    Included,
    /// Exclude the upper bound.
    Excluded,
}

/// One count-based angular interval, in degrees.
pub struct AngularAxis {
    start: f64,
    end: f64,
    samples: u32,
    boundary: AxisEnd,
}
impl AngularAxis {
    /// Bind an interval without resolving or validating it.
    pub fn new(start: f64, end: f64, samples: u32, boundary: AxisEnd) -> Self {
        Self {
            start,
            end,
            samples,
            boundary,
        }
    }
    fn values(&self, minimum: f64, maximum: f64) -> Result<Vec<f64>, GridError> {
        if !self.start.is_finite()
            || !self.end.is_finite()
            || !(minimum..=maximum).contains(&self.start)
            || !(minimum..=maximum).contains(&self.end)
            || !(1..=256).contains(&self.samples)
        {
            return Err(GridError::new(
                "axis bounds must be finite and in range; samples must be 1..=256",
            ));
        }
        let singleton = self.samples == 1 && matches!(self.boundary, AxisEnd::Included);
        if (singleton && self.start != self.end) || (!singleton && self.start >= self.end) {
            return Err(GridError::new(
                "included singleton needs equal bounds; other axes must increase",
            ));
        }
        let denominator = match self.boundary {
            AxisEnd::Included => self.samples - 1,
            AxisEnd::Excluded => self.samples,
        };
        let mut values = Vec::new();
        for i in 0..self.samples {
            let value = if i == 0 {
                self.start
            } else if matches!(self.boundary, AxisEnd::Included) && i == self.samples - 1 {
                self.end
            } else {
                self.start + (self.end - self.start) * (f64::from(i) / f64::from(denominator))
            };
            if values.last().is_some_and(|previous| value <= *previous)
                || (matches!(self.boundary, AxisEnd::Excluded) && value >= self.end)
            {
                return Err(GridError::new(
                    "floating samples collapse or reach an excluded bound",
                ));
            }
            values.push(value);
        }
        Ok(values)
    }
}

/// A bounded rectangular grid, zenith outermost and azimuth fastest.
pub struct AngularGrid {
    zenith: AngularAxis,
    azimuth: AngularAxis,
}
impl AngularGrid {
    /// Bind the two axes without sampling.
    pub fn new(zenith: AngularAxis, azimuth: AngularAxis) -> Self {
        Self { zenith, azimuth }
    }
}
/// Public deterministic grid resolution without any antenna or transport dependency.
pub trait GridResolution {
    /// Resolve unique [zenith, azimuth] samples in degrees, at most 256 rows.
    fn directions(&self) -> Result<Vec<[f64; 2]>, GridError>;
}
impl GridResolution for AngularGrid {
    fn directions(&self) -> Result<Vec<[f64; 2]>, GridError> {
        let zenith = self.zenith.values(0.0, 180.0)?;
        let azimuth = self.azimuth.values(-180.0, 180.0)?;
        if zenith.len() * azimuth.len() > 256 {
            return Err(GridError::new("grid exceeds 256 points"));
        }
        if azimuth.iter().any(|p| *p >= 180.0) {
            return Err(GridError::new("sampled azimuth must be below +180 degrees"));
        }
        if zenith.iter().any(|t| *t == 0.0 || *t == 180.0) && azimuth != [0.0] {
            return Err(GridError::new(
                "sampled poles require the singleton azimuth 0 degrees",
            ));
        }
        Ok(zenith
            .iter()
            .flat_map(|t| azimuth.iter().map(move |p| [*t, *p]))
            .collect())
    }
}
/// A rejected grid, distinct from a failed physical point.
#[derive(Debug, PartialEq)]
pub struct GridError {
    reason: &'static str,
}
impl GridError {
    fn new(reason: &'static str) -> Self {
        Self { reason }
    }
}
impl std::fmt::Display for GridError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.reason)
    }
}
impl std::error::Error for GridError {}

/// A fixed endpoint antenna, independent of the swept center position.
#[derive(Clone)]
pub struct SweepEndpoint {
    antenna: Antenna,
    panel: Panel,
    steering: Steering,
}
impl SweepEndpoint {
    /// Bind the immutable mechanical pattern, panel and electrical steering.
    pub fn new(antenna: Antenna, panel: Panel, steering: Steering) -> Self {
        Self {
            antenna,
            panel,
            steering,
        }
    }
    fn positioned(&self, position: [f64; 3]) -> PositionedArray {
        PositionedArray::new(
            position,
            self.antenna.clone(),
            self.panel.clone(),
            self.steering.clone(),
        )
    }
}
/// A fixed scenario sampled on a sphere around the gNodeB.
pub struct AngularSweep {
    grid: AngularGrid,
    carrier: f64,
    origin: [f64; 3],
    distance: f64,
    gnb: SweepEndpoint,
    ue: SweepEndpoint,
}
impl AngularSweep {
    /// Bind a grid, carrier Hz, origin metres, radius metres and fixed endpoint antennas.
    pub fn new(
        grid: AngularGrid,
        carrier: f64,
        origin: [f64; 3],
        distance: f64,
        gnb: SweepEndpoint,
        ue: SweepEndpoint,
    ) -> Self {
        Self {
            grid,
            carrier,
            origin,
            distance,
            gnb,
            ue,
        }
    }
}
/// Standalone complete-sweep evaluation contract.
pub trait SweepResponse {
    /// Evaluate all points in order; any failure returns its index and no partial table.
    fn points(&self) -> Result<Vec<SweepPoint>, SweepError>;
}
impl SweepResponse for AngularSweep {
    fn points(&self) -> Result<Vec<SweepPoint>, SweepError> {
        let directions = self.grid.directions().map_err(SweepError::Grid)?;
        let entries = u64::from(self.gnb.panel.rows)
            .saturating_mul(u64::from(self.gnb.panel.columns))
            .saturating_mul(u64::from(self.ue.panel.rows))
            .saturating_mul(u64::from(self.ue.panel.columns));
        if entries.saturating_mul(
            u64::from(self.grid.zenith.samples) * u64::from(self.grid.azimuth.samples),
        ) > 65536
        {
            return Err(SweepError::Grid(GridError::new(
                "sweep exceeds 65536 direct-path phase entries",
            )));
        }
        let mut points = Vec::new();
        for (index, [theta, phi]) in directions.into_iter().enumerate() {
            if !self.distance.is_finite() || !(1.0..=20000.0).contains(&self.distance) {
                return Err(SweepError::Point {
                    index,
                    cause: InvalidInput {
                        field: "distance_m",
                        value: self.distance,
                        minimum: 1.0,
                        maximum: 20000.0,
                    },
                });
            }
            let point = SweepPoint::new(
                [theta, phi],
                self.origin,
                self.distance,
                self.carrier,
                self.gnb.clone(),
                self.ue.clone(),
            );
            point
                .wave_response()
                .map_err(|cause| SweepError::Point { index, cause })?;
            points.push(point);
        }
        Ok(points)
    }
}
/// One immutable point retaining the precise geometry consumed by ArrayLink.
pub struct SweepPoint {
    direction: [f64; 2],
    origin: [f64; 3],
    distance: f64,
    carrier: f64,
    gnb: SweepEndpoint,
    ue: SweepEndpoint,
}
impl SweepPoint {
    fn new(
        direction: [f64; 2],
        origin: [f64; 3],
        distance: f64,
        carrier: f64,
        gnb: SweepEndpoint,
        ue: SweepEndpoint,
    ) -> Self {
        Self {
            direction,
            origin,
            distance,
            carrier,
            gnb,
            ue,
        }
    }
    fn link(&self) -> ArrayLink {
        let (_, [gnb, ue]) = self.geometry();
        ArrayLink::new(
            self.carrier,
            self.gnb.positioned(gnb),
            self.ue.positioned(ue),
        )
    }
}
/// Per-point observations with the existing scalar, array and phase conventions.
pub trait PointResponse {
    /// Return sampled [zenith, azimuth] degrees and actual [gNodeB, UE] positions metres.
    fn geometry(&self) -> ([f64; 2], [[f64; 3]; 2]);
    /// Evaluate [gNodeB, UE] local zenith, azimuth degrees and element gain dBi.
    fn element_observations(&self) -> Result<[[f64; 3]; 2], InvalidInput>;
    /// Evaluate endpoint [real, imaginary] unit-norm array factors.
    fn array_factors(&self) -> Result<[[f64; 2]; 2], InvalidInput>;
    /// Evaluate antenna coefficient and principal `[UE][gNodeB]` direct-path phases rad.
    fn wave_response(&self) -> Result<([f64; 2], Vec<Vec<f64>>), InvalidInput>;
}
impl PointResponse for SweepPoint {
    fn geometry(&self) -> ([f64; 2], [[f64; 3]; 2]) {
        let [theta, phi] = self.direction;
        let vector = if theta == 0.0 {
            [0.0, 0.0, 1.0]
        } else if theta == 180.0 {
            [0.0, 0.0, -1.0]
        } else {
            let (s, c) = theta.to_radians().sin_cos();
            let (sp, cp) = phi.to_radians().sin_cos();
            [s * cp, s * sp, if theta == 90.0 { 0.0 } else { c }]
        };
        let position = std::array::from_fn(|i| self.origin[i] + self.distance * vector[i]);
        (self.direction, [self.origin, position])
    }
    fn element_observations(&self) -> Result<[[f64; 3]; 2], InvalidInput> {
        self.link().element_observations()
    }
    fn array_factors(&self) -> Result<[[f64; 2]; 2], InvalidInput> {
        self.link().array_factors()
    }
    fn wave_response(&self) -> Result<([f64; 2], Vec<Vec<f64>>), InvalidInput> {
        Ok((
            self.link().coefficient()?,
            self.link().direct_path_phases()?,
        ))
    }
}
/// Complete evaluation failure retaining the original numerical cause and row index.
#[derive(Debug)]
pub enum SweepError {
    /// Grid shape or resource sizing failed.
    Grid(GridError),
    /// One point failed the unchanged numerical contract.
    Point {
        /// Zero-based row index.
        index: usize,
        /// Original numerical failure.
        cause: InvalidInput,
    },
}
impl std::fmt::Display for SweepError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Grid(error) => write!(f, "invalid grid: {error}"),
            Self::Point { index, cause } => write!(f, "sweep row {index}: {cause}"),
        }
    }
}
impl std::error::Error for SweepError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(match self {
            Self::Grid(error) => error,
            Self::Point { cause, .. } => cause,
        })
    }
}

mod distance;
pub use distance::{
    DistanceError, DistanceEvaluation, DistanceGrid, DistanceReport, DistanceResolution,
    DistanceSweep, DistanceTrack,
};
