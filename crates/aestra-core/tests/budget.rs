//! Independent 70-digit budget fixtures through the public standalone core boundary.
use aestra_core::{
    Antenna, ArrayLink, BudgetError, BudgetEvaluation, BudgetRadio, BudgetReport, Direction,
    LinkBudget, LosBranch, Orientation, Panel, Parameters, PositionedArray, Steering,
};
use serde_json::Value;

trait Evaluation {
    fn result(&self) -> Result<Value, BudgetError>;
}
struct Scenario {
    configuration: Value,
}
impl Scenario {
    fn new(configuration: Value) -> Self {
        Self { configuration }
    }
    fn endpoint(&self, name: &str, dimension: u32, default: Steering) -> PositionedArray {
        let c = &self.configuration[name];
        let position =
            std::array::from_fn(|i| c["position_m"][i].as_f64().expect("fixture position"));
        let orientation = &c["orientation"];
        let p = &c["element_parameters"];
        let pattern = Parameters::new(
            p["horizontal_3db_beamwidth_deg"].as_f64().unwrap_or(65.0),
            p["vertical_3db_beamwidth_deg"].as_f64().unwrap_or(65.0),
            p["peak_gain_dbi"].as_f64().unwrap_or(8.0),
            p["maximum_attenuation_db"].as_f64().unwrap_or(30.0),
            p["vertical_sidelobe_attenuation_db"]
                .as_f64()
                .unwrap_or(30.0),
        );
        let antenna = Antenna::new(
            Orientation::new(
                orientation["bearing_deg"].as_f64().unwrap_or(0.0),
                orientation["downtilt_deg"].as_f64().unwrap_or(0.0),
                orientation["slant_deg"].as_f64().unwrap_or(0.0),
            ),
            pattern,
        );
        let p = &c["panel"];
        let panel = Panel::new(
            p["rows"]
                .as_u64()
                .map(|n| u32::try_from(n).expect("bounded fixture rows"))
                .unwrap_or(dimension),
            p["columns"]
                .as_u64()
                .map(|n| u32::try_from(n).expect("bounded fixture columns"))
                .unwrap_or(dimension),
            p["horizontal_spacing_wavelengths"].as_f64().unwrap_or(0.5),
            p["vertical_spacing_wavelengths"].as_f64().unwrap_or(0.5),
        );
        let steering = match c["steering"]["mode"].as_str() {
            Some("geometric") => Steering::Geometric,
            Some("local-boresight") => Steering::LocalBoresight,
            Some("global-direction") => Steering::GlobalDirection(Direction::new(
                c["steering"]["zenith_deg"]
                    .as_f64()
                    .expect("fixture zenith"),
                c["steering"]["azimuth_deg"]
                    .as_f64()
                    .expect("fixture azimuth"),
            )),
            _ => default,
        };
        PositionedArray::new(position, antenna, panel, steering)
    }
}
impl Scenario {
    fn report<R: BudgetReport>(&self, report: &R) -> Result<R::Observation, BudgetError> {
        let c = &self.configuration;
        let r = &c["radio"];
        LinkBudget::new(
            ArrayLink::new(
                c["carrier_hz"].as_f64().expect("fixture carrier"),
                self.endpoint("gnb", 4, Steering::Geometric),
                self.endpoint("ue", 1, Steering::LocalBoresight),
            ),
            BudgetRadio::new(
                r["total_conducted_power_dbm"].as_f64().unwrap_or(46.0),
                r["channel_bandwidth_hz"].as_f64().unwrap_or(20e6),
                r["subcarrier_spacing_hz"].as_f64().unwrap_or(30e3),
                r["source_temperature_k"].as_f64().unwrap_or(290.0),
                r["ue_noise_figure_db"].as_f64().unwrap_or(7.0),
            ),
        )
        .budget(report)
    }
}
impl Evaluation for Scenario {
    fn result(&self) -> Result<Value, BudgetError> {
        self.report(self)
    }
}
impl BudgetReport for Scenario {
    type Observation = Value;
    fn observation(
        &self,
        gains: [[f64; 3]; 2],
        (propagation, branch): ([f64; 4], LosBranch),
        powers: [[f64; 2]; 2],
        snr_db: f64,
    ) -> Value {
        serde_json::json!({"configuration":self.configuration,"gains":gains,
            "propagation":propagation,"branch":match branch {
                LosBranch::BeforeOrAtBreakpoint=>"pl1",LosBranch::AfterBreakpoint=>"pl2"},
            "powers":powers,"snr_db":snr_db})
    }
}
trait Agreement {
    fn agreement(&self, quantity: &str, tolerance: f64) -> Result<(), String>;
}
struct Reference {
    name: &'static str,
}
impl Reference {
    fn new(name: &'static str) -> Self {
        Self { name }
    }
}
impl Reference {
    fn margin(&self, required_snr_db: f64) -> Result<String, String> {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../docs/science/reference/link-budget/independent.json"
        ))
        .map_err(|e| e.to_string())?;
        let row = fixture["cases"]
            .as_array()
            .ok_or("fixture cases")?
            .iter()
            .find(|r| r["name"] == self.name)
            .ok_or("named reference")?;
        Scenario::new(row["configuration"].clone())
            .report(&SnrMargin::new(required_snr_db))
            .map_err(|e| e.to_string())
    }
}
struct SnrMargin {
    required_db: f64,
}
impl SnrMargin {
    fn new(required_db: f64) -> Self {
        Self { required_db }
    }
}
impl BudgetReport for SnrMargin {
    type Observation = String;
    fn observation(
        &self,
        _: [[f64; 3]; 2],
        _: ([f64; 4], LosBranch),
        _: [[f64; 2]; 2],
        snr_db: f64,
    ) -> String {
        format!("SNR margin {:.9} dB", snr_db - self.required_db)
    }
}
#[test]
fn represents_a_complete_budget_through_a_caller_owned_margin_contract() {
    assert_eq!(
        Reference::new("reference")
            .margin(10.0)
            .expect("evaluate standalone core into a margin report"),
        "SNR margin 50.117595263 dB",
        "caller report must receive the independent reference SNR in dB"
    );
}
impl Agreement for Reference {
    fn agreement(&self, quantity: &str, tolerance: f64) -> Result<(), String> {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../docs/science/reference/link-budget/independent.json"
        ))
        .map_err(|e| e.to_string())?;
        let row = fixture["cases"]
            .as_array()
            .ok_or("fixture cases")?
            .iter()
            .find(|r| r["name"] == self.name)
            .ok_or("named fixture case")?;
        let result = Scenario::new(row["configuration"].clone())
            .result()
            .map_err(|e| e.to_string())?;
        let powers = &result["powers"];
        let observed = match quantity {
            "received_signal_dbm" => powers[0][1].as_f64().expect("numeric fixture power"),
            "received_signal_w" => powers[0][0].as_f64().expect("numeric fixture power"),
            "noise_dbm" => powers[1][1].as_f64().expect("numeric fixture power"),
            "noise_w" => powers[1][0].as_f64().expect("numeric fixture power"),
            "snr_db" => result["snr_db"].as_f64().expect("numeric fixture SNR"),
            "path_loss_db" => result["propagation"][0]
                .as_f64()
                .expect("numeric fixture attenuation"),
            "gnb_element" => result["gains"][0][0]
                .as_f64()
                .expect("numeric fixture gain"),
            "gnb_array" => result["gains"][0][1]
                .as_f64()
                .expect("numeric fixture gain"),
            "gnb_total" => result["gains"][0][2]
                .as_f64()
                .expect("numeric fixture gain"),
            "ue_element" => result["gains"][1][0]
                .as_f64()
                .expect("numeric fixture gain"),
            "ue_array" => result["gains"][1][1]
                .as_f64()
                .expect("numeric fixture gain"),
            "ue_total" => result["gains"][1][2]
                .as_f64()
                .expect("numeric fixture gain"),
            _ => return Err(format!("unrecognized fixture quantity {quantity}")),
        };
        let expected_value = match quantity {
            "gnb_element" => &row["expected"]["gnb"]["element_gain_dbi"],
            "gnb_array" => &row["expected"]["gnb"]["array_power_gain_linear"],
            "gnb_total" => &row["expected"]["gnb"]["total_gain_dbi"],
            "ue_element" => &row["expected"]["ue"]["element_gain_dbi"],
            "ue_array" => &row["expected"]["ue"]["array_power_gain_linear"],
            "ue_total" => &row["expected"]["ue"]["total_gain_dbi"],
            _ => &row["expected"][quantity],
        };
        let expected: f64 = expected_value
            .as_str()
            .ok_or("decimal fixture string")?
            .parse::<f64>()
            .map_err(|e| e.to_string())?;
        let error = if quantity.ends_with("_w") {
            ((observed - expected) / expected).abs()
        } else {
            (observed - expected).abs()
        };
        if error <= tolerance {
            Ok(())
        } else {
            Err(format!(
                "{} {quantity}: expected {expected}, observed {observed}, error {error}, tolerance {tolerance}",
                self.name
            ))
        }
    }
}

