use super::{
    ExpectedObservations, NodeLimits, ObservationBudget, Orientation, SlotTime, TickSeconds,
    TimelineEvaluation, TimelineInput, TimelineWorkload,
};
use crate::result_writer::CsvResultWriter;
use crate::workload::array::{BudgetInput, BudgetWorkload};
use crate::workload::{
    Evaluation, JobErrorContext, ScalarObservation, ScenarioContextReport, ScenarioParsing,
};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

struct Permit;
impl crate::EvaluationProgress for Permit {
    fn checkpoint(&self, _: u64) -> Result<bool, crate::Failure> {
        Ok(true)
    }
}

/// In-memory tick frames, cloned one at a time: the test double standing in
/// for a parsed scenario as a tick-frame source.
struct MemoryTicks<'a> {
    frames: &'a [Value],
}
impl<'a> MemoryTicks<'a> {
    /// Bind the frames without cloning them.
    fn new(frames: &'a [Value]) -> Self {
        Self { frames }
    }
}
impl super::TickFrames for MemoryTicks<'_> {
    fn frames(
        &self,
    ) -> Result<Box<dyn Iterator<Item = Result<Value, crate::Failure>> + '_>, crate::Failure> {
        Ok(Box::new(self.frames.iter().cloned().map(Ok)))
    }
    fn frame_failure(&self, cause: crate::Failure) -> super::EvaluationFailure {
        super::EvaluationFailure::Frames(cause)
    }
}
struct CancelAt {
    limit: u64,
}
impl CancelAt {
    fn new(limit: u64) -> Self {
        Self { limit }
    }
}
impl crate::EvaluationProgress for CancelAt {
    fn checkpoint(&self, completed: u64) -> Result<bool, crate::Failure> {
        Ok(completed < self.limit)
    }
}
struct Trace {
    sender: std::sync::mpsc::Sender<u64>,
}
impl Trace {
    fn new(sender: std::sync::mpsc::Sender<u64>) -> Self {
        Self { sender }
    }
}
impl crate::EvaluationProgress for Trace {
    fn checkpoint(&self, completed: u64) -> Result<bool, crate::Failure> {
        self.sender.send(completed)?;
        Ok(true)
    }
}
/// One decoded CSV result file: the unit-bearing header and the row records.
struct CsvObservation {
    header: Vec<String>,
    rows: Vec<Value>,
}
impl CsvObservation {
    /// Decode the file, reporting a malformed table as an observation error.
    fn read(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|cause| cause.to_string())?;
        let mut lines = text.split("\r\n").filter(|line| !line.is_empty());
        let header_line = loop {
            match lines.next() {
                Some(line) if line.starts_with("# ") => {}
                Some(line) => break line,
                None => return Err("CSV result header missing".to_owned()),
            }
        };
        let header = header_line
            .split(',')
            .map(|name| name.to_owned())
            .collect::<Vec<_>>();
        let mut rows = Vec::new();
        for line in lines {
            let record = line.split(',').map(str::to_owned).collect::<Vec<_>>();
            if record.len() != header.len() {
                return Err("CSV row width differs from its header".to_owned());
            }
            rows.push(Value::Object(
                header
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
                    .collect(),
            ));
        }
        Ok(Self { header, rows })
    }
}

struct Stored {
    _space: tempfile::TempDir,
    csv: PathBuf,
}
struct Scenario {
    configuration: Value,
    ticks: Value,
}
impl Scenario {
    fn valid() -> Self {
        Self {
            configuration: json!({
                "schema_version":3,
                "carrier_hz":3.5e9,
                "model":{"id":"uma-los-link-budget"},
                "phy":{
                    "downlink":{"channel":"pdsch","mcs":3,"tbs_bits":1024,"seed":42,
                        "bitrate_bps":1000.0},
                    "uplink":{"channel":"pusch","mcs":3,"tbs_bits":1024,"seed":42,
                        "bitrate_bps":1000.0}},
                "nodes":{
                    "gnb":{"panel":{"rows":4,"columns":4,"horizontal_spacing_wavelengths":0.5,
                            "vertical_spacing_wavelengths":0.5}},
                    "ue":{"panel":{"rows":1,"columns":1,"horizontal_spacing_wavelengths":0.5,
                            "vertical_spacing_wavelengths":0.5}}}}),
            ticks: Scenario::verbatim_ticks(),
        }
    }
    fn decoded(&self) -> TimelineInput {
        serde_json::from_value(self.configuration.clone()).expect("valid scenario wire")
    }
    /// Decode the configuration expecting rejection, reporting the message.
    fn decoded_err(&self) -> Result<String, String> {
        match serde_json::from_value::<TimelineInput>(self.configuration.clone()) {
            Ok(_) => Ok(String::new()),
            Err(cause) => Err(cause.to_string()),
        }
    }
    fn moving() -> Self {
        let mut scenario = Self::valid();
        scenario.ticks[1]["ue"]["position_m"] = json!([200, 0, 1.5]);
        scenario
    }
    /// One gNB plus the named UEs with per-tick positions, identity gNB
    /// poses and UE poses oriented at bearing 180 like the reference budget.
    fn roster(ue_positions: &[(&str, Vec<Value>)]) -> Self {
        let identity = json!({"bearing_deg":0.0,"downtilt_deg":0.0,"slant_deg":0.0});
        let ue_face = json!({"bearing_deg":180.0,"downtilt_deg":0.0,"slant_deg":0.0});
        let gnb = json!({"position_m":[0.0,0.0,25.0],"orientation":identity});
        let mut nodes = serde_json::Map::new();
        nodes.insert(
            "gnb".to_owned(),
            json!({"panel":{"rows":4,"columns":4,
            "horizontal_spacing_wavelengths":0.5,"vertical_spacing_wavelengths":0.5}}),
        );
        for (id, _) in ue_positions {
            nodes.insert(
                (*id).to_owned(),
                json!({"panel":{"rows":1,"columns":1,
                "horizontal_spacing_wavelengths":0.5,"vertical_spacing_wavelengths":0.5}}),
            );
        }
        let positions = ue_positions
            .iter()
            .map(|(_, positions)| positions.len())
            .max()
            .expect("at least one UE position");
        let mut ticks = Vec::new();
        for tick in 0..positions {
            let mut frame = serde_json::Map::new();
            frame.insert("gnb".to_owned(), gnb.clone());
            for (id, positions) in ue_positions {
                frame.insert(
                    (*id).to_owned(),
                    json!({
                    "position_m": positions[tick], "orientation": ue_face}),
                );
            }
            ticks.push(Value::Object(frame));
        }
        Self {
            configuration: json!({
                "schema_version":3,
                "carrier_hz":3.5e9,
                "model":{"id":"uma-los-link-budget"},
                "phy":{
                    "downlink":{"channel":"pdsch","mcs":3,"tbs_bits":1024,"seed":42,
                        "bitrate_bps":1000.0},
                    "uplink":{"channel":"pusch","mcs":3,"tbs_bits":1024,"seed":42,
                        "bitrate_bps":1000.0}},
                "nodes": Value::Object(nodes)}),
            ticks: json!(ticks),
        }
    }
    /// Two UEs: `ue_1` moves like the single-UE fixture, `ue_2` stays at
    /// [150,100,1.5], both with distinct geometry.
    fn two_ue_pair() -> Self {
        Self::roster(&[
            (
                "ue_1",
                vec![json!([100.0, 0.0, 1.5]), json!([100.005, 0.0, 1.5])],
            ),
            (
                "ue_2",
                vec![json!([150.0, 100.0, 1.5]), json!([150.0, 100.0, 1.5])],
            ),
        ])
    }
    fn panel_less() -> Self {
        let mut scenario = Self::valid();
        for node in ["gnb", "ue"] {
            scenario.configuration["nodes"][node]
                .as_object_mut()
                .expect("node object")
                .remove("panel");
        }
        scenario
    }
    fn stored(&self) -> Stored {
        let space = match std::env::var_os("AESTRA_TEST_RUNTIME_ROOT") {
            Some(root) => tempfile::tempdir_in(root).expect("owned store space"),
            None => tempfile::tempdir().expect("owned store space"),
        };
        let csv = space.path().join("scenario.csv");
        Stored { _space: space, csv }
    }
    fn configuration(&self) -> Value {
        TimelineWorkload::new(&self.decoded())
            .resolved()
            .expect("resolve the fixture scenario")
    }
    /// The UE identities of this scenario's roster in lexicographic order.
    fn ue_ids(&self) -> Vec<String> {
        self.decoded()
            .nodes
            .keys()
            .filter(|name| *name != "gnb")
            .cloned()
            .collect()
    }
    /// The number of authored tick frames of this scenario.
    fn tick_count(&self) -> usize {
        self.ticks.as_array().expect("fixture frames").len()
    }
    /// The frozen admitted snapshot of this scenario: the resolved
    /// configuration plus the server-recorded tick and UE counts, exactly as
    /// the evaluation receives it from an admitted job record.
    fn admitted_configuration(&self) -> Value {
        let mut configuration = self.configuration();
        configuration["tick_count"] =
            json!(self.ticks.as_array().expect("fixture frames").len() as u64);
        configuration["ue_count"] = json!(
            self.decoded()
                .nodes
                .keys()
                .filter(|name| *name != "gnb")
                .count() as u64
        );
        configuration
    }
    fn provenance(&self) -> Value {
        TimelineWorkload::new(&self.decoded())
            .provenance()
            .expect("the fixture provenance")
    }
    /// Observe the CSV result rows one tick source produces for this scenario.
    fn rows_via(&self, stored: &Stored, ticks: &dyn crate::workload::TickFrames) -> Vec<Value> {
        let writer = CsvResultWriter;
        match TimelineWorkload::new(&self.decoded()).controlled(
            &super::TimelineExecution::new(
                "fixture-scenario",
                &writer,
                &stored.csv,
                &self.provenance(),
                &self.admitted_configuration(),
            ),
            ticks,
            &Permit,
        ) {
            Ok(crate::EvaluationOutcome::Complete(_summary)) => {
                CsvObservation::read(&stored.csv)
                    .expect("decode the CSV result")
                    .rows
            }
            _ => panic!("a permitted timeline must complete"),
        }
    }
    fn rows(&self) -> Vec<Value> {
        let stored = self.stored();
        let frames = MemoryTicks::new(self.ticks.as_array().expect("fixture frames"));
        self.rows_via(&stored, &frames)
    }
    fn verdict(&self, progress: &dyn crate::EvaluationProgress) -> &'static str {
        let stored = self.stored();
        let frames = MemoryTicks::new(self.ticks.as_array().expect("fixture frames"));
        let writer = CsvResultWriter;
        match TimelineWorkload::new(&self.decoded()).controlled(
            &super::TimelineExecution::new(
                "fixture-scenario",
                &writer,
                &stored.csv,
                &self.provenance(),
                &self.admitted_configuration(),
            ),
            &frames,
            progress,
        ) {
            Ok(crate::EvaluationOutcome::Complete(_)) => "complete",
            Ok(crate::EvaluationOutcome::Cancelled) => "cancelled",
            Err(_) => "failed",
        }
    }
    /// The evaluation failure of the bound scenario observed against the
    /// given owned stored result space.
    fn failure_at(&self, stored: &Stored) -> crate::workload::EvaluationFailure {
        let frames = MemoryTicks::new(self.ticks.as_array().expect("fixture frames"));
        let writer = CsvResultWriter;
        TimelineWorkload::new(&self.decoded())
            .controlled(
                &super::TimelineExecution::new(
                    "fixture-scenario",
                    &writer,
                    &stored.csv,
                    &self.provenance(),
                    &self.admitted_configuration(),
                ),
                &frames,
                &Permit,
            )
            .expect_err("the bound scenario must fail its evaluation")
    }
    /// The evaluation failure of the bound scenario in its own stored space.
    fn failure(&self) -> crate::workload::EvaluationFailure {
        let stored = self.stored();
        self.failure_at(&stored)
    }
    /// The persisted-style error context of this scenario's failure.
    fn failure_context(&self) -> Value {
        match self.failure() {
            crate::workload::EvaluationFailure::Scenario(error) => {
                JobErrorContext.observation(&error)
            }
            other => panic!("the failure must stay a typed scenario error; observed {other}"),
        }
    }
    fn budget(&self, tick: usize) -> Value {
        self.budget_for(tick, "ue")
    }
    /// The accepted scalar budget observation for one UE pose of one tick:
    /// the standalone equivalent of that UE's timeline observation.
    fn budget_for(&self, tick: usize, ue_id: &str) -> Value {
        let position = self.ticks[tick][ue_id]["position_m"].clone();
        let input = serde_json::from_value::<BudgetInput>(json!({
            "schema_version":1,"model":{"id":"uma-los-link-budget"},"carrier_hz":3.5e9,
            "gnb":{"position_m":[0,0,25]},
            "ue":{"position_m":position,
                "orientation":{"bearing_deg":180,"downtilt_deg":0,"slant_deg":0}}}))
        .expect("independent budget wire");
        BudgetWorkload::new(&input)
            .observation()
            .expect("independent budget observation")
    }
    /// The completed evaluation summary one progress contract observes.
    fn summary(&self) -> Value {
        self.summary_via(&Permit)
    }
    /// The completed evaluation summary the bound progress contract observes.
    fn summary_via(&self, progress: &dyn crate::EvaluationProgress) -> Value {
        let stored = self.stored();
        let frames = MemoryTicks::new(self.ticks.as_array().expect("fixture frames"));
        let writer = CsvResultWriter;
        match TimelineWorkload::new(&self.decoded()).controlled(
            &super::TimelineExecution::new(
                "fixture-scenario",
                &writer,
                &stored.csv,
                &self.provenance(),
                &self.admitted_configuration(),
            ),
            &frames,
            progress,
        ) {
            Ok(crate::EvaluationOutcome::Complete(summary)) => summary,
            other => panic!("a permitted timeline must complete; observed {other:?}"),
        }
    }
    /// The evaluation outcome of this scenario through the bound writer and
    /// progress contracts in the owned stored space.
    fn gated_run(
        &self,
        stored: &Stored,
        writer: &dyn crate::result_writer::ResultWriter,
        progress: &dyn crate::EvaluationProgress,
    ) -> Result<crate::EvaluationOutcome, crate::workload::EvaluationFailure> {
        let frames = MemoryTicks::new(self.ticks.as_array().expect("fixture frames"));
        TimelineWorkload::new(&self.decoded()).controlled(
            &super::TimelineExecution::new(
                "fixture-scenario",
                writer,
                &stored.csv,
                &self.provenance(),
                &self.admitted_configuration(),
            ),
            &frames,
            progress,
        )
    }
    fn resolved(&self) -> Result<Value, String> {
        TimelineWorkload::new(&self.decoded())
            .resolved()
            .map_err(|error| error.to_string())
    }
    fn verbatim_ticks() -> Value {
        let identity = json!({"bearing_deg":0.0,"downtilt_deg":0.0,"slant_deg":0.0});
        let gnb = json!({"position_m":[0.0,0.0,25.0],"orientation":identity});
        json!([
            {"gnb":gnb,"ue":{"position_m":[100.0,0.0,1.5],
                "orientation":{"bearing_deg":180.0,"downtilt_deg":0.0,"slant_deg":0.0}}},
            {"gnb":gnb,"ue":{"position_m":[100.005,0.0,1.5],
                "orientation":{"bearing_deg":180.0,"downtilt_deg":0.0,"slant_deg":0.0}}}])
    }
    fn frozen_snapshot() -> Value {
        json!({"schema_version":3,"kind":"link.uma-los.timeline",
            "model":{"id":"uma-los-link-budget","revision":"uma-los-timeline-v4"},
            "carrier_hz":3.5e9,"polarization":"matched-single",
            "radio":{"channel_bandwidth_hz":20000000.0,
                "subcarrier_spacing_hz":30000.0,"source_temperature_k":290.0,
                "downlink":{"tx_power_dbm":46.0,"rx_noise_figure_db":7.0},
                "uplink":{"tx_power_dbm":23.0,"rx_noise_figure_db":5.0}},
            "phy":{
                "downlink":{"channel":"pdsch","mcs":3,"tbs_bits":1024,"seed":42,"bitrate_bps":1000.0},
                "uplink":{"channel":"pusch","mcs":3,"tbs_bits":1024,"seed":42,"bitrate_bps":1000.0}},
            "nodes":{
                "gnb":{"element_parameters":{"horizontal_3db_beamwidth_deg":65.0,"vertical_3db_beamwidth_deg":65.0,
                        "peak_gain_dbi":8.0,"maximum_attenuation_db":30.0,"vertical_sidelobe_attenuation_db":30.0},
                    "panel":{"rows":4,"columns":4,"horizontal_spacing_wavelengths":0.5,"vertical_spacing_wavelengths":0.5}},
                "ue":{"element_parameters":{"horizontal_3db_beamwidth_deg":65.0,"vertical_3db_beamwidth_deg":65.0,
                        "peak_gain_dbi":8.0,"maximum_attenuation_db":30.0,"vertical_sidelobe_attenuation_db":30.0},
                    "panel":{"rows":1,"columns":1,"horizontal_spacing_wavelengths":0.5,"vertical_spacing_wavelengths":0.5}}}})
    }
    fn completed_snapshot() -> Value {
        let mut snapshot = Self::frozen_snapshot();
        snapshot["tick_count"] = json!(2);
        snapshot["ue_count"] = json!(1);
        snapshot
    }
    fn completed_static_wire() -> Value {
        let mut snapshot = Self::completed_snapshot();
        let object = snapshot.as_object_mut().expect("configuration object");
        object.remove("tick_count");
        object.remove("ue_count");
        snapshot
    }
}

