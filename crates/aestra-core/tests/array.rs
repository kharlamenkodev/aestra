//! Independent analytic constants and fixed tolerances: docs/science/array-contract.md.
use aestra_core::{
    Antenna, ArrayLink, ArrayResponse, Direction, Orientation, Panel, Parameters, PositionedArray,
    Steering,
};

struct Reference {
    positions: [[f64; 3]; 2],
    rotations: [[f64; 3]; 2],
    dimensions: [[u32; 2]; 2],
    spacing: [f64; 2],
    carrier: f64,
    steering: [Aim; 2],
}
enum Aim {
    Geometric,
    Boresight,
    Global(f64, f64),
}
impl Reference {
    fn new(
        positions: [[f64; 3]; 2],
        rotations: [[f64; 3]; 2],
        dimensions: [[u32; 2]; 2],
        spacing: [f64; 2],
        carrier: f64,
        steering: [Aim; 2],
    ) -> Self {
        Self {
            positions,
            rotations,
            dimensions,
            spacing,
            carrier,
            steering,
        }
    }
    fn endpoint(&self, i: usize) -> PositionedArray {
        let [a, b, c] = self.rotations[i];
        let [rows, columns] = self.dimensions[i];
        PositionedArray::new(
            self.positions[i],
            Antenna::new(
                Orientation::new(a, b, c),
                Parameters::new(65.0, 65.0, 8.0, 30.0, 30.0),
            ),
            Panel::new(rows, columns, self.spacing[0], self.spacing[1]),
            match self.steering[i] {
                Aim::Geometric => Steering::Geometric,
                Aim::Boresight => Steering::LocalBoresight,
                Aim::Global(t, p) => Steering::GlobalDirection(Direction::new(t, p)),
            },
        )
    }
}
trait Evaluation {
    fn link(&self) -> ArrayLink;
}
impl Evaluation for Reference {
    fn link(&self) -> ArrayLink {
        ArrayLink::new(self.carrier, self.endpoint(0), self.endpoint(1))
    }
}
macro_rules! reference {
    ($positions:expr,$rotations:expr,$dimensions:expr,$steering:expr) => {
        Reference::new(
            $positions,
            $rotations,
            $dimensions,
            [0.5; 2],
            599584916.0,
            $steering,
        )
        .link()
    };
}
macro_rules! assert_close {
    ($actual:expr,$expected:expr,$tolerance:expr) => {{
        let actual = $actual;
        let expected: f64 = $expected;
        assert!(
            (actual - expected).abs() <= $tolerance,
            "expected {expected}, observed {actual}; absolute tolerance {}",
            $tolerance
        );
    }};
}
macro_rules! factor_case {
    ($name:ident,$positions:expr,$rotations:expr,$dims:expr,$steering:expr,$endpoint:expr,$expected:expr) => {
        check_number!(
            $name,
            reference!($positions, $rotations, $dims, $steering),
            Quantity::Real($endpoint),
            $expected,
            1e-11
        );
    };
}
macro_rules! check_number {
    ($name:ident,$link:expr,$quantity:expr,$expected:expr,$tolerance:expr) => {
        #[test]
        fn $name() {
            assert_close!(
                Measurement::new($link, $quantity).value(),
                $expected,
                $tolerance
            );
        }
    };
}
factor_case!(
    preserves_the_single_element_limit,
    [[0.0; 3], [10.0, 0.0, 0.0]],
    [[0.0; 3]; 2],
    [[1, 1]; 2],
    [Aim::Geometric, Aim::Boresight],
    0,
    1.0
);
factor_case!(
    normalizes_four_by_four_transmit_amplitude,
    [[0.0; 3], [10.0, 0.0, 0.0]],
    [[0.0; 3]; 2],
    [[4, 4], [1, 1]],
    [Aim::Geometric, Aim::Boresight],
    0,
    4.0
);
factor_case!(
    normalizes_receive_combining_amplitude,
    [[0.0; 3], [10.0, 0.0, 0.0]],
    [[0.0; 3]; 2],
    [[1, 1], [4, 4]],
    [Aim::Geometric, Aim::Geometric],
    1,
    4.0
);
factor_case!(
    cancels_a_symmetric_horizontal_null,
    [[0.0; 3], [0.0, 10.0, 0.0]],
    [[0.0; 3]; 2],
    [[1, 2], [1, 1]],
    [Aim::Boresight, Aim::Boresight],
    0,
    0.0
);
factor_case!(
    cancels_a_symmetric_vertical_null,
    [[0.0; 3], [0.0, 0.0, 10.0]],
    [[0.0; 3]; 2],
    [[2, 1], [1, 1]],
    [Aim::Boresight, Aim::Boresight],
    0,
    0.0
);
factor_case!(
    steers_toward_a_global_off_boresight_ray,
    [[0.0; 3], [0.0, 10.0, 0.0]],
    [[30.0; 3]; 2],
    [[4, 4], [1, 2]],
    [Aim::Global(90.0, 90.0), Aim::Geometric],
    0,
    4.0
);
factor_case!(
    retains_default_receiver_boresight_combining,
    [[0.0; 3], [0.0, 10.0, 0.0]],
    [[0.0; 3]; 2],
    [[1, 1], [1, 2]],
    [Aim::Geometric, Aim::Boresight],
    1,
    0.0
);
factor_case!(
    uses_the_independent_compound_rotation_for_offsets,
    [[0.0; 3], [10.0, 0.0, 0.0]],
    [[30.0; 3], [0.0; 3]],
    [[1, 2], [1, 1]],
    [Aim::Boresight, Aim::Boresight],
    0,
    1.3332152181887326
);

