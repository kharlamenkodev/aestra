use crate::workload::Evaluation;
use crate::workload::{ScenarioParsing, ScenarioText, TimelineWorkload};
use serde_json::{Value, json};

/// A minimal valid two-tick scenario for fast parse-logic tests.
fn tiny_scenario_text() -> &'static str {
    r#"
        schema_version = 3
        kind = "link.uma-los.timeline"
        carrier_hz = 3500000000
        polarization = "matched-single"

        [model]
        id = "uma-los-link-budget"
        revision = "uma-los-timeline-v4"

        [phy.downlink]
        channel = "pdsch"
        mcs = 3
        tbs_bits = 1024
        seed = 42
        bitrate_bps = 1000

        [phy.uplink]
        channel = "pusch"
        mcs = 3
        tbs_bits = 1024
        seed = 42
        bitrate_bps = 1000

        [nodes.gnb]
        panel = { rows = 4, columns = 4, horizontal_spacing_wavelengths = 0.5, vertical_spacing_wavelengths = 0.5 }

        [nodes.ue]

        [[ticks]]
        [ticks.gnb]
        position_m = [0.0, 0.0, 25.0]
        orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }
        [ticks.ue]
        position_m = [100.0, 0.0, 1.5]
        orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }

        [[ticks]]
        [ticks.gnb]
        position_m = [0.0, 0.0, 25.0]
        orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }
        [ticks.ue]
        position_m = [100.005, 0.0, 1.5]
        orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }
    "#
}

/// One complete one-tick scenario text with the named node section omitted
/// from its single frame.
fn frame_missing_node_text(omitted: &str) -> String {
    let mut text = String::from(
        r#"
        schema_version = 3
        kind = "link.uma-los.timeline"
        carrier_hz = 3500000000

        [model]
        id = "uma-los-link-budget"

        [phy.downlink]
        channel = "pdsch"
        mcs = 3
        tbs_bits = 1024
        seed = 42
        bitrate_bps = 1000

        [phy.uplink]
        channel = "pusch"
        mcs = 3
        tbs_bits = 1024
        seed = 42
        bitrate_bps = 1000

        [nodes.gnb]

        [nodes.ue]

        [[ticks]]
        "#,
    );
    for node in ["gnb", "ue"] {
        if node == omitted {
            continue;
        }
        text.push_str(&format!(
            "[ticks.{node}]\nposition_m = [100.0, 0.0, 1.5]\norientation = {{ bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }}\n"
        ));
    }
    text
}

#[test]
fn parses_a_valid_scenario() {
    let text = ScenarioText::new(tiny_scenario_text());
    let scenario = text.parsed().expect("parse tiny TOML");
    assert_eq!(
        scenario.tick_count, 2,
        "the tiny scenario must parse its two ticks"
    );
}

// Structural parity note: both the scenario parse path and the admission
// path delegate to the same `TimelineWorkload::resolved()`, so byte-identity
// of the resolved configuration is guaranteed by construction.
#[test]
fn resolves_an_identical_configuration_to_admission() {
    let text = ScenarioText::new(tiny_scenario_text());
    let scenario = text.parsed().expect("parse tiny TOML");
    let expected = TimelineWorkload::new(
        &serde_json::from_value::<crate::workload::TimelineInput>(serde_json::json!({
            "schema_version": 3,
            "carrier_hz": 3.5e9,
            "polarization": "matched-single",
            "model": {"id": "uma-los-link-budget", "revision": "uma-los-timeline-v4"},
            "phy": {
                "downlink": {"channel": "pdsch", "mcs": 3, "tbs_bits": 1024, "seed": 42,
                    "bitrate_bps": 1000.0},
                "uplink": {"channel": "pusch", "mcs": 3, "tbs_bits": 1024, "seed": 42,
                    "bitrate_bps": 1000.0}},
            "nodes": {
                "gnb": {"panel": {"rows": 4, "columns": 4,
                    "horizontal_spacing_wavelengths": 0.5, "vertical_spacing_wavelengths": 0.5}},
                "ue": {}
            }
        }))
        .expect("valid TimelineInput"),
    )
    .resolved()
    .expect("resolve via admission path");
    assert_eq!(
        scenario.configuration.clone(),
        expected,
        "the parsed scenario configuration must match the admission output"
    );
}