#[test]
fn evaluates_reference_received_signal_dbm() {
    assert_eq!(
        Reference::new("reference").agreement("received_signal_dbm", 1e-8),
        Ok(()),
        "independent received_signal_dbm reference must agree"
    );
}

#[test]
fn evaluates_reference_snr_db() {
    assert_eq!(
        Reference::new("reference").agreement("snr_db", 1e-8),
        Ok(()),
        "independent snr_db reference must agree"
    );
}

#[test]
fn evaluates_reference_noise_dbm() {
    assert_eq!(
        Reference::new("reference").agreement("noise_dbm", 1e-8),
        Ok(()),
        "independent noise_dbm reference must agree"
    );
}

#[test]
fn evaluates_reference_received_signal_w() {
    assert_eq!(
        Reference::new("reference").agreement("received_signal_w", 1e-12),
        Ok(()),
        "independent received_signal_w reference must agree"
    );
}

#[test]
fn evaluates_reference_noise_w() {
    assert_eq!(
        Reference::new("reference").agreement("noise_w", 1e-12),
        Ok(()),
        "independent noise_w reference must agree"
    );
}

#[test]
fn evaluates_reference_path_loss_db() {
    assert_eq!(
        Reference::new("reference").agreement("path_loss_db", 1e-8),
        Ok(()),
        "independent path_loss_db reference must agree"
    );
}

