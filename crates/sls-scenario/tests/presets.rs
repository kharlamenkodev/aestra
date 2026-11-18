//! Byte-reproducibility of the committed wire-format preset assets.

use std::path::{Path, PathBuf};

use sls_scenario::{PresetAssetsWriter, ScenarioTranslator, Translation, WritesPresetAssets};

const ROOT: &str = env!("CARGO_MANIFEST_DIR");

#[derive(Debug, PartialEq)]
struct PresetAssetsSnapshot {
    configuration: String,
    ticks: String,
    kind: String,
    tick_count: usize,
    first_position: Vec<f64>,
    last_position: Vec<f64>,
}

trait PresetAssetsSnapshotSource {
    fn snapshot(&self) -> PresetAssetsSnapshot;
}

struct CommittedPresetAssets {
    directory: PathBuf,
}

impl CommittedPresetAssets {
    fn at(directory: PathBuf) -> Self {
        Self { directory }
    }

    fn documented(
        &self,
        kind: &str,
        tick_count: usize,
        first_position: &[f64],
        last_position: &[f64],
    ) -> PresetAssetsSnapshot {
        PresetAssetsSnapshot {
            kind: kind.to_owned(),
            tick_count,
            first_position: first_position.to_vec(),
            last_position: last_position.to_vec(),
            ..self.snapshot()
        }
    }

    fn parse(&self) -> PresetAssetsSnapshot {
        let configuration = std::fs::read_to_string(self.directory.join("configuration.json"))
            .expect("readable configuration.json");
        let ticks = std::fs::read_to_string(self.directory.join("ticks.jsonl"))
            .expect("readable ticks.jsonl");
        let configuration_json: serde_json::Value =
            serde_json::from_str(&configuration).expect("configuration json");
        let frames: Vec<serde_json::Value> = ticks
            .lines()
            .map(|line| serde_json::from_str(line).expect("tick line json"))
            .collect();
        let position = |frame: &serde_json::Value| {
            frame["ue"]["position_m"]
                .as_array()
                .expect("ue position")
                .iter()
                .map(|coordinate| coordinate.as_f64().expect("position coordinate"))
                .collect()
        };
        PresetAssetsSnapshot {
            configuration,
            ticks,
            kind: configuration_json["kind"]
                .as_str()
                .expect("kind")
                .to_owned(),
            tick_count: frames.len(),
            first_position: position(frames.first().expect("a first frame")),
            last_position: position(frames.last().expect("a last frame")),
        }
    }
}

impl PresetAssetsSnapshotSource for CommittedPresetAssets {
    fn snapshot(&self) -> PresetAssetsSnapshot {
        self.parse()
    }
}

struct TranslatedPresetAssets<'a> {
    toml: &'a Path,
}

impl<'a> TranslatedPresetAssets<'a> {
    fn from(toml: &'a Path) -> Self {
        Self { toml }
    }
}

impl PresetAssetsSnapshotSource for TranslatedPresetAssets<'_> {
    fn snapshot(&self) -> PresetAssetsSnapshot {
        let directory = tempfile::tempdir().expect("temporary directory");
        let text = std::fs::read_to_string(self.toml).expect("readable scenario toml");
        let translated = ScenarioTranslator
            .translate(&text)
            .expect("translatable scenario");
        PresetAssetsWriter
            .write_preset_assets(directory.path(), &translated)
            .expect("writable preset assets");
        CommittedPresetAssets::at(directory.path().to_path_buf()).parse()
    }
}

struct GeneratorRun {
    arguments: Vec<std::ffi::OsString>,
}

impl GeneratorRun {
    fn with(arguments: Vec<std::ffi::OsString>) -> Self {
        Self { arguments }
    }

    fn command(&self) -> std::process::Command {
        let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_sls-preset-assets"));
        command.args(&self.arguments);
        command
    }

    fn usage_code(&self) -> Option<i32> {
        self.command()
            .status()
            .expect("generator binary runs")
            .code()
    }
}

impl PresetAssetsSnapshotSource for GeneratorRun {
    fn snapshot(&self) -> PresetAssetsSnapshot {
        let directory = tempfile::tempdir().expect("temporary directory");
        self.command()
            .arg(directory.path())
            .status()
            .expect("generator binary runs");
        CommittedPresetAssets::at(directory.path().to_path_buf()).parse()
    }
}

#[test]
fn reproduces_the_committed_move_away_preset_assets_byte_for_byte() {
    assert_eq!(
        TranslatedPresetAssets::from(
            &Path::new(ROOT).join("../../docs/science/reference/scenario/evaluation.toml"),
        )
        .snapshot(),
        CommittedPresetAssets::at(Path::new(ROOT).join("../sls-ui/presets/move-away")).documented(
            "link.uma-los.timeline",
            20_000,
            &[100.0, 0.0, 1.5],
            &[200.0, 0.0, 1.5]
        ),
        "the committed move-away preset assets must equal a fresh regeneration from evaluation.toml"
    );
}

#[test]
fn reproduces_the_committed_perpendicular_crossing_preset_assets_byte_for_byte() {
    assert_eq!(
        TranslatedPresetAssets::from(
            &Path::new(ROOT).join("../../docs/examples/boresight-crossing/boresight-crossing.toml"),
        )
        .snapshot(),
        CommittedPresetAssets::at(Path::new(ROOT).join("../sls-ui/presets/perpendicular-crossing"))
            .documented(
                "link.uma-los.timeline",
                30_000,
                &[100.0, -150.0, 1.5],
                &[100.0, 150.0, 1.5],
            ),
        "the committed perpendicular-crossing preset assets must equal a fresh regeneration"
    );
}

#[test]
fn generates_the_complete_move_away_preset_assets_through_the_generator_binary() {
    assert_eq!(
        GeneratorRun::with(vec![
            Path::new(ROOT)
                .join("../../docs/science/reference/scenario/evaluation.toml")
                .into_os_string()
        ])
        .snapshot(),
        CommittedPresetAssets::at(Path::new(ROOT).join("../sls-ui/presets/move-away")).documented(
            "link.uma-los.timeline",
            20_000,
            &[100.0, 0.0, 1.5],
            &[200.0, 0.0, 1.5]
        ),
        "the generator binary must write both committed move-away preset assets byte for byte"
    );
}

#[test]
fn rejects_an_invocation_without_an_output_directory() {
    assert_eq!(
        GeneratorRun::with(vec!["only-one-argument".into()]).usage_code(),
        Some(2),
        "a generator invocation without an output directory must exit with usage status"
    );
}