#[test]
fn requires_every_declared_node_in_each_frame() {
    let text = frame_missing_node_text("gnb");
    let error = ScenarioText::new(&text).parsed().expect_err("omitted gnb");
    assert!(
        error.to_string().contains("missing node 'gnb'") && error.to_string().contains("tick 0"),
        "omitting the stationary gnb must fail parsing at its tick; observed {error}"
    );
}

#[test]
fn rejects_a_static_node_position_in_configuration() {
    let text = tiny_scenario_text().replace(
        "[nodes.gnb]\n        panel",
        "[nodes.gnb]\n        position_m = [0, 0, 25]\n        panel",
    );
    let error = ScenarioText::new(&text)
        .parsed()
        .expect_err("static position");
    assert!(
        error.to_string().contains("position_m"),
        "a static position_m must be rejected explicitly; observed {error}"
    );
}

#[test]
fn rejects_a_static_node_orientation_in_configuration() {
    let text = tiny_scenario_text().replace(
        "[nodes.gnb]\n        panel",
        "[nodes.gnb]\n        orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }\n        panel",
    );
    let error = ScenarioText::new(&text)
        .parsed()
        .expect_err("static orientation");
    assert!(
        error.to_string().contains("orientation"),
        "a static orientation must be rejected explicitly; observed {error}"
    );
}

#[test]
fn rejects_an_incomplete_node_pose_without_position() {
    let text = tiny_scenario_text().replace(
        "[ticks.gnb]\n        position_m = [0.0, 0.0, 25.0]\n        ",
        "[ticks.gnb]\n        ",
    );
    let error = ScenarioText::new(&text)
        .parsed()
        .expect_err("missing position");
    assert!(
        error.to_string().contains("position_m"),
        "a pose without position_m must be rejected; observed {error}"
    );
}

#[test]
fn rejects_an_incomplete_node_pose_without_orientation() {
    let text = tiny_scenario_text().replace(
        "[ticks.gnb]\n        position_m = [0.0, 0.0, 25.0]\n        orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }",
        "[ticks.gnb]\n        position_m = [0.0, 0.0, 25.0]",
    );
    let error = ScenarioText::new(&text)
        .parsed()
        .expect_err("missing orientation");
    assert!(
        error.to_string().contains("orientation"),
        "a pose without orientation must be rejected; observed {error}"
    );
}

#[test]
fn rejects_an_incomplete_orientation_component() {
    let text = tiny_scenario_text().replace(
        "[ticks.gnb]\n        position_m = [0.0, 0.0, 25.0]\n        orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }",
        "[ticks.gnb]\n        position_m = [0.0, 0.0, 25.0]\n        orientation = { bearing_deg = 0, downtilt_deg = 0 }",
    );
    let error = ScenarioText::new(&text)
        .parsed()
        .expect_err("missing slant component");
    assert!(
        error.to_string().contains("slant_deg"),
        "an orientation missing slant_deg must be rejected; observed {error}"
    );
}

#[test]
fn rejects_an_unexpected_frame_node() {
    let text = tiny_scenario_text().replace(
        "        [[ticks]]\n        [ticks.gnb]",
        "        [[ticks]]\n        [ticks.relay]\n        position_m = [50.0, 0.0, 1.5]\n        orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }\n        [ticks.gnb]",
    );
    let error = ScenarioText::new(&text)
        .parsed()
        .expect_err("unexpected node");
    assert!(
        error.to_string().contains("declared nodes"),
        "an unexpected frame node must be rejected; observed {error}"
    );
}

#[test]
fn rejects_a_scenario_without_ticks() {
    let text = r#"
        schema_version = 3
        kind = "link.uma-los.timeline"
        carrier_hz = 3500000000
        polarization = "matched-single"

        [model]
        id = "uma-los-link-budget"
        revision = "uma-los-timeline-v4"

        [nodes.gnb]

        [nodes.ue]
    "#;
    assert!(
        ScenarioText::new(text).parsed().is_err(),
        "a scenario without ticks must be rejected"
    );
}

