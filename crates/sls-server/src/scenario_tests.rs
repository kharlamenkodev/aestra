use super::ScenarioText;
use crate::workload::Evaluation;
use serde_json::{Value, json};

/// A minimal valid two-tick scenario for fast parse-logic tests.
fn tiny_scenario_text() -> &'static str {
    r#"
        schema_version = 1
        kind = "link.uma-los.timeline"
        carrier_hz = 3500000000
        polarization = "matched-single"

        [model]
        id = "uma-los-link-budget"
        revision = "uma-los-timeline-v1"

        [nodes.gnb]
        position_m = [0, 0, 25]
        orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }

        [nodes.ue]

        [[ticks]]
        [ticks.ue]
        position_m = [100.0, 0.0, 1.5]
        orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }

        [[ticks]]
        [ticks.ue]
        position_m = [100.005, 0.0, 1.5]
        orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }
    "#
}

#[test]
fn parses_a_valid_scenario() {
    let text = ScenarioText {
        text: tiny_scenario_text(),
    };
    let scenario = text.parse().expect("parse tiny TOML");
    assert_eq!(
        scenario.tick_count, 2,
        "the tiny scenario must parse its two ticks"
    );
}

// Structural parity note: both the scenario parse path and the legacy
// admission path delegate to the same `TimelineWorkload::resolved()`, so
// byte-identity of the resolved configuration is guaranteed by construction.
#[test]
fn resolves_an_identical_configuration_to_admission() {
    let text = ScenarioText {
        text: tiny_scenario_text(),
    };
    let scenario = text.parse().expect("parse tiny TOML");
    let expected = crate::workload::TimelineWorkload::new(
        &serde_json::from_value::<crate::workload::TimelineInput>(serde_json::json!({
            "schema_version": 1,
            "carrier_hz": 3.5e9,
            "polarization": "matched-single",
            "model": {"id": "uma-los-link-budget", "revision": "uma-los-timeline-v1"},
            "nodes": {
                "gnb": {
                    "position_m": [0, 0, 25],
                    "orientation": {"bearing_deg": 0, "downtilt_deg": 0, "slant_deg": 0}
                },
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
        "the parsed scenario configuration must match the legacy admission output"
    );
}

#[test]
fn rejects_a_scenario_without_ticks() {
    let text = r#"
        schema_version = 1
        kind = "link.uma-los.timeline"
        carrier_hz = 3500000000
        polarization = "matched-single"

        [model]
        id = "uma-los-link-budget"
        revision = "uma-los-timeline-v1"

        [nodes.gnb]
        position_m = [0, 0, 25]
        orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }

        [nodes.ue]
    "#;
    assert!(
        ScenarioText { text }.parse().is_err(),
        "a scenario without ticks must be rejected"
    );
}

#[test]
fn rejects_an_out_of_range_tick_frame() {
    let text = r#"
        schema_version = 1
        kind = "link.uma-los.timeline"
        carrier_hz = 3500000000
        polarization = "matched-single"

        [model]
        id = "uma-los-link-budget"
        revision = "uma-los-timeline-v1"

        [nodes.gnb]
        position_m = [0, 0, 25]
        orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }

        [nodes.ue]

        [[ticks]]
        [ticks.ue]
        position_m = [100.0, 0.0, 1.5]
        orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }

        [[ticks]]
        [ticks.ue]
        position_m = [20000.0, 0.0, 1.5]
        orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }
    "#;
    assert!(
        ScenarioText { text }.parse().is_err(),
        "an out-of-range tick frame position must be rejected"
    );
}

#[test]
fn preserves_the_authored_frame_order() {
    let text = ScenarioText {
        text: tiny_scenario_text(),
    };
    let scenario = text.parse().expect("parse tiny TOML");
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
    let text = r#"
        schema_version = 1
        kind = "link.uma-los.timeline"
        carrier_hz = 3500000000
        polarization = "matched-single"

        [model]
        id = "uma-los-link-budget"
        revision = "uma-los-timeline-v1"

        [nodes.gnb]
        position_m = [0, 0, 25]
        orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }

        [nodes.ue]

        [[ticks]]
        [ticks.ue]
        position_m = [nan, 0.0, 1.5]
        orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }
    "#;
    assert!(
        ScenarioText { text }.parse().is_err(),
        "a non-finite tick coordinate must be rejected at the parser boundary"
    );
}

#[test]
fn rejects_a_wrong_kind() {
    // Complete valid scenario with only `kind` changed.
    let text = r#"
        schema_version = 1
        kind = "link.uma-los.evaluate"
        carrier_hz = 3500000000
        polarization = "matched-single"

        [model]
        id = "uma-los-link-budget"
        revision = "uma-los-timeline-v1"

        [nodes.gnb]
        position_m = [0, 0, 25]
        orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }

        [nodes.ue]

        [[ticks]]
        [ticks.ue]
        position_m = [100.0, 0.0, 1.5]
        orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }
    "#;
    assert!(
        ScenarioText { text }.parse().is_err(),
        "a scenario with the wrong kind must be rejected"
    );
}
