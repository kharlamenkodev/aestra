//! Independent matrix constants and tolerances: docs/science/orientation-contract.md.
use aestra_core::{
    Antenna, Direction, EndpointResponse, InvalidInput, Orientation, OrientedLink, Parameters,
};

struct Reference {
    direction: [f64; 2],
    orientations: [[f64; 3]; 2],
    parameters: [f64; 5],
}
impl Reference {
    fn new(direction: [f64; 2], orientations: [[f64; 3]; 2], parameters: [f64; 5]) -> Self {
        Self {
            direction,
            orientations,
            parameters,
        }
    }
    fn antenna(&self, [a, b, c]: [f64; 3]) -> Antenna {
        let [h, v, p, m, s] = self.parameters;
        Antenna::new(Orientation::new(a, b, c), Parameters::new(h, v, p, m, s))
    }
}
trait Observation {
    fn response(&self) -> Result<[[f64; 3]; 2], InvalidInput>;
}
impl Observation for Reference {
    fn response(&self) -> Result<[[f64; 3]; 2], InvalidInput> {
        OrientedLink::new(
            Direction::new(self.direction[0], self.direction[1]),
            self.antenna(self.orientations[0]),
            self.antenna(self.orientations[1]),
        )
        .observations()
    }
}
macro_rules! check_endpoint {
    ($name:ident, $direction:expr, $rotations:expr, $endpoint:expr, $expected:expr) => {
        #[test]
        fn $name() {
            assert_response!(
                Reference::new($direction, $rotations, [65.0, 65.0, 8.0, 30.0, 30.0]),
                $endpoint,
                $expected
            );
        }
    };
}
macro_rules! assert_response {
    ($reference:expr, $endpoint:expr, $expected:expr) => {{
        let observed = $reference.response().expect("evaluate supported endpoint geometry")[$endpoint];
        let expected: [f64;3] = $expected;
        assert!(observed.iter().zip(expected).zip([1e-10,1e-10,1e-9]).all(|((a,b), tolerance)| (a-b).abs() <= tolerance),
            "expected local [zenith deg, azimuth deg, gain dBi] {expected:?}, observed {observed:?}; tolerances [1e-10,1e-10,1e-9]");
    }};
}
check_endpoint!(
    preserves_identity,
    [122.5, 32.5],
    [[0.0; 3]; 2],
    0,
    [122.5, 32.5, 2.0]
);
check_endpoint!(
    looks_back_at_default_receiver,
    [90.0, 0.0],
    [[0.0; 3]; 2],
    1,
    [90.0, -180.0, -22.0]
);
check_endpoint!(
    faces_receiver_by_explicit_bearing,
    [90.0, 0.0],
    [[0.0; 3], [180.0, 0.0, 0.0]],
    1,
    [90.0, 0.0, 8.0]
);
check_endpoint!(
    rotates_positive_bearing,
    [90.0, 0.0],
    [[32.5, 0.0, 0.0], [0.0; 3]],
    0,
    [90.0, -32.5, 5.0]
);
check_endpoint!(
    rotates_positive_downtilt,
    [90.0, 0.0],
    [[0.0, 32.5, 0.0], [0.0; 3]],
    0,
    [57.5, 0.0, 5.0]
);
check_endpoint!(
    rotates_negative_downtilt,
    [90.0, 0.0],
    [[0.0, -32.5, 0.0], [0.0; 3]],
    0,
    [122.5, 0.0, 5.0]
);
check_endpoint!(
    rotates_slant_about_boresight,
    [122.5, 0.0],
    [[0.0, 0.0, 90.0], [0.0; 3]],
    0,
    [90.0, -32.5, 5.0]
);
check_endpoint!(
    evaluates_genuine_compound_rotation,
    [90.0, 0.0],
    [[30.0; 3], [0.0; 3]],
    0,
    [51.31781254651056, -16.102113751986015, 3.0137097463608246]
);
check_endpoint!(
    uses_same_compound_rotation_at_receiver,
    [90.0, 180.0],
    [[0.0; 3], [30.0; 3]],
    1,
    [51.31781254651056, -16.102113751986015, 3.0137097463608246]
);
check_endpoint!(
    evaluates_distinct_compound_angles,
    [90.0, 45.0],
    [[45.0, 30.0, 60.0], [0.0; 3]],
    0,
    [75.52248781407008, 26.56505117707799, 5.400330499972955]
);
check_endpoint!(
    canonicalizes_positive_seam,
    [90.0, 180.0],
    [[0.0; 3]; 2],
    0,
    [90.0, -180.0, -22.0]
);
check_endpoint!(
    preserves_negative_seam,
    [90.0, -180.0],
    [[0.0; 3]; 2],
    0,
    [90.0, -180.0, -22.0]
);
check_endpoint!(
    preserves_near_seam,
    [90.0, 179.999999],
    [[0.0; 3]; 2],
    0,
    [90.0, 179.999999, -22.0]
);
check_endpoint!(
    canonicalizes_north_pole_meridian,
    [0.0, 123.0],
    [[0.0; 3]; 2],
    0,
    [0.0, 0.0, -15.005917159763314]
);
check_endpoint!(
    canonicalizes_south_pole_meridian,
    [180.0, -95.0],
    [[0.0; 3]; 2],
    0,
    [180.0, 0.0, -15.005917159763314]
);
check_endpoint!(
    reaches_local_north_pole,
    [90.0, 0.0],
    [[0.0, 90.0, 0.0], [0.0; 3]],
    0,
    [0.0, 0.0, -15.005917159763314]
);
check_endpoint!(
    reaches_local_south_pole,
    [90.0, 0.0],
    [[0.0, -90.0, 0.0], [0.0; 3]],
    0,
    [180.0, 0.0, -15.005917159763314]
);
check_endpoint!(
    preserves_near_north_pole_meridian,
    [0.000001, 65.0],
    [[0.0; 3]; 2],
    0,
    [0.000001, 65.0, -22.0]
);
check_endpoint!(
    preserves_near_south_pole_meridian,
    [179.999999, 65.0],
    [[0.0; 3]; 2],
    0,
    [179.999999, 65.0, -22.0]
);
check_endpoint!(
    accepts_lower_orientation_limits,
    [90.0, 0.0],
    [[-180.0; 3], [0.0; 3]],
    0,
    [90.0, 0.0, 8.0]
);
check_endpoint!(
    accepts_upper_orientation_limits,
    [90.0, 0.0],
    [[180.0; 3], [0.0; 3]],
    0,
    [90.0, 0.0, 8.0]
);

