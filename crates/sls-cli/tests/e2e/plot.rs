//! Process-boundary checks of the offline `sls plot` command: the real
//! executable renders a fixture Result through a Vega-Lite spec into a static
//! artifact, with no shared server running.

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

const SPEC: &str = r#"{
  "$schema": "https://vega.github.io/schema/vega-lite/v5.json",
  "data": { "url": "result.csv" },
  "mark": "line",
  "encoding": {
    "x": { "field": "propagation_horizontal_distance_m", "type": "quantitative" },
    "y": { "field": "snr_db", "type": "quantitative" }
  }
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

struct PlotRun<'a> {
    job: &'a str,
    format: &'a str,
    spec: &'a str,
}
impl<'a> PlotRun<'a> {
    fn new(job: &'a str, format: &'a str, spec: &'a str) -> Self {
        Self { job, format, spec }
    }
    /// An owned project directory holding the fixture Result and spec.
    fn project(&self) -> Result<tempfile::TempDir, Failure> {
        let project = tempfile::Builder::new()
            .prefix("sls plot project ")
            .tempdir()?;
        let jobs = project.path().join(".sls/jobs");
        std::fs::create_dir_all(&jobs)?;
        std::fs::write(jobs.join(format!("{JOB}.csv")), RESULT)?;
        std::fs::write(project.path().join("plot.vl.json"), self.spec)?;
        Ok(project)
    }
    /// Launch the real executable against the fixture project.
    fn plot(&self, project: &Path, output: &str) -> Result<Output, Failure> {
        Ok(Command::new(env!("CARGO_BIN_EXE_sls"))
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
                "sls plot failed: {}",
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
    /// The artifact bytes of two plots of the same Result and spec.
    fn reruns(&self) -> Result<(Vec<u8>, Vec<u8>), Failure> {
        let project = self.project()?;
        let first = self.plot(project.path(), "first.out")?;
        let second = self.plot(project.path(), "second.out")?;
        if !first.status.success() || !second.status.success() {
            return Err("sls plot failed on a rerun of the same Result and spec".into());
        }
        Ok((
            std::fs::read(project.path().join("first.out"))?,
            std::fs::read(project.path().join("second.out"))?,
        ))
    }
}

#[test]
fn writes_an_openable_png_artifact() {
    assert_eq!(
        PlotRun::new(JOB, "png", SPEC)
            .artifact()
            .expect("plot the fixture result")[..8]
            .to_vec(),
        b"\x89PNG\r\n\x1a\n".to_vec(),
        "the plot command must write a real PNG artifact"
    );
}

#[test]
fn writes_an_openable_svg_artifact() {
    let artifact = PlotRun::new(JOB, "svg", SPEC)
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
    let (first, second) = PlotRun::new(JOB, "png", SPEC)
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
        PlotRun::new(JOB, "png", UNKNOWN_FIELD_SPEC)
            .exit_code()
            .expect("run the plot command"),
        Some(1),
        "a spec referencing a field the Result does not carry must fail loudly"
    );
}

#[test]
fn rejects_a_job_without_a_result() {
    assert_eq!(
        PlotRun::new(ABSENT_JOB, "png", SPEC)
            .exit_code()
            .expect("run the plot command"),
        Some(1),
        "a job id with no Result in the project store must fail loudly"
    );
}