#[test]
fn resolves_a_valid_scenario_with_complete_frame_poses() {
    assert_eq!(
        Scenario::valid().resolved(),
        Ok(Scenario::frozen_snapshot()),
        "a scenario whose nodes declare antenna configuration only must resolve without inline poses"
    );
}

#[test]
fn rejects_inline_ticks_at_admission() {
    let mut scenario = Scenario::valid();
    scenario.configuration["ticks"] = Scenario::verbatim_ticks();
    assert_eq!(
        scenario
            .resolved()
            .map_err(|message| message.contains("server-owned")),
        Err(true),
        "inline tick sequences must be rejected so scenarios stay server-owned"
    );
}

#[test]
fn rejects_a_supplied_tick_count_at_admission() {
    let mut scenario = Scenario::valid();
    scenario.configuration["tick_count"] = json!(2);
    assert_eq!(
        scenario
            .resolved()
            .map_err(|message| message.contains("tick_count")),
        Err(true),
        "a client-supplied tick_count must be rejected before queueing"
    );
}

#[test]
fn reopens_a_job_with_the_explicit_pose_format() {
    let configuration =
        serde_json::from_value::<crate::workload::Configuration>(Scenario::completed_static_wire())
            .expect("frozen wire");
    assert_eq!(
        crate::workload::Workload::new(configuration)
            .resolved()
            .map_err(|error| error.to_string()),
        Ok(Scenario::frozen_snapshot()),
        "re-resolving the stored snapshot after tick_count removal must yield identical bytes"
    );
}

/// One authored TOML document's parse verdict: the parsed scenario, its
/// tick count, its error text or its canonical first frame. The constructor
/// binds the text; the behaviors parse it.
struct ParseTrial {
    text: String,
}
impl ParseTrial {
    /// Bind the document text without parsing it.
    fn new(text: impl Into<String>) -> Self {
        Self { text: text.into() }
    }
    /// Author the single-tick document without the gNB pose.
    fn without_gnb_pose() -> Self {
        Self::new(ONE_TICK_TOML.replace(
            "[ticks.gnb]\nposition_m = [0.0, 0.0, 25.0]\norientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }\n",
            "",
        ))
    }
    /// Author the single-tick document with an extra frame node.
    fn with_extra_node() -> Self {
        Self::new(ONE_TICK_TOML.replace(
            "[[ticks]]",
            "[[ticks]]\n[ticks.relay]\nposition_m = [50.0, 0.0, 1.5]\norientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }",
        ))
    }
    /// Author the single-tick document with a frame defect and a selector
    /// defect at once: the ue position is missing and the carrier is
    /// outside the supported interval.
    fn with_frame_and_selector_defects() -> Self {
        Self::new(
            ONE_TICK_TOML
                .replace("carrier_hz = 3500000000", "carrier_hz = 200000000000")
                .replace("position_m = [100.0, 0.0, 1.5]\n", ""),
        )
    }
    /// Author the single-tick document with the ue pose at the exact
    /// coordinate and orientation envelope endpoints.
    fn with_exact_pose_endpoints() -> Self {
        Self::new(
            ONE_TICK_TOML
                .replace(
                    "position_m = [100.0, 0.0, 1.5]",
                    "position_m = [10000.0, -10000.0, 1.5]",
                )
                .replace(
                    "orientation = { bearing_deg = 180, downtilt_deg = 0, slant_deg = 0 }",
                    "orientation = { bearing_deg = 180, downtilt_deg = -180, slant_deg = 180 }",
                ),
        )
    }
    /// Author the single-tick document with the ue position components
    /// replaced by the bound ones.
    fn with_ue_position(position: &str) -> Self {
        Self::new(ONE_TICK_TOML.replace(
            "position_m = [100.0, 0.0, 1.5]",
            &format!("position_m = [{position}]"),
        ))
    }
    /// Author the single-tick document with the ue orientation angles
    /// replaced by the bound ones.
    fn with_ue_orientation(orientation: &str) -> Self {
        Self::new(ONE_TICK_TOML.replace(
            "orientation = { bearing_deg = 180, downtilt_deg = 0, slant_deg = 0 }",
            &format!("orientation = {{ {orientation} }}"),
        ))
    }
    fn scenario(&self) -> Result<crate::workload::TimelineScenario, String> {
        crate::workload::ScenarioText::new(&self.text)
            .parsed()
            .map_err(|cause| cause.to_string())
    }
    /// The parsed tick count, or the original parse error message.
    fn observed(&self) -> Result<u64, String> {
        self.scenario().map(|scenario| scenario.tick_count)
    }
    /// The original parse error message; panics when the document parses.
    fn error(&self) -> String {
        match self.scenario() {
            Ok(_) => panic!("the bound document must fail parsing"),
            Err(cause) => cause,
        }
    }
    /// The canonical JSON form of the parsed first frame.
    fn frame(&self) -> Value {
        self.scenario().expect("parse the bound document").frames[0].clone()
    }
    /// The parse failure located by its tick, node and offending component:
    /// each flag is true only when the error names it.
    fn located_error(&self, component: &str) -> Value {
        let error = self.error();
        json!({
            "tick": error.contains("tick 1") || error.contains("tick 0"),
            "node": error.contains("node 'ue'"),
            "component": error.contains(component),
        })
    }
}

const ONE_TICK_TOML: &str = r#"
schema_version = 3
kind = "link.uma-los.timeline"
carrier_hz = 3500000000

[model]
id = "uma-los-link-budget"
revision = "uma-los-timeline-v4"

[phy.downlink]
channel = "pdsch"
mcs = 3
tbs_bits = 1024
seed = 42
bitrate_bps = 1000

[phy.uplink]
channel = "pusch"
mcs = 3
tbs_bits = 1024
seed = 42
bitrate_bps = 1000

[nodes.gnb]

[nodes.ue]

[[ticks]]
[ticks.gnb]
position_m = [0.0, 0.0, 25.0]
orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }
[ticks.ue]
position_m = [100.0, 0.0, 1.5]
orientation = { bearing_deg = 180, downtilt_deg = 0, slant_deg = 0 }
"#;

#[test]
fn parses_a_complete_frame_for_every_declared_node() {
    assert_eq!(
        ParseTrial::new(ONE_TICK_TOML).frame(),
        json!({
            "gnb": {"position_m": [0.0, 0.0, 25.0],
                "orientation": {"bearing_deg": 0.0, "downtilt_deg": 0.0, "slant_deg": 0.0}},
            "ue": {"position_m": [100.0, 0.0, 1.5],
                "orientation": {"bearing_deg": 180.0, "downtilt_deg": 0.0, "slant_deg": 0.0}}
        }),
        "the canonical frame must carry both node poses and orientations"
    );
}

#[test]
fn requires_every_declared_node_in_each_frame() {
    assert_eq!(
        ParseTrial::without_gnb_pose().located_error("missing node 'gnb'")["component"],
        json!(true),
        "omitting the stationary gnb must name it with its tick context"
    );
}

#[test]
fn rejects_a_frame_with_an_extra_node() {
    assert_eq!(
        ParseTrial::with_extra_node().located_error("unexpected node 'relay'")["component"],
        json!(true),
        "a frame carrying a node outside the declared roster must name it"
    );
}

#[test]
fn reports_frame_defects_before_selector_defects() {
    assert_eq!(
        (
            ParseTrial::with_frame_and_selector_defects()
                .error()
                .contains("position_m"),
            ParseTrial::with_frame_and_selector_defects()
                .error()
                .contains("carrier_hz"),
        ),
        (true, false),
        "a simultaneous frame and selector defect must report the frame defect first"
    );
}

#[test]
fn accepts_exact_pose_envelope_endpoints() {
    assert_eq!(
        ParseTrial::with_exact_pose_endpoints().observed(),
        Ok(1),
        "the exact coordinate and orientation endpoints must be accepted"
    );
}

#[test]
fn rejects_an_out_of_range_frame_position_with_its_component() {
    assert_eq!(
        ParseTrial::with_ue_position("-20000.0, 0.0, 1.5").located_error("position_m[0]"),
        json!({"tick": true, "node": true, "component": true}),
        "the offending coordinate, tick and node must be identified"
    );
}

#[test]
fn rejects_an_out_of_range_frame_orientation_with_its_component() {
    assert_eq!(
        ParseTrial::with_ue_orientation("bearing_deg = 300, downtilt_deg = 0, slant_deg = 0")
            .located_error("bearing_deg"),
        json!({"tick": true, "node": true, "component": true}),
        "the offending angle, tick and node must be identified"
    );
}

#[test]
fn reports_a_nonfinite_frame_coordinate_as_safe_diagnostic_text() {
    assert_eq!(
        ParseTrial::with_ue_position("100.0, inf, 1.5")
            .located_error("observed non-finite value inf"),
        json!({"tick": true, "node": true, "component": true}),
        "a nonfinite TOML float must keep its value as safe diagnostic text"
    );
}

#[test]
fn rejects_a_scenario_missing_the_gnb_node() {
    let mut scenario = Scenario::valid();
    scenario.configuration["nodes"]
        .as_object_mut()
        .expect("nodes object")
        .remove("gnb");
    assert_eq!(
        scenario
            .resolved()
            .map_err(|message| message.contains("gnb")),
        Err(true),
        "a scenario without a gnb node must be rejected before queueing"
    );
}

#[test]
fn rejects_a_scenario_missing_the_ue_node() {
    let mut scenario = Scenario::valid();
    scenario.configuration["nodes"]
        .as_object_mut()
        .expect("nodes object")
        .remove("ue");
    assert_eq!(
        scenario
            .resolved()
            .map_err(|message| message.contains("contain a ue node")),
        Err(true),
        "a scenario without a ue node must be rejected before queueing"
    );
}

/// Whether admission rejects a scenario whose authored configuration carries
/// the reserved server-owned count field bound here.
struct SuppliedCountRejection {
    field: &'static str,
    value: Value,
}
impl SuppliedCountRejection {
    /// Bind the reserved field and the supplied value without authoring anything.
    fn new(field: &'static str, value: Value) -> Self {
        Self { field, value }
    }
    /// The admission verdict: "rejected" when resolution names this field,
    /// "accepted" when it passes, or the unexpected rejection message.
    fn verdict(&self) -> String {
        let mut scenario = Scenario::valid();
        scenario.configuration[self.field] = self.value.clone();
        match scenario.resolved() {
            Ok(_) => "accepted".to_owned(),
            Err(message) if message.contains(self.field) => "rejected".to_owned(),
            Err(message) => format!("unexpected rejection: {message}"),
        }
    }
}

#[test]
fn rejects_a_supplied_ue_count_at_admission() {
    assert_eq!(
        SuppliedCountRejection::new("ue_count", json!(1)).verdict(),
        "rejected",
        "a client-supplied ue_count must be rejected before queueing"
    );
}

/// The resolved node count of a scenario whose roster gains the bound extra
/// node identity: every node besides the reserved gnb is a UE.
struct ExtraNodeRoster {
    id: &'static str,
}
impl ExtraNodeRoster {
    /// Bind the extra node identity without authoring anything.
    fn new(id: &'static str) -> Self {
        Self { id }
    }
    /// The number of resolved nodes after the extra identity joins the roster.
    fn resolved_node_count(&self) -> usize {
        let mut scenario = Scenario::valid();
        scenario.configuration["nodes"][self.id] = json!({});
        scenario.resolved().expect("resolve the widened roster")["nodes"]
            .as_object()
            .expect("nodes object")
            .len()
    }
}

#[test]
fn treats_every_non_gnb_node_as_a_ue() {
    assert_eq!(
        ExtraNodeRoster::new("relay").resolved_node_count(),
        3,
        "every node besides the reserved gnb identity is a UE, so an extra node widens the roster"
    );
}

/// Whether admission rejects a scenario whose authored roster carries the
/// bound node identity, naming the bound message fragment.
struct AuthoredRosterRejection {
    id: &'static str,
    message: &'static str,
}
impl AuthoredRosterRejection {
    /// Bind the offending node identity and the expected message fragment.
    fn new(id: &'static str, message: &'static str) -> Self {
        Self { id, message }
    }
    /// The admission verdict: "rejected" when resolution names the expected
    /// contract, "accepted" when it passes, or the unexpected message.
    fn verdict(&self) -> String {
        let mut scenario = Scenario::valid();
        scenario.configuration["nodes"][self.id] = json!({});
        match scenario.resolved() {
            Ok(_) => "accepted".to_owned(),
            Err(message) if message.contains(self.message) => "rejected".to_owned(),
            Err(message) => format!("unexpected rejection: {message}"),
        }
    }
}

