use super::{
    FrameContract, NodeLimits, Orientation, TimelineEvaluation, TimelineInput, TimelineWorkload,
};
use crate::result_writer::CsvResultWriter;
use crate::tick_store::TickStore;
use crate::workload::array::{BudgetInput, BudgetWorkload};
use crate::workload::{Evaluation, ScalarObservation};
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
    path: PathBuf,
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
                "schema_version":1,
                "carrier_hz":3.5e9,
                "model":{"id":"uma-los-link-budget"},
                "nodes":{
                    "gnb":{"position_m":[0,0,25],
                        "orientation":{"bearing_deg":0,"downtilt_deg":0,"slant_deg":0},
                        "panel":{"rows":4,"columns":4,"horizontal_spacing_wavelengths":0.5,
                            "vertical_spacing_wavelengths":0.5}},
                    "ue":{"panel":{"rows":1,"columns":1,"horizontal_spacing_wavelengths":0.5,
                            "vertical_spacing_wavelengths":0.5}}}}),
            ticks: Scenario::verbatim_ticks(),
        }
    }
    fn decoded(&self) -> TimelineInput {
        serde_json::from_value(self.configuration.clone()).expect("valid scenario wire")
    }
    fn moving() -> Self {
        let mut scenario = Self::valid();
        scenario.ticks[1]["ue"]["position_m"] = json!([200, 0, 1.5]);
        scenario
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
        let path = space.path().join("scenario.ticks");
        let csv = space.path().join("scenario.csv");
        let mut appender = TickStore::new(&path)
            .appender()
            .expect("open fixture appender");
        for frame in self.ticks.as_array().expect("fixture frames") {
            appender.append(frame).expect("append fixture tick");
        }
        Stored {
            _space: space,
            path,
            csv,
        }
    }
    fn configuration(&self) -> Value {
        TimelineWorkload::new(&self.decoded())
            .resolved()
            .expect("resolve the fixture scenario")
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
            &self.configuration(),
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
        let store = TickStore::new(&stored.path);
        self.rows_via(&stored, &store)
    }
    fn memory_rows(&self) -> Vec<Value> {
        let stored = self.stored();
        let frames = MemoryTicks::new(self.ticks.as_array().expect("fixture frames"));
        self.rows_via(&stored, &frames)
    }
    fn verdict(&self, progress: &dyn crate::EvaluationProgress) -> &'static str {
        let stored = self.stored();
        let store = TickStore::new(&stored.path);
        let writer = CsvResultWriter;
        match TimelineWorkload::new(&self.decoded()).controlled(
            &store,
            &writer,
            &stored.csv,
            &self.provenance(),
            &self.configuration(),
            progress,
        ) {
            Ok(crate::EvaluationOutcome::Complete(_)) => "complete",
            Ok(crate::EvaluationOutcome::Cancelled) => "cancelled",
            Err(_) => "failed",
        }
    }
    fn budget(&self, tick: usize) -> Value {
        let position = self.ticks[tick]["ue"]["position_m"].clone();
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
    fn resolved(&self) -> Result<Value, String> {
        TimelineWorkload::new(&self.decoded())
            .resolved()
            .map_err(|error| error.to_string())
    }
    fn contract() -> FrameContract {
        let resolved = Self::valid().resolved().expect("resolved scenario");
        FrameContract::new(&resolved["nodes"])
    }
    fn verbatim_ticks() -> Value {
        json!([
            {"ue":{"position_m":[100.0,0.0,1.5],
                "orientation":{"bearing_deg":180.0,"downtilt_deg":0.0,"slant_deg":0.0}}},
            {"ue":{"position_m":[100.005,0.0,1.5],
                "orientation":{"bearing_deg":180.0,"downtilt_deg":0.0,"slant_deg":0.0}}}])
    }
    fn frozen_snapshot() -> Value {
        json!({"schema_version":1,"kind":"link.uma-los.timeline",
            "model":{"id":"uma-los-link-budget","revision":"uma-los-timeline-v1"},
            "carrier_hz":3.5e9,"polarization":"matched-single",
            "radio":{"total_conducted_power_dbm":46.0,"channel_bandwidth_hz":20000000.0,
                "subcarrier_spacing_hz":30000.0,"source_temperature_k":290.0,"ue_noise_figure_db":7.0},
            "nodes":{
                "gnb":{"orientation":{"bearing_deg":0.0,"downtilt_deg":0.0,"slant_deg":0.0},
                    "element_parameters":{"horizontal_3db_beamwidth_deg":65.0,"vertical_3db_beamwidth_deg":65.0,
                        "peak_gain_dbi":8.0,"maximum_attenuation_db":30.0,"vertical_sidelobe_attenuation_db":30.0},
                    "position_m":[0.0,0.0,25.0],
                    "panel":{"rows":4,"columns":4,"horizontal_spacing_wavelengths":0.5,"vertical_spacing_wavelengths":0.5}},
                "ue":{"element_parameters":{"horizontal_3db_beamwidth_deg":65.0,"vertical_3db_beamwidth_deg":65.0,
                        "peak_gain_dbi":8.0,"maximum_attenuation_db":30.0,"vertical_sidelobe_attenuation_db":30.0},
                    "panel":{"rows":1,"columns":1,"horizontal_spacing_wavelengths":0.5,"vertical_spacing_wavelengths":0.5}}}})
    }
    fn completed_snapshot() -> Value {
        let mut snapshot = Self::frozen_snapshot();
        snapshot["tick_count"] = json!(2);
        snapshot
    }
    fn completed_static_wire() -> Value {
        let mut snapshot = Self::completed_snapshot();
        snapshot
            .as_object_mut()
            .expect("configuration object")
            .remove("tick_count");
        snapshot
    }
}

