//! The reusable immutable-input validity contract and the invalid-input
//! reporter: the same support behavior the numerical evaluation paths call.
use aestra_core::{
    BudgetError, Carrier, InputValidity, InvalidInputReport, InvalidInputReporting, LosError,
    Panel, Parameters, Radio,
};

/// One bound element-parameter validity case.
struct ParameterValidity {
    horizontal: f64,
    vertical: f64,
    peak: f64,
    maximum: f64,
    sidelobe: f64,
}
impl ParameterValidity {
    /// Bind the five element parameters without checking them.
    fn new(horizontal: f64, vertical: f64, peak: f64, maximum: f64, sidelobe: f64) -> Self {
        Self {
            horizontal,
            vertical,
            peak,
            maximum,
            sidelobe,
        }
    }
    /// The core validity verdict of the bound parameters.
    fn verdict(&self) -> Result<(), aestra_core::InvalidInput> {
        Parameters::new(
            self.horizontal,
            self.vertical,
            self.peak,
            self.maximum,
            self.sidelobe,
        )
        .validity()
    }
}

/// One bound panel validity case.
struct PanelValidity {
    rows: u32,
    columns: u32,
    horizontal: f64,
    vertical: f64,
}
impl PanelValidity {
    /// Bind the panel configuration without checking it.
    fn new(rows: u32, columns: u32, horizontal: f64, vertical: f64) -> Self {
        Self {
            rows,
            columns,
            horizontal,
            vertical,
        }
    }
    /// The core validity verdict of the bound panel.
    fn verdict(&self) -> Result<(), aestra_core::InvalidInput> {
        Panel::new(self.rows, self.columns, self.horizontal, self.vertical).validity()
    }
}

/// One bound shared-radio validity case.
struct RadioValidity {
    tx_power_dbm: f64,
    bandwidth: f64,
    scs: f64,
    temperature: f64,
    rx_noise_figure_db: f64,
}
impl RadioValidity {
    /// Bind the five resolved radio values without checking them.
    fn new(
        tx_power_dbm: f64,
        bandwidth: f64,
        scs: f64,
        temperature: f64,
        rx_noise_figure_db: f64,
    ) -> Self {
        Self {
            tx_power_dbm,
            bandwidth,
            scs,
            temperature,
            rx_noise_figure_db,
        }
    }
    /// The core validity verdict of the bound radio.
    fn verdict(&self) -> Result<(), BudgetError> {
        Radio::new(
            self.tx_power_dbm,
            self.bandwidth,
            self.scs,
            self.temperature,
            self.rx_noise_figure_db,
        )
        .validity()
    }
}

/// One captured invalid-input observation for assertion.
struct CaptureReport;
impl InvalidInputReport for CaptureReport {
    type Observation = (String, f64, f64, f64);
    fn observation(
        &self,
        field: &str,
        value: f64,
        minimum: f64,
        maximum: f64,
    ) -> Self::Observation {
        (field.to_owned(), value, minimum, maximum)
    }
}

#[test]
fn retains_the_invalid_core_field_in_the_report() {
    assert_eq!(
        ParameterValidity::new(0.5, 65.0, 8.0, 30.0, 30.0)
            .verdict()
            .expect_err("sub-one-degree horizontal beamwidth must be rejected")
            .report(&CaptureReport),
        ("horizontal_3db_beamwidth_deg".to_owned(), 0.5, 1.0, 360.0),
        "the report must preserve the field, offending value and bounds without string parsing"
    );
}

#[test]
fn accepts_the_minimum_element_parameter_endpoints() {
    assert!(
        ParameterValidity::new(1.0, 1.0, -100.0, 0.0, 0.0)
            .verdict()
            .is_ok(),
        "every minimum inclusive element parameter endpoint must be accepted"
    );
}

#[test]
fn accepts_the_maximum_element_parameter_endpoints() {
    assert!(
        ParameterValidity::new(360.0, 180.0, 100.0, 100.0, 100.0)
            .verdict()
            .is_ok(),
        "every maximum inclusive element parameter endpoint must be accepted"
    );
}

#[test]
fn rejects_a_beamwidth_just_below_the_envelope() {
    assert!(
        ParameterValidity::new(0.9, 65.0, 8.0, 30.0, 30.0)
            .verdict()
            .is_err(),
        "a horizontal beamwidth just below the envelope must be rejected"
    );
}

#[test]
fn rejects_a_vertical_beamwidth_just_above_the_envelope() {
    assert!(
        ParameterValidity::new(65.0, 180.1, 8.0, 30.0, 30.0)
            .verdict()
            .is_err(),
        "a vertical beamwidth just above the envelope must be rejected"
    );
}

#[test]
fn rejects_a_nonfinite_element_parameter() {
    assert!(
        ParameterValidity::new(65.0, 65.0, f64::NAN, 30.0, 30.0)
            .verdict()
            .is_err(),
        "a nonfinite element parameter must be rejected separately from range violations"
    );
}

#[test]
fn accepts_the_minimum_panel_endpoints() {
    assert!(
        PanelValidity::new(1, 1, 0.1, 0.1).verdict().is_ok(),
        "the minimum panel dimensions and spacings must be accepted"
    );
}

