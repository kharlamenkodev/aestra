use crate::{Antenna, Direction, InputValidity, InvalidInput};
use std::f64::consts::{PI, TAU};

/// Electrical steering independent of mechanical pattern orientation.
#[derive(Clone)]
pub enum Steering {
    /// Look toward the opposite endpoint center.
    Geometric,
    /// Look along the panel's local +x normal.
    LocalBoresight,
    /// Look along an explicit global ray.
    GlobalDirection(Direction),
}

/// Centered uniform rectangular panel in the local y–z plane.
#[derive(Clone)]
pub struct Panel {
    rows: u32,
    columns: u32,
    horizontal: f64,
    vertical: f64,
}
impl Panel {
    /// Bind dimensions and horizontal/vertical spacing in wavelengths.
    pub fn new(rows: u32, columns: u32, horizontal: f64, vertical: f64) -> Self {
        Self {
            rows,
            columns,
            horizontal,
            vertical,
        }
    }
}
impl InputValidity for Panel {
    type Error = InvalidInput;
    fn validity(&self) -> Result<(), Self::Error> {
        for (field, value, minimum, maximum) in [
            ("rows", f64::from(self.rows), 1.0, 8.0),
            ("columns", f64::from(self.columns), 1.0, 8.0),
            ("horizontal_spacing_wavelengths", self.horizontal, 0.1, 1.0),
            ("vertical_spacing_wavelengths", self.vertical, 0.1, 1.0),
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

impl Panel {
    fn offsets(&self) -> Result<Vec<[f64; 2]>, InvalidInput> {
        self.validity()?;
        Ok((0..self.rows)
            .flat_map(|r| {
                (0..self.columns).map(move |c| {
                    [
                        (f64::from(c) - (f64::from(self.columns) - 1.0) / 2.0) * self.horizontal,
                        (f64::from(r) - (f64::from(self.rows) - 1.0) / 2.0) * self.vertical,
                    ]
                })
            })
            .collect())
    }

    fn diagonal(&self) -> f64 {
        ((f64::from(self.columns) - 1.0) * self.horizontal)
            .hypot((f64::from(self.rows) - 1.0) * self.vertical)
    }
}

/// An independently oriented array at a global center position in metres.
pub struct PositionedArray {
    position: [f64; 3],
    antenna: Antenna,
    panel: Panel,
    steering: Steering,
}
impl PositionedArray {
    /// Bind center, scalar antenna, panel and electrical steering without evaluation.
    pub fn new(position: [f64; 3], antenna: Antenna, panel: Panel, steering: Steering) -> Self {
        Self {
            position,
            antenna,
            panel,
            steering,
        }
    }

    fn phases(&self, look: [f64; 3]) -> Result<Vec<f64>, InvalidInput> {
        let [_, y, z] = self.antenna.components(look)?;
        Ok(self
            .panel
            .offsets()?
            .iter()
            .map(|[dy, dz]| TAU * (y * dy + z * dz))
            .collect())
    }

    fn factor(&self, look: [f64; 3]) -> Result<[f64; 2], InvalidInput> {
        let target = self.phases(look)?;
        let steering = match &self.steering {
            Steering::Geometric => target.clone(),
            Steering::LocalBoresight => vec![0.0; target.len()],
            Steering::GlobalDirection(direction) => self.phases(direction.vector()?)?,
        };
        let norm = f64::from(self.panel.rows * self.panel.columns).sqrt();
        Ok(target
            .iter()
            .zip(steering)
            .fold([0.0; 2], |[re, im], (a, b)| {
                let (s, c) = (a - b).sin_cos();
                [re + c / norm, im + s / norm]
            }))
    }
}

/// Standalone antenna response: no attenuation, noise or transport dependencies.
pub trait ArrayResponse {
    /// Return endpoint [local zenith deg, azimuth deg, scalar element gain dBi]
    /// in link order: gNodeB then UE on the downlink, UE then gNodeB on the uplink.
    fn element_observations(&self) -> Result<[[f64; 3]; 2], InvalidInput>;
    /// Return unit-norm weighted endpoint array factors [real, imaginary] in
    /// the same link order as `element_observations`.
    fn array_factors(&self) -> Result<[[f64; 2]; 2], InvalidInput>;
    /// Return principal direct-path phases in radians, indexed `[second endpoint][first endpoint]`
    /// (`[UE][gNodeB]` on the downlink, `[gNodeB][UE]` on the uplink).
    fn direct_path_phases(&self) -> Result<Vec<Vec<f64>>, InvalidInput>;
    /// Return the complex antenna-only coefficient, including center path phase.
    fn coefficient(&self) -> Result<[f64; 2], InvalidInput>;
}

/// One far-field plane-wave link between two panel centers in transmit-then-
/// receive order: gNodeB then UE on the downlink, UE then gNodeB on the uplink.
pub struct ArrayLink {
    carrier: f64,
    first: PositionedArray,
    second: PositionedArray,
    direction: crate::LinkDirection,
}
impl ArrayLink {
    /// Bind a downlink (gNodeB-to-UE) link without validation or calculation.
    pub fn new(carrier: f64, gnb: PositionedArray, ue: PositionedArray) -> Self {
        Self::with_direction(carrier, gnb, ue, crate::LinkDirection::Downlink)
    }
    /// Bind an uplink (UE-to-gNodeB) link with the UE as transmitter and the
    /// 25 m gNodeB as receiver, without validation or calculation.
    pub fn uplink(carrier: f64, ue: PositionedArray, gnb: PositionedArray) -> Self {
        Self::with_direction(carrier, ue, gnb, crate::LinkDirection::Uplink)
    }
    /// Primary constructor binding the endpoints in transmit-then-receive order.
    fn with_direction(
        carrier: f64,
        first: PositionedArray,
        second: PositionedArray,
        direction: crate::LinkDirection,
    ) -> Self {
        Self {
            carrier,
            first,
            second,
            direction,
        }
    }
    /// The physical node identity of each positional endpoint slot.
    pub(crate) fn endpoint_names(&self) -> [&'static str; 2] {
        match self.direction {
            crate::LinkDirection::Downlink => ["gnb", "ue"],
            crate::LinkDirection::Uplink => ["ue", "gnb"],
        }
    }

    fn outdoor_path(&self) -> crate::UmaLos {
        let [tx, rx] = [self.first.position, self.second.position];
        // UMa LOS heights belong to the physical BS (25 m) and UT (1.5–13 m),
        // independent of which endpoint transmits in this direction.
        let [bs_height, ut_height] = match self.direction {
            crate::LinkDirection::Downlink => [tx[2], rx[2]],
            crate::LinkDirection::Uplink => [rx[2], tx[2]],
        };
        crate::UmaLos::new(
            crate::LosGeometry::new(
                crate::LosDistance::Horizontal((rx[0] - tx[0]).hypot(rx[1] - tx[1])),
                bs_height,
                ut_height,
            ),
            crate::Carrier::Hertz(self.carrier),
        )
    }

    fn geometry(&self) -> Result<([f64; 3], [f64; 3], f64), InvalidInput> {
        let [first, second] = [&self.first, &self.second];
        let mut checked = vec![("carrier_hz", self.carrier, 0.5e9, 100e9)];
        for (slot, endpoint) in [first, second].into_iter().enumerate() {
            let name = self.endpoint_names()[slot];
            for (axis, value) in endpoint.position.iter().enumerate() {
                let field = match (name, axis) {
                    ("gnb", 0) => "gnb.position.x_m",
                    ("gnb", 1) => "gnb.position.y_m",
                    ("gnb", 2) => "gnb.position.z_m",
                    (_, 0) => "ue.position.x_m",
                    (_, 1) => "ue.position.y_m",
                    (_, _) => "ue.position.z_m",
                };
                checked.push((field, *value, -10000.0, 10000.0));
            }
        }
        for (field, value, minimum, maximum) in checked {
            if !value.is_finite() || !(minimum..=maximum).contains(&value) {
                return Err(InvalidInput {
                    field,
                    value,
                    minimum,
                    maximum,
                });
            }
        }
        first.panel.offsets()?;
        second.panel.offsets()?;
        let [x, y, z] = std::array::from_fn(|i| second.position[i] - first.position[i]);
        let d = x.hypot(y).hypot(z);
        let wavelength = 299792458.0 / self.carrier;
        let minimum =
            (2.0 * (first.panel.diagonal() + second.panel.diagonal()).powi(2) * wavelength)
                .max(1.0);
        if !(minimum..=20000.0).contains(&d) {
            return Err(InvalidInput {
                field: "distance_m (including far-field bound)",
                value: d,
                minimum,
                maximum: 20000.0,
            });
        }
        let tx = [x / d, y / d, z / d];
        let rx = [-x / d, -y / d, -z / d];
        // Validate every collaborator even for observations that consume only one contribution.
        first.antenna.observation(tx)?;
        second.antenna.observation(rx)?;
        first.factor(tx)?;
        second.factor(rx)?;
        Ok((tx, rx, -TAU * ((d / wavelength).rem_euclid(1.0))))
    }
}
impl ArrayResponse for ArrayLink {
    fn element_observations(&self) -> Result<[[f64; 3]; 2], InvalidInput> {
        let (tx, rx, _) = self.geometry()?;
        Ok([
            self.first.antenna.observation(tx)?,
            self.second.antenna.observation(rx)?,
        ])
    }
    fn array_factors(&self) -> Result<[[f64; 2]; 2], InvalidInput> {
        let (tx, rx, _) = self.geometry()?;
        Ok([self.first.factor(tx)?, self.second.factor(rx)?])
    }
    fn direct_path_phases(&self) -> Result<Vec<Vec<f64>>, InvalidInput> {
        let (tx, rx, center) = self.geometry()?;
        let departure = self.first.phases(tx)?;
        Ok(self
            .second
            .phases(rx)?
            .iter()
            .map(|arrival| {
                departure
                    .iter()
                    .map(|p| (center + arrival + p + PI).rem_euclid(TAU) - PI)
                    .collect()
            })
            .collect())
    }
    fn coefficient(&self) -> Result<[f64; 2], InvalidInput> {
        let (_, _, phase) = self.geometry()?;
        let [[a, b], [c, d]] = self.array_factors()?;
        let [tx, rx] = self.element_observations()?;
        let amplitude = 10.0_f64.powf((tx[2] + rx[2]) / 20.0);
        let (s, r) = phase.sin_cos();
        Ok([
            ((a * c - b * d) * r - (a * d + b * c) * s) * amplitude,
            ((a * c - b * d) * s + (a * d + b * c) * r) * amplitude,
        ])
    }
}

mod sweep;
pub use sweep::{
    AngularAxis, AngularGrid, AngularSweep, AxisEnd, GridError, GridResolution, PointResponse,
    SweepEndpoint, SweepError, SweepPoint, SweepResponse,
};

mod budget;
pub use budget::{BudgetError, BudgetEvaluation, BudgetReport, LinkBudget, Radio};

pub use sweep::{
    DistanceError, DistanceEvaluation, DistanceGrid, DistanceReport, DistanceResolution,
    DistanceSweep, DistanceTrack,
};
