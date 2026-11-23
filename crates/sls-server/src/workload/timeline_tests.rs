use super::{
    ExpectedObservations, FrameContract, FrameValidation, NodeLimits, ObservationBudget,
    Orientation, SlotTime, TickSeconds, TickState, TimelineEvaluation, TimelineInput,
    TimelineWorkload,
};
use crate::result_writer::CsvResultWriter;
use crate::workload::array::{BudgetInput, BudgetWorkload};
use crate::workload::{Evaluation, ScalarObservation, ScenarioParsing};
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
                "schema_version":2,
                "carrier_hz":3.5e9,
                "model":{"id":"uma-los-link-budget"},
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
                "schema_version":2,
                "carrier_hz":3.5e9,
                "model":{"id":"uma-los-link-budget"},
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
        let space = match std::env::var_os("SLS_TEST_RUNTIME_ROOT") {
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
        TimelineWorkload::new(&self.decoded()).provenance()
    }
    /// Observe the CSV result rows one tick source produces for this scenario.
    fn rows_via(&self, stored: &Stored, ticks: &dyn crate::workload::TickFrames) -> Vec<Value> {
        let writer = CsvResultWriter;
        match TimelineWorkload::new(&self.decoded()).controlled(
            ticks,
            &writer,
            &stored.csv,
            &self.provenance(),
            &self.admitted_configuration(),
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
            &frames,
            &writer,
            &stored.csv,
            &self.provenance(),
            &self.admitted_configuration(),
            progress,
        ) {
            Ok(crate::EvaluationOutcome::Complete(_)) => "complete",
            Ok(crate::EvaluationOutcome::Cancelled) => "cancelled",
            Err(_) => "failed",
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
        let stored = self.stored();
        let frames = MemoryTicks::new(self.ticks.as_array().expect("fixture frames"));
        let writer = CsvResultWriter;
        match TimelineWorkload::new(&self.decoded()).controlled(
            &frames,
            &writer,
            &stored.csv,
            &self.provenance(),
            &self.admitted_configuration(),
            &Permit,
        ) {
            Ok(crate::EvaluationOutcome::Complete(summary)) => summary,
            other => panic!("a permitted timeline must complete; observed {other:?}"),
        }
    }
    fn resolved(&self) -> Result<Value, String> {
        TimelineWorkload::new(&self.decoded())
            .resolved()
            .map_err(|error| error.to_string())
    }
    /// Validate one frame against this scenario's resolved node roster.
    fn frame_verdict(frame: Value) -> Result<Value, String> {
        let resolved = Self::valid().resolved().expect("resolved scenario");
        let frame: std::collections::BTreeMap<String, TickState> =
            serde_json::from_value(frame).map_err(|cause| cause.to_string())?;
        FrameContract::new(&resolved["nodes"])
            .validated(&frame)
            .map_err(|cause| cause.to_string())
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
        json!({"schema_version":2,"kind":"link.uma-los.timeline",
            "model":{"id":"uma-los-link-budget","revision":"uma-los-timeline-v3"},
            "carrier_hz":3.5e9,"polarization":"matched-single",
            "radio":{"total_conducted_power_dbm":46.0,"channel_bandwidth_hz":20000000.0,
                "subcarrier_spacing_hz":30000.0,"source_temperature_k":290.0,"ue_noise_figure_db":7.0},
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

#[test]
fn validates_a_frame_for_every_declared_node() {
    let frame = Scenario::verbatim_ticks()[0].clone();
    let accepted = Scenario::frame_verdict(frame.clone()).expect("valid frame");
    assert_eq!(
        accepted, frame,
        "a frame carrying the complete pose of every declared node must validate"
    );
}

#[test]
fn requires_every_declared_node_in_each_frame() {
    let mut frame = Scenario::verbatim_ticks()[0].clone();
    frame.as_object_mut().expect("frame object").remove("gnb");
    assert_eq!(
        Scenario::frame_verdict(frame),
        Err("each tick frame must contain exactly the declared nodes".to_owned()),
        "omitting the stationary gnb must be rejected by the frame contract"
    );
}

#[test]
fn rejects_a_frame_missing_a_declared_node() {
    let mut frame = Scenario::verbatim_ticks()[0].clone();
    frame.as_object_mut().expect("frame object").remove("ue");
    assert_eq!(
        Scenario::frame_verdict(frame),
        Err("each tick frame must contain exactly the declared nodes".to_owned()),
        "a frame missing a declared node must be rejected by the frame contract"
    );
}

#[test]
fn rejects_a_frame_with_an_extra_node() {
    let mut frame = Scenario::verbatim_ticks()[0].clone();
    frame["relay"] = json!({"position_m":[50,0,1.5],
        "orientation":{"bearing_deg":0,"downtilt_deg":0,"slant_deg":0}});
    assert_eq!(
        Scenario::frame_verdict(frame),
        Err("each tick frame must contain exactly the declared nodes".to_owned()),
        "a frame carrying a node outside the declared roster must be rejected by the frame contract"
    );
}

#[test]
fn rejects_an_out_of_range_frame_position() {
    let mut frame = Scenario::verbatim_ticks()[0].clone();
    frame["ue"]["position_m"] = json!([-20000, 0, 1.5]);
    assert_eq!(
        Scenario::frame_verdict(frame),
        Err("position_m must be finite within [-10000,10000]".to_owned()),
        "an out-of-range frame position must be rejected by the frame contract"
    );
}

#[test]
fn rejects_an_out_of_range_frame_orientation() {
    let mut frame = Scenario::verbatim_ticks()[0].clone();
    frame["ue"]["orientation"]["bearing_deg"] = json!(300);
    assert_eq!(
        Scenario::frame_verdict(frame),
        Err("orientation must be finite within [-180,180]".to_owned()),
        "an out-of-range frame orientation must be rejected by the frame contract"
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
schema_version = 2
kind = "link.uma-los.timeline"
carrier_hz = 3500000000

[model]
id = "uma-los-link-budget"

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
        "a schema_version other than 2 must be rejected before queueing"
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
            &frames,
            &writer,
            &stored.csv,
            &scenario.provenance(),
            &scenario.admitted_configuration(),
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
                    "noise_equivalent_bandwidth_hz [Hz]"
                ],
                "rows": [
                    [0.0, 0.0, "ue", 100.0, 1.5, 83.87447947566167],
                    [1.0, 0.0005, "ue", 100.005, 1.5, 83.87412261074631],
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
            &frames,
            &writer,
            &stored.csv,
            &scenario.provenance(),
            &scenario.admitted_configuration(),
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
            .map(|row| row["tick"].clone())
            .collect::<Vec<_>>(),
        vec![json!(0.0), json!(1.0)],
        "ticks must be reported in admission order"
    );
}

#[test]
fn derives_t_s_from_the_slot_duration() {
    let rows = Scenario::valid().rows();
    assert_eq!(
        rows.iter()
            .map(|row| row["t_s"].clone())
            .collect::<Vec<_>>(),
        vec![json!(0.0), json!(0.0005)],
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
        rows[1]["gnb_element_gain_dbi"].as_f64() > rows[0]["gnb_element_gain_dbi"].as_f64(),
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
            .map(|row| CsvBudgetRow::new(row).cells())
            .collect::<Vec<_>>(),
        independent,
        "each tick must equal the accepted scalar link budget for its own geometry"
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
        rows[1]["t_s"].clone(),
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
        rows[1]["t_s"].clone(),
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
        vec![json!(25.0), json!(25.0)],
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
            rows[1]["gnb_position_m_y"],
            rows[1]["propagation_horizontal_distance_m"]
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
                .filter(|row| row["ue_id"] == json!(self.ue_id))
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
            json!([0.0, "ue_2"]),
            json!([1.0, "ue_10"]),
            json!([1.0, "ue_2"]),
        ],
        "rows must be tick-major with lexicographic string UE order, never declaration order"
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
            .filter(|row| row["ue_id"] == json!("ue_2"))
            .map(|row| CsvBudgetRow::new(row).cells())
            .collect();
        json!({
            "stationary_equal": stationary[0] == stationary[1],
            "ue_1_x": [rows[0]["ue_position_m_x"], rows[2]["ue_position_m_x"]],
            "t_s": [rows[0]["t_s"], rows[2]["t_s"]],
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
        vec![json!("ue_1"), json!("ue_2"), json!("ue_3")],
        "a three-UE roster must produce one ordered observation per UE, not a hardcoded two"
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
                    .filter(|row| row["ue_id"] == json!(ue))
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
        json!({"rows": 4}),
        "two ticks and two UEs must complete four observations, while progress stays tick-based"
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
        vec![0, 1, 2],
        "checkpoints must report completed ticks even though each tick writes two rows"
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
        Ok(4),
        "two ticks and two UEs must admit exactly four observations before any row is written"
    );
}

#[test]
fn reconciles_the_written_count_against_the_admitted_counts() {
    assert_eq!(
        AdmittedCountObservation::new(2, 2).reconciliation(4),
        Ok(4),
        "a complete written table must reconcile against the admitted observation budget"
    );
}

#[test]
fn rejects_an_observation_count_that_overflows_u64() {
    assert_eq!(
        AdmittedCountObservation::new(u64::MAX, 2).budget(),
        Err("admitted tick_count times ue_count overflows u64".to_owned()),
        "a tick-times-UE product above u64::MAX must fail instead of wrapping"
    );
}

#[test]
fn rejects_a_written_count_that_differs_from_the_admitted_counts() {
    assert_eq!(
        AdmittedCountObservation::new(2, 2).reconciliation(3),
        Err("written 3 rows differ from the admitted 4 observations".to_owned()),
        "a short written table must fail reconciliation before completion is published"
    );
}
