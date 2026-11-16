use super::{TimelineInput, TimelineWorkload};
use crate::workload::Evaluation;
use serde_json::{Value, json};

struct Scenario {
    configuration: Value,
}
impl Scenario {
    fn valid() -> Self {
        Self {
            configuration: json!({
                "schema_version":1,
                "carrier_hz":3.5e9,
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
                        "orientation":{"bearing_deg":180,"downtilt_deg":0,"slant_deg":0}}}]}),
        }
    }
    fn decoded(&self) -> TimelineInput {
        serde_json::from_value(self.configuration.clone()).expect("valid scenario wire")
    }
    fn resolved(&self) -> Result<Value, String> {
        TimelineWorkload::new(&self.decoded())
            .resolved()
            .map_err(|error| error.to_string())
    }
    fn verbatim_ticks() -> Value {
        json!([
            {"ue":{"position_m":[100.0,0.0,1.5],
                "orientation":{"bearing_deg":180.0,"downtilt_deg":0.0,"slant_deg":0.0}}},
            {"ue":{"position_m":[100.005,0.0,1.5],
                "orientation":{"bearing_deg":180.0,"downtilt_deg":0.0,"slant_deg":0.0}}}])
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
            "ticks":Scenario::verbatim_ticks()})
    }
}

#[test]
fn resolves_a_valid_scenario_with_a_static_gnb_and_dynamic_ue() {
    assert_eq!(
        Scenario::valid()
            .resolved()
            .map(|snapshot| snapshot["ticks"].clone()),
        Ok(Scenario::verbatim_ticks()),
        "a static gnb and a dynamic ue must resolve with ticks preserved verbatim"
    );
}

#[test]
fn rejects_a_scenario_missing_the_gnb_node() {
    let mut scenario = Scenario::valid();
    scenario.configuration["nodes"]
        .as_object_mut()
        .expect("nodes object")
        .remove("gnb");
    assert_eq!(
        scenario
            .resolved()
            .map_err(|message| message.contains("gnb")),
        Err(true),
        "a scenario without a gnb node must be rejected before queueing"
    );
}

#[test]
fn rejects_a_scenario_missing_the_ue_node() {
    let mut scenario = Scenario::valid();
    scenario.configuration["nodes"]
        .as_object_mut()
        .expect("nodes object")
        .remove("ue");
    assert_eq!(
        scenario
            .resolved()
            .map_err(|message| message.contains("contain a ue node")),
        Err(true),
        "a scenario without a ue node must be rejected before queueing"
    );
}

#[test]
fn rejects_an_unknown_node() {
    let mut scenario = Scenario::valid();
    scenario.configuration["nodes"]["relay"] = json!({});
    assert_eq!(
        scenario
            .resolved()
            .map_err(|message| message.contains("exactly the gnb and ue")),
        Err(true),
        "a scenario with an extra node must be rejected before queueing"
    );
}

#[test]
fn rejects_an_out_of_range_carrier() {
    let mut scenario = Scenario::valid();
    scenario.configuration["carrier_hz"] = json!(200e9);
    assert_eq!(
        scenario
            .resolved()
            .map_err(|message| message.contains("carrier_hz")),
        Err(true),
        "an out-of-range carrier must be rejected before queueing"
    );
}

#[test]
fn rejects_an_unsupported_schema_version() {
    let mut scenario = Scenario::valid();
    scenario.configuration["schema_version"] = json!(2);
    assert_eq!(
        scenario
            .resolved()
            .map_err(|message| message.contains("schema_version")),
        Err(true),
        "an unsupported schema_version must be rejected before queueing"
    );
}

#[test]
fn rejects_an_unsupported_model_or_revision() {
    let mut scenario = Scenario::valid();
    scenario.configuration["model"]["revision"] = json!("future");
    assert_eq!(
        scenario
            .resolved()
            .map_err(|message| message.contains("model")),
        Err(true),
        "an unsupported model or revision must be rejected before queueing"
    );
}

#[test]
fn rejects_a_dynamic_node_missing_from_a_tick() {
    let mut scenario = Scenario::valid();
    scenario.configuration["ticks"][0]
        .as_object_mut()
        .expect("tick frame")
        .remove("ue");
    assert_eq!(
        scenario
            .resolved()
            .map_err(|message| message.contains("every tick")),
        Err(true),
        "a tick missing a dynamic node must be rejected before queueing"
    );
}

#[test]
fn rejects_a_static_node_present_in_a_tick() {
    let mut scenario = Scenario::valid();
    scenario.configuration["ticks"][0]["gnb"] = json!({
        "position_m":[0,0,25],"orientation":{"bearing_deg":0,"downtilt_deg":0,"slant_deg":0}});
    assert_eq!(
        scenario
            .resolved()
            .map_err(|message| message.contains("static nodes")),
        Err(true),
        "a tick containing a static node must be rejected before queueing"
    );
}

