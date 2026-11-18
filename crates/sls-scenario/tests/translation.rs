//! Public-interface checks for the scenario translation contract.

use sls_scenario::{ScenarioTranslator, Translated, Translation};

const TIMELINE_SCENARIO: &str = "schema_version = 1\nkind = \"link.uma-los.timeline\"\n\
    carrier_hz = 3.5e9\n[[ticks]]\n[ticks.ue]\nposition_m = [100.0, 0.0, 1.5]\n";

fn rejection(text: &str) -> Result<Translated, String> {
    ScenarioTranslator
        .translate(text)
        .map_err(|cause| cause.to_string())
}

#[test]
fn exposes_the_translated_configuration_and_tick_lines_at_the_public_boundary() {
    assert_eq!(
        rejection(TIMELINE_SCENARIO),
        Ok(Translated {
            configuration: serde_json::json!({
                "schema_version": 1,
                "kind": "link.uma-los.timeline",
                "carrier_hz": 3.5e9,
            }),
            ticks: Some(vec![
                serde_json::to_string(
                    &serde_json::json!({"ue": {"position_m": [100.0, 0.0, 1.5]}})
                )
                .expect("tick line")
            ]),
        }),
        "the public contract must expose the static configuration and one line per tick frame"
    );
}
