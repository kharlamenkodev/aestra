//! Independent scalar antenna element model, pinned to TR 38.901 V19.1.0 Table 7.3-1.

mod orientation;
pub use orientation::{Antenna, Direction, EndpointResponse, Orientation, OrientedLink};

/// Scalar power response contract. Angles are local degrees; output is dBi.
pub trait Response {
    /// Evaluate a validated observation, preserving the invalid field on failure.
    fn gain_dbi(&self) -> Result<f64, InvalidInput>;
}

/// Immutable scientific input checked against its accepted finite envelope.
///
/// Both the numerical evaluation paths and a caller-side configuration
/// preflight use this one contract, so a configuration check and the
/// evaluation it guards can never drift apart.
pub trait InputValidity {
    /// The existing typed error of the evaluated contract.
    type Error;
    /// Check the immutable configuration without evaluating it.
    fn validity(&self) -> Result<(), Self::Error>;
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
impl InputValidity for Parameters {
    type Error = InvalidInput;
    fn validity(&self) -> Result<(), Self::Error> {
        for (field, value, minimum, maximum) in [
            ("horizontal_3db_beamwidth_deg", self.horizontal, 1.0, 360.0),
            ("vertical_3db_beamwidth_deg", self.vertical, 1.0, 180.0),
            ("peak_gain_dbi", self.peak, -100.0, 100.0),
            ("maximum_attenuation_db", self.maximum, 0.0, 100.0),
            (
                "vertical_sidelobe_attenuation_db",
                self.sidelobe,
                0.0,
                100.0,
            ),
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
        Ok(())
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

/// Caller-owned observation of one rejected field, preserving the offending
/// value and its accepted bounds without exposing private state.
pub trait InvalidInputReport {
    /// The caller's representation, independent of the numerical engine.
    type Observation;
    /// Observe the rejected field name, its offending value and the accepted
    /// finite inclusive bounds.
    fn observation(&self, field: &str, value: f64, minimum: f64, maximum: f64)
    -> Self::Observation;
}

/// Reporting behavior of one rejected immutable input.
pub trait InvalidInputReporting {
    /// Report this rejection through the caller-owned representation.
    fn report<R: InvalidInputReport>(&self, report: &R) -> R::Observation;
}
impl InvalidInputReporting for InvalidInput {
    fn report<R: InvalidInputReport>(&self, report: &R) -> R::Observation {
        report.observation(self.field, self.value, self.minimum, self.maximum)
    }
}

impl Response for Element {
    fn gain_dbi(&self) -> Result<f64, InvalidInput> {
        let p = &self.parameters;
        for (field, value, minimum, maximum) in [
            ("zenith_deg", self.zenith, 0.0, 180.0),
            ("azimuth_deg", self.azimuth, -180.0, 180.0),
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
        p.validity()?;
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

pub use array::{BudgetError, BudgetEvaluation, BudgetReport, LinkBudget, Radio};

mod phy;
pub use phy::{
    BlerCurve, BlerCurveRepository, CbrTrafficSource, CurveFamilies, DataPhy, DrawStream,
    LinkDirection, Node, PhyChannel, PhyError, PhyLayer, PhyMessage, Prng, Stack, TickEvaluation,
    TrafficLoad, TrafficSource, Verdict,
};

pub use array::{
    DistanceError, DistanceEvaluation, DistanceGrid, DistanceReport, DistanceResolution,
    DistanceSweep, DistanceTrack,
};