#[test]
fn rejects_an_empty_node_id() {
    assert_eq!(
        AuthoredRosterRejection::new("", "nonempty").verdict(),
        "rejected",
        "an empty node id must be rejected before queueing"
    );
}

const THREE_UE_TOML: &str = r#"
schema_version = 3
kind = "link.uma-los.timeline"
carrier_hz = 3500000000

[model]
id = "uma-los-link-budget"

[phy.downlink]
channel = "pdsch"
mcs = 3
tbs_bits = 1024
seed = 42
bitrate_bps = 1000

[phy.uplink]
channel = "pusch"
mcs = 3
tbs_bits = 1024
seed = 42
bitrate_bps = 1000

[nodes.gnb]

[nodes.ue_1]

[nodes.ue_2]

[nodes.ue_3]

[[ticks]]
[ticks.gnb]
position_m = [0.0, 0.0, 25.0]
orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }
[ticks.ue_1]
position_m = [100.0, 0.0, 1.5]
orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }
[ticks.ue_2]
position_m = [150.0, 100.0, 1.5]
orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }
[ticks.ue_3]
position_m = [50.0, 40.0, 1.5]
orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }
"#;

/// The parsed boundary counts of one committed scenario document.
struct ParsedRosterCounts {
    text: &'static str,
}
impl ParsedRosterCounts {
    /// Bind the document text without parsing it.
    fn new(text: &'static str) -> Self {
        Self { text }
    }
    /// The parsed (tick count, roster-derived UE count) pair.
    fn counts(&self) -> (u64, u64) {
        let parsed = crate::workload::ScenarioText::new(self.text)
            .parsed()
            .expect("parse a three-UE scenario");
        (parsed.tick_count, parsed.ue_count)
    }
}

#[test]
fn derives_the_ue_count_from_the_roster() {
    assert_eq!(
        ParsedRosterCounts::new(THREE_UE_TOML).counts(),
        (1, 3),
        "the parsed boundary must derive the UE count from the validated roster, never a literal"
    );
}

#[test]
fn rejects_an_out_of_range_carrier() {
    let mut scenario = Scenario::valid();
    scenario.configuration["carrier_hz"] = json!(200e9);
    assert_eq!(
        scenario
            .resolved()
            .map_err(|message| message.contains("carrier_hz")),
        Err(true),
        "an out-of-range carrier must be rejected before queueing"
    );
}

#[test]
fn rejects_an_unsupported_schema_version() {
    let mut scenario = Scenario::valid();
    scenario.configuration["schema_version"] = json!(1);
    assert_eq!(
        scenario
            .resolved()
            .map_err(|message| message.contains("schema_version")),
        Err(true),
        "a schema_version other than 3 must be rejected before queueing"
    );
}

/// A schema-3 configuration carrying a legacy schema-2 version tag.
struct SchemaV2TaggedScenario;
impl SchemaV2TaggedScenario {
    fn resolved(&self) -> Result<Value, String> {
        let mut scenario = Scenario::valid();
        scenario.configuration["schema_version"] = json!(2);
        scenario.configuration["model"]["revision"] = json!("uma-los-timeline-v3");
        scenario.resolved()
    }
}

#[test]
fn schema_v2_downlink_only_is_rejected() {
    assert_eq!(
        SchemaV2TaggedScenario.resolved(),
        Err("supported schema_version: 3".to_owned()),
        "a schema-2 version tag must be rejected by the explicit schema-version gate"
    );
}

const LEGACY_V2_TOML: &str = r#"
schema_version = 2
kind = "link.uma-los.timeline"
carrier_hz = 3500000000

[model]
id = "uma-los-link-budget"
revision = "uma-los-timeline-v3"

[phy]
channel = "pdsch"
mcs = 3
tbs_bits = 1024
seed = 42
bitrate_bps = 1000

[nodes.gnb]

[nodes.ue]

[[ticks]]
[ticks.gnb]
position_m = [0.0, 0.0, 25.0]
orientation = { bearing_deg = 0, downtilt_deg = 0, slant_deg = 0 }
[ticks.ue]
position_m = [100.0, 0.0, 1.5]
orientation = { bearing_deg = 180, downtilt_deg = 0, slant_deg = 0 }
"#;

/// One legacy schema-2 downlink-only document's admission verdict.
struct LegacyV2Document;
impl LegacyV2Document {
    fn verdict(&self) -> &'static str {
        match crate::workload::ScenarioText::new(LEGACY_V2_TOML).parsed() {
            Ok(_) => "accepted",
            Err(_) => "rejected",
        }
    }
}

#[test]
fn schema_v2_flat_downlink_phy_shape_is_rejected() {
    assert_eq!(
        LegacyV2Document.verdict(),
        "rejected",
        "a legacy downlink-only schema-2 TOML document must be rejected at the parse boundary"
    );
}

/// The resolved snapshot of a schema-3 scenario with customized uplink load.
struct DirectionalRadioAdmission;
impl DirectionalRadioAdmission {
    fn observation(&self) -> Value {
        let mut scenario = Scenario::valid();
        scenario.configuration["radio"] = json!({
            "channel_bandwidth_hz": 20000000.0,
            "subcarrier_spacing_hz": 30000.0,
            "source_temperature_k": 290.0,
            "downlink": {"tx_power_dbm": 46.0, "rx_noise_figure_db": 7.0},
            "uplink": {"tx_power_dbm": 23.0, "rx_noise_figure_db": 5.0}
        });
        scenario.configuration["phy"]["uplink"]["bitrate_bps"] = json!(2048000.0);
        let resolved = scenario
            .resolved()
            .expect("admit schema-v3 per-direction configuration");
        json!({
            "schema": resolved["schema_version"],
            "revision": resolved["model"]["revision"],
            "dl_radio": resolved["radio"]["downlink"],
            "ul_radio": resolved["radio"]["uplink"],
            "dl_channel": resolved["phy"]["downlink"]["channel"],
            "ul_channel": resolved["phy"]["uplink"]["channel"],
            "ul_bitrate": resolved["phy"]["uplink"]["bitrate_bps"],
        })
    }
}

#[test]
fn schema_v3_admission_accepts_per_direction_phy_and_radio() {
    assert_eq!(
        DirectionalRadioAdmission.observation(),
        json!({
            "schema": 3,
            "revision": "uma-los-timeline-v4",
            "dl_radio": {"tx_power_dbm": 46.0, "rx_noise_figure_db": 7.0},
            "ul_radio": {"tx_power_dbm": 23.0, "rx_noise_figure_db": 5.0},
            "dl_channel": "pdsch",
            "ul_channel": "pusch",
            "ul_bitrate": 2048000.0,
        }),
        "schema v3 must admit distinct per-direction PHY and radio scopes and round-trip both"
    );
}

/// A scenario whose uplink PHY scope contradicts its direction with a PDSCH tag.
struct MismatchedUplinkChannel;
impl MismatchedUplinkChannel {
    fn resolved(&self) -> Result<Value, String> {
        let mut scenario = Scenario::valid();
        scenario.configuration["phy"]["uplink"]["channel"] = json!("pdsch");
        scenario.resolved()
    }
}

#[test]
fn rejects_a_mismatched_direction_channel() {
    assert_eq!(
        MismatchedUplinkChannel.resolved(),
        Err("supported phy channel: pusch".to_owned()),
        "the uplink PHY scope must reject a PDSCH tag so invalid direction pairings fail clearly"
    );
}

/// An out-of-envelope transmit power in one direction, observed at preflight.
struct RadioScopeDiagnostic {
    direction: &'static str,
}
impl RadioScopeDiagnostic {
    fn observation(&self) -> Value {
        let mut scenario = Scenario::valid();
        scenario.configuration["radio"] = json!({
            "downlink": {"tx_power_dbm": 46.0, "rx_noise_figure_db": 7.0},
            "uplink": {"tx_power_dbm": 23.0, "rx_noise_figure_db": 5.0}
        });
        scenario.configuration["radio"][self.direction]["tx_power_dbm"] = json!(500.0);
        let stored = scenario.stored();
        let error = scenario.failure_at(&stored);
        let crate::workload::EvaluationFailure::Scenario(typed) = error else {
            panic!(
                "an out-of-envelope radio must fail as a typed scenario error; observed {error}"
            );
        };
        let context = JobErrorContext.observation(&typed);
        json!({
            "rejected_before_output": !stored.csv.exists(),
            "parameter": context["parameter"],
        })
    }
}

#[test]
fn reports_an_invalid_uplink_radio_at_its_direction_scope_before_output() {
    assert_eq!(
        RadioScopeDiagnostic {
            direction: "uplink"
        }
        .observation(),
        json!({"rejected_before_output": true, "parameter": "/radio/uplink/tx_power_dbm"}),
        "an out-of-envelope uplink power must fail before output at /radio/uplink/tx_power_dbm"
    );
}

#[test]
fn reports_an_invalid_downlink_radio_at_its_direction_scope_before_output() {
    assert_eq!(
        RadioScopeDiagnostic {
            direction: "downlink"
        }
        .observation(),
        json!({"rejected_before_output": true, "parameter": "/radio/downlink/tx_power_dbm"}),
        "an out-of-envelope downlink power must fail before output at /radio/downlink/tx_power_dbm"
    );
}

/// A nonfinite TOML bitrate in one direction's PHY scope.
struct NonfiniteBitrateDiagnostic {
    direction: &'static str,
}
impl NonfiniteBitrateDiagnostic {
    fn verdict(&self) -> String {
        let marker = format!("[phy.{}]", self.direction);
        let (head, tail) = ONE_TICK_TOML
            .split_once(&marker)
            .expect("direction PHY section");
        let text = format!(
            "{head}{marker}{}",
            tail.replacen("bitrate_bps = 1000", "bitrate_bps = inf", 1)
        );
        let expected_field = format!("phy.{}.bitrate_bps", self.direction);
        match crate::workload::ScenarioText::new(&text).parsed() {
            Ok(_) => "accepted".to_owned(),
            Err(cause) if cause.to_string().contains(&expected_field) => "rejected".to_owned(),
            Err(cause) => format!("unexpected rejection: {cause}"),
        }
    }
}

#[test]
fn rejects_a_nonfinite_uplink_bitrate_with_its_direction_scope() {
    assert_eq!(
        NonfiniteBitrateDiagnostic {
            direction: "uplink"
        }
        .verdict(),
        "rejected",
        "a nonfinite uplink bitrate must be rejected naming phy.uplink.bitrate_bps"
    );
}

#[test]
fn rejects_a_nonfinite_downlink_bitrate_with_its_direction_scope() {
    assert_eq!(
        NonfiniteBitrateDiagnostic {
            direction: "downlink"
        }
        .verdict(),
        "rejected",
        "a nonfinite downlink bitrate must be rejected naming phy.downlink.bitrate_bps"
    );
}

#[test]
fn rejects_an_unsupported_model_or_revision() {
    let mut scenario = Scenario::valid();
    scenario.configuration["model"]["revision"] = json!("future");
    assert_eq!(
        scenario
            .resolved()
            .map_err(|message| message.contains("model")),
        Err(true),
        "an unsupported model or revision must be rejected before queueing"
    );
}

#[test]
fn rejects_a_static_node_position_in_configuration() {
    let mut scenario = Scenario::valid();
    scenario.configuration["nodes"]["gnb"]["position_m"] = json!([0, 0, 25]);
    assert_eq!(
        scenario
            .decoded_err()
            .map_err(|message| message.contains("position_m")),
        Err(true),
        "a position_m in static node configuration must be rejected, not ignored"
    );
}

#[test]
fn rejects_a_static_node_orientation_in_configuration() {
    let mut scenario = Scenario::valid();
    scenario.configuration["nodes"]["gnb"]["orientation"] =
        json!({"bearing_deg":0,"downtilt_deg":0,"slant_deg":0});
    assert_eq!(
        scenario
            .decoded_err()
            .map_err(|message| message.contains("orientation")),
        Err(true),
        "an orientation in static node configuration must be rejected, not ignored"
    );
}

#[test]
fn rejects_an_unsupported_subcarrier_spacing() {
    let mut scenario = Scenario::valid();
    scenario.configuration["radio"] = json!({"subcarrier_spacing_hz":45000});
    assert_eq!(
        scenario
            .resolved()
            .map_err(|message| message.contains("subcarrier_spacing_hz")),
        Err(true),
        "an unsupported subcarrier spacing must be rejected before queueing"
    );
}

#[test]
fn pins_the_resolved_snapshot_defaults() {
    assert_eq!(
        Scenario::valid().resolved(),
        Ok(Scenario::frozen_snapshot()),
        "the frozen snapshot must pin element, radio, model and polarization defaults"
    );
}

#[test]
fn rejects_an_unsupported_polarization() {
    let mut scenario = Scenario::valid();
    scenario.configuration["polarization"] = json!("dual");
    assert_eq!(
        scenario
            .resolved()
            .map_err(|message| message.contains("matched-single")),
        Err(true),
        "an unsupported polarization must be rejected before queueing"
    );
}

#[test]
fn evaluates_each_tick_with_the_link_budget() {
    let rows = Scenario::valid().rows();
    assert!(
        rows.iter().all(|row| row["gnb_total_gain_dbi"].is_number()
            && row["ue_total_gain_dbi"].is_number()
            && row["propagation_path_loss_db"].is_number()
            && row["received_signal_dbm"].is_number()
            && row["noise_dbm"].is_number()
            && row["snr_db"].is_number()),
        "every tick must carry the complete accepted link budget; observed {rows:?}"
    );
}

