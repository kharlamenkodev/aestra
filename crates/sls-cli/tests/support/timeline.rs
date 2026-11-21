use super::{Launch, Observation, OwnedProcess, Process, ProcessResult};
use serde_json::{Value, json};
use sls_server::Failure;
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

const SCENARIO: &str = "schema_version = 1\nkind = \"link.uma-los.timeline\"\ncarrier_hz = 3.5e9\n\n[model]\nid = \"uma-los-link-budget\"\n\n[nodes.gnb]\nposition_m = [0, 0, 25]\n\n[nodes.gnb.orientation]\nbearing_deg = 0\ndowntilt_deg = 0\nslant_deg = 0\n\n[nodes.gnb.panel]\nrows = 4\ncolumns = 4\nhorizontal_spacing_wavelengths = 0.5\nvertical_spacing_wavelengths = 0.5\n\n[nodes.ue.panel]\nrows = 1\ncolumns = 1\nhorizontal_spacing_wavelengths = 0.5\nvertical_spacing_wavelengths = 0.5\n\n[[ticks]]\n[ticks.ue]\nposition_m = [100, 0, 1.5]\n\n[ticks.ue.orientation]\nbearing_deg = 180\ndowntilt_deg = 0\nslant_deg = 0\n\n[[ticks]]\n[ticks.ue]\nposition_m = [100.005, 0, 1.5]\n\n[ticks.ue.orientation]\nbearing_deg = 180\ndowntilt_deg = 0\nslant_deg = 0\n";

pub(super) struct TimelineWorkflow<'a> {
    runtime: &'a Path,
    project: &'a Path,
    monitor: &'a OwnedProcess,
}
impl<'a> TimelineWorkflow<'a> {
    pub(super) fn new(runtime: &'a Path, project: &'a Path, monitor: &'a OwnedProcess) -> Self {
        Self {
            runtime,
            project,
            monitor,
        }
    }
    fn frame(&self, command: &[u8], marker: &str) -> Result<String, Failure> {
        (&self.monitor.stdin).write_all(command)?;
        let deadline = Instant::now() + Duration::from_secs(2);
        loop {
            let frame = self.monitor.view()?;
            if frame.contains(marker) {
                return Ok(frame);
            }
            if Instant::now() >= deadline {
                return Err(format!("expected {marker}, observed {frame}").into());
            }
        }
    }
}
impl Observation for TimelineWorkflow<'_> {
    fn observe(&self) -> Result<Value, Failure> {
        std::fs::write(self.project.join("timeline.toml"), SCENARIO)?;
        let process = Process::new(
            self.runtime,
            self.project,
            &["run", "--config", "timeline.toml"],
        )
        .launch()?;
        let status = process.exit()?;
        if status != 0 {
            return Err(format!("timeline CLI expected exit 0, observed {status}").into());
        }
        let mut output = String::new();
        loop {
            match process.output.recv_timeout(Duration::from_secs(30)) {
                Ok(line) => output.push_str(&line?),
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
                Err(error) => return Err(error.into()),
            }
        }
        let result: Value = serde_json::from_str(&output)?;
        let rows = result["observation"]["rows"]
            .as_array()
            .ok_or("timeline rows missing")?;
        let finite = rows
            .iter()
            .all(|row| row["snr_db"].as_f64().is_some_and(f64::is_finite));
        let view = self.frame(b"r\n", "TICK 1")?;
        let first = view.find("TICK 0");
        let second = view.find("TICK 1");
        let ordered = first.is_some() && second.is_some() && first < second;
        let stored = std::fs::read_dir(self.project.join(".sls/jobs"))?
            .flatten()
            .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "ticks"))
            .count();
        self.monitor.close()?;
        Ok(json!({
            "exit": status,
            "ticks": rows.len(),
            "finite": finite,
            "ordered": ordered,
            "stored": stored,
        }))
    }
}