#[test]
fn rejects_an_out_of_range_tick_frame() {
    let text = tiny_scenario_text().replace(
        "position_m = [100.005, 0.0, 1.5]",
        "position_m = [20000.0, 0.0, 1.5]",
    );
    assert!(
        ScenarioText::new(&text).parsed().is_err(),
        "an out-of-range tick frame position must be rejected"
    );
}

#[test]
fn preserves_the_authored_frame_order() {
    let text = ScenarioText::new(tiny_scenario_text());
    let scenario = text.parsed().expect("parse tiny TOML");
    let positions = scenario
        .frames
        .iter()
        .map(|frame| frame["ue"]["position_m"].clone())
        .collect::<Vec<Value>>();
    assert_eq!(
        positions,
        vec![json!([100.0, 0.0, 1.5]), json!([100.005, 0.0, 1.5])],
        "frames must stay in authored order; a reversed source would report 100.005 first"
    );
}

#[test]
fn rejects_a_nonfinite_tick_coordinate() {
    let text = tiny_scenario_text().replace(
        "position_m = [100.005, 0.0, 1.5]",
        "position_m = [nan, 0.0, 1.5]",
    );
    assert!(
        ScenarioText::new(&text).parsed().is_err(),
        "a non-finite tick coordinate must be rejected at the parser boundary"
    );
}

#[test]
fn rejects_a_wrong_kind() {
    // Complete valid scenario with only `kind` changed.
    let text = tiny_scenario_text().replace("link.uma-los.timeline", "link.uma-los.evaluate");
    assert!(
        ScenarioText::new(&text).parsed().is_err(),
        "a scenario with the wrong kind must be rejected"
    );
}

/// One authored scenario document's parse error, located by its tick, node
/// and offending component. The constructor binds the text.
struct ParseFailure {
    text: String,
}
impl ParseFailure {
    /// Bind the document text without parsing it.
    fn new(text: String) -> Self {
        Self { text }
    }
    /// Author the two-tick tiny document with the second tick's ue pose
    /// missing its position.
    fn missing_pose_at_second_tick() -> Self {
        Self::new(tiny_scenario_text().replace(
            "[ticks.ue]\n        position_m = [100.005, 0.0, 1.5]",
            "[ticks.ue]",
        ))
    }
    /// Author the two-tick tiny document with the second tick's ue z
    /// coordinate just above the accepted envelope.
    fn out_of_range_coordinate() -> Self {
        Self::new(tiny_scenario_text().replace(
            "position_m = [100.005, 0.0, 1.5]",
            "position_m = [100.005, 0.0, 20000.0]",
        ))
    }
    /// Author the two-tick tiny document with a nonfinite ue x coordinate.
    fn nonfinite_coordinate() -> Self {
        Self::new(tiny_scenario_text().replace(
            "position_m = [100.005, 0.0, 1.5]",
            "position_m = [nan, 0.0, 1.5]",
        ))
    }
    /// The parse error located: each flag is true only when the error names it.
    fn located(&self, tick: &str, component: &str) -> serde_json::Value {
        let error = match ScenarioText::new(&self.text).parsed() {
            Ok(_) => panic!("the bound document must fail parsing"),
            Err(cause) => cause.to_string(),
        };
        serde_json::json!({
            "tick": error.contains(tick),
            "node": error.contains("node 'ue'") || error.contains("node 'gnb'"),
            "component": error.contains(component),
        })
    }
}

#[test]
fn identifies_the_missing_pose_at_its_tick() {
    assert_eq!(
        ParseFailure::missing_pose_at_second_tick().located("tick 1", "position_m"),
        serde_json::json!({"tick": true, "node": true, "component": true}),
        "the missing pose must be identified at its tick and node"
    );
}

#[test]
fn identifies_the_out_of_range_coordinate_component() {
    assert_eq!(
        ParseFailure::out_of_range_coordinate().located("tick 1", "position_m[2]"),
        serde_json::json!({"tick": true, "node": true, "component": true}),
        "the offending coordinate component must be identified"
    );
}

