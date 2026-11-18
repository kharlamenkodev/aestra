//! Generates the committed wire-format preset assets from a scenario TOML document.

use std::path::PathBuf;

use sls_scenario::{PresetAssetsWriter, ScenarioTranslator, Translation, WritesPresetAssets};

fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if arguments.len() != 2 {
        eprintln!("usage: sls-preset-assets <scenario.toml> <output directory>");
        std::process::exit(2);
    }
    let scenario = PathBuf::from(&arguments[0]);
    let output = PathBuf::from(&arguments[1]);
    let text = std::fs::read_to_string(&scenario)?;
    let translated = ScenarioTranslator.translate(&text)?;
    std::fs::create_dir_all(&output)?;
    PresetAssetsWriter.write_preset_assets(&output, &translated)?;
    Ok(())
}