#[test]
fn evaluates_reference_gnb_element() {
    assert_eq!(
        Reference::new("reference").agreement("gnb_element", 1e-8),
        Ok(()),
        "independent gnb_element reference must agree"
    );
}

#[test]
fn evaluates_reference_gnb_array() {
    assert_eq!(
        Reference::new("reference").agreement("gnb_array", 1e-9),
        Ok(()),
        "independent gnb_array reference must agree"
    );
}

#[test]
fn evaluates_reference_gnb_total() {
    assert_eq!(
        Reference::new("reference").agreement("gnb_total", 1e-8),
        Ok(()),
        "independent gnb_total reference must agree"
    );
}

#[test]
fn evaluates_reference_ue_element() {
    assert_eq!(
        Reference::new("reference").agreement("ue_element", 1e-8),
        Ok(()),
        "independent ue_element reference must agree"
    );
}

#[test]
fn evaluates_reference_ue_array() {
    assert_eq!(
        Reference::new("reference").agreement("ue_array", 1e-9),
        Ok(()),
        "independent ue_array reference must agree"
    );
}

#[test]
fn evaluates_reference_ue_total() {
    assert_eq!(
        Reference::new("reference").agreement("ue_total", 1e-8),
        Ok(()),
        "independent ue_total reference must agree"
    );
}

#[test]
fn evaluates_distance_559_999_received_signal_dbm() {
    assert_eq!(
        Reference::new("distance-559.999").agreement("received_signal_dbm", 1e-8),
        Ok(()),
        "independent received_signal_dbm reference must agree"
    );
}

#[test]
fn evaluates_distance_559_999_snr_db() {
    assert_eq!(
        Reference::new("distance-559.999").agreement("snr_db", 1e-8),
        Ok(()),
        "independent snr_db reference must agree"
    );
}

#[test]
fn evaluates_distance_560_received_signal_dbm() {
    assert_eq!(
        Reference::new("distance-560").agreement("received_signal_dbm", 1e-8),
        Ok(()),
        "independent received_signal_dbm reference must agree"
    );
}