struct WritesTheCsvThroughTheSeamCase;
impl WritesTheCsvThroughTheSeamCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        let scenario = Scenario::valid();
        let stored = scenario.stored();
        let frames = MemoryTicks::new(scenario.ticks.as_array().expect("fixture frames"));
        let writer = CsvResultWriter;
        match TimelineWorkload::new(&scenario.decoded()).controlled(
            &super::TimelineExecution::new(
                "fixture-scenario",
                &writer,
                &stored.csv,
                &scenario.provenance(),
                &scenario.admitted_configuration(),
            ),
            &frames,
            &Permit,
        ) {
            Ok(crate::EvaluationOutcome::Complete(_)) => {}
            other => panic!("a permitted timeline must complete; observed {other:?}"),
        }
        let csv = CsvObservation::read(&stored.csv).expect("decode the CSV result");
        let shape = |row: &Value| {
            json!([
                row["tick"],
                row["t_s"],
                row["ue_id"],
                row["direction"],
                row["ue_position_m_x"],
                row["ue_position_m_z"],
                row["snr_db"],
            ])
        };
        (
            json!({
                "header": csv.header,
                "rows": csv.rows.iter().map(shape).collect::<Vec<_>>(),
            }),
            json!({
                "header": [
                    "tick [1]",
                    "t_s [s]",
                    "ue_id",
                    "direction",
                    "gnb_position_m_x [m]",
                    "gnb_position_m_y [m]",
                    "gnb_position_m_z [m]",
                    "ue_position_m_x [m]",
                    "ue_position_m_y [m]",
                    "ue_position_m_z [m]",
                    "gnb_orientation_bearing_deg [deg]",
                    "gnb_orientation_downtilt_deg [deg]",
                    "gnb_orientation_slant_deg [deg]",
                    "ue_orientation_bearing_deg [deg]",
                    "ue_orientation_downtilt_deg [deg]",
                    "ue_orientation_slant_deg [deg]",
                    "gnb_element_gain_dbi [dBi]",
                    "gnb_array_power_gain_linear [1]",
                    "gnb_total_gain_dbi [dBi]",
                    "ue_element_gain_dbi [dBi]",
                    "ue_array_power_gain_linear [1]",
                    "ue_total_gain_dbi [dBi]",
                    "propagation_path_loss_db [dB]",
                    "propagation_horizontal_distance_m [m]",
                    "propagation_spatial_distance_m [m]",
                    "propagation_breakpoint_m [m]",
                    "propagation_branch",
                    "received_signal_w [W]",
                    "received_signal_dbm [dBm]",
                    "noise_w [W]",
                    "noise_dbm [dBm]",
                    "snr_db [dB]",
                    "signal_integration_bandwidth_hz [Hz]",
                    "noise_equivalent_bandwidth_hz [Hz]",
                    "phy_delivered [1]",
                    "phy_errored [1]",
                    "phy_bler [1]",
                    "phy_offered_bits [bit]",
                    "phy_goodput_bits [bit]"
                ],
                "rows": [
                    [0.0, 0.0, "ue", "downlink", 100.0, 1.5, 83.87447947566167],
                    [0.0, 0.0, "ue", "uplink", 100.0, 1.5, 62.8744794756617],
                    [1.0, 0.0005, "ue", "downlink", 100.005, 1.5, 83.87412261074631],
                    [1.0, 0.0005, "ue", "uplink", 100.005, 1.5, 62.87412261074633],
                ],
            }),
        )
    }
}

#[test]
fn writes_the_csv_through_the_seam() {
    let (observed, expected) = WritesTheCsvThroughTheSeamCase.observation();
    assert_eq!(
        observed, expected,
        "the unit-bearing header and one row per observation in order must be written to the CSV"
    );
}

#[test]
fn classifies_a_malformed_memory_frame_as_a_frame_failure() {
    let scenario = Scenario::valid();
    let stored = scenario.stored();
    let malformed = [json!({"ue":{"position_m":[100.0,0.0,1.5]}})];
    let frames = MemoryTicks::new(&malformed);
    let writer = CsvResultWriter;
    let error = TimelineWorkload::new(&scenario.decoded())
        .controlled(
            &super::TimelineExecution::new(
                "fixture-scenario",
                &writer,
                &stored.csv,
                &scenario.provenance(),
                &scenario.admitted_configuration(),
            ),
            &frames,
            &Permit,
        )
        .expect_err("a malformed in-memory frame must fail the job");
    assert!(
        error.to_string().starts_with("tick frame failure: "),
        "the frame failure must keep its classified message and cause; observed {error}"
    );
}

#[test]
fn reports_ticks_in_order() {
    let rows = Scenario::valid().rows();
    assert_eq!(
        rows.iter()
            .map(|row| json!([row["tick"], row["direction"]]))
            .collect::<Vec<_>>(),
        vec![
            json!([0.0, "downlink"]),
            json!([0.0, "uplink"]),
            json!([1.0, "downlink"]),
            json!([1.0, "uplink"]),
        ],
        "each tick must report its downlink row then its uplink row in admission order"
    );
}

#[test]
fn derives_t_s_from_the_slot_duration() {
    let rows = Scenario::valid().rows();
    assert_eq!(
        rows.iter()
            .map(|row| row["t_s"].clone())
            .collect::<Vec<_>>(),
        vec![json!(0.0), json!(0.0), json!(0.0005), json!(0.0005)],
        "t_s must be the tick index times the 0.5 ms slot of the default 30 kHz subcarrier spacing"
    );
}

#[test]
fn cooperates_at_each_tick_boundary() {
    let (sender, receiver) = std::sync::mpsc::channel();
    Scenario::valid().verdict(&Trace::new(sender));
    assert_eq!(
        receiver.iter().collect::<Vec<u64>>(),
        vec![0, 1, 2],
        "checkpoint(0) and checkpoint(1) must precede each tick and checkpoint(2) must follow the last tick"
    );
}

#[test]
fn keeps_gnb_array_power_coherent_under_geometric_tracking() {
    let rows = Scenario::valid().rows();
    assert!(
        rows.iter()
            .all(|row| row["gnb_array_power_gain_linear"] == json!(16.0)),
        "geometric steering of the 4x4 panel must keep the coherent 16x array power; observed {rows:?}"
    );
}

#[test]
fn updates_geometric_steering_as_the_ue_moves() {
    let rows = Scenario::moving().rows();
    assert!(
        rows[2]["gnb_element_gain_dbi"].as_f64() > rows[0]["gnb_element_gain_dbi"].as_f64(),
        "the gNodeB element gain must track the lowering elevation as the UE moves away; observed {rows:?}"
    );
}

/// The flat CSV cells carrying one tick's accepted budget, keyed like the
/// independent scalar budget observation they must equal.
struct CsvBudgetRow<'a> {
    row: &'a Value,
}
impl<'a> CsvBudgetRow<'a> {
    fn new(row: &'a Value) -> Self {
        Self { row }
    }
    fn cells(&self) -> Value {
        json!({
            "gnb_total_gain_dbi": self.row["gnb_total_gain_dbi"],
            "ue_total_gain_dbi": self.row["ue_total_gain_dbi"],
            "path_loss_db": self.row["propagation_path_loss_db"],
            "received_signal_dbm": self.row["received_signal_dbm"],
            "noise_dbm": self.row["noise_dbm"],
            "snr_db": self.row["snr_db"],
        })
    }
}

/// One independent scalar budget observation, bound for comparison.
struct IndependentBudget<'a> {
    observation: &'a Value,
}
impl<'a> IndependentBudget<'a> {
    fn new(observation: &'a Value) -> Self {
        Self { observation }
    }
    /// The same budget cells extracted from the independent observation.
    fn reference(&self) -> Value {
        json!({
            "gnb_total_gain_dbi": self.observation["gnb"]["total_gain_dbi"],
            "ue_total_gain_dbi": self.observation["ue"]["total_gain_dbi"],
            "path_loss_db": self.observation["propagation"]["path_loss_db"],
            "received_signal_dbm": self.observation["received_signal_dbm"],
            "noise_dbm": self.observation["noise_dbm"],
            "snr_db": self.observation["snr_db"],
        })
    }
}

#[test]
fn reports_the_reference_gnb_total_gain_and_path_loss_per_tick() {
    let rows = Scenario::valid().rows();
    assert_eq!(
        rows.iter()
            .map(|row| { json!([row["gnb_total_gain_dbi"], row["propagation_path_loss_db"],]) })
            .collect::<Vec<_>>(),
        vec![
            json!([19.54447437074251, 83.13815667685238]),
            json!([19.54447437074251, 83.13815667685238]),
            json!([19.544522294387733, 83.13860938905819]),
            json!([19.544522294387733, 83.13860938905819]),
        ],
        "each tick must carry the pinned gNodeB total gain and UMa LOS path loss of the reference geometry"
    );
}

#[test]
fn matches_an_independent_two_tick_budget() {
    let scenario = Scenario::valid();
    let rows = scenario.rows();
    let independent = (0..2)
        .map(|tick| IndependentBudget::new(&scenario.budget(tick)).reference())
        .collect::<Vec<_>>();
    assert_eq!(
        rows.iter()
            .filter(|row| row["direction"] == json!("downlink"))
            .map(|row| CsvBudgetRow::new(row).cells())
            .collect::<Vec<_>>(),
        independent,
        "each tick's downlink row must equal the accepted scalar link budget for its geometry"
    );
}

#[test]
fn cancels_without_a_partial_result() {
    assert_eq!(
        Scenario::valid().verdict(&CancelAt::new(1)),
        "cancelled",
        "cancellation after the first tick must not publish a partial result"
    );
}

#[test]
fn cancels_before_the_first_tick_is_evaluated() {
    assert_eq!(
        Scenario::valid().verdict(&CancelAt::new(0)),
        "cancelled",
        "cancellation at the first boundary must evaluate no tick"
    );
}

#[test]
fn fails_a_scenario_whose_first_tick_geometry_is_out_of_domain() {
    let mut scenario = Scenario::valid();
    scenario.ticks[0]["ue"]["position_m"] = json!([0, 0, 1.5]);
    assert_eq!(
        scenario.verdict(&Permit),
        "failed",
        "the zero-distance first tick must fail the accepted budget when it is evaluated"
    );
}

#[test]
fn cancels_a_scenario_whose_first_tick_would_fail() {
    let mut scenario = Scenario::valid();
    scenario.ticks[0]["ue"]["position_m"] = json!([0, 0, 1.5]);
    assert_eq!(
        scenario.verdict(&CancelAt::new(0)),
        "cancelled",
        "checkpoint(0) must run before the tick: the failing first tick must never be evaluated"
    );
}

#[test]
fn derives_t_s_from_the_15khz_slot_duration() {
    let mut scenario = Scenario::valid();
    scenario.configuration["radio"] = json!({"subcarrier_spacing_hz": 15000});
    let rows = scenario.rows();
    assert_eq!(
        rows[2]["t_s"].clone(),
        json!(0.001),
        "a 15 kHz subcarrier spacing must give a 1 ms slot"
    );
}

#[test]
fn derives_t_s_from_the_240khz_slot_duration() {
    let mut scenario = Scenario::valid();
    scenario.configuration["radio"] = json!({"subcarrier_spacing_hz": 240000});
    let rows = scenario.rows();
    assert_eq!(
        rows[2]["t_s"].clone(),
        json!(0.0000625),
        "a 240 kHz subcarrier spacing must give a 0.0625 ms slot"
    );
}

#[test]
fn evaluates_nodes_without_panels_with_default_dimensions() {
    let rows = Scenario::panel_less().rows();
    assert!(
        rows.iter()
            .all(|row| row["gnb_array_power_gain_linear"] == json!(16.0)
                && row["ue_array_power_gain_linear"] == json!(1.0)),
        "panel-less nodes must default to the 4x4 gNodeB and 1x1 UE panels; observed {rows:?}"
    );
}

#[test]
fn rejects_a_nonfinite_position_via_limits() {
    let limits = NodeLimits::accepted();
    let position = [f64::NAN, 0.0, 1.5];
    let orientation = Orientation {
        bearing_deg: 0.0,
        downtilt_deg: 0.0,
        slant_deg: 0.0,
    };
    assert!(
        limits.check(&position, &orientation).is_err(),
        "a non-finite position must be rejected by the node limits"
    );
}

#[test]
fn preserves_repeated_stationary_poses() {
    let rows = Scenario::valid().rows();
    assert_eq!(
        rows.iter()
            .map(|row| row["gnb_position_m_z"].clone())
            .collect::<Vec<_>>(),
        vec![json!(25.0), json!(25.0), json!(25.0), json!(25.0)],
        "a stationary gnb must repeat its authored pose in every row instead of a static field"
    );
}

#[test]
fn uses_the_current_gnb_pose_for_each_observation() {
    let mut scenario = Scenario::valid();
    scenario.ticks[1]["gnb"]["position_m"] = json!([0.0, 50.0, 25.0]);
    let rows = scenario.rows();
    assert_eq!(
        json!([
            rows[0]["gnb_position_m_y"],
            rows[2]["gnb_position_m_y"],
            rows[2]["propagation_horizontal_distance_m"]
        ]),
        json!([0.0, 50.0, 111.80787103330427]),
        "the second observation must use the second frame's gnb pose, not the first tick's geometry"
    );
}

