//! Process-boundary checks of the offline `aestra plot` command: the real
//! executable renders a fixture Result through a Vega-Lite spec into a static
//! artifact, with no shared server running. The checks lock the plot's
//! observable semantics: one series per UE by default, unit-bearing axis
//! titles, composed filters, visible gaps for missing measurements, and a
//! byte-stable artifact across reruns.

use std::error::Error;
use std::path::Path;
use std::process::{Command, Output};

type Failure = Box<dyn Error>;

const JOB: &str = "1ad42c72-5b5e-4f4c-9c3d-2f0a1b2c3d4e";
const ABSENT_JOB: &str = "9f1b2c3d-4e5f-4a6b-8c9d-0e1f2a3b4c5d";

const RESULT: &str = concat!(
    "# provenance: {\"scenario\":\"fixture\",\"seed\":7}\r\n",
    "# configuration: {\"kind\":\"link.uma-los.timeline\"}\r\n",
    "tick [1],ue_id,propagation_horizontal_distance_m [m],snr_db [dB]\r\n",
    "0,ue_1,100,12.5\r\n",
    "1,ue_1,120,NaN\r\n",
    "2,ue_1,140,9.25\r\n",
);

const MULTI_UE_RESULT: &str = concat!(
    "# provenance: {\"scenario\":\"fixture\",\"seed\":7}\r\n",
    "# configuration: {\"kind\":\"link.uma-los.timeline\"}\r\n",
    "tick [1],ue_id,propagation_horizontal_distance_m [m],snr_db [dB]\r\n",
    "0,ue_1,100,12.5\r\n",
    "1,ue_1,120,10.5\r\n",
    "2,ue_1,140,9.25\r\n",
    "0,ue_2,100,8.0\r\n",
    "1,ue_2,120,9.75\r\n",
    "2,ue_2,140,7.5\r\n",
);

const SPEC: &str = r#"{
  "$schema": "https://vega.github.io/schema/vega-lite/v5.json",
  "data": { "url": "result.csv" },
  "mark": "line",
  "encoding": {
    "x": { "field": "propagation_horizontal_distance_m", "type": "quantitative" },
    "y": { "field": "snr_db", "type": "quantitative" }
  }
}"#;

const COMPOSED_FILTER_SPEC: &str = r#"{
  "$schema": "https://vega.github.io/schema/vega-lite/v5.json",
  "data": { "url": "result.csv" },
  "mark": "line",
  "encoding": {
    "x": { "field": "propagation_horizontal_distance_m", "type": "quantitative" },
    "y": { "field": "snr_db", "type": "quantitative" }
  },
  "transform": [
    { "filter": "datum.ue_id == 'ue_2' && datum.propagation_horizontal_distance_m >= 120 && datum.propagation_horizontal_distance_m <= 140" }
  ]
}"#;

const UNKNOWN_FIELD_SPEC: &str = r#"{
  "$schema": "https://vega.github.io/schema/vega-lite/v5.json",
  "data": { "url": "result.csv" },
  "mark": "line",
  "encoding": {
    "x": { "field": "propagation_horizontal_distance_m", "type": "quantitative" },
    "y": { "field": "snr_typo_db", "type": "quantitative" }
  }
}"#;

#[derive(Clone, Copy)]
struct PlotRun<'a> {
    job: &'a str,
    format: &'a str,
    spec: &'a str,
    result: &'a str,
}
impl<'a> PlotRun<'a> {
    fn new(job: &'a str, format: &'a str, spec: &'a str, result: &'a str) -> Self {
        Self {
            job,
            format,
            spec,
            result,
        }
    }
    /// An owned project directory holding the fixture Result and spec.
    fn project(&self) -> Result<tempfile::TempDir, Failure> {
        let project = tempfile::Builder::new()
            .prefix("aestra plot project ")
            .tempdir()?;
        let jobs = project.path().join(".aestra/jobs");
        std::fs::create_dir_all(&jobs)?;
        std::fs::write(jobs.join(format!("{JOB}.csv")), self.result)?;
        std::fs::write(project.path().join("plot.vl.json"), self.spec)?;
        Ok(project)
    }
    /// Launch the real executable against the fixture project.
    fn plot(&self, project: &Path, output: &str) -> Result<Output, Failure> {
        Ok(Command::new(env!("CARGO_BIN_EXE_aestra"))
            .arg("plot")
            .arg(self.job)
            .arg(project.join("plot.vl.json"))
            .arg("--project")
            .arg(project)
            .arg("--format")
            .arg(self.format)
            .arg("--output")
            .arg(project.join(output))
            .output()?)
    }
    /// The artifact bytes of one successful plot.
    fn artifact(&self) -> Result<Vec<u8>, Failure> {
        let project = self.project()?;
        let produced = self.plot(project.path(), "plot.out")?;
        if !produced.status.success() {
            return Err(format!(
                "aestra plot failed: {}",
                String::from_utf8_lossy(&produced.stderr)
            )
            .into());
        }
        Ok(std::fs::read(project.path().join("plot.out"))?)
    }
    /// The exit code of one plot attempt, successful or not.
    fn exit_code(&self) -> Result<Option<i32>, Failure> {
        let project = self.project()?;
        Ok(self.plot(project.path(), "plot.out")?.status.code())
    }
    /// The exit code of one plot launched from a nested working directory
    /// inside the project, without any explicit project flag, so the project
    /// store must be discovered by walking up.
    fn discovered_exit_code(&self) -> Result<Option<i32>, Failure> {
        let project = self.project()?;
        let nested = project.path().join("a/b");
        std::fs::create_dir_all(&nested)?;
        Ok(Command::new(env!("CARGO_BIN_EXE_aestra"))
            .arg("plot")
            .arg(self.job)
            .arg(project.path().join("plot.vl.json"))
            .arg("--format")
            .arg(self.format)
            .arg("--output")
            .arg(project.path().join("plot.out"))
            .current_dir(&nested)
            .output()?
            .status
            .code())
    }
    /// The artifact bytes of two plots of the same Result and spec.
    fn reruns(&self) -> Result<(Vec<u8>, Vec<u8>), Failure> {
        let project = self.project()?;
        let first = self.plot(project.path(), "first.out")?;
        let second = self.plot(project.path(), "second.out")?;
        if !first.status.success() || !second.status.success() {
            return Err("aestra plot failed on a rerun of the same Result and spec".into());
        }
        Ok((
            std::fs::read(project.path().join("first.out"))?,
            std::fs::read(project.path().join("second.out"))?,
        ))
    }
    /// The SVG artifact text of one plot, however the run is configured.
    fn svg(&self) -> Result<String, Failure> {
        let svg = Self {
            format: "svg",
            ..*self
        };
        Ok(String::from_utf8(svg.artifact()?)?)
    }
    /// The `d` path data of every line mark in the plotted SVG artifact.
    fn line_marks(&self) -> Result<Vec<String>, Failure> {
        let needle = "aria-roledescription=\"line mark\" d=\"";
        let svg = self.svg()?;
        Ok(svg
            .match_indices(needle)
            .map(|(index, _)| {
                let path = &svg[index + needle.len()..];
                path[..path.find('"').expect("a closed path attribute")].to_owned()
            })
            .collect())
    }
    /// The drawn segment count of every line mark in the plotted SVG artifact:
    /// one fewer than the mark's point count, so a narrowed plot draws fewer.
    fn line_segment_counts(&self) -> Result<Vec<usize>, Failure> {
        Ok(self
            .line_marks()?
            .iter()
            .map(|path| path.matches('L').count())
            .collect())
    }
}