#[test]
fn rejects_an_extra_node_in_a_tick() {
    let mut scenario = Scenario::valid();
    scenario.configuration["ticks"][0]["relay"] = json!({
        "position_m":[50,0,1.5],"orientation":{"bearing_deg":0,"downtilt_deg":0,"slant_deg":0}});
    assert_eq!(
        scenario
            .resolved()
            .map_err(|message| message.contains("exactly the dynamic nodes")),
        Err(true),
        "a tick carrying a node that is not dynamic must be rejected before queueing"
    );
}

#[test]
fn rejects_a_half_static_node() {
    let mut scenario = Scenario::valid();
    scenario.configuration["nodes"]["ue"]["position_m"] = json!([100, 0, 1.5]);
    assert_eq!(
        scenario
            .resolved()
            .map_err(|message| message.contains("both position_m and orientation")),
        Err(true),
        "a node with only position_m must be rejected before queueing"
    );
}

#[test]
fn rejects_an_out_of_range_static_node_position() {
    let mut scenario = Scenario::valid();
    scenario.configuration["nodes"]["gnb"]["position_m"] = json!([20000, 0, 25]);
    assert_eq!(
        scenario
            .resolved()
            .map_err(|message| message.contains("[-10000,10000]")),
        Err(true),
        "a static node with an out-of-range position must be rejected before queueing"
    );
}

#[test]
fn rejects_an_out_of_range_static_node_orientation() {
    let mut scenario = Scenario::valid();
    scenario.configuration["nodes"]["gnb"]["orientation"]["bearing_deg"] = json!(300);
    assert_eq!(
        scenario
            .resolved()
            .map_err(|message| message.contains("[-180,180]")),
        Err(true),
        "a static node with an out-of-range orientation must be rejected before queueing"
    );
}

#[test]
fn rejects_a_nonfinite_tick_position() {
    let mut input = Scenario::valid().decoded();
    input.ticks[0].get_mut("ue").expect("ue tick").position_m[0] = f64::NAN;
    assert_eq!(
        TimelineWorkload::new(&input)
            .resolved()
            .map_err(|error| error.to_string().contains("position_m")),
        Err(true),
        "a nonfinite tick position must be rejected before queueing"
    );
}

#[test]
fn rejects_an_out_of_range_tick_position() {
    let mut scenario = Scenario::valid();
    scenario.configuration["ticks"][0]["ue"]["position_m"] = json!([-20000, 0, 1.5]);
    assert_eq!(
        scenario
            .resolved()
            .map_err(|message| message.contains("[-10000,10000]")),
        Err(true),
        "an out-of-range tick position must be rejected before queueing"
    );
}

#[test]
fn rejects_an_out_of_range_tick_orientation() {
    let mut scenario = Scenario::valid();
    scenario.configuration["ticks"][0]["ue"]["orientation"]["bearing_deg"] = json!(300);
    assert_eq!(
        scenario
            .resolved()
            .map_err(|message| message.contains("[-180,180]")),
        Err(true),
        "an out-of-range tick orientation must be rejected before queueing"
    );
}

#[test]
fn rejects_an_unsupported_subcarrier_spacing() {
    let mut scenario = Scenario::valid();
    scenario.configuration["radio"] = json!({"subcarrier_spacing_hz":45000});
    assert_eq!(
        scenario
            .resolved()
            .map_err(|message| message.contains("subcarrier_spacing_hz")),
        Err(true),
        "an unsupported subcarrier spacing must be rejected before queueing"
    );
}

#[test]
fn rejects_an_empty_tick_sequence() {
    let mut scenario = Scenario::valid();
    scenario.configuration["ticks"] = json!([]);
    assert_eq!(
        scenario
            .resolved()
            .map_err(|message| message.contains("empty")),
        Err(true),
        "an empty tick sequence must be rejected before queueing"
    );
}

#[test]
fn pins_the_resolved_snapshot_defaults() {
    assert_eq!(
        Scenario::valid().resolved(),
        Ok(Scenario::frozen_snapshot()),
        "the frozen snapshot must pin element, radio, model and polarization defaults"
    );
}

#[test]
fn reresolves_the_frozen_snapshot_identically() {
    let snapshot = Scenario::valid().resolved().expect("resolved scenario");
    let configuration =
        serde_json::from_value::<crate::workload::Configuration>(snapshot).expect("frozen wire");
    assert_eq!(
        crate::workload::Workload::new(configuration)
            .resolved()
            .map_err(|error| error.to_string()),
        Ok(Scenario::frozen_snapshot()),
        "re-resolving the frozen snapshot must yield identical bytes for persisted replay"
    );
}

#[test]
fn rejects_an_unsupported_polarization() {
    let mut scenario = Scenario::valid();
    scenario.configuration["polarization"] = json!("dual");
    assert_eq!(
        scenario
            .resolved()
            .map_err(|message| message.contains("matched-single")),
        Err(true),
        "an unsupported polarization must be rejected before queueing"
    );
}