#[test]
fn resolves_a_valid_scenario_with_a_static_gnb_and_dynamic_ue() {
    assert_eq!(
        Scenario::valid().resolved(),
        Ok(Scenario::frozen_snapshot()),
        "a static gnb and a dynamic ue must resolve without inline ticks"
    );
}

#[test]
fn rejects_inline_ticks_at_admission() {
    let mut scenario = Scenario::valid();
    scenario.configuration["ticks"] = Scenario::verbatim_ticks();
    assert_eq!(
        scenario
            .resolved()
            .map_err(|message| message.contains("streamed")),
        Err(true),
        "inline tick sequences must be rejected so scenarios are streamed into job storage"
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
fn reresolves_the_completed_snapshot_after_tick_count_is_recorded() {
    let configuration =
        serde_json::from_value::<crate::workload::Configuration>(Scenario::completed_static_wire())
            .expect("frozen wire");
    assert_eq!(
        crate::workload::Workload::new(configuration)
            .resolved()
            .map_err(|error| error.to_string()),
        Ok(Scenario::frozen_snapshot()),
        "re-resolving the stored static snapshot after tick_count removal must yield identical bytes"
    );
}

#[test]
fn validates_a_streamed_frame_for_the_dynamic_nodes() {
    let frame = Scenario::verbatim_ticks()[0].clone();
    let accepted = Scenario::contract().frame(frame).expect("valid frame");
    assert_eq!(
        accepted,
        Scenario::verbatim_ticks()[0].clone(),
        "a frame carrying exactly the dynamic nodes must validate"
    );
}

#[test]
fn rejects_a_frame_missing_a_dynamic_node() {
    let mut frame = Scenario::verbatim_ticks()[0].clone();
    frame.as_object_mut().expect("frame object").remove("ue");
    assert_eq!(
        Scenario::contract()
            .frame(frame)
            .map_err(|cause| cause.to_string()),
        Err("each tick must contain exactly the dynamic nodes".to_owned()),
        "a frame missing a dynamic node must be rejected during streaming"
    );
}

#[test]
fn rejects_a_frame_with_an_extra_node() {
    let mut frame = Scenario::verbatim_ticks()[0].clone();
    frame["relay"] = json!({"position_m":[50,0,1.5],
        "orientation":{"bearing_deg":0,"downtilt_deg":0,"slant_deg":0}});
    assert_eq!(
        Scenario::contract()
            .frame(frame)
            .map_err(|cause| cause.to_string()),
        Err("each tick must contain exactly the dynamic nodes".to_owned()),
        "a frame carrying a node that is not dynamic must be rejected during streaming"
    );
}

#[test]
fn rejects_an_out_of_range_frame_position() {
    let mut frame = Scenario::verbatim_ticks()[0].clone();
    frame["ue"]["position_m"] = json!([-20000, 0, 1.5]);
    assert_eq!(
        Scenario::contract()
            .frame(frame)
            .map_err(|cause| cause.to_string()),
        Err("position_m must be finite within [-10000,10000]".to_owned()),
        "an out-of-range frame position must be rejected during streaming"
    );
}

#[test]
fn rejects_an_out_of_range_frame_orientation() {
    let mut frame = Scenario::verbatim_ticks()[0].clone();
    frame["ue"]["orientation"]["bearing_deg"] = json!(300);
    assert_eq!(
        Scenario::contract()
            .frame(frame)
            .map_err(|cause| cause.to_string()),
        Err("orientation must be finite within [-180,180]".to_owned()),
        "an out-of-range frame orientation must be rejected during streaming"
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

#[test]
fn rejects_an_unknown_node() {
    let mut scenario = Scenario::valid();
    scenario.configuration["nodes"]["relay"] = json!({});
    assert_eq!(
        scenario
            .resolved()
            .map_err(|message| message.contains("exactly the gnb and ue")),
        Err(true),
        "a scenario with an extra node must be rejected before queueing"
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
    scenario.configuration["schema_version"] = json!(2);
    assert_eq!(
        scenario
            .resolved()
            .map_err(|message| message.contains("schema_version")),
        Err(true),
        "an unsupported schema_version must be rejected before queueing"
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
fn rejects_a_half_static_node() {
    let mut scenario = Scenario::valid();
    scenario.configuration["nodes"]["ue"]["position_m"] = json!([100, 0, 1.5]);
    assert_eq!(
        scenario
            .resolved()
            .map_err(|message| message.contains("both position_m and orientation")),
        Err(true),
        "a node with only position_m must be rejected before queueing"
    );
}

#[test]
fn rejects_an_out_of_range_static_node_position() {
    let mut scenario = Scenario::valid();
    scenario.configuration["nodes"]["gnb"]["position_m"] = json!([20000, 0, 25]);
    assert_eq!(
        scenario
            .resolved()
            .map_err(|message| message.contains("[-10000,10000]")),
        Err(true),
        "a static node with an out-of-range position must be rejected before queueing"
    );
}

#[test]
fn rejects_an_out_of_range_static_node_orientation() {
    let mut scenario = Scenario::valid();
    scenario.configuration["nodes"]["gnb"]["orientation"]["bearing_deg"] = json!(300);
    assert_eq!(
        scenario
            .resolved()
            .map_err(|message| message.contains("[-180,180]")),
        Err(true),
        "a static node with an out-of-range orientation must be rejected before queueing"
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
        let store = TickStore::new(&stored.path);
        let writer = CsvResultWriter;
        match TimelineWorkload::new(&scenario.decoded()).controlled(
            &store,
            &writer,
            &stored.csv,
            &scenario.provenance(),
            &scenario.configuration(),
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
                    [0.0, 0.0, 100.0, 1.5, 83.87447947566167],
                    [1.0, 0.0005, 100.005, 1.5, 83.87412261074631],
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
        "the unit-bearing header and one row per tick in order must be written to the CSV"
    );
}

#[test]
fn evaluates_in_memory_frames_identically_to_the_store() {
    let scenario = Scenario::valid();
    assert_eq!(
        scenario.memory_rows(),
        scenario.rows(),
        "in-memory frames must produce identical CSV rows to the job-owned tick store"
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
            &scenario.configuration(),
            &Permit,
        )
        .expect_err("a malformed in-memory frame must fail the job");
    assert!(
        matches!(error, crate::workload::EvaluationFailure::Frames(_)),
        "a memory-source parse fault must be a frame failure, never a tick store failure; observed {error:?}"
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