check_number!(
    scales_fixed_power_coherent_gain_by_sixteen,
    reference!(
        [[0.0; 3], [10.0, 0.0, 0.0]],
        [[0.0; 3]; 2],
        [[4, 4], [1, 1]],
        [Aim::Geometric, Aim::Boresight]
    ),
    Quantity::Power(0),
    16.0,
    1e-9
);
check_number!(
    rotates_the_center_phase_by_a_quarter_wavelength,
    reference!(
        [[0.0; 3], [10.125, 0.0, 0.0]],
        [[0.0; 3]; 2],
        [[1, 1]; 2],
        [Aim::Geometric, Aim::Boresight]
    ),
    Quantity::Phase(0, 0),
    -std::f64::consts::FRAC_PI_2,
    2e-7
);
check_number!(
    orders_horizontal_element_direct_phases,
    reference!(
        [[0.0; 3], [0.0, 10.0, 0.0]],
        [[0.0; 3]; 2],
        [[1, 2], [1, 1]],
        [Aim::Geometric, Aim::Boresight]
    ),
    Quantity::Phase(0, 0),
    -std::f64::consts::FRAC_PI_2,
    2e-7
);
check_number!(
    reverses_the_receive_spatial_phase_sign,
    reference!(
        [[0.0; 3], [0.0, 10.0, 0.0]],
        [[0.0; 3]; 2],
        [[1, 1], [1, 2]],
        [Aim::Geometric, Aim::Geometric]
    ),
    Quantity::Phase(0, 0),
    std::f64::consts::FRAC_PI_2,
    2e-7
);
check_number!(
    orders_vertical_elements_after_each_horizontal_row,
    reference!(
        [[0.0; 3], [0.0, 0.0, 10.0]],
        [[0.0; 3]; 2],
        [[2, 2], [1, 1]],
        [Aim::Geometric, Aim::Boresight]
    ),
    Quantity::Phase(0, 2),
    std::f64::consts::FRAC_PI_2,
    2e-7
);
check_number!(
    includes_element_amplitudes_without_path_attenuation,
    reference!(
        [[0.0; 3], [10.0, 0.0, 0.0]],
        [[0.0; 3], [180.0, 0.0, 0.0]],
        [[1, 1]; 2],
        [Aim::Geometric, Aim::Boresight]
    ),
    Quantity::Coefficient(0),
    6.309573444801933,
    2e-7
);
check_number!(
    preserves_negative_distance_phase_in_the_coefficient,
    reference!(
        [[0.0; 3], [10.125, 0.0, 0.0]],
        [[0.0; 3], [180.0, 0.0, 0.0]],
        [[1, 1]; 2],
        [Aim::Geometric, Aim::Boresight]
    ),
    Quantity::Coefficient(1),
    -6.309573444801933,
    2e-7
);
check_number!(
    doubles_the_panel_amplitude_against_the_quarter_wavelength_offset,
    reference!(
        [[0.0; 3], [10.125, 0.0, 0.0]],
        [[0.0; 3], [180.0, 0.0, 0.0]],
        [[2, 2], [1, 1]],
        [Aim::Geometric, Aim::Boresight]
    ),
    Quantity::Coefficient(1),
    -12.619146889603866,
    2e-7
);
check_number!(
    evaluates_the_existing_compound_element_pattern,
    reference!(
        [[0.0; 3], [10.0, 0.0, 0.0]],
        [[30.0; 3], [0.0; 3]],
        [[1, 1]; 2],
        [Aim::Geometric, Aim::Boresight]
    ),
    Quantity::ElementGain(0),
    3.0137097463608246,
    1e-9
);