/// The per-(tick, UE) budget-cell comparison of one roster scenario against
/// the independent standalone scalar budget of each UE's own geometry.
struct StandaloneParity {
    scenario: Scenario,
}
impl StandaloneParity {
    /// Bind the roster scenario without evaluating anything.
    fn new(scenario: Scenario) -> Self {
        Self { scenario }
    }
    /// The budget cells of the roster's rows, per (tick, UE) in row order.
    fn observed_cells(&self) -> Value {
        json!(
            self.scenario
                .rows()
                .iter()
                .filter(|row| row["direction"] == json!("downlink"))
                .map(|row| CsvBudgetRow::new(row).cells())
                .collect::<Vec<_>>()
        )
    }
    /// The accepted standalone scalar budget references for the same geometry.
    fn standalone_references(&self) -> Value {
        let ticks = self.scenario.tick_count();
        let ids = self.scenario.ue_ids();
        json!(
            (0..ticks)
                .flat_map(|tick| {
                    ids.iter()
                        .map(move |ue| {
                            IndependentBudget::new(&self.scenario.budget_for(tick, ue)).reference()
                        })
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        )
    }
}

#[test]
fn evaluates_each_ue_like_its_standalone_scenario() {
    assert_eq!(
        StandaloneParity::new(Scenario::two_ue_pair()).observed_cells(),
        StandaloneParity::new(Scenario::two_ue_pair()).standalone_references(),
        "every UE at every tick must equal the accepted scalar budget of its own geometry"
    );
}

/// The observation-identity preservation comparison between one paired
/// roster and the standalone scenario of the retained UE bound here.
struct UePreservation {
    paired: Scenario,
    single: Scenario,
    ue_id: &'static str,
}
impl UePreservation {
    /// Bind the paired roster, the standalone scenario and the retained UE.
    fn new(paired: Scenario, single: Scenario, ue_id: &'static str) -> Self {
        Self {
            paired,
            single,
            ue_id,
        }
    }
    /// The retained UE's budget cells inside the paired roster.
    fn retained_observations(&self) -> Value {
        json!(
            self.paired
                .rows()
                .iter()
                .filter(|row| row["ue_id"] == json!(self.ue_id)
                    && row["direction"] == json!("downlink"))
                .map(|row| CsvBudgetRow::new(row).cells())
                .collect::<Vec<_>>()
        )
    }
    /// The same UE's budget cells in its standalone scenario.
    fn standalone_observations(&self) -> Value {
        json!(
            self.single
                .rows()
                .iter()
                .filter(|row| row["direction"] == json!("downlink"))
                .map(|row| CsvBudgetRow::new(row).cells())
                .collect::<Vec<_>>()
        )
    }
}

#[test]
fn preserves_a_ue_when_another_ue_is_added() {
    assert_eq!(
        UePreservation::new(Scenario::two_ue_pair(), Scenario::valid(), "ue_1")
            .retained_observations(),
        UePreservation::new(Scenario::two_ue_pair(), Scenario::valid(), "ue_1")
            .standalone_observations(),
        "adding ue_2 must leave ue_1's observations identical to its standalone scenario"
    );
}

#[test]
fn preserves_a_ue_when_another_ue_is_removed() {
    assert_eq!(
        UePreservation::new(
            Scenario::two_ue_pair(),
            Scenario::roster(&[(
                "ue_2",
                vec![json!([150.0, 100.0, 1.5]), json!([150.0, 100.0, 1.5])],
            )]),
            "ue_2",
        )
        .retained_observations(),
        UePreservation::new(
            Scenario::two_ue_pair(),
            Scenario::roster(&[(
                "ue_2",
                vec![json!([150.0, 100.0, 1.5]), json!([150.0, 100.0, 1.5])],
            )]),
            "ue_2",
        )
        .standalone_observations(),
        "removing ue_1 must leave ue_2's observations identical to its standalone scenario"
    );
}

/// The ordered (tick, ue_id) identity sequence one roster scenario publishes.
struct RowIdentityOrder {
    scenario: Scenario,
}
impl RowIdentityOrder {
    /// Bind the roster scenario without evaluating anything.
    fn new(scenario: Scenario) -> Self {
        Self { scenario }
    }
    /// The (tick, ue_id) pair of every published row, in row order.
    fn observed(&self) -> Vec<Value> {
        self.scenario
            .rows()
            .iter()
            .map(|row| json!([row["tick"], row["ue_id"]]))
            .collect()
    }
}

#[test]
fn orders_rows_by_tick_then_ue_identity() {
    assert_eq!(
        RowIdentityOrder::new(Scenario::roster(&[
            (
                "ue_2",
                vec![json!([100.0, 0.0, 1.5]), json!([100.005, 0.0, 1.5])]
            ),
            (
                "ue_10",
                vec![json!([120.0, 0.0, 1.5]), json!([120.005, 0.0, 1.5])]
            ),
        ]))
        .observed(),
        vec![
            json!([0.0, "ue_10"]),
            json!([0.0, "ue_10"]),
            json!([0.0, "ue_2"]),
            json!([0.0, "ue_2"]),
            json!([1.0, "ue_10"]),
            json!([1.0, "ue_10"]),
            json!([1.0, "ue_2"]),
            json!([1.0, "ue_2"]),
        ],
        "rows must be tick-major with lexicographic string UE order and one downlink/uplink pair per UE"
    );
}

/// The stationarity evidence of one two-UE scenario: whether the stationary
/// UE's link observations stay constant while the other UE moves and time
/// still advances.
struct StationaryConstancy {
    scenario: Scenario,
}
impl StationaryConstancy {
    /// Bind the two-UE scenario without evaluating anything.
    fn new(scenario: Scenario) -> Self {
        Self { scenario }
    }
    /// The stationarity observation: equality of the stationary budget cells
    /// across ticks, with the moving UE's positions and times still advancing.
    fn observation(&self) -> Value {
        let rows = self.scenario.rows();
        let stationary: Vec<Value> = rows
            .iter()
            .filter(|row| row["ue_id"] == json!("ue_2") && row["direction"] == json!("downlink"))
            .map(|row| CsvBudgetRow::new(row).cells())
            .collect();
        json!({
            "stationary_equal": stationary[0] == stationary[1],
            "ue_1_x": [rows[0]["ue_position_m_x"], rows[4]["ue_position_m_x"]],
            "t_s": [rows[0]["t_s"], rows[4]["t_s"]],
        })
    }
}

#[test]
fn keeps_stationary_link_observations_constant() {
    assert_eq!(
        StationaryConstancy::new(Scenario::two_ue_pair()).observation(),
        json!({
            "stationary_equal": true,
            "ue_1_x": [100.0, 100.005],
            "t_s": [0.0, 0.0005],
        }),
        "the moving UE must not leak into the stationary UE's constant link observations"
    );
}

/// The published UE identity sequence of one roster scenario, one entry per
/// observation in canonical row order.
struct RosterIdentitySequence {
    scenario: Scenario,
}
impl RosterIdentitySequence {
    /// Bind the roster scenario without evaluating anything.
    fn new(scenario: Scenario) -> Self {
        Self { scenario }
    }
    /// The ue_id of every published row, in row order.
    fn observed(&self) -> Vec<Value> {
        self.scenario
            .rows()
            .iter()
            .map(|row| row["ue_id"].clone())
            .collect()
    }
}

#[test]
fn supports_a_roster_larger_than_the_example() {
    assert_eq!(
        RosterIdentitySequence::new(Scenario::roster(&[
            ("ue_1", vec![json!([100.0, 0.0, 1.5])]),
            ("ue_2", vec![json!([150.0, 100.0, 1.5])]),
            ("ue_3", vec![json!([80.0, -40.0, 1.5])]),
        ]))
        .observed(),
        vec![
            json!("ue_1"),
            json!("ue_1"),
            json!("ue_2"),
            json!("ue_2"),
            json!("ue_3"),
            json!("ue_3"),
        ],
        "a three-UE roster must produce an ordered downlink/uplink observation pair per UE"
    );
}

/// The per-UE array-power deviations from the bound expected gain when the
/// bound UE carries its own two-column panel in an otherwise default roster.
/// The per-UE array-power deviations from the coherent rows-times-columns
/// expectation when ue_2 alone carries the bound two-column panel in an
/// otherwise default roster: both UEs are always reported, so a missing row
/// or a panel leaked into the other UE fails instead of passing vacuously.
struct DistinctPanelGains {
    columns: u32,
}
impl DistinctPanelGains {
    /// Bind the two-column panel override without authoring anything.
    fn new(columns: u32) -> Self {
        Self { columns }
    }
    /// Every UE's absolute deviations (rounded to 1e-12 so the coherent
    /// binary64 Dirichlet residual compares exactly), one per tick, in
    /// lexicographic UE order.
    fn deviations(&self) -> Value {
        let mut scenario = Scenario::roster(&[
            (
                "ue_1",
                vec![json!([100.0, 0.0, 1.5]), json!([100.005, 0.0, 1.5])],
            ),
            (
                "ue_2",
                vec![json!([150.0, 0.0, 1.5]), json!([150.0, 0.0, 1.5])],
            ),
        ]);
        scenario.configuration["nodes"]["ue_2"]["panel"]["columns"] = json!(self.columns);
        let rows = scenario.rows();
        json!(["ue_1", "ue_2"].map(|ue| {
            let expected = if ue == "ue_2" {
                f64::from(self.columns)
            } else {
                1.0
            };
            json!({
                "ue_id": ue,
                "deviations": rows
                    .iter()
                    .filter(|row| row["ue_id"] == json!(ue)
                        && row["direction"] == json!("downlink"))
                    .map(|row| {
                        let deviation = (row["ue_array_power_gain_linear"]
                            .as_f64()
                            .expect("ue array power gain")
                            - expected)
                            .abs();
                        (deviation * 1e12).round() / 1e12
                    })
                    .collect::<Vec<_>>(),
            })
        }))
    }
}

#[test]
fn applies_distinct_antenna_configurations_per_ue() {
    assert_eq!(
        DistinctPanelGains::new(2).deviations(),
        json!([
            {"ue_id": "ue_1", "deviations": [0.0, 0.0]},
            {"ue_id": "ue_2", "deviations": [0.0, 0.0]},
        ]),
        "each UE must carry its own panel configuration into its own observation; \
         a leaked panel or a dropped row must fail exactly"
    );
}

#[test]
fn reports_ticks_independently_of_observation_count() {
    assert_eq!(
        Scenario::two_ue_pair().summary(),
        json!({"rows": 8}),
        "two ticks and two UEs in both directions must complete eight observations, while progress stays tick-based"
    );
}

/// The completed-tick checkpoint sequence one progress contract observes for
/// one bound scenario.
struct CheckpointSequence {
    scenario: Scenario,
}
impl CheckpointSequence {
    /// Bind the scenario without evaluating anything.
    fn new(scenario: Scenario) -> Self {
        Self { scenario }
    }
    /// The completed-tick counts published at every checkpoint, in order.
    fn observed(&self) -> Vec<u64> {
        let (sender, receiver) = std::sync::mpsc::channel();
        self.scenario.verdict(&Trace::new(sender));
        receiver.iter().collect()
    }
}

#[test]
fn cooperates_at_tick_boundaries_independently_of_the_ue_count() {
    assert_eq!(
        CheckpointSequence::new(Scenario::two_ue_pair()).observed(),
        vec![0, 0, 1, 1, 2],
        "checkpoints must report completed ticks before every UE evaluation, repeating one \
         count per tick, even though each tick writes two rows"
    );
}

#[test]
fn represents_tick_indices_beyond_u32() {
    assert!(
        matches!(
            SlotTime::new(u64::from(u32::MAX) + 1, 0.0005).seconds(),
            Ok(seconds) if seconds == 2_147_483.648
        ),
        "the tick after u32::MAX must keep its exact binary64 slot time"
    );
}

#[test]
fn rejects_tick_indices_beyond_the_binary64_exact_range() {
    assert!(
        SlotTime::new((1 << 53) + 1, 0.0005).seconds().is_err(),
        "a tick index above 2^53 must fail explicitly as a representation error"
    );
}

/// The observation-budget arithmetic of one admitted (tick count, UE count)
/// pair against the bound written row count.
struct AdmittedCountObservation {
    ticks: u64,
    ue_count: u64,
}
impl AdmittedCountObservation {
    /// Bind the admitted counts without extracting or evaluating anything.
    fn new(ticks: u64, ue_count: u64) -> Self {
        Self { ticks, ue_count }
    }
    /// The admitted configuration snapshot binding these counts.
    fn configuration(&self) -> Value {
        json!({"tick_count": self.ticks, "ue_count": self.ue_count})
    }
    /// The checked tick-times-UE budget, or its original failure message.
    fn budget(&self) -> Result<u64, String> {
        let configuration = self.configuration();
        ExpectedObservations::admitted(&configuration)
            .budget()
            .map_err(|error| error.to_string())
    }
    /// The written row count when reconciliation accepts it, or the original
    /// failure message.
    fn reconciliation(&self, written: u64) -> Result<u64, String> {
        let configuration = self.configuration();
        ExpectedObservations::admitted(&configuration)
            .reconcile(written)
            .map(|()| written)
            .map_err(|error| error.to_string())
    }
}

#[test]
fn computes_the_expected_observation_count_from_the_admitted_counts() {
    assert_eq!(
        AdmittedCountObservation::new(2, 2).budget(),
        Ok(8),
        "two ticks and two UEs in two directions must admit eight observations before any row is written"
    );
}

#[test]
fn reconciles_the_written_count_against_the_admitted_counts() {
    assert_eq!(
        AdmittedCountObservation::new(2, 2).reconciliation(8),
        Ok(8),
        "a complete written table must reconcile against the admitted observation budget"
    );
}

#[test]
fn rejects_an_observation_count_that_overflows_u64() {
    assert_eq!(
        AdmittedCountObservation::new(u64::MAX, 2).budget(),
        Err("admitted tick_count times ue_count overflows u64".to_owned()),
        "a tick-times-UE-times-direction product above u64::MAX must fail instead of wrapping"
    );
}

#[test]
fn rejects_a_written_count_that_differs_from_the_admitted_counts() {
    assert_eq!(
        AdmittedCountObservation::new(2, 2).reconciliation(7),
        Err("written 7 rows differ from the admitted 8 observations".to_owned()),
        "a short written table must fail reconciliation before completion is published"
    );
}

/// One two-UE scenario whose later UE carries the bound invalid panel.
struct InvalidLaterUe {
    rows: u32,
}
impl InvalidLaterUe {
    /// Bind the invalid panel dimension without authoring anything.
    fn new(rows: u32) -> Self {
        Self { rows }
    }
    /// The scenario with ue_2's panel rows replaced by the bound value.
    fn scenario(&self) -> Scenario {
        let mut scenario = Scenario::two_ue_pair();
        scenario.configuration["nodes"]["ue_2"]["panel"]["rows"] = json!(self.rows);
        scenario
    }
}

/// One scenario whose later UE carries an out-of-envelope peak gain.
struct InvalidLaterElement {
    peak_gain_dbi: f64,
}
impl InvalidLaterElement {
    /// Bind the invalid peak gain without authoring anything.
    fn new(peak_gain_dbi: f64) -> Self {
        Self { peak_gain_dbi }
    }
    /// Compose the two-UE scenario with the bound peak gain on ue_2.
    fn scenario(&self) -> Scenario {
        let mut scenario = Scenario::two_ue_pair();
        scenario.configuration["nodes"]["ue_2"]["element_parameters"] = json!({
            "horizontal_3db_beamwidth_deg": 65.0, "vertical_3db_beamwidth_deg": 65.0,
            "peak_gain_dbi": self.peak_gain_dbi, "maximum_attenuation_db": 30.0,
            "vertical_sidelobe_attenuation_db": 30.0});
        scenario
    }
}

/// One evaluation of a failing scenario, observing whether the bound
/// configuration scope failed before any output reached the result file.
struct PreflightTrial {
    scenario: Scenario,
    scope: String,
}
impl PreflightTrial {
    /// Bind the scenario and the expected failing scope without evaluating.
    fn new(scenario: Scenario, scope: &str) -> Self {
        Self {
            scenario,
            scope: scope.to_owned(),
        }
    }
    /// "rejected-before-output" when the bound scope fails and one owned
    /// stored result space stays untouched; otherwise the observed text.
    fn verdict(&self) -> String {
        let stored = self.scenario.stored();
        let error = self.scenario.failure_at(&stored).to_string();
        if error.contains(&self.scope) && !stored.csv.exists() {
            "rejected-before-output".to_owned()
        } else {
            error
        }
    }
}

#[test]
fn rejects_an_invalid_later_ue_panel_configuration_before_output() {
    assert_eq!(
        PreflightTrial::new(InvalidLaterUe::new(9).scenario(), "panel of node ue_2").verdict(),
        "rejected-before-output",
        "the invalid later UE panel must fail preflight before any row is emitted"
    );
}

#[test]
fn rejects_an_invalid_later_ue_element_configuration_before_output() {
    assert_eq!(
        PreflightTrial::new(
            InvalidLaterElement::new(500.0).scenario(),
            "element parameters of node ue_2",
        )
        .verdict(),
        "rejected-before-output",
        "the invalid later UE element parameters must fail preflight before any row is emitted"
    );
}

/// The stable category and original cause of one failing scenario.
struct ScientificCategory {
    scenario: Scenario,
}
impl ScientificCategory {
    /// Bind the failing scenario without evaluating it.
    fn new(scenario: Scenario) -> Self {
        Self { scenario }
    }
    /// The category and whether the original cause names its parameter.
    fn observed(&self) -> Value {
        match self.scenario.failure() {
            crate::workload::EvaluationFailure::Scenario(error) => json!({
                "category": error.category(),
                "cause_names_parameter": std::error::Error::source(&error)
                    .expect("original cause").to_string().contains("horizontal_distance_m"),
            }),
            other => panic!("the failure must stay a typed scenario error; observed {other}"),
        }
    }
}

#[test]
fn retains_the_original_scientific_failure_category() {
    assert_eq!(
        ScientificCategory::new(GeometryFailure::new(0, "ue_2").scenario()).observed(),
        json!({"category": "unsupported_link_budget_input", "cause_names_parameter": true}),
        "the typed scientific cause and category must survive the context wrapper"
    );
}

#[test]
fn reports_configuration_failure_without_a_fake_tick() {
    assert!(
        !InvalidLaterUe::new(9)
            .scenario()
            .failure_context()
            .as_object()
            .expect("context object")
            .contains_key("tick"),
        "a configuration failure must not invent a tick"
    );
}

/// One two-UE geometry failure scenario at the bound tick and UE.
struct GeometryFailure {
    tick: usize,
    ue_id: &'static str,
}
impl GeometryFailure {
    /// Compose the two-UE scenario with the bound UE 5 m from the gNB.
    fn new(tick: usize, ue_id: &'static str) -> Self {
        Self { tick, ue_id }
    }
    fn scenario(&self) -> Scenario {
        let mut scenario = Scenario::two_ue_pair();
        scenario.ticks[self.tick][self.ue_id]["position_m"] = json!([5.0, 0.0, 1.5]);
        scenario
    }
    /// The persisted context of the failure.
    fn context(&self) -> Value {
        self.scenario().failure_context()
    }
}

#[test]
fn reports_a_later_ue_geometry_failure() {
    assert_eq!(
        GeometryFailure::new(0, "ue_2").context(),
        json!({
            "scenario_id": "fixture-scenario",
            "tick": 0,
            "t_s": 0.0,
            "ue_id": "ue_2",
            "direction": "downlink",
            "parameter": "/links/ue_2/downlink/horizontal_distance_m",
            "observed": "5",
            "expected": "10 <= horizontal distance <= 5000 m"
        }),
        "the failing later UE and its parameter must be identified at tick zero"
    );
}

#[test]
fn reports_a_later_tick_geometry_failure() {
    assert_eq!(
        GeometryFailure::new(1, "ue_1").context(),
        json!({
            "scenario_id": "fixture-scenario",
            "tick": 1,
            "t_s": 0.0005,
            "ue_id": "ue_1",
            "direction": "downlink",
            "parameter": "/links/ue_1/downlink/horizontal_distance_m",
            "observed": "5",
            "expected": "10 <= horizontal distance <= 5000 m"
        }),
        "the failing later tick must be reported, not only tick zero"
    );
}

/// One two-UE scenario with both UEs out of domain at tick zero, one at the
/// bound ue_1 distance and one at the bound ue_2 distance.
struct FirstFailureOrder {
    ue_1_distance_m: f64,
    ue_2_distance_m: f64,
}
impl FirstFailureOrder {
    /// Bind both UE distances without authoring anything.
    fn new(ue_1_distance_m: f64, ue_2_distance_m: f64) -> Self {
        Self {
            ue_1_distance_m,
            ue_2_distance_m,
        }
    }
    /// Compose the two-UE scenario with both UEs 5-6 m from the gNB.
    fn scenario(&self) -> Scenario {
        let mut scenario = Scenario::two_ue_pair();
        scenario.ticks[0]["ue_1"]["position_m"] = json!([self.ue_1_distance_m, 0.0, 1.5]);
        scenario.ticks[0]["ue_2"]["position_m"] = json!([self.ue_2_distance_m, 0.0, 1.5]);
        scenario
    }
    /// The persisted context of the first failure in canonical link order.
    fn context(&self) -> Value {
        self.scenario().failure_context()
    }
}

#[test]
fn selects_the_first_failure_in_canonical_link_order() {
    assert_eq!(
        FirstFailureOrder::new(5.0, 6.0).context(),
        json!({
            "scenario_id": "fixture-scenario",
            "tick": 0,
            "t_s": 0.0,
            "ue_id": "ue_1",
            "direction": "downlink",
            "parameter": "/links/ue_1/downlink/horizontal_distance_m",
            "observed": "5",
            "expected": "10 <= horizontal distance <= 5000 m"
        }),
        "with both UEs invalid at one tick the lexicographically first UE must be reported"
    );
}

/// The persisted context of one array-response failure of the bound core
/// endpoint label at the bound UE link of a two-UE scenario.
struct ArrayResponseContext {
    endpoint: &'static str,
    residual: Option<f64>,
    ue_id: &'static str,
}
impl ArrayResponseContext {
    /// Bind the endpoint label, optional unresolved residual and UE identity.
    fn new(endpoint: &'static str, residual: Option<f64>, ue_id: &'static str) -> Self {
        Self {
            endpoint,
            residual,
            ue_id,
        }
    }
    /// The persisted context of the array-response failure.
    fn observed(&self) -> Value {
        let cause = match self.residual {
            Some(residual) => aestra_core::BudgetError::UnresolvedResponse(self.endpoint, residual),
            None => aestra_core::BudgetError::ZeroResponse(self.endpoint),
        };
        let error = super::ScenarioEvaluationError::link(
            "fixture-scenario",
            0,
            0.0,
            self.ue_id,
            aestra_core::LinkDirection::Downlink,
            super::ScenarioCause::Budget(cause),
        );
        JobErrorContext.observation(&error)
    }
}

#[test]
fn maps_a_zero_response_to_the_real_ue_identity() {
    assert_eq!(
        ArrayResponseContext::new("ue", None, "ue_2").observed(),
        json!({
            "scenario_id": "fixture-scenario",
            "tick": 0,
            "t_s": 0.0,
            "ue_id": "ue_2",
            "node_id": "ue_2",
            "direction": "downlink",
            "parameter": "/links/ue_2/downlink/array_power",
            "observed": "0",
            "expected": "positive array power for finite logarithmic gain"
        }),
        "the core ue endpoint must map to the evaluated UE identity"
    );
}

#[test]
fn maps_an_unresolved_response_with_its_residual_and_bound() {
    assert_eq!(
        ArrayResponseContext::new("ue", Some(1.0e-23), "ue_2").observed(),
        json!({
            "scenario_id": "fixture-scenario",
            "tick": 0,
            "t_s": 0.0,
            "ue_id": "ue_2",
            "node_id": "ue_2",
            "direction": "downlink",
            "parameter": "/links/ue_2/downlink/array_power",
            "observed": "0.00000000000000000000001",
            "expected": "array power above 1e-22 for resolved logarithmic gain"
        }),
        "the unresolved residual and its 1e-22 bound must be reported"
    );
}

#[test]
fn maps_a_gnb_response_to_the_gnb_identity() {
    assert_eq!(
        ArrayResponseContext::new("gnb", None, "ue_2").observed()["node_id"],
        json!("gnb"),
        "the core gnb endpoint must keep the gNB identity"
    );
}

/// Whether admission rejects the scenario whose carrier equals one of the
/// strict interval endpoints.
struct CarrierEndpointRejection {
    carrier_hz: f64,
}
impl CarrierEndpointRejection {
    /// Bind the endpoint carrier without authoring anything.
    fn new(carrier_hz: f64) -> Self {
        Self { carrier_hz }
    }
    /// The admission verdict: "rejected" when resolution names the carrier.
    fn verdict(&self) -> String {
        let mut scenario = Scenario::valid();
        scenario.configuration["carrier_hz"] = json!(self.carrier_hz);
        match scenario.resolved() {
            Ok(_) => "accepted".to_owned(),
            Err(message) if message.contains("carrier_hz") => "rejected".to_owned(),
            Err(message) => format!("unexpected rejection: {message}"),
        }
    }
}

#[test]
fn rejects_the_lower_carrier_endpoint() {
    assert_eq!(
        CarrierEndpointRejection::new(0.5e9).verdict(),
        "rejected",
        "the lower strict carrier endpoint must be rejected by the catalog check"
    );
}

#[test]
fn rejects_the_upper_carrier_endpoint() {
    assert_eq!(
        CarrierEndpointRejection::new(100e9).verdict(),
        "rejected",
        "the upper strict carrier endpoint must be rejected by the catalog check"
    );
}

/// One arrival at the gate-before-delegate progress boundary: the completed
/// count announced by the evaluation plus the owned release channel of this
/// visit. Dropping the arrival without releasing closes the channel and fails
/// the waiting checkpoint; closing the arrival receiver fails any later
/// checkpoint send, so no test exit path can hang the worker.
struct ProgressArrival {
    completed: u64,
    release: std::sync::mpsc::Sender<()>,
}
impl ProgressArrival {
    /// The completed-tick count announced at this gate.
    fn completed(&self) -> u64 {
        self.completed
    }
    /// Release this gate; the delegate is consulted only after the release.
    fn release(self) {
        let _ = self.release.send(());
    }
}

/// Gate-before-delegate progress: announce the visit on the owned channel,
/// wait for the test controller's release, and only then consult the real
/// delegate, so a cancellation recorded while the gate is held is observed
/// by the permission read. The wait is an owned channel interaction, never a
/// sleep or a shared counter.
struct GateBeforeDelegate {
    delegate: Box<dyn crate::EvaluationProgress + Send>,
    arrivals: std::sync::mpsc::Sender<ProgressArrival>,
}
impl GateBeforeDelegate {
    /// Bind the real delegate and the owned arrival channel without gating.
    fn new(
        delegate: Box<dyn crate::EvaluationProgress + Send>,
        arrivals: std::sync::mpsc::Sender<ProgressArrival>,
    ) -> Self {
        Self { delegate, arrivals }
    }
}
impl crate::EvaluationProgress for GateBeforeDelegate {
    fn checkpoint(&self, completed: u64) -> Result<bool, crate::Failure> {
        let (release, wait) = std::sync::mpsc::channel();
        self.arrivals.send(ProgressArrival { completed, release })?;
        wait.recv().map_err(|cause| -> crate::Failure {
            format!("progress gate release failed: {cause}").into()
        })?;
        self.delegate.checkpoint(completed)
    }
}

/// A progress delegate whose cancellation notice travels an owned channel:
/// permission is granted until the controller's notice arrives.
struct CancelByNotice {
    notice: std::sync::mpsc::Receiver<()>,
}
impl CancelByNotice {
    /// Bind the owned notice channel without requesting cancellation.
    fn new(notice: std::sync::mpsc::Receiver<()>) -> Self {
        Self { notice }
    }
}
impl crate::EvaluationProgress for CancelByNotice {
    fn checkpoint(&self, completed: u64) -> Result<bool, crate::Failure> {
        let _ = completed;
        Ok(matches!(
            self.notice.try_recv(),
            Err(std::sync::mpsc::TryRecvError::Empty)
        ))
    }
}

/// A progress delegate whose checkpoint fails once the controller's notice
/// arrives on the owned channel, standing in for a failing progress resource.
struct FailByNotice {
    notice: std::sync::mpsc::Receiver<()>,
}
impl FailByNotice {
    /// Bind the owned failure notice channel without failing anything.
    fn new(notice: std::sync::mpsc::Receiver<()>) -> Self {
        Self { notice }
    }
}
impl crate::EvaluationProgress for FailByNotice {
    fn checkpoint(&self, completed: u64) -> Result<bool, crate::Failure> {
        let _ = completed;
        match self.notice.try_recv() {
            Ok(()) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                Err("controlled checkpoint fault".into())
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => Ok(true),
        }
    }
}

/// A result session reporting every appended row's UE identity over its
/// owned channel: the row events one evaluation emitted, in write order.
struct RowEventSession {
    events: std::sync::mpsc::Sender<String>,
}
impl crate::result_writer::ResultSession for RowEventSession {
    fn row(&mut self, values: &[Value]) -> Result<(), crate::Failure> {
        let ue_id = values[2].as_str().ok_or("row is missing its ue_id cell")?;
        self.events.send(ue_id.to_owned())?;
        Ok(())
    }
    fn finish(&mut self) -> Result<(), crate::Failure> {
        Ok(())
    }
}

/// A result writer opening sessions that announce every row's UE identity
/// over the owned channel bound here.
struct RecordingWriter {
    events: std::sync::mpsc::Sender<String>,
}
impl RecordingWriter {
    /// Bind the owned row-event channel without writing anything.
    fn new(events: std::sync::mpsc::Sender<String>) -> Self {
        Self { events }
    }
}
impl crate::result_writer::ResultWriter for RecordingWriter {
    fn open(
        &self,
        _: &Path,
        _: &Value,
        _: &Value,
        _: &[crate::result_writer::Column],
    ) -> Result<Box<dyn crate::result_writer::ResultSession>, crate::Failure> {
        Ok(Box::new(RowEventSession {
            events: self.events.clone(),
        }))
    }
}

/// One inter-UE cancellation observation on the two-UE fixture: drives the
/// tick-zero gates in order, records the bound moment while the inter-UE
/// gate is held, and reports the gate counts, the rows emitted before the
/// held gate, the outcome and the final row events as one JSON value.
struct InterUeGateTrial {
    scenario: Scenario,
}
impl InterUeGateTrial {
    /// Bind the two-UE scenario without evaluating it.
    fn new(scenario: Scenario) -> Self {
        Self { scenario }
    }
    /// The composed observation when cancellation is requested while the gate
    /// immediately before the second UE's evaluation of tick zero is held.
    fn observed(&self) -> Value {
        let stored = self.scenario.stored();
        let (notice_tx, notice_rx) = std::sync::mpsc::channel();
        let (arrivals_tx, arrivals_rx) = std::sync::mpsc::channel();
        let (events_tx, events_rx) = std::sync::mpsc::channel();
        let delegate = CancelByNotice::new(notice_rx);
        let progress = GateBeforeDelegate::new(Box::new(delegate), arrivals_tx);
        let writer = RecordingWriter::new(events_tx);
        let scenario = &self.scenario;
        std::thread::scope(|scope| {
            let running = scope.spawn(move || scenario.gated_run(&stored, &writer, &progress));
            let first = arrivals_rx.recv().expect("the first UE gate");
            let first_completed = first.completed();
            first.release();
            let second = arrivals_rx.recv().expect("the inter-UE gate");
            let second_completed = second.completed();
            let rows_before_release: Vec<String> = events_rx.try_iter().collect();
            let _ = notice_tx.send(());
            second.release();
            // Close the controller side before joining: if the evaluation
            // wrongly continues past this gate, its next checkpoint send fails
            // as an operational error instead of blocking forever unreleased.
            drop(arrivals_rx);
            let outcome = running
                .join()
                .expect("the gated evaluation thread")
                .map(|outcome| match outcome {
                    crate::EvaluationOutcome::Complete(_) => "complete".to_owned(),
                    crate::EvaluationOutcome::Cancelled => "cancelled".to_owned(),
                })
                .unwrap_or_else(|error| format!("failed: {error}"));
            let rows: Vec<String> = events_rx.try_iter().collect();
            json!({
                "gates": [first_completed, second_completed],
                "rows_before_release": rows_before_release,
                "outcome": outcome,
                "rows": rows,
            })
        })
    }
}

#[test]
fn cancels_before_evaluating_the_next_ue() {
    assert_eq!(
        InterUeGateTrial::new(Scenario::two_ue_pair()).observed(),
        json!({
            "gates": [0, 0],
            "rows_before_release": ["ue_1", "ue_1"],
            "outcome": "cancelled",
            "rows": []
        }),
        "cancellation recorded while the inter-UE gate is held must prevent the second UE: \
         only the first UE's downlink and uplink observations are ever emitted"
    );
}

#[test]
fn keeps_partial_tick_progress_incomplete() {
    assert_eq!(
        InterUeGateTrial::new(Scenario::two_ue_pair()).observed()["gates"],
        json!([0, 0]),
        "after one of two UEs the inter-UE gate must still carry zero completed ticks"
    );
}

#[test]
fn advances_progress_only_after_every_ue() {
    let (sender, receiver) = std::sync::mpsc::channel();
    let scenario = Scenario::two_ue_pair();
    let summary = scenario.summary_via(&Trace::new(sender));
    assert_eq!(
        json!({"checkpoints": receiver.iter().collect::<Vec<u64>>(), "summary": summary}),
        json!({"checkpoints": [0, 0, 1, 1, 2], "summary": {"rows": 8}}),
        "completion must report two fully completed ticks while the result carries eight directional observations"
    );
}

#[test]
fn cancels_before_a_failing_next_ue_geometry() {
    let failing = GeometryFailure::new(1, "ue_2").scenario();
    assert_eq!(
        json!({
            "cancelled": failing.verdict(&CancelAt::new(1)),
            "failed": failing.verdict(&Permit)
        }),
        json!({"cancelled": "cancelled", "failed": "failed"}),
        "a refusal before the next UE must leave its invalid per-tick geometry unevaluated, \
         while an otherwise identical permitted run fails on it"
    );
}

/// One checkpoint-failure observation on the two-UE fixture: releases the
/// first UE gate, arms the failing delegate while the inter-UE gate is held,
/// and reports the outcome and the emitted row events as one JSON value.
struct CheckpointFaultTrial {
    scenario: Scenario,
}
impl CheckpointFaultTrial {
    /// Bind the two-UE scenario without evaluating it.
    fn new(scenario: Scenario) -> Self {
        Self { scenario }
    }
    /// The composed observation when the progress delegate faults at the gate
    /// immediately before the second UE's evaluation of tick zero.
    fn observed(&self) -> Value {
        let stored = self.scenario.stored();
        let (notice_tx, notice_rx) = std::sync::mpsc::channel();
        let (arrivals_tx, arrivals_rx) = std::sync::mpsc::channel();
        let (events_tx, events_rx) = std::sync::mpsc::channel();
        let delegate = FailByNotice::new(notice_rx);
        let progress = GateBeforeDelegate::new(Box::new(delegate), arrivals_tx);
        let writer = RecordingWriter::new(events_tx);
        let scenario = &self.scenario;
        std::thread::scope(|scope| {
            let running = scope.spawn(move || scenario.gated_run(&stored, &writer, &progress));
            arrivals_rx.recv().expect("the first UE gate").release();
            let second = arrivals_rx.recv().expect("the inter-UE gate");
            let _ = notice_tx.send(());
            second.release();
            // Close the controller side before joining: if the evaluation
            // wrongly continues past this gate, its next checkpoint send fails
            // as an operational error instead of blocking forever unreleased.
            drop(arrivals_rx);
            let outcome = running
                .join()
                .expect("the gated evaluation thread")
                .map(|outcome| match outcome {
                    crate::EvaluationOutcome::Complete(_) => "complete".to_owned(),
                    crate::EvaluationOutcome::Cancelled => "cancelled".to_owned(),
                })
                .unwrap_or_else(|error| format!("failed: {error}"));
            let rows: Vec<String> = events_rx.try_iter().collect();
            json!({"outcome": outcome, "rows": rows})
        })
    }
}

#[test]
fn propagates_checkpoint_failure_before_the_next_ue() {
    assert_eq!(
        CheckpointFaultTrial::new(Scenario::two_ue_pair()).observed(),
        json!({"outcome": "failed: controlled checkpoint fault", "rows": ["ue_1", "ue_1"]}),
        "a checkpoint fault at the inter-UE gate must retain the operational failure \
         and emit no second UE's observations"
    );
}

/// A single-UE scenario under a configured PHY load: static 100 m geometry,
/// a chosen MCS, conducted power and constant bitrate, evaluated for its
/// per-tick PHY and traffic columns. The conducted power places the link
/// budget SNR inside the generated BLER grid: 46 dBm observes about 83.9 dB
/// at 100 m with the fixture antennas, so -18.6 dBm lands mid-waterfall.
struct PhyLoadTrial {
    scenario: Scenario,
}
impl PhyLoadTrial {
    /// Author the static one-UE scenario of `ticks` identical frames with the
    /// bound MCS, conducted power and bitrate.
    fn new(ticks: usize, mcs: u8, power_dbm: f64, bitrate_bps: f64) -> Self {
        let mut scenario = Scenario::roster(&[("ue", vec![json!([100.0, 0.0, 1.5]); ticks])]);
        for direction in ["downlink", "uplink"] {
            scenario.configuration["phy"][direction]["mcs"] = json!(mcs);
            scenario.configuration["phy"][direction]["bitrate_bps"] = json!(bitrate_bps);
        }
        scenario.configuration["radio"] = json!({
            "downlink": {"tx_power_dbm": power_dbm},
            "uplink": {"tx_power_dbm": power_dbm}
        });
        Self { scenario }
    }
    /// The per-tick PHY columns of every written downlink row.
    fn observations(&self) -> Vec<Value> {
        self.scenario
            .rows()
            .iter()
            .filter(|row| row["direction"] == json!("downlink"))
            .map(|row| {
                json!({
                    "delivered": row["phy_delivered"],
                    "errored": row["phy_errored"],
                    "bler": row["phy_bler"],
                    "offered_bits": row["phy_offered_bits"],
                    "goodput_bits": row["phy_goodput_bits"],
                })
            })
            .collect()
    }
    /// The evaluation verdict of the bound scenario: complete, cancelled or
    /// failed.
    fn verdict(&self) -> &'static str {
        self.scenario.verdict(&Permit)
    }
    /// The summed delivered/errored counts and offered/goodput bits of the
    /// whole run plus the constant per-tick BLER of the static link.
    fn load(&self) -> Value {
        let rows = self.observations();
        let sum = |key: &str| rows.iter().filter_map(|row| row[key].as_f64()).sum::<f64>();
        json!({
            "ticks": rows.len(),
            "delivered": sum("delivered"),
            "errored": sum("errored"),
            "offered_bits": sum("offered_bits"),
            "goodput_bits": sum("goodput_bits"),
            "bler": rows.first().and_then(|row| row["bler"].as_f64()),
        })
    }
}

#[test]
fn single_ue_result_carries_phy_and_traffic_columns() {
    let observations = PhyLoadTrial::new(2, 3, -18.6, 2048000.0).observations();
    assert_eq!(
        json!(observations),
        json!([
            {"delivered":1.0,"errored":0.0,"bler":0.0,
                "offered_bits":1024.0,"goodput_bits":1024.0},
            {"delivered":1.0,"errored":0.0,"bler":0.0,
                "offered_bits":1024.0,"goodput_bits":1024.0}
        ]),
        "each tick must carry one delivered block at the configured load: the in-grid link \
         sits below the MCS 3 waterfall, so every looked-up block is delivered with BLER 0"
    );
}

#[test]
fn an_out_of_grid_link_snr_fails_the_job() {
    let verdict = PhyLoadTrial::new(2, 3, 46.0, 2048000.0).verdict();
    assert_eq!(
        verdict, "failed",
        "the 46 dBm fixture link observes about 84 dB SNR, far above the generated grid: \
         offering a whole block there must reject the lookup and fail the job, never \
         fabricate a verdict"
    );
}

#[test]
fn goodput_scales_with_bler() {
    let load = PhyLoadTrial::new(2000, 28, -18.6, 2048000.0).load();
    let delivered_fraction = load["goodput_bits"].as_f64().expect("goodput bits")
        / load["offered_bits"].as_f64().expect("offered bits");
    let expected = 1.0 - load["bler"].as_f64().expect("per-tick bler");
    assert!(
        (delivered_fraction - expected).abs() < 0.05,
        "the delivered fraction {delivered_fraction} of the offered load must track the \
         per-block delivery probability {expected} of the mid-waterfall link"
    );
}

#[test]
fn a_link_below_the_bler_waterfall_delivers_every_block() {
    let load = PhyLoadTrial::new(100, 3, -18.6, 2048000.0).load();
    assert_eq!(
        json!([
            load["delivered"],
            load["errored"],
            load["goodput_bits"],
            load["bler"]
        ]),
        json!([100.0, 0.0, 102400.0, 0.0]),
        "an in-grid link below the MCS 3 waterfall (BLER 0) must deliver every offered block"
    );
}

#[test]
fn a_link_above_the_bler_waterfall_delivers_nothing() {
    let load = PhyLoadTrial::new(100, 28, -22.0, 2048000.0).load();
    assert_eq!(
        json!([
            load["delivered"],
            load["errored"],
            load["goodput_bits"],
            load["bler"]
        ]),
        json!([0.0, 100.0, 0.0, 1.0]),
        "an in-grid link above the MCS 28 waterfall (BLER 1) must error every offered block"
    );
}

#[test]
fn above_capacity_saturates() {
    let load = PhyLoadTrial::new(50, 3, -18.6, 204800000.0).load();
    assert_eq!(
        json!([load["offered_bits"], load["ticks"]]),
        json!([51200.0, 50]),
        "a bitrate one hundred times the per-slot capacity must saturate at the one-block \
         capacity of 1024 bits per tick"
    );
}

#[test]
fn below_capacity_offers_no_whole_blocks() {
    let load = PhyLoadTrial::new(10, 3, 46.0, 1000.0).load();
    assert_eq!(
        json!([
            load["offered_bits"],
            load["delivered"],
            load["goodput_bits"]
        ]),
        json!([0.0, 0.0, 0.0]),
        "a bitrate below one whole block per slot offers nothing: the source emits only \
         whole transport blocks"
    );
}

#[test]
fn verdict_is_seeded_and_reproducible() {
    let first = PhyLoadTrial::new(200, 28, -18.6, 2048000.0).observations();
    let second = PhyLoadTrial::new(200, 28, -18.6, 2048000.0).observations();
    let scenario = Scenario::valid();
    assert_eq!(
        json!({
            "reproduced": first == second,
            "seed": scenario.configuration()["phy"]["downlink"]["seed"],
            "curve_version": scenario.provenance()["bler_curves"]["version"],
        }),
        json!({"reproduced": true, "seed": 42, "curve_version": "pdsch-bler-v1"}),
        "a mid-waterfall run must replay its identical verdicts from the recorded seed, and \
         the resolved configuration and provenance must record the seed and curve version"
    );
}

impl Scenario {
    /// The committed PHY + traffic acceptance fixture: one static UE at
    /// 100 m, mid-waterfall on the MCS 28 curve, loaded at exactly the
    /// one-block-per-slot capacity, so every tick draws a seeded verdict.
    fn committed_phy_traffic() -> Self {
        let fixture: Value =
            serde_json::from_str(include_str!("../../tests/fixtures/phy-traffic.json"))
                .expect("committed PHY traffic scenario fixture");
        Self {
            configuration: fixture["configuration"].clone(),
            ticks: fixture["ticks"].clone(),
        }
    }
}

/// Both directions' seeded-waterfall accounting over the committed 64-tick fixture.
struct CommittedWaterfall;
impl CommittedWaterfall {
    fn direction_summary(cells: &[Value], drawn: bool) -> Value {
        let summed = |index: usize| {
            cells
                .iter()
                .filter_map(|row| row[index].as_f64())
                .sum::<f64>()
        };
        json!({
            "rows": cells.len(),
            "one_verdict_per_tick": cells.iter().all(|row| {
                row[3] == json!(1024.0)
                    && row[0].as_f64().unwrap_or(0.0) + row[1].as_f64().unwrap_or(0.0) == 1.0
            }),
            "drawn": drawn,
            "goodput_minus_delivered_bits": summed(4) - 1024.0 * summed(0),
        })
    }
    fn expected_direction() -> Value {
        json!({
            "rows": 64,
            "one_verdict_per_tick": true,
            "drawn": true,
            "goodput_minus_delivered_bits": 0.0,
        })
    }
    fn observation(&self) -> Value {
        let scenario = Scenario::committed_phy_traffic();
        let verdicts = UeVerdicts::new(&scenario, "ue");
        json!({
            "downlink": Self::direction_summary(&verdicts.cells_for("downlink"), verdicts.drawn_for("downlink")),
            "uplink": Self::direction_summary(&verdicts.cells_for("uplink"), verdicts.drawn_for("uplink")),
        })
    }
}

#[test]
fn committed_phy_traffic_scenario_exercises_the_seeded_waterfall() {
    assert_eq!(
        CommittedWaterfall.observation(),
        json!({
            "downlink": CommittedWaterfall::expected_direction(),
            "uplink": CommittedWaterfall::expected_direction(),
        }),
        "the committed scenario must offer one whole block per tick in each direction, \
         decide every block by the seeded draw in both directions, and account goodput \
         as exactly the delivered block bits in each direction"
    );
}

#[test]
fn committed_phy_traffic_scenario_replays_from_its_recorded_seed() {
    let first = Scenario::committed_phy_traffic();
    let second = Scenario::committed_phy_traffic();
    assert_eq!(
        json!({
            "replayed": json!(first.rows()) == json!(second.rows()),
            "seed": first.configuration()["phy"]["downlink"]["seed"],
            "curve_version": first.provenance()["bler_curves"]["version"],
        }),
        json!({"replayed": true, "seed": 42, "curve_version": "pdsch-bler-v1"}),
        "re-running the committed seeded scenario must replay identical rows, and the \
         resolved configuration and provenance must record the seed and curve version"
    );
}

/// A multi-UE scenario on the MCS 28 mid-waterfall link at the bound static
/// UE positions, loaded at the one-block-per-tick capacity: the seeded draw
/// actually decides a verdict every tick, so any cross-UE stream coupling
/// would surface in the verdict columns.
fn waterfall_roster(ue_positions: &[(&str, Vec<Value>)]) -> Scenario {
    let mut scenario = Scenario::roster(ue_positions);
    for direction in ["downlink", "uplink"] {
        scenario.configuration["phy"][direction]["mcs"] = json!(28);
        scenario.configuration["phy"][direction]["bitrate_bps"] = json!(2048000.0);
    }
    scenario.configuration["radio"] = json!({
        "downlink": {"tx_power_dbm": -18.6},
        "uplink": {"tx_power_dbm": -18.6}
    });
    scenario
}

/// One UE's per-row PHY verdict columns inside one scenario: the immutable
/// scenario-and-identity pair whose observation is the seeded verdict trail.
struct UeVerdicts<'a> {
    scenario: &'a Scenario,
    ue_id: &'a str,
}
impl<'a> UeVerdicts<'a> {
    /// Bind the scenario and the observed UE identity without evaluating.
    fn new(scenario: &'a Scenario, ue_id: &'a str) -> Self {
        Self { scenario, ue_id }
    }
    /// This UE's verdict cells for one direction over the bound scenario.
    fn cells_for(&self, direction: &str) -> Vec<Value> {
        LinkVerdictTrail::new(&self.scenario.rows(), self.ue_id, direction).cells()
    }
    /// Whether this UE's downlink verdict trail is genuinely draw-driven.
    fn drawn(&self) -> bool {
        self.drawn_for("downlink")
    }
    /// Whether one direction's verdict trail mixes delivered and errored
    /// blocks, so an all-zero or all-delivered trail — which any shared or
    /// misderived stream would also produce — cannot pass as draw evidence.
    fn drawn_for(&self, direction: &str) -> bool {
        LinkVerdictTrail::new(&self.scenario.rows(), self.ue_id, direction).drawn()
    }
}