#[test]
fn evaluates_distance_560_snr_db() {
    assert_eq!(
        Reference::new("distance-560").agreement("snr_db", 1e-8),
        Ok(()),
        "independent snr_db reference must agree"
    );
}

#[test]
fn evaluates_distance_560_001_received_signal_dbm() {
    assert_eq!(
        Reference::new("distance-560.001").agreement("received_signal_dbm", 1e-8),
        Ok(()),
        "independent received_signal_dbm reference must agree"
    );
}

#[test]
fn evaluates_distance_560_001_snr_db() {
    assert_eq!(
        Reference::new("distance-560.001").agreement("snr_db", 1e-8),
        Ok(()),
        "independent snr_db reference must agree"
    );
}

#[test]
fn evaluates_distance_1000_received_signal_dbm() {
    assert_eq!(
        Reference::new("distance-1000").agreement("received_signal_dbm", 1e-8),
        Ok(()),
        "independent received_signal_dbm reference must agree"
    );
}

#[test]
fn evaluates_distance_1000_snr_db() {
    assert_eq!(
        Reference::new("distance-1000").agreement("snr_db", 1e-8),
        Ok(()),
        "independent snr_db reference must agree"
    );
}

#[test]
fn evaluates_power_plus3_received_signal_dbm() {
    assert_eq!(
        Reference::new("power-plus3").agreement("received_signal_dbm", 1e-8),
        Ok(()),
        "independent received_signal_dbm reference must agree"
    );
}

#[test]
fn evaluates_power_plus3_snr_db() {
    assert_eq!(
        Reference::new("power-plus3").agreement("snr_db", 1e-8),
        Ok(()),
        "independent snr_db reference must agree"
    );
}

#[test]
fn evaluates_double_bandwidth_received_signal_dbm() {
    assert_eq!(
        Reference::new("double-bandwidth").agreement("received_signal_dbm", 1e-8),
        Ok(()),
        "independent received_signal_dbm reference must agree"
    );
}

#[test]
fn evaluates_double_bandwidth_snr_db() {
    assert_eq!(
        Reference::new("double-bandwidth").agreement("snr_db", 1e-8),
        Ok(()),
        "independent snr_db reference must agree"
    );
}

#[test]
fn evaluates_double_bandwidth_noise_dbm() {
    assert_eq!(
        Reference::new("double-bandwidth").agreement("noise_dbm", 1e-8),
        Ok(()),
        "independent noise_dbm reference must agree"
    );
}

#[test]
fn evaluates_double_bandwidth_noise_w() {
    assert_eq!(
        Reference::new("double-bandwidth").agreement("noise_w", 1e-12),
        Ok(()),
        "independent noise_w reference must agree"
    );
}

#[test]
fn evaluates_double_temperature_received_signal_dbm() {
    assert_eq!(
        Reference::new("double-temperature").agreement("received_signal_dbm", 1e-8),
        Ok(()),
        "independent received_signal_dbm reference must agree"
    );
}

#[test]
fn evaluates_double_temperature_snr_db() {
    assert_eq!(
        Reference::new("double-temperature").agreement("snr_db", 1e-8),
        Ok(()),
        "independent snr_db reference must agree"
    );
}

#[test]
fn evaluates_double_temperature_noise_dbm() {
    assert_eq!(
        Reference::new("double-temperature").agreement("noise_dbm", 1e-8),
        Ok(()),
        "independent noise_dbm reference must agree"
    );
}

#[test]
fn evaluates_double_temperature_noise_w() {
    assert_eq!(
        Reference::new("double-temperature").agreement("noise_w", 1e-12),
        Ok(()),
        "independent noise_w reference must agree"
    );
}

#[test]
fn evaluates_ideal_receiver_received_signal_dbm() {
    assert_eq!(
        Reference::new("ideal-receiver").agreement("received_signal_dbm", 1e-8),
        Ok(()),
        "independent received_signal_dbm reference must agree"
    );
}

#[test]
fn evaluates_ideal_receiver_snr_db() {
    assert_eq!(
        Reference::new("ideal-receiver").agreement("snr_db", 1e-8),
        Ok(()),
        "independent snr_db reference must agree"
    );
}

#[test]
fn evaluates_ideal_double_temperature_received_signal_dbm() {
    assert_eq!(
        Reference::new("ideal-double-temperature").agreement("received_signal_dbm", 1e-8),
        Ok(()),
        "independent received_signal_dbm reference must agree"
    );
}

