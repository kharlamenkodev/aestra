//! The offline plot command's rendering path: one job's Result becomes a
//! static PNG or SVG through the `vl-convert` renderer, invoked as a
//! subprocess outside the numerical engine and the server.
//!
//! The Result is read out-of-band from the project store by immutable job id;
//! its provenance travels in the CSV's own metadata section, so a saved spec
//! re-run against the same job resolves the same CSV and reproduces the same
//! plot. The spec file never embeds rows: the bound rows join the renderer
//! input only in a temporary file that never outlives the render. No shared
//! server is started or contacted.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};
use uuid::Uuid;

use super::bind::{bind_rows, bind_spec};
use super::catalog::field_catalog;
use crate::Failure;
use crate::result_writer::{self, CsvResult};

/// The static image format one plot renders to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PlotFormat {
    /// A raster PNG image.
    Png,
    /// A vector SVG image.
    Svg,
}
impl PlotFormat {
    /// The vl-convert conversion subcommand producing this format.
    fn conversion(&self) -> &'static str {
        match self {
            Self::Png => "vl2png",
            Self::Svg => "vl2svg",
        }
    }
}

/// Offline plotting behavior: one job's Result rendered through a spec.
pub trait Plot {
    /// Produce the static plot artifact, failing loudly on any boundary fault.
    fn render(&self) -> Result<(), Failure>;
}

/// One offline plot: a job's Result in a project store, a Vega-Lite spec,
/// and the requested static artifact.
pub struct OfflinePlot<'a> {
    project: &'a Path,
    job: &'a str,
    spec: &'a Path,
    format: PlotFormat,
    output: &'a Path,
}
impl<'a> OfflinePlot<'a> {
    /// Bind the plot's inputs without touching the filesystem or the renderer.
    pub fn new(
        project: &'a Path,
        job: &'a str,
        spec: &'a Path,
        format: PlotFormat,
        output: &'a Path,
    ) -> Self {
        Self {
            project,
            job,
            spec,
            format,
            output,
        }
    }
    /// The job-owned CSV path in the project store, resolved by immutable id.
    fn csv(&self) -> Result<PathBuf, Failure> {
        let id = Uuid::parse_str(self.job)
            .map_err(|_| format!("job id `{}` is not a valid UUID", self.job))?;
        Ok(self.project.join(".aestra/jobs").join(format!("{id}.csv")))
    }
    /// The job-owned Result, read out-of-band exactly as the milestone tests do.
    fn result(&self) -> Result<CsvResult, Failure> {
        let path = self.csv()?;
        result_writer::read(&path).map_err(|cause| {
            format!(
                "cannot read the result of job {} at {}: {cause}",
                self.job,
                path.display()
            )
            .into()
        })
    }
    /// The parsed Vega-Lite spec document, with its path on failure.
    fn document(&self) -> Result<Value, Failure> {
        let text = std::fs::read_to_string(self.spec).map_err(|cause| {
            format!(
                "cannot read the plot spec at {}: {cause}",
                self.spec.display()
            )
        })?;
        serde_json::from_str(&text).map_err(|cause| {
            format!(
                "the plot spec at {} is not valid JSON: {cause}",
                self.spec.display()
            )
            .into()
        })
    }
}
impl Plot for OfflinePlot<'_> {
    fn render(&self) -> Result<(), Failure> {
        let result = self.result()?;
        let catalog = field_catalog(&result.header)?;
        let bound = bind_spec(&self.document()?, &catalog, &result.rows)?;
        let rows = bind_rows(&result.rows, &catalog)?;
        let mut input = bound.spec;
        input
            .as_object_mut()
            .ok_or("the bound plot spec is not a JSON object")?
            .insert("data".to_owned(), json!({ "values": rows }));
        VlConvert::new(self.format).render(&input, self.output)
    }
}

/// The `vl-convert` renderer invoked as a subprocess: the non-Rust tool
/// dependency, never linked into the engine or the server.
struct VlConvert {
    format: PlotFormat,
}
impl VlConvert {
    fn new(format: PlotFormat) -> Self {
        Self { format }
    }
    /// Render the bound spec through a temporary input file, so the saved
    /// spec on disk never carries embedded rows.
    fn render(&self, input: &Value, output: &Path) -> Result<(), Failure> {
        let mut staging = tempfile::Builder::new()
            .prefix("aestra plot ")
            .suffix(".vl.json")
            .tempfile()?;
        serde_json::to_writer(&mut staging, input)?;
        let produced = Command::new("vl-convert")
            .arg(self.format.conversion())
            .arg("--input")
            .arg(staging.path())
            .arg("--output")
            .arg(output)
            .output()
            .map_err(|cause| format!("the vl-convert renderer could not be started: {cause}"))?;
        if !produced.status.success() {
            return Err(format!(
                "vl-convert failed ({}): {}",
                produced.status,
                String::from_utf8_lossy(&produced.stderr)
            )
            .into());
        }
        Ok(())
    }
}