/// One (UE, direction) link's seeded verdict trail extracted from completed
/// scenario rows: the bound row slice, UE identity and link direction whose
/// behavior yields the verdict cells and the draw-driven evidence.
struct LinkVerdictTrail<'a> {
    rows: &'a [Value],
    ue_id: &'a str,
    direction: &'a str,
}
impl<'a> LinkVerdictTrail<'a> {
    /// Bind the written rows and the observed link without extracting cells.
    fn new(rows: &'a [Value], ue_id: &'a str, direction: &'a str) -> Self {
        Self {
            rows,
            ue_id,
            direction,
        }
    }
    /// This link's per-tick PHY verdict cells in row order.
    fn cells(&self) -> Vec<Value> {
        self.rows
            .iter()
            .filter(|row| {
                row["ue_id"] == json!(self.ue_id) && row["direction"] == json!(self.direction)
            })
            .map(|row| {
                json!([
                    row["phy_delivered"],
                    row["phy_errored"],
                    row["phy_bler"],
                    row["phy_offered_bits"],
                    row["phy_goodput_bits"],
                ])
            })
            .collect()
    }
    /// Whether this link's trail mixes delivered and errored blocks, so an
    /// all-zero or all-delivered trail — which any shared or misderived
    /// stream would also produce — cannot pass as draw evidence.
    fn drawn(&self) -> bool {
        let cells = self.cells();
        let summed = |index: usize| {
            cells
                .iter()
                .filter_map(|row| row[index].as_f64())
                .sum::<f64>()
        };
        summed(0) > 0.0 && summed(1) > 0.0
    }
}