macro_rules! rejects_geometry {
    ($name:ident, $direction:expr, $rotations:expr, $field:expr) => {
        #[test]
        fn $name() {
            assert_invalid!(
                Reference::new($direction, $rotations, [65.0, 65.0, 8.0, 30.0, 30.0]),
                $field
            );
        }
    };
}
macro_rules! assert_invalid {
    ($reference:expr, $field:expr) => {{
        let observed = $reference
            .response()
            .expect_err("reject invalid geometry")
            .to_string();
        assert!(
            observed.starts_with($field),
            "expected field {}, observed {observed}",
            $field
        );
    }};
}
rejects_geometry!(
    rejects_nan_global_zenith,
    [f64::NAN, 0.0],
    [[0.0; 3]; 2],
    "zenith_deg"
);
rejects_geometry!(
    rejects_infinite_global_azimuth,
    [90.0, f64::INFINITY],
    [[0.0; 3]; 2],
    "azimuth_deg"
);
rejects_geometry!(
    rejects_low_global_zenith,
    [-0.1, 0.0],
    [[0.0; 3]; 2],
    "zenith_deg"
);
rejects_geometry!(
    rejects_high_global_zenith,
    [180.1, 0.0],
    [[0.0; 3]; 2],
    "zenith_deg"
);
rejects_geometry!(
    rejects_low_global_azimuth,
    [90.0, -180.1],
    [[0.0; 3]; 2],
    "azimuth_deg"
);
rejects_geometry!(
    rejects_high_global_azimuth,
    [90.0, 180.1],
    [[0.0; 3]; 2],
    "azimuth_deg"
);
rejects_geometry!(
    rejects_nan_bearing,
    [90.0, 0.0],
    [[f64::NAN, 0.0, 0.0], [0.0; 3]],
    "bearing_deg"
);
rejects_geometry!(
    rejects_infinite_downtilt,
    [90.0, 0.0],
    [[0.0, f64::NEG_INFINITY, 0.0], [0.0; 3]],
    "downtilt_deg"
);
rejects_geometry!(
    rejects_infinite_receiver_slant,
    [90.0, 0.0],
    [[0.0; 3], [0.0, 0.0, f64::INFINITY]],
    "slant_deg"
);
rejects_geometry!(
    rejects_high_bearing,
    [90.0, 0.0],
    [[180.1, 0.0, 0.0], [0.0; 3]],
    "bearing_deg"
);
rejects_geometry!(
    rejects_low_bearing,
    [90.0, 0.0],
    [[-180.1, 0.0, 0.0], [0.0; 3]],
    "bearing_deg"
);
rejects_geometry!(
    rejects_high_downtilt,
    [90.0, 0.0],
    [[0.0, 180.1, 0.0], [0.0; 3]],
    "downtilt_deg"
);
rejects_geometry!(
    rejects_low_downtilt,
    [90.0, 0.0],
    [[0.0, -180.1, 0.0], [0.0; 3]],
    "downtilt_deg"
);
rejects_geometry!(
    rejects_high_slant,
    [90.0, 0.0],
    [[0.0; 3], [0.0, 0.0, 180.1]],
    "slant_deg"
);
rejects_geometry!(
    rejects_low_slant,
    [90.0, 0.0],
    [[0.0; 3], [0.0, 0.0, -180.1]],
    "slant_deg"
);
#[test]
fn rejects_invalid_endpoint_pattern() {
    assert_invalid!(
        Reference::new([90.0, 0.0], [[0.0; 3]; 2], [0.0, 65.0, 8.0, 30.0, 30.0]),
        "horizontal_3db_beamwidth_deg"
    );
}
#[test]
fn applies_configured_pattern_to_oriented_ray() {
    assert_response!(
        Reference::new(
            [90.0, 0.0],
            [[32.5, 0.0, 0.0], [0.0; 3]],
            [65.0, 65.0, 3.0, 30.0, 30.0]
        ),
        0,
        [90.0, -32.5, 0.0]
    );
}

check_endpoint!(
    canonicalizes_roundoff_scale_poles,
    [1e-14, 65.0],
    [[0.0; 3]; 2],
    0,
    [0.0, 0.0, -15.005917159763314]
);
check_endpoint!(
    preserves_meridian_above_pole_threshold,
    [1e-12, 65.0],
    [[0.0; 3]; 2],
    0,
    [1e-12, 65.0, -22.0]
);
check_endpoint!(
    reverses_compound_receiver_look_direction,
    [90.0, 0.0],
    [[0.0; 3], [30.0; 3]],
    1,
    [128.68218745348944, 163.89788624801398, -22.0]
);
