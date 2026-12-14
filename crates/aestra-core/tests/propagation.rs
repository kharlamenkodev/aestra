//! Independent decimal acceptance through the public propagation contract.
use aestra_core::{Carrier, LosBranch, LosDistance, LosError, LosGeometry, Propagation, UmaLos};
struct Case {
    distance: f64,
    frequency: f64,
    bs: f64,
    ut: f64,
}
impl Case {
    fn new(distance: f64, frequency: f64, bs: f64, ut: f64) -> Self {
        Self {
            distance,
            frequency,
            bs,
            ut,
        }
    }
    fn path(&self) -> UmaLos {
        UmaLos::new(
            LosGeometry::new(LosDistance::Horizontal(self.distance), self.bs, self.ut),
            Carrier::Hertz(self.frequency),
        )
    }
    fn spatial(&self) -> UmaLos {
        UmaLos::new(
            LosGeometry::new(LosDistance::Spatial(self.distance), self.bs, self.ut),
            Carrier::Gigahertz(self.frequency),
        )
    }
}
macro_rules! assert_close {
    ($observed:expr,$expected:expr,$tolerance:expr) => {{
        let observed = $observed.expect("evaluate supported LOS geometry");
        let expected: f64 = $expected;
        assert!(
            (observed - expected).abs() <= $tolerance,
            "expected {expected}, observed {observed}; absolute tolerance {}",
            $tolerance
        );
    }};
}
macro_rules! assert_rejection {
    ($observation:expr,$category:ident,$field:expr) => {{
        let observed = $observation;
        assert!(matches!(&observed, Err(LosError::$category(field, _, _)) if *field == $field),
            "expected {} {}, observed {observed:?}", stringify!($category), $field);
    }};
}
macro_rules! assert_cause {
    ($observation:expr, $expected:expr) => {{
        let observed = $observation
            .expect_err("reject invalid or unsupported path")
            .to_string();
        assert!(
            observed.contains($expected),
            "expected causal detail {}, observed {observed}",
            $expected
        );
    }};
}
#[test]
fn evaluates_minimum_horizontal_range() {
    assert_close!(
        Case::new(10.0, 3500000000.0, 25.0, 1.5)
            .path()
            .attenuation_db(),
        69.83991585250035,
        1e-9
    );
}
#[test]
fn evaluates_agreed_35_m_geometry_without_shadow_loss() {
    assert_close!(
        Case::new(35.0, 3500000000.0, 25.0, 1.5)
            .path()
            .attenuation_db(),
        74.62859463890854,
        1e-9
    );
}
#[test]
fn evaluates_100_m_geometry() {
    assert_close!(
        Case::new(100.0, 3500000000.0, 25.0, 1.5)
            .path()
            .attenuation_db(),
        83.13815667685238,
        1e-9
    );
}
#[test]
fn evaluates_below_breakpoint() {
    assert_close!(
        Case::new(559.999, 3500000000.0, 25.0, 1.5)
            .path()
            .attenuation_db(),
        99.34988577532837,
        1e-9
    );
}
#[test]
fn evaluates_at_breakpoint() {
    assert_close!(
        Case::new(560.0, 3500000000.0, 25.0, 1.5)
            .path()
            .attenuation_db(),
        99.34990280691983,
        1e-9
    );
}
#[test]
fn evaluates_above_breakpoint() {
    assert_close!(
        Case::new(560.001, 3500000000.0, 25.0, 1.5)
            .path()
            .attenuation_db(),
        99.34993377339465,
        1e-9
    );
}
#[test]
fn evaluates_agreed_1_km_geometry() {
    assert_close!(
        Case::new(1000.0, 3500000000.0, 25.0, 1.5)
            .path()
            .attenuation_db(),
        109.411894774695,
        1e-9
    );
}
#[test]
fn evaluates_maximum_horizontal_range() {
    assert_close!(
        Case::new(5000.0, 3500000000.0, 25.0, 1.5)
            .path()
            .attenuation_db(),
        137.3660913587902,
        1e-9
    );
}
#[test]
fn evaluates_just_above_minimum_frequency() {
    assert_close!(
        Case::new(10.0, 500000001.0, 25.0, 1.5)
            .path()
            .attenuation_db(),
        52.937955069587,
        1e-9
    );
}
#[test]
fn evaluates_just_below_maximum_frequency() {
    assert_close!(
        Case::new(5000.0, 99999999999.0, 25.0, 1.5)
            .path()
            .attenuation_db(),
        149.37744562335615,
        1e-9
    );
}
#[test]
fn evaluates_highest_selected_deterministic_ut() {
    assert_close!(
        Case::new(1000.0, 3500000000.0, 25.0, 12.999)
            .path()
            .attenuation_db(),
        104.8820488745812,
        1e-9
    );
}
#[test]
fn evaluates_alternative_supported_ut_height() {
    assert_close!(
        Case::new(100.0, 1000000000.0, 25.0, 2.5)
            .path()
            .attenuation_db(),
        72.235925038619,
        1e-9
    );
}
#[test]
fn resolves_the_correct_spatial_distance() {
    assert_close!(
        Case::new(35.0, 3.5e9, 25.0, 1.5)
            .path()
            .distances_m()
            .map(|d| d[1]),
        42.15744299646268,
        1e-9
    );
}
#[test]
fn resolves_the_source_rounded_breakpoint() {
    assert_close!(
        Case::new(35.0, 3.5e9, 25.0, 1.5).path().breakpoint_m(),
        560.0,
        1e-9
    );
}
#[test]
fn converts_3d_geometry_and_gigahertz_units() {
    assert_close!(
        Case::new(42.15744299646268, 3.5, 25.0, 1.5)
            .spatial()
            .attenuation_db(),
        74.62859463890854,
        1e-9
    );
}
#[test]
fn includes_breakpoint_equality_in_the_first_branch() {
    assert_eq!(
        Case::new(560.0, 3.5e9, 25.0, 1.5).path().branch(),
        Ok(LosBranch::BeforeOrAtBreakpoint),
        "equality must select PL1"
    );
}
#[test]
fn selects_the_second_branch_strictly_above_breakpoint() {
    assert_eq!(
        Case::new(560.001, 3.5e9, 25.0, 1.5).path().branch(),
        Ok(LosBranch::AfterBreakpoint),
        "above breakpoint must select PL2"
    );
}
#[test]
fn rejects_zero_horizontal_distance() {
    assert_rejection!(
        Case::new(0.0, 3500000000.0, 25.0, 1.5)
            .path()
            .attenuation_db(),
        Invalid,
        "horizontal_distance_m"
    );
}
#[test]
fn rejects_negative_distance() {
    assert_rejection!(
        Case::new(-1.0, 3500000000.0, 25.0, 1.5)
            .path()
            .attenuation_db(),
        Invalid,
        "horizontal_distance_m"
    );
}
#[test]
fn rejects_nonfinite_distance() {
    assert_rejection!(
        Case::new(f64::NAN, 3500000000.0, 25.0, 1.5)
            .path()
            .attenuation_db(),
        Invalid,
        "horizontal_distance_m"
    );
}
#[test]
fn rejects_nonfinite_carrier() {
    assert_rejection!(
        Case::new(35.0, f64::INFINITY, 25.0, 1.5)
            .path()
            .attenuation_db(),
        Invalid,
        "carrier_hz"
    );
}
#[test]
fn rejects_zero_carrier() {
    assert_rejection!(
        Case::new(35.0, 0.0, 25.0, 1.5).path().attenuation_db(),
        Invalid,
        "carrier_hz"
    );
}
#[test]
fn rejects_nonpositive_bs_height() {
    assert_rejection!(
        Case::new(35.0, 3500000000.0, 0.0, 1.5)
            .path()
            .attenuation_db(),
        Invalid,
        "bs_height_m"
    );
}
#[test]
fn rejects_nonfinite_ut_height() {
    assert_rejection!(
        Case::new(35.0, 3500000000.0, 25.0, f64::NAN)
            .path()
            .attenuation_db(),
        Invalid,
        "ut_height_m"
    );
}
#[test]
fn rejects_nonpositive_ut_height() {
    assert_rejection!(
        Case::new(35.0, 3500000000.0, 25.0, 0.0)
            .path()
            .attenuation_db(),
        Invalid,
        "ut_height_m"
    );
}
#[test]
fn rejects_below_minimum_horizontal_range() {
    assert_rejection!(
        Case::new(9.999, 3500000000.0, 25.0, 1.5)
            .path()
            .attenuation_db(),
        Unsupported,
        "horizontal_distance_m"
    );
}
#[test]
fn rejects_above_maximum_horizontal_range() {
    assert_rejection!(
        Case::new(5000.001, 3500000000.0, 25.0, 1.5)
            .path()
            .attenuation_db(),
        Unsupported,
        "horizontal_distance_m"
    );
}
#[test]
fn rejects_minimum_frequency_endpoint() {
    assert_rejection!(
        Case::new(35.0, 500000000.0, 25.0, 1.5)
            .path()
            .attenuation_db(),
        Unsupported,
        "carrier_hz"
    );
}
#[test]
fn rejects_maximum_frequency_endpoint() {
    assert_rejection!(
        Case::new(35.0, 100000000000.0, 25.0, 1.5)
            .path()
            .attenuation_db(),
        Unsupported,
        "carrier_hz"
    );
}
#[test]
fn rejects_other_bs_heights() {
    assert_rejection!(
        Case::new(35.0, 3500000000.0, 24.999, 1.5)
            .path()
            .attenuation_db(),
        Unsupported,
        "bs_height_m"
    );
}
#[test]
fn rejects_unsupported_low_ut_height() {
    assert_rejection!(
        Case::new(35.0, 3500000000.0, 25.0, 1.499)
            .path()
            .attenuation_db(),
        Unsupported,
        "ut_height_m"
    );
}
#[test]
fn rejects_stochastic_ut_domain() {
    assert_rejection!(
        Case::new(35.0, 3500000000.0, 25.0, 13.0)
            .path()
            .attenuation_db(),
        Unsupported,
        "ut_height_m"
    );
}
#[test]
fn rejects_beyond_standard_ut_height() {
    assert_rejection!(
        Case::new(35.0, 3500000000.0, 25.0, 22.501)
            .path()
            .attenuation_db(),
        Unsupported,
        "ut_height_m"
    );
}
#[test]
fn rejects_impossible_spatial_geometry() {
    assert_rejection!(
        Case::new(23.5, 3.5, 25.0, 1.5).spatial().attenuation_db(),
        Invalid,
        "spatial_distance_m"
    );
}
#[test]
fn rejects_nonfinite_spatial_geometry() {
    assert_rejection!(
        Case::new(f64::INFINITY, 3.5, 25.0, 1.5)
            .spatial()
            .attenuation_db(),
        Invalid,
        "spatial_distance_m"
    );
}
#[test]
fn preserves_invalid_field_diagnostics() {
    assert_cause!(
        Case::new(-1.0, 3.5e9, 25.0, 1.5).path().attenuation_db(),
        "observed -1; expected finite positive distance"
    );
}
#[test]
fn preserves_unsupported_domain_diagnostics() {
    assert_cause!(
        Case::new(35.0, 3.5e9, 25.0, 13.0).path().attenuation_db(),
        "deterministic environment"
    );
}