#[test]
fn accepts_the_maximum_panel_endpoints() {
    assert!(
        PanelValidity::new(8, 8, 1.0, 1.0).verdict().is_ok(),
        "the maximum panel dimensions and spacings must be accepted"
    );
}

#[test]
fn rejects_panel_rows_above_the_envelope() {
    assert!(
        PanelValidity::new(9, 1, 0.5, 0.5).verdict().is_err(),
        "panel rows above the envelope must be rejected"
    );
}

#[test]
fn rejects_a_spacing_just_below_the_envelope() {
    assert!(
        PanelValidity::new(1, 1, 0.09, 0.5).verdict().is_err(),
        "a horizontal spacing just below the envelope must be rejected"
    );
}

#[test]
fn rejects_a_nonfinite_panel_spacing() {
    assert!(
        PanelValidity::new(1, 1, 0.5, f64::NEG_INFINITY)
            .verdict()
            .is_err(),
        "a nonfinite panel spacing must be rejected"
    );
}

#[test]
fn accepts_the_minimum_radio_endpoints() {
    assert!(
        RadioValidity::new(-100.0, 1e6, 30000.0, 1.0, 0.0)
            .verdict()
            .is_ok(),
        "the minimum inclusive shared-radio endpoints must be accepted"
    );
}

#[test]
fn accepts_the_maximum_radio_endpoints() {
    assert!(
        RadioValidity::new(100.0, 400e6, 30000.0, 2000.0, 40.0)
            .verdict()
            .is_ok(),
        "the maximum inclusive shared-radio endpoints must be accepted"
    );
}

#[test]
fn rejects_power_just_below_the_envelope() {
    assert!(
        RadioValidity::new(-100.1, 20e6, 30000.0, 290.0, 7.0)
            .verdict()
            .is_err(),
        "a conducted power just below the envelope must be rejected"
    );
}

#[test]
fn rejects_bandwidth_just_below_the_envelope() {
    assert!(
        RadioValidity::new(46.0, 1e6 - 1.0, 30000.0, 290.0, 7.0)
            .verdict()
            .is_err(),
        "a channel bandwidth just below the envelope must be rejected"
    );
}

#[test]
fn rejects_a_nonfinite_radio_value() {
    assert!(
        matches!(
            RadioValidity::new(f64::NAN, 20e6, 30000.0, 290.0, 7.0).verdict(),
            Err(BudgetError::Radio(..))
        ),
        "a nonfinite radio value must keep its typed radio cause"
    );
}

#[test]
fn rejects_a_non_finite_transmit_power() {
    assert_eq!(
        RadioValidity::new(f64::NAN, 20e6, 30000.0, 290.0, 7.0)
            .verdict()
            .expect_err("a non-finite transmit power must be rejected")
            .to_string(),
        "radio: tx_power_dbm: observed NaN, expected finite [-100, 100]",
        "a non-finite transmit power must be rejected under the renamed tx_power_dbm label"
    );
}

#[test]
fn rejects_a_negative_receive_noise_figure() {
    assert_eq!(
        RadioValidity::new(46.0, 20e6, 30000.0, 290.0, -1.0)
            .verdict()
            .expect_err("a negative receive noise figure must be rejected")
            .to_string(),
        "radio: rx_noise_figure_db: observed -1, expected finite [0, 40]",
        "an out-of-range receive noise figure must be rejected under the renamed \
         rx_noise_figure_db label"
    );
}

#[test]
fn rejects_a_non_finite_receive_noise_figure() {
    assert_eq!(
        RadioValidity::new(46.0, 20e6, 30000.0, 290.0, f64::NAN)
            .verdict()
            .expect_err("a non-finite receive noise figure must be rejected")
            .to_string(),
        "radio: rx_noise_figure_db: observed NaN, expected finite [0, 40]",
        "a non-finite receive noise figure must be rejected under the renamed rx_noise_figure_db label"
    );
}

#[test]
fn rejects_unsupported_radio_scs_through_validity() {
    assert!(
        matches!(
            RadioValidity::new(46.0, 20e6, 45000.0, 290.0, 7.0).verdict(),
            Err(BudgetError::SubcarrierSpacing(45000.0))
        ),
        "an unsupported subcarrier spacing must keep its typed cause"
    );
}

/// One bound carrier-endpoint validity case.
struct CarrierEndpoint {
    hertz: f64,
}
impl CarrierEndpoint {
    /// Bind the carrier frequency without checking it.
    fn new(hertz: f64) -> Self {
        Self { hertz }
    }
    /// "rejected" when the shared core contract rejects the endpoint.
    fn verdict(&self) -> String {
        match Carrier::Hertz(self.hertz).validity() {
            Ok(()) => "accepted".to_owned(),
            Err(LosError::Unsupported("carrier_hz", ..)) => "rejected".to_owned(),
            Err(cause) => format!("unexpected rejection: {cause}"),
        }
    }
}

#[test]
fn rejects_the_lower_carrier_endpoint() {
    assert_eq!(
        CarrierEndpoint::new(0.5e9).verdict(),
        "rejected",
        "the lower strict carrier endpoint must be rejected by the core contract"
    );
}

#[test]
fn rejects_the_upper_carrier_endpoint() {
    assert_eq!(
        CarrierEndpoint::new(100e9).verdict(),
        "rejected",
        "the upper strict carrier endpoint must be rejected by the core contract"
    );
}
