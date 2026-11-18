//! Translation of a TOML scenario document into the wire submission shapes.

use std::path::Path;

use toml::Value;

/// One translated scenario: the static configuration and, for timelines, one line per tick.
#[derive(Debug, PartialEq)]
pub struct Translated {
    /// The static configuration value with any `[[ticks]]` array removed.
    pub configuration: serde_json::Value,
    /// One JSON line per tick frame; absent for non-timeline documents.
    pub ticks: Option<Vec<String>>,
}

/// Translates a TOML scenario document without contacting anything.
pub trait Translation {
    /// Translate a TOML scenario document into the static configuration and tick lines.
    fn translate(&self, text: &str)
    -> Result<Translated, Box<dyn std::error::Error + Send + Sync>>;
}

/// Translates scenario documents using the pinned TOML and JSON rules.
pub struct ScenarioTranslator;

impl Translation for ScenarioTranslator {
    fn translate(
        &self,
        text: &str,
    ) -> Result<Translated, Box<dyn std::error::Error + Send + Sync>> {
        let mut configuration: Value = toml::from_str(text)?;
        let timeline =
            configuration.get("kind").and_then(Value::as_str) == Some("link.uma-los.timeline");
        let ticks = if timeline {
            match configuration
                .as_table_mut()
                .and_then(|table| table.remove("ticks"))
            {
                Some(ticks) => Some(ticks),
                None => return Err("timeline configurations require a [[ticks]] array".into()),
            }
        } else {
            None
        };
        // Shape, finiteness and serialization are validated before admission so a
        // malformed scenario never leaves an admitted job awaiting ticks.
        let lines = match &ticks {
            Some(ticks) => Some(tick_lines(ticks)?),
            None => None,
        };
        Ok(Translated {
            configuration: serde_json::to_value(configuration)?,
            ticks: lines,
        })
    }
}

/// Writes the wire-format preset assets of one translated scenario into a directory.
pub trait WritesPresetAssets {
    /// Writes `configuration.json` and, for timelines, `ticks.jsonl` into `output`.
    fn write_preset_assets(
        &self,
        output: &Path,
        translated: &Translated,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>>;
}

/// The committed wire-format preset asset files of one translated scenario.
pub struct PresetAssetsWriter;

impl WritesPresetAssets for PresetAssetsWriter {
    fn write_preset_assets(
        &self,
        output: &Path,
        translated: &Translated,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        std::fs::write(
            output.join("configuration.json"),
            serde_json::to_string_pretty(&translated.configuration)?,
        )?;
        if let Some(ticks) = &translated.ticks {
            let mut lines = ticks.join("\n");
            lines.push('\n');
            std::fs::write(output.join("ticks.jsonl"), lines)?;
        }
        Ok(())
    }
}

fn tick_lines(ticks: &Value) -> Result<Vec<String>, Box<dyn std::error::Error + Send + Sync>> {
    let frames = ticks
        .as_array()
        .ok_or("timeline ticks must be a TOML array")?;
    let mut lines = Vec::with_capacity(frames.len());
    for frame in frames {
        finite(frame)?;
        lines.push(serde_json::to_string(frame)?);
    }
    Ok(lines)
}

fn finite(value: &Value) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    match value {
        Value::Float(number) if !number.is_finite() => {
            Err("timeline ticks must be finite numbers".into())
        }
        Value::Array(items) => items.iter().try_for_each(finite),
        Value::Table(table) => table.values().try_for_each(finite),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::{ScenarioTranslator, Translated, Translation};

    const TICKLESS_SCENARIO: &str =
        "schema_version = 1\nkind = \"link.uma-los.timeline\"\ncarrier_hz = 3.5e9\n";

    const NONFINITE_SCENARIO: &str = "schema_version = 1\nkind = \"link.uma-los.timeline\"\n\
        carrier_hz = 3.5e9\n[[ticks]]\n[ticks.ue]\nposition_m = [nan, 0.0, 1.5]\n\
        [ticks.ue.orientation]\nbearing_deg = 180\ndowntilt_deg = 0\nslant_deg = 0\n";

    const TIMELINE_SCENARIO: &str = "schema_version = 1\nkind = \"link.uma-los.timeline\"\n\
        carrier_hz = 3.5e9\n[[ticks]]\n[ticks.ue]\nposition_m = [100.0, 0.0, 1.5]\n\
        [[ticks]]\n[ticks.ue]\nposition_m = [200.0, 0.0, 1.5]\n";

    const STATIC_SCENARIO: &str =
        "schema_version = 1\nkind = \"link.uma-los\"\ncarrier_hz = 3.5e9\n";

    fn rejection(text: &str) -> Result<Translated, String> {
        ScenarioTranslator
            .translate(text)
            .map_err(|cause| cause.to_string())
    }

    fn timeline_configuration() -> serde_json::Value {
        serde_json::json!({"schema_version": 1, "kind": "link.uma-los.timeline", "carrier_hz": 3.5e9})
    }

    fn line(position: f64) -> String {
        serde_json::to_string(&serde_json::json!({"ue": {"position_m": [position, 0.0, 1.5]}}))
            .expect("tick line")
    }

    #[test]
    fn rejects_nonfinite_tick_frames_before_any_submission() {
        assert_eq!(
            rejection(NONFINITE_SCENARIO),
            Err("timeline ticks must be finite numbers".to_owned()),
            "a nonfinite tick frame must fail translation before any client contact"
        );
    }

    #[test]
    fn rejects_a_timeline_configuration_without_ticks_before_any_submission() {
        assert_eq!(
            rejection(TICKLESS_SCENARIO),
            Err("timeline configurations require a [[ticks]] array".to_owned()),
            "a timeline configuration without [[ticks]] must fail translation"
        );
    }

    #[test]
    fn serializes_each_tick_frame_to_one_json_line() {
        assert_eq!(
            rejection(TIMELINE_SCENARIO),
            Ok(Translated {
                configuration: timeline_configuration(),
                ticks: Some(vec![line(100.0), line(200.0)]),
            }),
            "each [[ticks]] frame must become one JSON line, with ticks removed from the configuration"
        );
    }

    #[test]
    fn translates_a_static_configuration_without_ticks() {
        assert_eq!(
            rejection(STATIC_SCENARIO),
            Ok(Translated {
                configuration: serde_json::json!({"schema_version": 1, "kind": "link.uma-los", "carrier_hz": 3.5e9}),
                ticks: None,
            }),
            "a static configuration must translate without any tick lines"
        );
    }
}