/// The per-row PHY verdict columns of one retained UE inside a paired
/// roster, compared against the same UE's standalone scenario under the
/// identical mid-waterfall load in the bound direction.
struct UeVerdictPreservation {
    paired: Scenario,
    single: Scenario,
    ue_id: &'static str,
    direction: &'static str,
}
impl UeVerdictPreservation {
    /// Bind the paired roster, the standalone scenario, the retained UE and
    /// the observed link direction.
    fn new(
        paired: Scenario,
        single: Scenario,
        ue_id: &'static str,
        direction: &'static str,
    ) -> Self {
        Self {
            paired,
            single,
            ue_id,
            direction,
        }
    }
    /// The retained UE's verdict cells inside the paired roster.
    fn retained_verdicts(&self) -> Vec<Value> {
        UeVerdicts::new(&self.paired, self.ue_id).cells_for(self.direction)
    }
    /// Whether the retained UE's paired-roster trail is draw-driven.
    fn retained_drawn(&self) -> bool {
        UeVerdicts::new(&self.paired, self.ue_id).drawn_for(self.direction)
    }
    /// The same UE's verdict cells in its standalone scenario.
    fn standalone_verdicts(&self) -> Vec<Value> {
        UeVerdicts::new(&self.single, self.ue_id).cells_for(self.direction)
    }
}

