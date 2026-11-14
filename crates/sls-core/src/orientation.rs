use crate::{Element, InvalidInput, Parameters, Response};

/// A global spherical direction in degrees, zenith from +z and azimuth from +x toward +y.
#[derive(Clone)]
pub struct Direction {
    zenith: f64,
    azimuth: f64,
}
impl Direction {
    /// Bind angles; evaluation rejects nonfinite and out-of-range inputs.
    pub fn new(zenith: f64, azimuth: f64) -> Self {
        Self { zenith, azimuth }
    }

    pub(crate) fn vector(&self) -> Result<[f64; 3], InvalidInput> {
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
        let (s, c) = self.zenith.to_radians().sin_cos();
        let (sp, cp) = self.azimuth.to_radians().sin_cos();
        Ok([s * cp, s * sp, c])
    }
}

/// Intrinsic right-hand-positive z-y-x mechanical orientation, in degrees.
#[derive(Clone)]
pub struct Orientation {
    bearing: f64,
    downtilt: f64,
    slant: f64,
}
impl Orientation {
    /// Bind bearing, downtilt and slant; construction performs no rotation.
    pub fn new(bearing: f64, downtilt: f64, slant: f64) -> Self {
        Self {
            bearing,
            downtilt,
            slant,
        }
    }

    pub(crate) fn components(&self, [x, y, z]: [f64; 3]) -> Result<[f64; 3], InvalidInput> {
        for (field, value) in [
            ("bearing_deg", self.bearing),
            ("downtilt_deg", self.downtilt),
            ("slant_deg", self.slant),
        ] {
            if !value.is_finite() || !(-180.0..=180.0).contains(&value) {
                return Err(InvalidInput {
                    field,
                    value,
                    minimum: -180.0,
                    maximum: 180.0,
                });
            }
        }
        let (sa, ca) = self.bearing.to_radians().sin_cos();
        let (sb, cb) = self.downtilt.to_radians().sin_cos();
        let (sg, cg) = self.slant.to_radians().sin_cos();
        let bx = ca * x + sa * y;
        let by = -sa * x + ca * y;
        let cx = cb * bx - sb * z;
        let cz = sb * bx + cb * z;
        let ly = cg * by + sg * cz;
        let lz = -sg * by + cg * cz;
        Ok([cx, ly, lz])
    }

    fn local(&self, vector: [f64; 3]) -> Result<[f64; 2], InvalidInput> {
        let [cx, ly, lz] = self.components(vector)?;
        let radius = cx.hypot(ly);
        if radius <= 32.0 * f64::EPSILON {
            return Ok([if lz >= 0.0 { 0.0 } else { 180.0 }, 0.0]);
        }
        let azimuth = ly.atan2(cx).to_degrees();
        Ok([
            radius.atan2(lz).to_degrees(),
            if azimuth >= 180.0 { -180.0 } else { azimuth },
        ])
    }
}

/// One endpoint using the shared element pattern and mechanical orientation behavior.
#[derive(Clone)]
pub struct Antenna {
    orientation: Orientation,
    parameters: Parameters,
}
impl Antenna {
    /// Bind immutable endpoint collaborators.
    pub fn new(orientation: Orientation, parameters: Parameters) -> Self {
        Self {
            orientation,
            parameters,
        }
    }

    pub(crate) fn components(&self, vector: [f64; 3]) -> Result<[f64; 3], InvalidInput> {
        self.orientation.components(vector)
    }

    pub(crate) fn observation(&self, vector: [f64; 3]) -> Result<[f64; 3], InvalidInput> {
        let [zenith, azimuth] = self.orientation.local(vector)?;
        let gain = Element::new(zenith, azimuth, self.parameters.clone()).gain_dbi()?;
        Ok([zenith, azimuth, gain])
    }
}

/// Matched single-polarization endpoint observations, without propagation or beamforming.
pub trait EndpointResponse {
    /// Return gNodeB then UE [local zenith deg, local azimuth deg, element gain dBi].
    /// UE looks toward gNodeB, opposite the submitted global gNodeB-to-UE ray.
    fn observations(&self) -> Result<[[f64; 3]; 2], InvalidInput>;
}

/// A fixed global link ray and two independently oriented antennas.
pub struct OrientedLink {
    direction: Direction,
    gnb: Antenna,
    ue: Antenna,
}
impl OrientedLink {
    /// Bind a global direction and endpoint antennas without evaluating them.
    pub fn new(direction: Direction, gnb: Antenna, ue: Antenna) -> Self {
        Self { direction, gnb, ue }
    }
}
impl EndpointResponse for OrientedLink {
    fn observations(&self) -> Result<[[f64; 3]; 2], InvalidInput> {
        let [x, y, z] = self.direction.vector()?;
        Ok([
            self.gnb.observation([x, y, z])?,
            self.ue.observation([-x, -y, -z])?,
        ])
    }
}