#[test]
fn evaluates_ideal_double_temperature_snr_db() {
    assert_eq!(
        Reference::new("ideal-double-temperature").agreement("snr_db", 1e-8),
        Ok(()),
        "independent snr_db reference must agree"
    );
}

#[test]
fn evaluates_ideal_double_temperature_noise_dbm() {
    assert_eq!(
        Reference::new("ideal-double-temperature").agreement("noise_dbm", 1e-8),
        Ok(()),
        "independent noise_dbm reference must agree"
    );
}

#[test]
fn evaluates_ideal_double_temperature_noise_w() {
    assert_eq!(
        Reference::new("ideal-double-temperature").agreement("noise_w", 1e-12),
        Ok(()),
        "independent noise_w reference must agree"
    );
}

#[test]
fn evaluates_nf10_received_signal_dbm() {
    assert_eq!(
        Reference::new("nf10").agreement("received_signal_dbm", 1e-8),
        Ok(()),
        "independent received_signal_dbm reference must agree"
    );
}

#[test]
fn evaluates_nf10_snr_db() {
    assert_eq!(
        Reference::new("nf10").agreement("snr_db", 1e-8),
        Ok(()),
        "independent snr_db reference must agree"
    );
}

#[test]
fn evaluates_nf10_noise_dbm() {
    assert_eq!(
        Reference::new("nf10").agreement("noise_dbm", 1e-8),
        Ok(()),
        "independent noise_dbm reference must agree"
    );
}

#[test]
fn evaluates_nf10_noise_w() {
    assert_eq!(
        Reference::new("nf10").agreement("noise_w", 1e-12),
        Ok(()),
        "independent noise_w reference must agree"
    );
}

#[test]
fn evaluates_scs60_received_signal_dbm() {
    assert_eq!(
        Reference::new("scs60").agreement("received_signal_dbm", 1e-8),
        Ok(()),
        "independent received_signal_dbm reference must agree"
    );
}

#[test]
fn evaluates_scs60_snr_db() {
    assert_eq!(
        Reference::new("scs60").agreement("snr_db", 1e-8),
        Ok(()),
        "independent snr_db reference must agree"
    );
}

#[test]
fn evaluates_minimum_radio_received_signal_dbm() {
    assert_eq!(
        Reference::new("minimum-radio").agreement("received_signal_dbm", 1e-8),
        Ok(()),
        "independent received_signal_dbm reference must agree"
    );
}

#[test]
fn evaluates_minimum_radio_snr_db() {
    assert_eq!(
        Reference::new("minimum-radio").agreement("snr_db", 1e-8),
        Ok(()),
        "independent snr_db reference must agree"
    );
}

#[test]
fn evaluates_minimum_radio_noise_dbm() {
    assert_eq!(
        Reference::new("minimum-radio").agreement("noise_dbm", 1e-8),
        Ok(()),
        "independent noise_dbm reference must agree"
    );
}

#[test]
fn evaluates_minimum_radio_noise_w() {
    assert_eq!(
        Reference::new("minimum-radio").agreement("noise_w", 1e-12),
        Ok(()),
        "independent noise_w reference must agree"
    );
}

#[test]
fn evaluates_maximum_radio_received_signal_dbm() {
    assert_eq!(
        Reference::new("maximum-radio").agreement("received_signal_dbm", 1e-8),
        Ok(()),
        "independent received_signal_dbm reference must agree"
    );
}

#[test]
fn evaluates_maximum_radio_snr_db() {
    assert_eq!(
        Reference::new("maximum-radio").agreement("snr_db", 1e-8),
        Ok(()),
        "independent snr_db reference must agree"
    );
}

#[test]
fn evaluates_maximum_radio_noise_dbm() {
    assert_eq!(
        Reference::new("maximum-radio").agreement("noise_dbm", 1e-8),
        Ok(()),
        "independent noise_dbm reference must agree"
    );
}

#[test]
fn evaluates_maximum_radio_noise_w() {
    assert_eq!(
        Reference::new("maximum-radio").agreement("noise_w", 1e-12),
        Ok(()),
        "independent noise_w reference must agree"
    );
}

