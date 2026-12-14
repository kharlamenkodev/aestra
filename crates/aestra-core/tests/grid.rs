//! Independent grid construction expectations: docs/science/sweep-contract.md.
use aestra_core::{AngularAxis, AngularGrid, AxisEnd, GridResolution};

struct GridCase {
    zenith: (f64, f64, u32, AxisEnd),
    azimuth: (f64, f64, u32, AxisEnd),
}
impl GridCase {
    fn new(zenith: (f64, f64, u32, AxisEnd), azimuth: (f64, f64, u32, AxisEnd)) -> Self {
        Self { zenith, azimuth }
    }
    fn directions(&self) -> Result<Vec<[f64; 2]>, String> {
        let (a, b, n, e) = self.zenith;
        let (c, d, m, f) = self.azimuth;
        AngularGrid::new(AngularAxis::new(a, b, n, e), AngularAxis::new(c, d, m, f))
            .directions()
            .map_err(|e| e.to_string())
    }
}
#[test]
fn orders_azimuth_fastest_with_inclusive_exact_endpoints() {
    assert_eq!(
        GridCase::new(
            (60.0, 120.0, 2, AxisEnd::Included),
            (-30.0, 30.0, 2, AxisEnd::Included)
        )
        .directions()
        .expect("resolve grid"),
        vec![[60.0, -30.0], [60.0, 30.0], [120.0, -30.0], [120.0, 30.0]],
        "zenith must be outer and azimuth inner"
    );
}
#[test]
fn excludes_the_duplicate_rear_seam() {
    assert_eq!(
        GridCase::new(
            (90.0, 90.0, 1, AxisEnd::Included),
            (-180.0, 180.0, 4, AxisEnd::Excluded)
        )
        .directions()
        .expect("resolve seam"),
        vec![[90.0, -180.0], [90.0, -90.0], [90.0, 0.0], [90.0, 90.0]],
        "exclude +180 without removing or duplicating rows"
    );
}
#[test]
fn samples_both_poles_once_on_the_canonical_meridian() {
    assert_eq!(
        GridCase::new(
            (0.0, 180.0, 3, AxisEnd::Included),
            (0.0, 0.0, 1, AxisEnd::Included)
        )
        .directions()
        .expect("resolve poles"),
        vec![[0.0, 0.0], [90.0, 0.0], [180.0, 0.0]],
        "canonical pole samples must remain unique"
    );
}
#[test]
fn resolves_an_excluded_singleton_to_its_start() {
    assert_eq!(
        GridCase::new(
            (20.0, 30.0, 1, AxisEnd::Excluded),
            (0.0, 0.0, 1, AxisEnd::Included)
        )
        .directions()
        .expect("resolve singleton"),
        vec![[20.0, 0.0]],
        "excluded singleton samples its lower bound"
    );
}
#[test]
fn constructs_fractional_samples_without_accumulated_steps() {
    assert_eq!(
        GridCase::new(
            (90.0, 90.0, 1, AxisEnd::Included),
            (0.1, 0.8, 4, AxisEnd::Included)
        )
        .directions()
        .expect("resolve fractions")[2][1],
        0.1 + (0.8 - 0.1) * (2.0 / 3.0),
        "each sample uses the indexed expression"
    );
}
macro_rules! rejects_grid {
    ($name:ident,$t:expr,$p:expr,$message:expr) => {
        #[test]
        fn $name() {
            assert_eq!(
                GridCase::new($t, $p)
                    .directions()
                    .expect_err("reject invalid grid"),
                $message,
                "invalid grids must preserve their reason"
            );
        }
    };
}
rejects_grid!(
    rejects_empty_axes,
    (90.0, 90.0, 0, AxisEnd::Included),
    (0.0, 0.0, 1, AxisEnd::Included),
    "axis bounds must be finite and in range; samples must be 1..=256"
);
rejects_grid!(
    rejects_nonfinite_bounds,
    (f64::NAN, 90.0, 1, AxisEnd::Included),
    (0.0, 0.0, 1, AxisEnd::Included),
    "axis bounds must be finite and in range; samples must be 1..=256"
);
rejects_grid!(
    rejects_out_of_range_bounds,
    (-1.0, 90.0, 2, AxisEnd::Included),
    (0.0, 0.0, 1, AxisEnd::Included),
    "axis bounds must be finite and in range; samples must be 1..=256"
);
rejects_grid!(
    rejects_excessive_axis_counts,
    (20.0, 90.0, 257, AxisEnd::Included),
    (0.0, 0.0, 1, AxisEnd::Included),
    "axis bounds must be finite and in range; samples must be 1..=256"
);
rejects_grid!(
    rejects_oversized_rectangles,
    (20.0, 90.0, 17, AxisEnd::Included),
    (-30.0, 30.0, 16, AxisEnd::Included),
    "grid exceeds 256 points"
);
rejects_grid!(
    rejects_a_sampled_positive_seam,
    (90.0, 90.0, 1, AxisEnd::Included),
    (-180.0, 180.0, 3, AxisEnd::Included),
    "sampled azimuth must be below +180 degrees"
);
rejects_grid!(
    rejects_duplicate_pole_rays,
    (0.0, 90.0, 2, AxisEnd::Included),
    (-10.0, 10.0, 2, AxisEnd::Included),
    "sampled poles require the singleton azimuth 0 degrees"
);
rejects_grid!(
    rejects_a_noncanonical_pole_meridian,
    (0.0, 0.0, 1, AxisEnd::Included),
    (30.0, 30.0, 1, AxisEnd::Included),
    "sampled poles require the singleton azimuth 0 degrees"
);
rejects_grid!(
    rejects_inconsistent_singletons,
    (20.0, 30.0, 1, AxisEnd::Included),
    (0.0, 0.0, 1, AxisEnd::Included),
    "included singleton needs equal bounds; other axes must increase"
);
rejects_grid!(
    rejects_descending_axes,
    (90.0, 20.0, 2, AxisEnd::Included),
    (0.0, 0.0, 1, AxisEnd::Included),
    "included singleton needs equal bounds; other axes must increase"
);
rejects_grid!(
    rejects_constant_multisample_axes,
    (90.0, 90.0, 2, AxisEnd::Included),
    (0.0, 0.0, 1, AxisEnd::Included),
    "included singleton needs equal bounds; other axes must increase"
);
rejects_grid!(
    rejects_collapsed_floating_samples,
    (90.0, 90.00000000000001, 4, AxisEnd::Included),
    (0.0, 0.0, 1, AxisEnd::Included),
    "floating samples collapse or reach an excluded bound"
);
rejects_grid!(
    rejects_rounding_onto_an_excluded_end,
    (90.0, 90.0, 1, AxisEnd::Included),
    (90.0, 90.00000000000001, 2, AxisEnd::Excluded),
    "floating samples collapse or reach an excluded bound"
);

macro_rules! assert_decimal_angle {
    ($actual:expr,$expected:expr) => {{
        let actual = $actual;
        let expected: f64 = $expected;
        assert!((actual-expected).abs() <= 1e-12,"independent decimal angle expected {expected} deg, observed {actual} deg; tolerance 1e-12 deg");
    }};
}
#[test]
fn agrees_with_an_independent_rational_grid_sample() {
    assert_decimal_angle!(
        GridCase::new(
            (90.0, 90.0, 1, AxisEnd::Included),
            (0.1, 0.8, 4, AxisEnd::Included)
        )
        .directions()
        .expect("resolve fractional grid")[2][1],
        0.5666666666666667
    );
}