#[test]
fn reports_a_nonfinite_tick_coordinate_with_safe_diagnostic_text() {
    assert_eq!(
        ParseFailure::nonfinite_coordinate().located("tick 1", "observed non-finite value NaN"),
        serde_json::json!({"tick": true, "node": true, "component": true}),
        "a nonfinite TOML coordinate must keep its value as safe diagnostic text"
    );
}

/// Whether the catalog rejects one nonfinite static configuration value,
/// identified by its node and field.
struct NonfiniteStaticConfig {
    text: String,
}
impl NonfiniteStaticConfig {
    /// Bind the authored static configuration text without parsing.
    fn new(text: String) -> Self {
        Self { text }
    }
    /// Author the single-tick document with a nonfinite source temperature.
    fn nonfinite_radio() -> Self {
        Self::new(STATIC_HEAD.replace(
            "[[ticks]]",
            "[nodes.gnb]\n\n[nodes.ue]\n\n[radio]\nsource_temperature_k = nan\n\n[[ticks]]",
        ))
    }
    /// Author the single-tick document with a nonfinite gNB panel spacing.
    fn nonfinite_panel_spacing() -> Self {
        Self::new(STATIC_HEAD.replace(
            "[[ticks]]",
            "[nodes.gnb]\npanel = { rows = 4, columns = 4, horizontal_spacing_wavelengths = nan, vertical_spacing_wavelengths = 0.5 }\n\n[nodes.ue]\n\n[[ticks]]",
        ))
    }
    /// Author the single-tick document with a nonfinite gNB element beamwidth.
    fn nonfinite_element_parameter() -> Self {
        Self::new(STATIC_HEAD.replace(
            "[[ticks]]",
            "[nodes.gnb]\nelement_parameters = { horizontal_3db_beamwidth_deg = inf, vertical_3db_beamwidth_deg = 65.0, peak_gain_dbi = 8.0, maximum_attenuation_db = 30.0, vertical_sidelobe_attenuation_db = 30.0 }\n\n[nodes.ue]\n\n[[ticks]]",
        ))
    }
    /// The parse verdict: "rejected" when the error names the bound field.
    fn verdict(&self, field: &str) -> String {
        match ScenarioText::new(&self.text).parsed() {
            Ok(_) => "accepted".to_owned(),
            Err(cause) if cause.to_string().contains(field) => "rejected".to_owned(),
            Err(cause) => format!("unexpected rejection: {cause}"),
        }
    }
}

const STATIC_HEAD: &str = r#"
schema_version = 3
kind = "link.uma-los.timeline"
carrier_hz = 3500000000

[model]
id = "uma-los-link-budget"
revision = "uma-los-timeline-v4"

[phy.downlink]
channel = "pdsch"
mcs = 3
tbs_bits = 1024
seed = 42
bitrate_bps = 1000

[phy.uplink]
channel = "pusch"
mcs = 3
tbs_bits = 1024
seed = 42
bitrate_bps = 1000

[[ticks]]
[ticks.gnb]
position_m = [0.0, 0.0, 25.0]
orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }
[ticks.ue]
position_m = [100.0, 0.0, 1.5]
orientation = { bearing_deg = 180, downtilt_deg = 0, slant_deg = 0 }
"#;

#[test]
fn rejects_a_nonfinite_static_radio_value() {
    assert_eq!(
        NonfiniteStaticConfig::nonfinite_radio().verdict("source_temperature_k"),
        "rejected",
        "a nonfinite shared-radio value must be rejected with its field"
    );
}

#[test]
fn rejects_a_nonfinite_static_panel_spacing() {
    assert_eq!(
        NonfiniteStaticConfig::nonfinite_panel_spacing().verdict("horizontal_spacing_wavelengths"),
        "rejected",
        "a nonfinite panel spacing must be rejected with its node and field"
    );
}

