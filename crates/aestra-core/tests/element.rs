//! Independent rational fixtures documented in docs/science/element-contract.md.
use aestra_core::{Element, Parameters, Response};

struct Reference {
    zenith: f64,
    azimuth: f64,
    parameters: [f64; 5],
}
impl Reference {
    fn new(zenith: f64, azimuth: f64, parameters: [f64; 5]) -> Self {
        Self {
            zenith,
            azimuth,
            parameters,
        }
    }
}
trait Observation {
    fn gain(&self) -> Result<f64, aestra_core::InvalidInput>;
}
impl Observation for Reference {
    fn gain(&self) -> Result<f64, aestra_core::InvalidInput> {
        let [horizontal, vertical, peak, maximum, sidelobe] = self.parameters;
        Element::new(
            self.zenith,
            self.azimuth,
            Parameters::new(horizontal, vertical, peak, maximum, sidelobe),
        )
        .gain_dbi()
    }
}
macro_rules! assert_gain {
    ($case:expr, $expected:expr) => {{
        let actual = $case.gain().expect("evaluate finite supported element");
        let expected: f64 = $expected;
        assert!(
            (actual - expected).abs() <= 1e-12,
            "expected {expected} dBi, observed {actual} dBi; tolerance 1e-12 dB"
        );
    }};
}
macro_rules! assert_invalid {
    ($case:expr, $field:expr) => {{
        let observed = $case
            .gain()
            .expect_err("reject invalid numerical input")
            .to_string();
        assert!(
            observed.starts_with($field),
            "expected invalid field {}, observed {observed}",
            $field
        );
    }};
}
#[test]
fn evaluates_boresight() {
    assert_gain!(
        Reference::new(90.0, 0.0, [65.0, 65.0, 8.0, 30.0, 30.0]),
        8.0
    );
}
#[test]
fn evaluates_horizontal_half_beamwidth() {
    assert_gain!(
        Reference::new(90.0, 32.5, [65.0, 65.0, 8.0, 30.0, 30.0]),
        5.0
    );
}
#[test]
fn preserves_azimuth_symmetry() {
    assert_gain!(
        Reference::new(90.0, -32.5, [65.0, 65.0, 8.0, 30.0, 30.0]),
        5.0
    );
}
#[test]
fn combines_both_cuts() {
    assert_gain!(
        Reference::new(122.5, 32.5, [65.0, 65.0, 8.0, 30.0, 30.0]),
        2.0
    );
}
#[test]
fn evaluates_vertical_full_beamwidth() {
    assert_gain!(
        Reference::new(25.0, 0.0, [65.0, 65.0, 8.0, 30.0, 30.0]),
        -4.0
    );
}
#[test]
fn evaluates_horizontal_full_beamwidth() {
    assert_gain!(
        Reference::new(90.0, 65.0, [65.0, 65.0, 8.0, 30.0, 30.0]),
        -4.0
    );
}
#[test]
fn evaluates_north_pole() {
    assert_gain!(
        Reference::new(0.0, 0.0, [65.0, 65.0, 8.0, 30.0, 30.0]),
        -15.005917159763314
    );
}
#[test]
fn evaluates_south_pole() {
    assert_gain!(
        Reference::new(180.0, 0.0, [65.0, 65.0, 8.0, 30.0, 30.0]),
        -15.005917159763314
    );
}
#[test]
fn caps_positive_rear_seam() {
    assert_gain!(
        Reference::new(90.0, 180.0, [65.0, 65.0, 8.0, 30.0, 30.0]),
        -22.0
    );
}
#[test]
fn caps_negative_rear_seam() {
    assert_gain!(
        Reference::new(90.0, -180.0, [65.0, 65.0, 8.0, 30.0, 30.0]),
        -22.0
    );
}
#[test]
fn caps_combined_attenuation() {
    assert_gain!(
        Reference::new(0.0, 65.0, [65.0, 65.0, 8.0, 30.0, 30.0]),
        -22.0
    );
}
#[test]
fn evaluates_below_attenuation_boundary() {
    assert_gain!(
        Reference::new(90.0, 89.0, [60.0, 65.0, 8.0, 27.0, 30.0]),
        -18.403333333333332
    );
}
#[test]
fn evaluates_exact_attenuation_boundary() {
    assert_gain!(
        Reference::new(90.0, 90.0, [60.0, 65.0, 8.0, 27.0, 30.0]),
        -19.0
    );
}
#[test]
fn evaluates_above_attenuation_boundary() {
    assert_gain!(
        Reference::new(90.0, 91.0, [60.0, 65.0, 8.0, 27.0, 30.0]),
        -19.0
    );
}
#[test]
fn caps_vertical_sidelobe() {
    assert_gain!(
        Reference::new(0.0, 0.0, [65.0, 30.0, 8.0, 30.0, 12.0]),
        -4.0
    );
}
#[test]
fn permits_zero_attenuation() {
    assert_gain!(
        Reference::new(0.0, 180.0, [65.0, 65.0, -7.0, 0.0, 0.0]),
        -7.0
    );
}
#[test]
fn rejects_nonfinite_zenith() {
    assert_invalid!(
        Reference::new(f64::NAN, 0.0, [65.0, 65.0, 8.0, 30.0, 30.0]),
        "zenith_deg"
    );
}
#[test]
fn rejects_zenith_below_range() {
    assert_invalid!(
        Reference::new(-0.1, 0.0, [65.0, 65.0, 8.0, 30.0, 30.0]),
        "zenith_deg"
    );
}
#[test]
fn rejects_zenith_above_range() {
    assert_invalid!(
        Reference::new(180.1, 0.0, [65.0, 65.0, 8.0, 30.0, 30.0]),
        "zenith_deg"
    );
}
#[test]
fn rejects_infinite_azimuth() {
    assert_invalid!(
        Reference::new(90.0, f64::INFINITY, [65.0, 65.0, 8.0, 30.0, 30.0]),
        "azimuth_deg"
    );
}
#[test]
fn rejects_azimuth_below_range() {
    assert_invalid!(
        Reference::new(90.0, -180.1, [65.0, 65.0, 8.0, 30.0, 30.0]),
        "azimuth_deg"
    );
}
#[test]
fn rejects_azimuth_above_range() {
    assert_invalid!(
        Reference::new(90.0, 180.1, [65.0, 65.0, 8.0, 30.0, 30.0]),
        "azimuth_deg"
    );
}
#[test]
fn rejects_zero_beamwidth() {
    assert_invalid!(
        Reference::new(90.0, 0.0, [0.0, 65.0, 8.0, 30.0, 30.0]),
        "horizontal_3db_beamwidth_deg"
    );
}
#[test]
fn rejects_unsupported_vertical_beamwidth() {
    assert_invalid!(
        Reference::new(90.0, 0.0, [65.0, 181.0, 8.0, 30.0, 30.0]),
        "vertical_3db_beamwidth_deg"
    );
}
#[test]
fn rejects_nonfinite_peak() {
    assert_invalid!(
        Reference::new(90.0, 0.0, [65.0, 65.0, f64::NEG_INFINITY, 30.0, 30.0]),
        "peak_gain_dbi"
    );
}
#[test]
fn rejects_negative_maximum_attenuation() {
    assert_invalid!(
        Reference::new(90.0, 0.0, [65.0, 65.0, 8.0, -1.0, 30.0]),
        "maximum_attenuation_db"
    );
}
#[test]
fn rejects_negative_sidelobe_attenuation() {
    assert_invalid!(
        Reference::new(90.0, 0.0, [65.0, 65.0, 8.0, 30.0, -1.0]),
        "vertical_sidelobe_attenuation_db"
    );
}
