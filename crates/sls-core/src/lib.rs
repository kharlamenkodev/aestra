//! Independent scalar antenna element model, pinned to TR 38.901 V19.1.0 Table 7.3-1.

mod orientation;
pub use orientation::{Antenna, Direction, EndpointResponse, Orientation, OrientedLink};

/// Scalar power response contract. Angles are local degrees; output is dBi.
pub trait Response {
    /// Evaluate a validated observation, preserving the invalid field on failure.
    fn gain_dbi(&self) -> Result<f64, InvalidInput>;
}

/// One analytical element observation with immutable parameters.
pub struct Element {
    zenith: f64,
    azimuth: f64,
    parameters: Parameters,
}
impl Element {
    /// Bind a local direction and parameters without validation or calculation.
    pub fn new(zenith: f64, azimuth: f64, parameters: Parameters) -> Self {
        Self {
            zenith,
            azimuth,
            parameters,
        }
    }
}

/// Immutable analytical pattern parameters, in degrees, dBi and dB respectively.
#[derive(Clone)]
pub struct Parameters {
    horizontal: f64,
    vertical: f64,
    peak: f64,
    maximum: f64,
    sidelobe: f64,
}
impl Parameters {
    /// Bind beamwidths, peak gain, combined attenuation and vertical attenuation caps.
    pub fn new(horizontal: f64, vertical: f64, peak: f64, maximum: f64, sidelobe: f64) -> Self {
        Self {
            horizontal,
            vertical,
            peak,
            maximum,
            sidelobe,
        }
    }
}

/// A field outside the scientific contract's finite supported envelope.
#[derive(Debug, PartialEq)]
pub struct InvalidInput {
    field: &'static str,
    value: f64,
    minimum: f64,
    maximum: f64,
}
impl std::fmt::Display for InvalidInput {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            output,
            "{}: observed {}, expected finite [{}, {}]",
            self.field, self.value, self.minimum, self.maximum
        )
    }
}
impl std::error::Error for InvalidInput {}

impl Response for Element {
    fn gain_dbi(&self) -> Result<f64, InvalidInput> {
        let p = &self.parameters;
        for (field, value, minimum, maximum) in [
            ("zenith_deg", self.zenith, 0.0, 180.0),
            ("azimuth_deg", self.azimuth, -180.0, 180.0),
            ("horizontal_3db_beamwidth_deg", p.horizontal, 1.0, 360.0),
            ("vertical_3db_beamwidth_deg", p.vertical, 1.0, 180.0),
            ("peak_gain_dbi", p.peak, -100.0, 100.0),
            ("maximum_attenuation_db", p.maximum, 0.0, 100.0),
            ("vertical_sidelobe_attenuation_db", p.sidelobe, 0.0, 100.0),
        ] {
            if !value.is_finite() || !(minimum..=maximum).contains(&value) {
                return Err(InvalidInput {
                    field,
                    value,
                    minimum,
                    maximum,
                });
            }
        }
        let vertical = (12.0 * ((self.zenith - 90.0) / p.vertical).powi(2)).min(p.sidelobe);
        let horizontal = (12.0 * (self.azimuth / p.horizontal).powi(2)).min(p.maximum);
        Ok(p.peak - (vertical + horizontal).min(p.maximum))
    }
}

mod array;
pub use array::{ArrayLink, ArrayResponse, Panel, PositionedArray, Steering};

pub use array::{
    AngularAxis, AngularGrid, AngularSweep, AxisEnd, GridError, GridResolution, PointResponse,
    SweepEndpoint, SweepError, SweepPoint, SweepResponse,
};

mod propagation;
pub use propagation::{
    Carrier, LosBranch, LosDistance, LosError, LosGeometry, Propagation, UmaLos,
};

pub use array::{BudgetError, BudgetEvaluation, BudgetRadio, BudgetReport, LinkBudget};

pub use array::{
    DistanceError, DistanceEvaluation, DistanceGrid, DistanceReport, DistanceResolution,
    DistanceSweep, DistanceTrack,
};