#[test]
fn rejects_a_nonfinite_static_element_parameter() {
    assert_eq!(
        NonfiniteStaticConfig::nonfinite_element_parameter()
            .verdict("horizontal_3db_beamwidth_deg"),
        "rejected",
        "a nonfinite element parameter must be rejected with its node and field"
    );
}

/// The startup parse failure of one catalog whose definition text is replaced
/// with the bound malformed text.
struct BrokenCatalog {
    id: &'static str,
    text: &'static str,
}
impl BrokenCatalog {
    /// Bind the broken definition identity and text without parsing.
    fn new(id: &'static str, text: &'static str) -> Self {
        Self { id, text }
    }
    /// The catalog parse error naming the offending scenario.
    fn failure(&self) -> String {
        let catalog = crate::scenario::ScenarioCatalog::for_test(self.id, self.text);
        match catalog.parse() {
            Ok(_) => panic!("the broken catalog must fail before readiness"),
            Err(cause) => cause.to_string(),
        }
    }
}

#[test]
fn names_the_scenario_in_a_catalog_parse_failure() {
    assert!(
        BrokenCatalog::new("broken-scenario", "schema_version = 2\nkind =")
            .failure()
            .contains("broken-scenario"),
        "a catalog parse failure must name the offending scenario"
    );
}

#[test]
fn reports_the_original_cause_in_a_catalog_parse_failure() {
    assert!(
        BrokenCatalog::new("broken-scenario", "schema_version = 2\nkind =")
            .failure()
            .contains("TOML parse error"),
        "the original parse cause must survive the scenario identity"
    );
}

/// One authored scenario document with the named number of ticks, each tick
/// moving its UE one meter along the x-axis so tick identity is readable
/// from the sampled positions.
struct LinearDocument {
    ticks: usize,
}
impl LinearDocument {
    /// Author the document text without parsing it.
    fn text(&self) -> String {
        let mut text = String::from(
            r#"
            schema_version = 3
            kind = "link.uma-los.timeline"
            carrier_hz = 3500000000

            [model]
            id = "uma-los-link-budget"

            [phy.downlink]
            channel = "pdsch"
            mcs = 3
            tbs_bits = 1024
            seed = 42
            bitrate_bps = 1000

            [phy.uplink]
            channel = "pusch"
            mcs = 3
            tbs_bits = 1024
            seed = 42
            bitrate_bps = 1000

            [nodes.gnb]

            [nodes.ue]
            "#,
        );
        for index in 0..self.ticks {
            text.push_str(&format!(
                "\n[[ticks]]\n[ticks.gnb]\nposition_m = [0.0, 0.0, 25.0]\norientation = {{ bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }}\n[ticks.ue]\nposition_m = [{index}.0, 5.0, 1.5]\norientation = {{ bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }}\n"
            ));
        }
        text
    }
    /// The derived preview of the authored document, as its served JSON.
    fn preview(&self) -> Value {
        let scenario = ScenarioText::new(&self.text())
            .parsed()
            .expect("parse the linear document");
        serde_json::to_value(crate::scenario::ScenarioPreview::derived(&scenario).expect("derive"))
            .expect("serialize the derived preview")
    }
}

#[test]
fn previews_both_ticks_of_a_two_tick_scenario() {
    let frames = LinearDocument { ticks: 2 }.preview()["frames"]
        .as_array()
        .expect("preview frames")
        .clone();
    assert_eq!(
        frames.len(),
        2,
        "a two-tick scenario must preview both ticks"
    );
}

#[test]
fn opens_the_preview_at_the_first_tick_positions() {
    let frames = LinearDocument { ticks: 2 }.preview()["frames"]
        .as_array()
        .expect("preview frames")
        .clone();
    assert_eq!(
        frames[0]["nodes"]["ue"],
        json!([0.0, 5.0, 1.5]),
        "the first frame must match the first tick's positions"
    );
}

#[test]
fn closes_the_preview_at_the_last_tick_positions() {
    let frames = LinearDocument { ticks: 2 }.preview()["frames"]
        .as_array()
        .expect("preview frames")
        .clone();
    assert_eq!(
        frames[1]["nodes"]["ue"],
        json!([1.0, 5.0, 1.5]),
        "the last frame must match the last tick's positions"
    );
}