#[test]
fn evaluates_single_received_signal_dbm() {
    assert_eq!(
        Reference::new("single").agreement("received_signal_dbm", 1e-8),
        Ok(()),
        "independent received_signal_dbm reference must agree"
    );
}

#[test]
fn evaluates_single_snr_db() {
    assert_eq!(
        Reference::new("single").agreement("snr_db", 1e-8),
        Ok(()),
        "independent snr_db reference must agree"
    );
}

#[test]
fn evaluates_single_gnb_array() {
    assert_eq!(
        Reference::new("single").agreement("gnb_array", 1e-9),
        Ok(()),
        "independent gnb_array reference must agree"
    );
}

#[test]
fn evaluates_off_steering_received_signal_dbm() {
    assert_eq!(
        Reference::new("off-steering").agreement("received_signal_dbm", 1e-8),
        Ok(()),
        "independent received_signal_dbm reference must agree"
    );
}

#[test]
fn evaluates_off_steering_snr_db() {
    assert_eq!(
        Reference::new("off-steering").agreement("snr_db", 1e-8),
        Ok(()),
        "independent snr_db reference must agree"
    );
}

#[test]
fn evaluates_off_steering_gnb_array() {
    assert_eq!(
        Reference::new("off-steering").agreement("gnb_array", 1e-9),
        Ok(()),
        "independent gnb_array reference must agree"
    );
}

#[test]
fn evaluates_pattern_received_signal_dbm() {
    assert_eq!(
        Reference::new("pattern").agreement("received_signal_dbm", 1e-8),
        Ok(()),
        "independent received_signal_dbm reference must agree"
    );
}

#[test]
fn evaluates_pattern_snr_db() {
    assert_eq!(
        Reference::new("pattern").agreement("snr_db", 1e-8),
        Ok(()),
        "independent snr_db reference must agree"
    );
}

#[test]
fn evaluates_ue_facing_received_signal_dbm() {
    assert_eq!(
        Reference::new("ue-facing").agreement("received_signal_dbm", 1e-8),
        Ok(()),
        "independent received_signal_dbm reference must agree"
    );
}

#[test]
fn evaluates_ue_facing_snr_db() {
    assert_eq!(
        Reference::new("ue-facing").agreement("snr_db", 1e-8),
        Ok(()),
        "independent snr_db reference must agree"
    );
}

#[test]
fn evaluates_ue_array_received_signal_dbm() {
    assert_eq!(
        Reference::new("ue-array").agreement("received_signal_dbm", 1e-8),
        Ok(()),
        "independent received_signal_dbm reference must agree"
    );
}

#[test]
fn evaluates_ue_array_snr_db() {
    assert_eq!(
        Reference::new("ue-array").agreement("snr_db", 1e-8),
        Ok(()),
        "independent snr_db reference must agree"
    );
}

#[test]
fn evaluates_ue_array_ue_array() {
    assert_eq!(
        Reference::new("ue-array").agreement("ue_array", 1e-9),
        Ok(()),
        "independent ue_array reference must agree"
    );
}

#[test]
fn evaluates_translated_received_signal_dbm() {
    assert_eq!(
        Reference::new("translated").agreement("received_signal_dbm", 1e-8),
        Ok(()),
        "independent received_signal_dbm reference must agree"
    );
}

#[test]
fn evaluates_translated_snr_db() {
    assert_eq!(
        Reference::new("translated").agreement("snr_db", 1e-8),
        Ok(()),
        "independent snr_db reference must agree"
    );
}

struct Rejection {
    radio: [f64; 5],
}
impl Rejection {
    fn new(radio: [f64; 5]) -> Self {
        Self { radio }
    }
    fn cause(&self) -> String {
        let [p, b, s, t, n] = self.radio;
        let link = ArrayLink::new(
            3.5e9,
            PositionedArray::new(
                [0.0, 0.0, 25.0],
                Antenna::new(
                    Orientation::new(0.0, 0.0, 0.0),
                    Parameters::new(65.0, 65.0, 8.0, 30.0, 30.0),
                ),
                Panel::new(4, 4, 0.5, 0.5),
                Steering::Geometric,
            ),
            PositionedArray::new(
                [35.0, 0.0, 1.5],
                Antenna::new(
                    Orientation::new(0.0, 0.0, 0.0),
                    Parameters::new(65.0, 65.0, 8.0, 30.0, 30.0),
                ),
                Panel::new(1, 1, 0.5, 0.5),
                Steering::LocalBoresight,
            ),
        );
        match LinkBudget::new(link, BudgetRadio::new(p, b, s, t, n)).budget(self) {
            Ok(report) => report,
            Err(e) => e.to_string(),
        }
    }
}

