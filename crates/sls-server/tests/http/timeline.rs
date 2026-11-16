use super::support::endpoints::{EndpointCase, EndpointObservation};
use serde_json::{Value, json};

struct Scenario {
    change: Option<(&'static str, Value)>,
}
impl Scenario {
    fn new(change: Option<(&'static str, Value)>) -> Self {
        Self { change }
    }
    fn case(&self) -> EndpointCase {
        let mut configuration = Scenario::wire();
        if let Some((path, value)) = &self.change {
            if let Some(target) = configuration.pointer_mut(path) {
                *target = value.clone();
            } else {
                let (parent, key) = path.rsplit_once('/').expect("fixture pointer");
                configuration.pointer_mut(parent).expect("fixture parent")[key] = value.clone();
            }
        }
        EndpointCase::new(configuration)
    }
    fn admission(&self) -> (u16, Value) {
        let (status, job) = self.case().admission().expect("observe timeline admission");
        (status, job["configuration"].clone())
    }
    fn wire() -> Value {
        json!({"schema_version":1,"kind":"link.uma-los.timeline","carrier_hz":3.5e9,
            "model":{"id":"uma-los-link-budget"},
            "nodes":{
                "gnb":{"position_m":[0,0,25],
                    "orientation":{"bearing_deg":0,"downtilt_deg":0,"slant_deg":0},
                    "panel":{"rows":4,"columns":4,"horizontal_spacing_wavelengths":0.5,
                        "vertical_spacing_wavelengths":0.5}},
                "ue":{"panel":{"rows":1,"columns":1,"horizontal_spacing_wavelengths":0.5,
                    "vertical_spacing_wavelengths":0.5}}},
            "ticks":[
                {"ue":{"position_m":[100,0,1.5],
                    "orientation":{"bearing_deg":180,"downtilt_deg":0,"slant_deg":0}}},
                {"ue":{"position_m":[100.005,0,1.5],
                    "orientation":{"bearing_deg":180,"downtilt_deg":0,"slant_deg":0}}}]})
    }
    fn frozen_snapshot() -> Value {
        json!({"schema_version":1,"kind":"link.uma-los.timeline",
            "model":{"id":"uma-los-link-budget","revision":"uma-los-timeline-v1"},
            "carrier_hz":3.5e9,"polarization":"matched-single",
            "radio":{"total_conducted_power_dbm":46.0,"channel_bandwidth_hz":20000000.0,
                "subcarrier_spacing_hz":30000.0,"source_temperature_k":290.0,"ue_noise_figure_db":7.0},
            "nodes":{
                "gnb":{"orientation":{"bearing_deg":0.0,"downtilt_deg":0.0,"slant_deg":0.0},
                    "element_parameters":{"horizontal_3db_beamwidth_deg":65.0,"vertical_3db_beamwidth_deg":65.0,
                        "peak_gain_dbi":8.0,"maximum_attenuation_db":30.0,"vertical_sidelobe_attenuation_db":30.0},
                    "position_m":[0.0,0.0,25.0],
                    "panel":{"rows":4,"columns":4,"horizontal_spacing_wavelengths":0.5,"vertical_spacing_wavelengths":0.5}},
                "ue":{"element_parameters":{"horizontal_3db_beamwidth_deg":65.0,"vertical_3db_beamwidth_deg":65.0,
                        "peak_gain_dbi":8.0,"maximum_attenuation_db":30.0,"vertical_sidelobe_attenuation_db":30.0},
                    "panel":{"rows":1,"columns":1,"horizontal_spacing_wavelengths":0.5,"vertical_spacing_wavelengths":0.5}}},
            "ticks":[
                {"ue":{"position_m":[100.0,0.0,1.5],
                    "orientation":{"bearing_deg":180.0,"downtilt_deg":0.0,"slant_deg":0.0}}},
                {"ue":{"position_m":[100.005,0.0,1.5],
                    "orientation":{"bearing_deg":180.0,"downtilt_deg":0.0,"slant_deg":0.0}}}]})
    }
}

#[test]
fn admits_a_valid_timeline_scenario_with_the_frozen_snapshot() {
    assert_eq!(
        Scenario::new(None).admission(),
        (202, Scenario::frozen_snapshot()),
        "a valid timeline scenario must be admitted with its frozen resolved snapshot"
    );
}

#[test]
fn rejects_an_invalid_timeline_scenario_with_422() {
    let (status, problem) = Scenario::new(Some(("/nodes/relay", json!({}))))
        .case()
        .admission()
        .expect("observe timeline rejection");
    assert_eq!(
        (status, problem["code"].clone()),
        (422, json!("invalid_configuration")),
        "an unknown node must fail admission before queueing with invalid_configuration"
    );
}

#[test]
fn rejects_an_out_of_range_tick_position_with_422() {
    let (status, problem) =
        Scenario::new(Some(("/ticks/0/ue/position_m", json!([-20000, 0, 1.5]))))
            .case()
            .admission()
            .expect("observe timeline rejection");
    assert_eq!(
        (status, problem["code"].clone()),
        (422, json!("invalid_configuration")),
        "an out-of-range tick position must fail admission before queueing with invalid_configuration"
    );
}