#[test]
fn carries_every_roster_node_in_every_frame() {
    let frames = LinearDocument { ticks: 2 }.preview()["frames"]
        .as_array()
        .expect("preview frames")
        .clone();
    assert!(
        frames
            .iter()
            .all(|frame| frame["nodes"].get("gnb").is_some() && frame["nodes"].get("ue").is_some()),
        "every roster node must be present in every frame"
    );
}

#[test]
fn downsamples_to_the_120_frame_budget() {
    let frames = LinearDocument { ticks: 200 }.preview()["frames"]
        .as_array()
        .expect("preview frames")
        .clone();
    assert_eq!(
        frames.len(),
        120,
        "a 200-tick scenario must downsample to the 120-frame budget"
    );
}

#[test]
fn opens_the_downsampled_preview_at_the_first_tick() {
    let frames = LinearDocument { ticks: 200 }.preview()["frames"]
        .as_array()
        .expect("preview frames")
        .clone();
    assert_eq!(
        frames
            .first()
            .and_then(|frame| frame["nodes"]["ue"][0].as_f64()),
        Some(0.0),
        "the first sampled frame must be the first tick"
    );
}

#[test]
fn closes_the_downsampled_preview_at_the_last_tick() {
    let frames = LinearDocument { ticks: 200 }.preview()["frames"]
        .as_array()
        .expect("preview frames")
        .clone();
    assert_eq!(
        frames
            .last()
            .and_then(|frame| frame["nodes"]["ue"][0].as_f64()),
        Some(199.0),
        "the last sampled frame must be the last tick"
    );
}

#[test]
fn samples_the_preview_with_a_uniform_stride() {
    let frames = LinearDocument { ticks: 200 }.preview()["frames"]
        .as_array()
        .expect("preview frames")
        .clone();
    let sampled_ticks = frames
        .iter()
        .map(|frame| frame["nodes"]["ue"][0].as_f64().expect("sampled ue x"))
        .collect::<Vec<f64>>();
    let strides = sampled_ticks
        .windows(2)
        .map(|pair| pair[1] - pair[0])
        .collect::<Vec<f64>>();
    assert!(
        strides
            .iter()
            .all(|stride| (*stride - strides[0]).abs() <= 1.0),
        "the sampling stride must be uniform; observed {strides:?}"
    );
}

#[test]
fn bounds_span_the_sampled_minimum_and_maximum() {
    let preview = LinearDocument { ticks: 200 }.preview();
    assert_eq!(
        preview["bounds"],
        json!({"x": [0.0, 199.0], "y": [0.0, 5.0]}),
        "bounds must span the true minimum and maximum over all sampled positions, gnb included"
    );
}

/// The served catalog of the bundled scenarios, as JSON items.
fn bundled_catalog() -> Value {
    let parsed = crate::scenario::ScenarioCatalog::bundled()
        .parse()
        .expect("parse the bundled catalog");
    serde_json::to_value(parsed.list()).expect("serialize the catalog listing")
}

/// The served catalog item of the bundled two-ue scenario.
fn two_ue_item() -> Value {
    bundled_catalog()
        .as_array()
        .expect("catalog items")
        .iter()
        .find(|item| item["id"] == "two-ue")
        .expect("the two-ue scenario")
        .clone()
}

#[test]
fn heads_the_preview_roster_with_the_gnb() {
    let roster = two_ue_item()["preview"]["nodes"]
        .as_array()
        .expect("preview roster")
        .clone();
    assert_eq!(
        roster[0],
        json!({"id": "gnb", "kind": "gnb"}),
        "the gnb must head the roster"
    );
}

#[test]
fn previews_the_two_ue_scenario_with_exactly_two_ue_nodes() {
    let roster = two_ue_item()["preview"]["nodes"]
        .as_array()
        .expect("preview roster")
        .clone();
    let ue_nodes = roster.iter().filter(|node| node["kind"] == "ue").count();
    assert_eq!(
        ue_nodes, 2,
        "the two-ue scenario must preview exactly two UE nodes"
    );
}