macro_rules! rejects_input {
    ($name:ident,$positions:expr,$rotations:expr,$dimensions:expr,$spacing:expr,$carrier:expr,$steering:expr,$field:expr) => {
        #[test]
        fn $name() {
            assert_invalid!(
                Reference::new(
                    $positions,
                    $rotations,
                    $dimensions,
                    $spacing,
                    $carrier,
                    $steering
                ),
                $field
            );
        }
    };
}
macro_rules! assert_invalid {
    ($reference:expr,$field:expr) => {{
        let actual = $reference
            .link()
            .coefficient()
            .expect_err("reject unsupported numerical array")
            .to_string();
        assert!(
            actual.starts_with($field),
            "expected invalid field {}, observed {actual}",
            $field
        );
    }};
}
rejects_input!(
    rejects_coincident_centers,
    [[0.0; 3]; 2],
    [[0.0; 3]; 2],
    [[1, 1]; 2],
    [0.5; 2],
    599584916.0,
    [Aim::Geometric, Aim::Boresight],
    "distance_m"
);
rejects_input!(
    rejects_near_field_panels,
    [[0.0; 3], [1.0, 0.0, 0.0]],
    [[0.0; 3]; 2],
    [[8, 8]; 2],
    [0.5; 2],
    599584916.0,
    [Aim::Geometric, Aim::Boresight],
    "distance_m"
);
rejects_input!(
    rejects_zero_rows,
    [[0.0; 3], [10.0, 0.0, 0.0]],
    [[0.0; 3]; 2],
    [[0, 1], [1, 1]],
    [0.5; 2],
    599584916.0,
    [Aim::Geometric, Aim::Boresight],
    "rows"
);
rejects_input!(
    rejects_excessive_columns,
    [[0.0; 3], [10.0, 0.0, 0.0]],
    [[0.0; 3]; 2],
    [[1, 1], [1, 9]],
    [0.5; 2],
    599584916.0,
    [Aim::Geometric, Aim::Boresight],
    "columns"
);
rejects_input!(
    rejects_low_horizontal_spacing,
    [[0.0; 3], [10.0, 0.0, 0.0]],
    [[0.0; 3]; 2],
    [[1, 1]; 2],
    [0.0, 0.5],
    599584916.0,
    [Aim::Geometric, Aim::Boresight],
    "horizontal_spacing"
);
rejects_input!(
    rejects_nonfinite_vertical_spacing,
    [[0.0; 3], [10.0, 0.0, 0.0]],
    [[0.0; 3]; 2],
    [[1, 1]; 2],
    [0.5, f64::NAN],
    599584916.0,
    [Aim::Geometric, Aim::Boresight],
    "vertical_spacing"
);
rejects_input!(
    rejects_low_carrier,
    [[0.0; 3], [10.0, 0.0, 0.0]],
    [[0.0; 3]; 2],
    [[1, 1]; 2],
    [0.5; 2],
    1.0,
    [Aim::Geometric, Aim::Boresight],
    "carrier_hz"
);
rejects_input!(
    rejects_nonfinite_carrier,
    [[0.0; 3], [10.0, 0.0, 0.0]],
    [[0.0; 3]; 2],
    [[1, 1]; 2],
    [0.5; 2],
    f64::INFINITY,
    [Aim::Geometric, Aim::Boresight],
    "carrier_hz"
);
rejects_input!(
    rejects_nonfinite_positions,
    [[0.0; 3], [10.0, f64::NAN, 0.0]],
    [[0.0; 3]; 2],
    [[1, 1]; 2],
    [0.5; 2],
    599584916.0,
    [Aim::Geometric, Aim::Boresight],
    "ue.position.y_m"
);
rejects_input!(
    rejects_huge_global_positions,
    [[1e300, 0.0, 0.0], [10.0, 0.0, 0.0]],
    [[0.0; 3]; 2],
    [[1, 1]; 2],
    [0.5; 2],
    599584916.0,
    [Aim::Geometric, Aim::Boresight],
    "gnb.position.x_m"
);
rejects_input!(
    rejects_invalid_orientations,
    [[0.0; 3], [10.0, 0.0, 0.0]],
    [[181.0, 0.0, 0.0], [0.0; 3]],
    [[1, 1]; 2],
    [0.5; 2],
    599584916.0,
    [Aim::Geometric, Aim::Boresight],
    "bearing_deg"
);
rejects_input!(
    rejects_invalid_steering_angles,
    [[0.0; 3], [10.0, 0.0, 0.0]],
    [[0.0; 3]; 2],
    [[1, 1]; 2],
    [0.5; 2],
    599584916.0,
    [Aim::Global(190.0, 0.0), Aim::Boresight],
    "zenith_deg"
);