#[test]
fn writes_an_openable_png_artifact() {
    assert_eq!(
        PlotRun::new(JOB, "png", SPEC, RESULT)
            .artifact()
            .expect("plot the fixture result")[..8]
            .to_vec(),
        b"\x89PNG\r\n\x1a\n".to_vec(),
        "the plot command must write a real PNG artifact"
    );
}

#[test]
fn writes_an_openable_svg_artifact() {
    let artifact = PlotRun::new(JOB, "svg", SPEC, RESULT)
        .artifact()
        .expect("plot the fixture result");
    assert!(
        String::from_utf8(artifact)
            .expect("the SVG artifact must be UTF-8 text")
            .contains("<svg"),
        "the plot command must write a real SVG artifact"
    );
}

#[test]
fn reproduces_the_same_artifact_when_rerun() {
    let (first, second) = PlotRun::new(JOB, "png", SPEC, RESULT)
        .reruns()
        .expect("plot the fixture result twice");
    assert_eq!(
        first, second,
        "re-running the same Result and spec must reproduce the same artifact"
    );
}

#[test]
fn rejects_a_spec_referencing_an_unknown_field() {
    assert_eq!(
        PlotRun::new(JOB, "png", UNKNOWN_FIELD_SPEC, RESULT)
            .exit_code()
            .expect("run the plot command"),
        Some(1),
        "a spec referencing a field the Result does not carry must fail loudly"
    );
}

#[test]
fn rejects_a_job_without_a_result() {
    assert_eq!(
        PlotRun::new(ABSENT_JOB, "png", SPEC, RESULT)
            .exit_code()
            .expect("run the plot command"),
        Some(1),
        "a job id with no Result in the project store must fail loudly"
    );
}

#[test]
fn discovers_the_project_above_the_working_directory() {
    assert_eq!(
        PlotRun::new(JOB, "svg", SPEC, RESULT)
            .discovered_exit_code()
            .expect("plot from a nested directory"),
        Some(0),
        "a flag-less plot must discover the project store above the working directory"
    );
}

#[test]
fn plots_one_series_per_ue_by_default() {
    assert_eq!(
        PlotRun::new(JOB, "svg", SPEC, MULTI_UE_RESULT)
            .line_marks()
            .expect("plot the multi-UE fixture")
            .len(),
        2,
        "a multi-UE Result must draw one series per UE without author grouping"
    );
}

#[test]
fn plots_a_single_series_for_a_single_ue_result() {
    assert_eq!(
        PlotRun::new(JOB, "svg", SPEC, RESULT)
            .line_marks()
            .expect("plot the single-UE fixture")
            .len(),
        1,
        "a single-UE Result must draw exactly one series"
    );
}

#[test]
fn titles_axes_with_the_fields_physical_units() {
    assert_eq!(
        PlotRun::new(JOB, "svg", SPEC, RESULT)
            .svg()
            .expect("plot the fixture result")
            .matches("aria-label=\"X-axis titled 'propagation_horizontal_distance_m [m]'")
            .count(),
        1,
        "the x-axis title must carry the field's physical unit"
    );
}

#[test]
fn narrows_rows_with_composed_ue_and_range_filters() {
    assert_eq!(
        PlotRun::new(JOB, "svg", COMPOSED_FILTER_SPEC, MULTI_UE_RESULT)
            .line_segment_counts()
            .expect("plot the filtered fixture"),
        vec![1],
        "the composed `ue_id` and distance-range filter must leave exactly ue_2's two in-range points as one two-point line"
    );
}

#[test]
fn renders_a_missing_measurement_as_a_gap() {
    assert_eq!(
        PlotRun::new(JOB, "svg", SPEC, RESULT)
            .line_marks()
            .expect("plot the fixture with a missing measurement")
            .first()
            .expect("one series")
            .matches('M')
            .count(),
        2,
        "a missing measurement must break the line into two segments, not interpolate"
    );
}
