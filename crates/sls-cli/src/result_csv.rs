//! Reading one job-owned timeline CSV result from the project storage.
//!
//! Results are no longer served over HTTP (ADR 0002): the first-party monitor
//! and submission render a completed timeline from its self-describing CSV file.

use serde_json::{Value, json};
use sls_server::Failure;
use std::path::PathBuf;

/// One decoded job-owned timeline CSV: header cells and one flat record per tick.
pub(crate) struct TimelineCsv {
    path: PathBuf,
}

impl TimelineCsv {
    /// Bind the CSV path without reading it.
    pub(crate) fn new(path: PathBuf) -> Self {
        Self { path }
    }
    /// The per-tick rows re-nested into the historical timeline row shape used
    /// by the rendering tables.
    pub(crate) fn rows(&self) -> Result<Value, Failure> {
        let text = std::fs::read_to_string(&self.path)?;
        let mut lines = text.split("\r\n").filter(|line| !line.is_empty());
        let header_line = loop {
            let line = lines.next().ok_or("timeline CSV header missing")?;
            if !line.starts_with("# ") {
                break line;
            }
        };
        let header = header_line
            .split(',')
            .map(|name| name.to_owned())
            .collect::<Vec<_>>();
        let mut rows = Vec::new();
        for line in lines {
            let record = line.split(',').collect::<Vec<_>>();
            if record.len() != header.len() {
                return Err("timeline CSV row width differs from its header".into());
            }
            let cells: serde_json::Map<String, Value> = header
                .iter()
                .zip(record)
                .map(|(name, field)| {
                    let key = name
                        .split_once(" [")
                        .map_or(name.as_str(), |(key, _)| key)
                        .to_owned();
                    let value = field
                        .parse::<f64>()
                        .map_or_else(|_| json!(field), |number| json!(number));
                    (key, value)
                })
                .collect();
            rows.push(TimelineCells::new(&cells).nested()?);
        }
        Ok(Value::Array(rows))
    }
}

/// One flat per-tick record of the timeline CSV, bound for re-nesting.
struct TimelineCells<'a> {
    cells: &'a serde_json::Map<String, Value>,
}

impl<'a> TimelineCells<'a> {
    /// Bind the parsed cells without validating them.
    fn new(cells: &'a serde_json::Map<String, Value>) -> Self {
        Self { cells }
    }
    /// Re-nest these cells into the historical per-tick row shape.
    ///
    /// The bandwidth and noise conventions are not CSV columns: they are the
    /// fixed conventions of the `uma-los-timeline-v1` model revision named in
    /// the run's provenance, re-attached here so the historical rendering keeps
    /// working.
    fn nested(&self) -> Result<Value, Failure> {
        let number = |key: &str| -> Result<f64, Failure> {
            self.cells
                .get(key)
                .and_then(Value::as_f64)
                .ok_or_else(|| format!("timeline CSV {key} missing").into())
        };
        let vector = |key: &str| -> Result<Value, Failure> {
            Ok(json!([
                number(&format!("{key}_x"))?,
                number(&format!("{key}_y"))?,
                number(&format!("{key}_z"))?
            ]))
        };
        let orientation = |key: &str| -> Result<Value, Failure> {
            Ok(json!({
                "bearing_deg": number(&format!("{key}_bearing_deg"))?,
                "downtilt_deg": number(&format!("{key}_downtilt_deg"))?,
                "slant_deg": number(&format!("{key}_slant_deg"))?,
            }))
        };
        let endpoint = |key: &str| -> Result<Value, Failure> {
            Ok(json!({
                "element_gain_dbi": number(&format!("{key}_element_gain_dbi"))?,
                "array_power_gain_linear": number(&format!("{key}_array_power_gain_linear"))?,
                "total_gain_dbi": number(&format!("{key}_total_gain_dbi"))?,
            }))
        };
        let tick = number("tick")?;
        if !tick.is_finite() || tick < 0.0 || tick.fract() != 0.0 || tick >= 2f64.powi(64) {
            return Err("timeline CSV tick is not a nonnegative integer".into());
        }
        let tick =
            u64::try_from(tick as i128).map_err(|cause| -> Failure { cause.to_string().into() })?;
        let branch = self
            .cells
            .get("propagation_branch")
            .cloned()
            .ok_or("timeline CSV propagation_branch missing")?;
        Ok(json!({
            "tick": tick,
            "t_s": number("t_s")?,
            "gnb_position_m": vector("gnb_position_m")?,
            "ue_position_m": vector("ue_position_m")?,
            "gnb_orientation": orientation("gnb_orientation")?,
            "ue_orientation": orientation("ue_orientation")?,
            "gnb": endpoint("gnb")?,
            "ue": endpoint("ue")?,
            "propagation": {
                "path_loss_db": number("propagation_path_loss_db")?,
                "horizontal_distance_m": number("propagation_horizontal_distance_m")?,
                "spatial_distance_m": number("propagation_spatial_distance_m")?,
                "breakpoint_m": number("propagation_breakpoint_m")?,
                "branch": branch,
            },
            "received_signal_w": number("received_signal_w")?,
            "received_signal_dbm": number("received_signal_dbm")?,
            "noise_w": number("noise_w")?,
            "noise_dbm": number("noise_dbm")?,
            "snr_db": number("snr_db")?,
            "signal_integration_bandwidth_hz": number("signal_integration_bandwidth_hz")?,
            "noise_equivalent_bandwidth_hz": number("noise_equivalent_bandwidth_hz")?,
            "bandwidth_convention": "matched-rectangular-channel-v1",
            "noise_convention": "source-plus-fixed-receiver-temperature-v1",
        }))
    }
}
