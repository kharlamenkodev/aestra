use crate::workload::Evaluation;
use crate::workload::{ScenarioParsing, ScenarioText, TimelineWorkload};
use serde_json::{Value, json};

/// A minimal valid two-tick scenario for fast parse-logic tests.
fn tiny_scenario_text() -> &'static str {
    r#"
        schema_version = 2
        kind = "link.uma-los.timeline"
        carrier_hz = 3500000000
        polarization = "matched-single"

        [model]
        id = "uma-los-link-budget"
        revision = "uma-los-timeline-v3"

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
        schema_version = 2
        kind = "link.uma-los.timeline"
        carrier_hz = 3500000000

        [model]
        id = "uma-los-link-budget"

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
            "schema_version": 2,
            "carrier_hz": 3.5e9,
            "polarization": "matched-single",
            "model": {"id": "uma-los-link-budget", "revision": "uma-los-timeline-v3"},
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
        error.to_string().contains("declared nodes"),
        "omitting the stationary gnb must fail parsing; observed {error}"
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
        schema_version = 2
        kind = "link.uma-los.timeline"
        carrier_hz = 3500000000
        polarization = "matched-single"

        [model]
        id = "uma-los-link-budget"
        revision = "uma-los-timeline-v3"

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
