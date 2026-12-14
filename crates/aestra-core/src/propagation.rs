/// Explicit carrier units, converted only during evaluation.
pub enum Carrier {
    /// Frequency in hertz.
    Hertz(f64),
    /// Frequency in gigahertz.
    Gigahertz(f64),
}
impl Carrier {
    fn hertz(&self) -> Result<f64, LosError> {
        let value = match self {
            Self::Hertz(value) => *value,
            Self::Gigahertz(value) => value * 1e9,
        };
        if !value.is_finite() || value <= 0.0 {
            return Err(LosError::Invalid(
                "carrier_hz",
                value,
                "finite positive frequency",
            ));
        }
        if value <= 0.5e9 || value >= 100e9 {
            return Err(LosError::Unsupported(
                "carrier_hz",
                value,
                "0.5e9 < frequency < 100e9",
            ));
        }
        Ok(value)
    }
}
impl crate::InputValidity for Carrier {
    type Error = LosError;
    fn validity(&self) -> Result<(), Self::Error> {
        self.hertz().map(|_| ())
    }
}

/// Distance between endpoint centers; both representations use metres.
pub enum LosDistance {
    /// Horizontal separation.
    Horizontal(f64),
    /// Three-dimensional separation, including the physical height difference.
    Spatial(f64),
}

/// Physical endpoint geometry above a common ground plane.
pub struct LosGeometry {
    distance: LosDistance,
    bs: f64,
    ut: f64,
}
impl LosGeometry {
    /// Bind distance and actual BS/UT heights in metres without validation.
    pub fn new(distance: LosDistance, bs: f64, ut: f64) -> Self {
        Self { distance, bs, ut }
    }
    fn distances(&self) -> Result<[f64; 2], LosError> {
        for (name, value) in [("bs_height_m", self.bs), ("ut_height_m", self.ut)] {
            if !value.is_finite() || value <= 0.0 {
                return Err(LosError::Invalid(name, value, "finite positive height"));
            }
        }
        if self.bs != 25.0 {
            return Err(LosError::Unsupported(
                "bs_height_m",
                self.bs,
                "BS height exactly 25 m",
            ));
        }
        if !(1.5..13.0).contains(&self.ut) {
            return Err(LosError::Unsupported(
                "ut_height_m",
                self.ut,
                "1.5 <= UT height < 13 m; deterministic environment",
            ));
        }
        let delta = (self.bs - self.ut).abs();
        let (name, value) = match self.distance {
            LosDistance::Horizontal(value) => ("horizontal_distance_m", value),
            LosDistance::Spatial(value) => ("spatial_distance_m", value),
        };
        if !value.is_finite() || value <= 0.0 {
            return Err(LosError::Invalid(name, value, "finite positive distance"));
        }
        let distances = match self.distance {
            LosDistance::Horizontal(value) => [value, value.hypot(delta)],
            LosDistance::Spatial(value) => {
                if value <= delta {
                    return Err(LosError::Invalid(
                        name,
                        value,
                        "3D distance greater than height difference",
                    ));
                }
                [(value - delta).sqrt() * (value + delta).sqrt(), value]
            }
        };
        if !(10.0..=5000.0).contains(&distances[0]) {
            return Err(LosError::Unsupported(
                "horizontal_distance_m",
                distances[0],
                "10 <= horizontal distance <= 5000 m",
            ));
        }
        Ok(distances)
    }
}

/// First branch includes the breakpoint; both equations agree there.
#[derive(Debug, PartialEq)]
pub enum LosBranch {
    /// PL1, including equality at the breakpoint.
    BeforeOrAtBreakpoint,
    /// PL2, strictly above the breakpoint.
    AfterBreakpoint,
}

/// Deterministic propagation observations independent of antennas and transport.
pub trait Propagation {
    /// Positive power attenuation in dB; no shadow fading or antenna gains.
    fn attenuation_db(&self) -> Result<f64, LosError>;
    /// Resolved [horizontal, three-dimensional] distances in metres.
    fn distances_m(&self) -> Result<[f64; 2], LosError>;
    /// Effective breakpoint in metres, using the table's rounded c.
    fn breakpoint_m(&self) -> Result<f64, LosError>;
    /// Applicable equation branch after validation.
    fn branch(&self) -> Result<LosBranch, LosError>;
}

/// One outdoor UMa LOS path under the pinned deterministic height restriction.
pub struct UmaLos {
    geometry: LosGeometry,
    carrier: Carrier,
}
impl UmaLos {
    /// Bind geometry and carrier without evaluating or validating them.
    pub fn new(geometry: LosGeometry, carrier: Carrier) -> Self {
        Self { geometry, carrier }
    }
    fn resolved(&self) -> Result<([f64; 2], f64, f64), LosError> {
        let distances = self.geometry.distances()?;
        let frequency = self.carrier.hertz()?;
        let breakpoint =
            4.0 * (self.geometry.bs - 1.0) * (self.geometry.ut - 1.0) * frequency / 300_000_000.0;
        Ok((distances, frequency, breakpoint))
    }
}
impl Propagation for UmaLos {
    fn attenuation_db(&self) -> Result<f64, LosError> {
        let ([horizontal, spatial], frequency, breakpoint) = self.resolved()?;
        let common = 28.0 + 20.0 * (frequency / 1e9).log10();
        Ok(if horizontal <= breakpoint {
            common + 22.0 * spatial.log10()
        } else {
            common + 40.0 * spatial.log10()
                - 9.0 * (breakpoint.powi(2) + (self.geometry.bs - self.geometry.ut).powi(2)).log10()
        })
    }
    fn distances_m(&self) -> Result<[f64; 2], LosError> {
        Ok(self.resolved()?.0)
    }
    fn breakpoint_m(&self) -> Result<f64, LosError> {
        Ok(self.resolved()?.2)
    }
    fn branch(&self) -> Result<LosBranch, LosError> {
        let ([horizontal, _], _, breakpoint) = self.resolved()?;
        Ok(if horizontal <= breakpoint {
            LosBranch::BeforeOrAtBreakpoint
        } else {
            LosBranch::AfterBreakpoint
        })
    }
}

/// Invalid physical input versus a scenario outside the supported model domain.
#[derive(Debug, PartialEq)]
pub enum LosError {
    /// Field, observed value and required physical condition.
    Invalid(&'static str, f64, &'static str),
    /// Field, observed value and supported model condition.
    Unsupported(&'static str, f64, &'static str),
}
impl std::fmt::Display for LosError {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (category, field, value, requirement) = match self {
            Self::Invalid(field, value, requirement) => ("invalid", field, value, requirement),
            Self::Unsupported(field, value, requirement) => {
                ("unsupported", field, value, requirement)
            }
        };
        write!(
            output,
            "{category} {field}: observed {value}; expected {requirement}"
        )
    }
}
impl std::error::Error for LosError {}