impl BudgetReport for Rejection {
    type Observation = String;
    fn observation(
        &self,
        _: [[f64; 3]; 2],
        _: ([f64; 4], LosBranch),
        _: [[f64; 2]; 2],
        snr_db: f64,
    ) -> String {
        format!(
            "unexpected successful budget for radio {:?}: observed SNR {snr_db} dB",
            self.radio
        )
    }
}
#[test]
fn rejects_excessive_conducted_power() {
    assert_eq!(
        Rejection::new([101.0, 20e6, 30e3, 290.0, 7.0]).cause(),
        "radio: total_conducted_power_dbm: observed 101, expected finite [-100, 100]",
        "retain rejected radio field and observed cause"
    );
}

#[test]
fn rejects_negative_bandwidth() {
    assert_eq!(
        Rejection::new([46.0, -1.0, 30e3, 290.0, 7.0]).cause(),
        "radio: channel_bandwidth_hz: observed -1, expected finite [1000000, 400000000]",
        "retain rejected radio field and observed cause"
    );
}

#[test]
fn rejects_zero_temperature() {
    assert_eq!(
        Rejection::new([46.0, 20e6, 30e3, 0.0, 7.0]).cause(),
        "radio: source_temperature_k: observed 0, expected finite [1, 2000]",
        "retain rejected radio field and observed cause"
    );
}

#[test]
fn rejects_negative_noise_figure() {
    assert_eq!(
        Rejection::new([46.0, 20e6, 30e3, 290.0, -1.0]).cause(),
        "radio: ue_noise_figure_db: observed -1, expected finite [0, 40]",
        "retain rejected radio field and observed cause"
    );
}

#[test]
fn rejects_nonfinite_power() {
    assert_eq!(
        Rejection::new([f64::NAN, 20e6, 30e3, 290.0, 7.0]).cause(),
        "radio: total_conducted_power_dbm: observed NaN, expected finite [-100, 100]",
        "retain rejected radio field and observed cause"
    );
}

#[test]
fn rejects_infinite_bandwidth() {
    assert_eq!(
        Rejection::new([46.0, f64::INFINITY, 30e3, 290.0, 7.0]).cause(),
        "radio: channel_bandwidth_hz: observed inf, expected finite [1000000, 400000000]",
        "retain rejected radio field and observed cause"
    );
}

#[test]
fn rejects_unsupported_scs() {
    assert_eq!(
        Rejection::new([46.0, 20e6, 45000.0, 290.0, 7.0]).cause(),
        "subcarrier_spacing_hz: observed 45000; expected 15000,30000,60000,120000,240000",
        "retain rejected radio field and observed cause"
    );
}

#[test]
fn rejects_nonfinite_scs() {
    assert_eq!(
        Rejection::new([46.0, 20e6, f64::NAN, 290.0, 7.0]).cause(),
        "subcarrier_spacing_hz: observed NaN; expected 15000,30000,60000,120000,240000",
        "retain rejected radio field and observed cause"
    );
}