struct Translation {
    offset: [f64; 3],
}
impl Translation {
    fn new(offset: [f64; 3]) -> Self {
        Self { offset }
    }
    fn phases(&self) -> Vec<Vec<f64>> {
        reference!(
            [
                self.offset,
                [self.offset[0] + 10.125, self.offset[1], self.offset[2]]
            ],
            [[30.0; 3], [0.0; 3]],
            [[2, 3], [3, 2]],
            [Aim::Geometric, Aim::Boresight]
        )
        .direct_path_phases()
        .expect("evaluate translated centers")
    }
}
#[test]
fn preserves_phases_under_common_translation() {
    assert_eq!(
        Translation::new([9000.0, -5000.0, 200.0]).phases(),
        Translation::new([0.0; 3]).phases(),
        "center-relative phase must be invariant under joint translation"
    );
}
check_number!(
    preserves_array_power_when_only_center_phase_changes,
    reference!(
        [[0.0; 3], [10.125, 0.0, 0.0]],
        [[0.0; 3]; 2],
        [[4, 4], [1, 1]],
        [Aim::Geometric, Aim::Boresight]
    ),
    Quantity::Power(0),
    16.0,
    1e-9
);
check_number!(
    derives_compound_element_phase_from_an_independent_radical,
    reference!(
        [[0.0; 3], [10.0, 0.0, 0.0]],
        [[30.0; 3], [0.0; 3]],
        [[1, 2], [1, 1]],
        [Aim::Geometric, Aim::Boresight]
    ),
    Quantity::Phase(0, 1),
    -0.34008738079391585,
    2e-7
);