/// The two mid-waterfall UE positions of the preservation trials: both links
/// sit on the MCS 28 waterfall, so both verdict columns are draw-driven.
fn waterfall_pair() -> [(&'static str, Vec<Value>); 2] {
    [
        ("ue_1", vec![json!([100.0, 0.0, 1.5]); 200]),
        ("ue_2", vec![json!([110.0, 0.0, 1.5]); 200]),
    ]
}

#[test]
fn adding_or_removing_a_ue_does_not_change_other_verdicts() {
    let pair = waterfall_pair();
    let added = UeVerdictPreservation::new(
        waterfall_roster(&pair),
        waterfall_roster(&[pair[0].clone()]),
        "ue_1",
        "downlink",
    );
    let removed = UeVerdictPreservation::new(
        waterfall_roster(&pair),
        waterfall_roster(&[pair[1].clone()]),
        "ue_2",
        "downlink",
    );
    assert_eq!(
        json!({
            "added": added.retained_verdicts() == added.standalone_verdicts(),
            "removed": removed.retained_verdicts() == removed.standalone_verdicts(),
            "drawn": added.retained_drawn() && removed.retained_drawn(),
        }),
        json!({"added": true, "removed": true, "drawn": true}),
        "each UE draws from its own per-node stream, so adding ue_2 must leave ue_1's \
         verdict columns unchanged and removing ue_1 must leave ue_2's unchanged, with \
         both retained trails mixing delivered and errored blocks"
    );
}

#[test]
fn multi_ue_result_reproduces_from_the_seed() {
    let scenario = waterfall_roster(&waterfall_pair());
    let every_ue_drawn = ["ue_1", "ue_2"]
        .into_iter()
        .all(|ue| UeVerdicts::new(&scenario, ue).drawn());
    assert_eq!(
        json!({
            "reproduced": json!(scenario.rows()) == json!(scenario.rows()),
            "drawn": every_ue_drawn,
        }),
        json!({"reproduced": true, "drawn": true}),
        "re-running the same multi-UE job must replay every UE's draw-driven verdict \
         columns from the single recorded seed"
    );
}

/// The two-UE mid-waterfall fixture with the uplink conducted power offset
/// (-20.6 dBm vs -18.6 dBm downlink) that places both directions on the MCS
/// 28 waterfall: the 2 dB lower uplink power offsets the 2 dB quieter gNodeB
/// receiver, so uplink and downlink SNRs coincide on the same waterfall.
fn bidirectional_waterfall_roster(ue_positions: &[(&str, Vec<Value>)]) -> Scenario {
    let mut scenario = waterfall_roster(ue_positions);
    scenario.configuration["radio"]["uplink"]["tx_power_dbm"] = json!(-20.6);
    scenario
}

#[test]
fn adding_or_removing_a_ue_does_not_change_other_uplink_verdicts() {
    let pair = waterfall_pair();
    let added = UeVerdictPreservation::new(
        bidirectional_waterfall_roster(&pair),
        bidirectional_waterfall_roster(&[pair[0].clone()]),
        "ue_1",
        "uplink",
    );
    let removed = UeVerdictPreservation::new(
        bidirectional_waterfall_roster(&pair),
        bidirectional_waterfall_roster(&[pair[1].clone()]),
        "ue_2",
        "uplink",
    );
    assert_eq!(
        json!({
            "added": added.retained_verdicts() == added.standalone_verdicts(),
            "removed": removed.retained_verdicts() == removed.standalone_verdicts(),
            "drawn": added.retained_drawn() && removed.retained_drawn(),
        }),
        json!({"added": true, "removed": true, "drawn": true}),
        "the gNodeB draws on a per-link stream for each UE, so adding ue_2 must \
         leave ue_1's uplink verdict columns unchanged and removing ue_1 must leave \
         ue_2's unchanged, with both retained trails mixing delivered and errored blocks"
    );
}

/// Two replays of one two-UE bidirectional mid-waterfall job, checking both
/// directions' verdict columns for every UE.
struct BidirectionalWaterfallReplay {
    scenario: Scenario,
}
impl BidirectionalWaterfallReplay {
    /// The per-link replay and draw evidence keyed by `(ue_id, direction)`,
    /// carrying the exact mismatching ticks and cells whenever two runs differ.
    fn observation(&self) -> Value {
        let first = self.scenario.rows();
        let second = self.scenario.rows();
        let mut links = serde_json::Map::new();
        for ue_id in ["ue_1", "ue_2"] {
            for direction in ["downlink", "uplink"] {
                let run = LinkVerdictTrail::new(&first, ue_id, direction);
                let replay = LinkVerdictTrail::new(&second, ue_id, direction).cells();
                let mismatches: Vec<Value> = run
                    .cells()
                    .into_iter()
                    .zip(replay)
                    .enumerate()
                    .filter(|(_, (left, right))| left != right)
                    .map(|(tick, (left, right))| {
                        json!({"tick": tick, "first": left, "second": right})
                    })
                    .collect();
                links.insert(
                    format!("{ue_id}/{direction}"),
                    json!({
                        "replayed": mismatches.is_empty(),
                        "drawn": run.drawn(),
                        "mismatches": mismatches,
                    }),
                );
            }
        }
        Value::Object(links)
    }
}

#[test]
fn multi_ue_uplink_reproduces_from_the_seed() {
    assert_eq!(
        BidirectionalWaterfallReplay {
            scenario: bidirectional_waterfall_roster(&waterfall_pair()),
        }
        .observation(),
        json!({
            "ue_1/downlink": {"replayed": true, "drawn": true, "mismatches": []},
            "ue_1/uplink": {"replayed": true, "drawn": true, "mismatches": []},
            "ue_2/downlink": {"replayed": true, "drawn": true, "mismatches": []},
            "ue_2/uplink": {"replayed": true, "drawn": true, "mismatches": []},
        }),
        "re-running a two-UE bidirectional job from the same seed must replay every \
         UE's downlink and uplink verdict columns, each genuinely driven by seeded draws"
    );
}

#[test]
fn admission_rejects_unknown_phy_scope() {
    let verdict = |field: &str, value: Value| {
        let mut scenario = Scenario::valid();
        scenario.configuration["phy"]["downlink"][field] = value;
        match scenario.resolved() {
            Ok(_) => "accepted".to_owned(),
            Err(message) => message,
        }
    };
    assert_eq!(
        json!({
            "channel": verdict("channel", json!("pusch")).contains("phy channel"),
            "low_mcs": verdict("mcs", json!(2)).contains("phy mcs"),
            "high_mcs": verdict("mcs", json!(29)).contains("phy mcs"),
            "tbs": verdict("tbs_bits", json!(4096)).contains("phy tbs_bits"),
            "zero_bitrate": verdict("bitrate_bps", json!(0.0)).contains("phy bitrate_bps"),
            "negative_bitrate": verdict("bitrate_bps", json!(-5.0))
                .contains("phy bitrate_bps"),
        }),
        json!({
            "channel": true,
            "low_mcs": true,
            "high_mcs": true,
            "tbs": true,
            "zero_bitrate": true,
            "negative_bitrate": true
        }),
        "every out-of-scope PHY input must fail at admission naming its phy field"
    );
}

/// The first two ticks of the committed mid-waterfall fixture, observed per direction.
struct TwoTickBidirectionalRun;
impl TwoTickBidirectionalRun {
    fn observation(&self) -> Value {
        let mut scenario = Scenario::committed_phy_traffic();
        scenario
            .ticks
            .as_array_mut()
            .expect("fixture frames")
            .truncate(2);
        let rows = scenario.rows();
        json!({
            "summary_rows": rows.len(),
            "identities": rows.iter().map(|row| json!([row["tick"], row["direction"], row["phy_offered_bits"]])).collect::<Vec<_>>(),
            "verdicts_present": rows.iter().all(|row| row["phy_delivered"].is_number()
                && row["phy_errored"].is_number() && row["phy_bler"].is_number()
                && row["phy_goodput_bits"].is_number()),
        })
    }
}

#[test]
fn bidirectional_execution_emits_one_row_per_direction() {
    assert_eq!(
        TwoTickBidirectionalRun.observation(),
        json!({
            "summary_rows": 4,
            "identities": [
                [0.0, "downlink", 1024.0], [0.0, "uplink", 1024.0],
                [1.0, "downlink", 1024.0], [1.0, "uplink", 1024.0],
            ],
            "verdicts_present": true,
        }),
        "two ticks of one UE must emit one downlink and one uplink row per tick, each \
         carrying its own offered bits and complete per-direction PHY verdict fields"
    );
}

/// The read-back CSV export of the bidirectional fixture in its own stored space.
struct CsvExportRoundTrip;
impl CsvExportRoundTrip {
    /// The direction cells and per-direction radio/PHY sections of the export.
    fn observation(&self) -> Value {
        let scenario = Scenario::valid();
        let stored = scenario.stored();
        let frames = MemoryTicks::new(scenario.ticks.as_array().expect("fixture frames"));
        TimelineWorkload::new(&scenario.decoded())
            .controlled(
                &super::TimelineExecution::new(
                    "fixture-scenario",
                    &CsvResultWriter,
                    &stored.csv,
                    &scenario.provenance(),
                    &scenario.admitted_configuration(),
                ),
                &frames,
                &Permit,
            )
            .expect("complete the bidirectional fixture");
        let exported = crate::result_writer::read(&stored.csv).expect("read back exported CSV");
        let direction_index = exported
            .header
            .iter()
            .position(|label| label == "direction")
            .expect("exported header carries the direction dimension");
        json!({
            "directions": exported.rows.iter().map(|row| row[direction_index].clone()).collect::<Vec<_>>(),
            "dl_radio": exported.configuration["radio"]["downlink"],
            "ul_phy": exported.configuration["phy"]["uplink"],
        })
    }
}

#[test]
fn direction_dimension_round_trips_through_export() {
    assert_eq!(
        CsvExportRoundTrip.observation(),
        json!({
            "directions": ["downlink", "uplink", "downlink", "uplink"],
            "dl_radio": {"tx_power_dbm": 46.0, "rx_noise_figure_db": 7.0},
            "ul_phy": {"channel": "pusch", "mcs": 3, "tbs_bits": 1024, "seed": 42, "bitrate_bps": 1000.0},
        }),
        "the exported CSV must preserve the direction column and per-direction radio/PHY metadata"
    );
}

/// Tick-zero parity of both directions of the bidirectional fixture against
/// the committed 70-digit bidirectional scenario reference.
struct ScenarioReferenceParity;
impl ScenarioReferenceParity {
    fn observation(&self) -> Value {
        let reference: Value = serde_json::from_str(include_str!(
            "../../../../docs/science/reference/scenario/independent.json"
        ))
        .expect("decode the committed bidirectional scenario reference");
        let mut scenario = Scenario::valid();
        scenario.ticks[0]["ue"]["orientation"] =
            json!({"bearing_deg":0.0,"downtilt_deg":0.0,"slant_deg":0.0});
        let rows = scenario.rows();
        let endpoint = |index: usize, key: &str| -> f64 {
            let expected = reference["endpoints"]["start"][key]["snr_db"]
                .as_str()
                .expect("reference decimal");
            let observed = rows[index]["snr_db"].as_f64().expect("row snr");
            (observed - expected.parse::<f64>().expect("numeric decimal")).abs()
        };
        json!({
            "dl_within_tolerance": endpoint(0, "expected") <= 1e-8,
            "ul_within_tolerance": endpoint(1, "uplink_expected") <= 1e-8,
            "path_loss_equal": (rows[0]["propagation_path_loss_db"].as_f64().unwrap_or(0.0)
                - rows[1]["propagation_path_loss_db"].as_f64().unwrap_or(1.0)).abs() <= 1e-12,
        })
    }
}

#[test]
fn bidirectional_scenario_matches_committed_both_direction_reference() {
    assert_eq!(
        ScenarioReferenceParity.observation(),
        json!({"dl_within_tolerance": true, "ul_within_tolerance": true, "path_loss_equal": true}),
        "both direction rows at tick zero must match the independent 70-digit reference within 1e-8 dB"
    );
}