struct NullBeam {
    distance: f64,
    azimuth: f64,
}
impl NullBeam {
    fn new(distance: f64, azimuth: f64) -> Self {
        Self { distance, azimuth }
    }
    fn observation(&self) -> Result<Value, BudgetError> {
        Scenario::new(serde_json::json!({"carrier_hz":3.5e9,
            "gnb":{"position_m":[0,0,25],"panel":{"rows":2,"columns":2,
            "horizontal_spacing_wavelengths":0.5,"vertical_spacing_wavelengths":0.5},
            "steering":{"mode":"global-direction","zenith_deg":90,"azimuth_deg":self.azimuth}},
            "ue":{"position_m":[self.distance,0,1.5]}}))
        .result()
    }
    fn absence(&self) -> String {
        match self.observation() {
            Err(e) => e.to_string(),
            Ok(result) => format!(
                "received {} W",
                result["powers"][0][0]
                    .as_f64()
                    .expect("numeric fixture signal")
            ),
        }
    }
    fn unresolved(&self) -> Result<(), String> {
        match self.observation() {
            Err(BudgetError::UnresolvedResponse("gnb", _)) => Ok(()),
            Err(e) => Err(format!("expected unresolved gNodeB response, observed {e}")),
            Ok(result) => Err(format!(
                "expected unresolved gNodeB response, observed {} W",
                result["powers"][0][0]
                    .as_f64()
                    .expect("numeric fixture signal")
            )),
        }
    }
    fn near_null(&self) -> Result<(), String> {
        let result = self.observation().map_err(|e| e.to_string())?;
        let power = result["gains"][0][1]
            .as_f64()
            .expect("numeric fixture gain");
        let signal = result["powers"][0][0]
            .as_f64()
            .expect("numeric fixture signal");
        if power > 0.0 && power < 1e-6 && signal.is_normal() && signal > 0.0 {
            Ok(())
        } else {
            Err(format!(
                "expected positive near-null array power below 1e-6 and normal signal W, observed array {power}, signal {signal}"
            ))
        }
    }
}
#[test]
fn rejects_an_exact_numeric_beam_null_without_a_fake_floor() {
    assert_eq!(
        NullBeam::new(10.0, -90.0).absence(),
        "zero_array_response at gnb: expected positive array power for finite logarithmic gain",
        "a zero weighted response must have an explicit causal failure"
    );
}
#[test]
fn retains_a_finite_near_null_without_epsilon_gain_clamping() {
    assert_eq!(
        NullBeam::new(35.0, -89.0).near_null(),
        Ok(()),
        "near cancellation must retain its finite residual power rather than a made-up floor"
    );
}

#[test]
fn rejects_unresolved_cancellation_residuals_instead_of_claiming_signal() {
    assert_eq!(
        NullBeam::new(35.0, -90.0).unresolved(),
        Ok(()),
        "expected an explicit unresolved gNodeB response at an analytic null"
    );
}

/// One envelope-extreme budget observing whether the derived received signal
/// stays representable. Zero, subnormal, overflow and nonfinite received
/// signals are unreachable through the documented finite input envelope
/// (maximum received level ≈ 275 dBm, minimum ≈ -780 dBm), so the
/// `Representation` guard on the received signal remains defensive; these
/// cases pin the closest reachable extremes through the public contract.
struct ExtremeSignal {
    configuration: serde_json::Value,
}
impl ExtremeSignal {
    /// Bind the authored extreme budget without evaluating it.
    fn new(configuration: serde_json::Value) -> Self {
        Self { configuration }
    }
    /// The derived received signal in watts.
    fn received_w(&self) -> f64 {
        Scenario::new(self.configuration.clone())
            .result()
            .expect("evaluate the envelope-extreme budget")["powers"][0][0]
            .as_f64()
            .expect("numeric received signal")
    }
}

#[test]
fn keeps_the_maximum_envelope_signal_representable() {
    assert!(
        ExtremeSignal::new(serde_json::json!({"carrier_hz":3.5e9,
            "gnb":{"position_m":[0,0,25]},
            "ue":{"position_m":[10,0,1.5],
                "element_parameters":{"peak_gain_dbi":100.0}},
            "radio":{"total_conducted_power_dbm":100.0}}))
        .received_w()
        .is_normal(),
        "the strongest envelope-valid budget (max power and gains at min distance) \
         must stay a finite positive normal received signal"
    );
}

#[test]
fn keeps_the_minimum_envelope_signal_representable() {
    assert!(
        ExtremeSignal::new(serde_json::json!({"carrier_hz":3.5e9,
            "gnb":{"position_m":[0,0,25]},
            "ue":{"position_m":[5000,0,1.5],
                "element_parameters":{"peak_gain_dbi":-100.0,"maximum_attenuation_db":100.0}},
            "radio":{"total_conducted_power_dbm":-100.0}}))
        .received_w()
        .is_normal(),
        "the weakest envelope-valid budget (min power and gains at max distance) \
         must stay a finite positive normal received signal"
    );
}