enum Quantity {
    Real(usize),
    Power(usize),
    Phase(usize, usize),
    Coefficient(usize),
    CoefficientPower,
    ElementGain(usize),
}
struct Measurement {
    link: ArrayLink,
    quantity: Quantity,
}
impl Measurement {
    fn new(link: ArrayLink, quantity: Quantity) -> Self {
        Self { link, quantity }
    }
    fn value(&self) -> f64 {
        match self.quantity {
            Quantity::Real(i) => self.link.array_factors().expect("evaluate array factors")[i][0],
            Quantity::Power(i) => {
                let [re, im] = self
                    .link
                    .array_factors()
                    .expect("evaluate fixed-power array")[i];
                re * re + im * im
            }
            Quantity::Phase(r, c) => self
                .link
                .direct_path_phases()
                .expect("evaluate direct phases")[r][c],
            Quantity::CoefficientPower => {
                let [re, im] = self
                    .link
                    .coefficient()
                    .expect("evaluate antenna coefficient power");
                re * re + im * im
            }
            Quantity::Coefficient(i) => self
                .link
                .coefficient()
                .expect("evaluate complex coefficient")[i],
            Quantity::ElementGain(i) => self
                .link
                .element_observations()
                .expect("evaluate scalar elements")[i][2],
        }
    }
}

check_number!(
    preserves_antenna_power_under_a_common_quarter_wave_phase,
    reference!(
        [[0.0; 3], [10.125, 0.0, 0.0]],
        [[0.0; 3], [180.0, 0.0, 0.0]],
        [[1, 1]; 2],
        [Aim::Geometric, Aim::Boresight]
    ),
    Quantity::CoefficientPower,
    39.810_717_055_349_73,
    2e-7
);
check_number!(
    preserves_antenna_power_at_an_integer_wave_center_phase,
    reference!(
        [[0.0; 3], [10.0, 0.0, 0.0]],
        [[0.0; 3], [180.0, 0.0, 0.0]],
        [[1, 1]; 2],
        [Aim::Geometric, Aim::Boresight]
    ),
    Quantity::CoefficientPower,
    39.810_717_055_349_73,
    2e-7
);
check_number!(
    normalizes_both_four_by_four_coherent_endpoint_powers,
    reference!(
        [[0.0; 3], [100.0, 0.0, 0.0]],
        [[0.0; 3], [180.0, 0.0, 0.0]],
        [[4, 4]; 2],
        [Aim::Geometric, Aim::Geometric]
    ),
    Quantity::CoefficientPower,
    10191.54356616953,
    2e-7
);
check_number!(
    orders_the_second_horizontal_direct_path_phase,
    reference!(
        [[0.0; 3], [0.0, 10.0, 0.0]],
        [[0.0; 3]; 2],
        [[1, 2], [1, 1]],
        [Aim::Geometric, Aim::Boresight]
    ),
    Quantity::Phase(0, 1),
    std::f64::consts::FRAC_PI_2,
    2e-7
);
check_number!(
    resolves_phase_at_the_maximum_carrier_and_distance,
    Reference::new(
        [[-10000.0, 0.0, 0.0], [10000.0, 0.0, 0.0]],
        [[0.0; 3]; 2],
        [[8, 8]; 2],
        [1.0; 2],
        100e9,
        [Aim::Geometric, Aim::Boresight]
    )
    .link(),
    Quantity::Phase(0, 0),
    0.603418009788343,
    2e-7
);
factor_case!(
    sums_half_wave_elements_at_a_half_direction_cosine,
    [[0.0; 3], [8.660254037844386, 5.0, 0.0]],
    [[0.0; 3]; 2],
    [[1, 2], [1, 1]],
    [Aim::Boresight, Aim::Boresight],
    0,
    1.0
);

rejects_input!(
    rejects_array_center_distance_just_above_the_envelope,
    [[-10000.0, -10000.0, -10000.0], [10000.0, 10000.0, 10000.0]],
    [[0.0; 3]; 2],
    [[8, 8]; 2],
    [1.0; 2],
    100e9,
    [Aim::Geometric, Aim::Boresight],
    "distance_m"
);
