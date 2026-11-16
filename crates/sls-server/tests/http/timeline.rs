use super::export_support::{ExportCase, ExportObservation};
use super::support::endpoints::{EndpointCase, EndpointObservation};
use super::support::resources::{Boot, OwnedServer, Readiness};
use super::support::space::{RuntimeSpace, TemporaryStorage};
use serde_json::{Value, json};
use sls_server::{
    EvaluationFailure, EvaluationOutcome, EvaluationProgress, Exchange, Failure, HttpClient,
    HttpService, JobEvaluation, NumericalEvaluation, RunValidity, Service,
};
use std::error::Error;
use std::sync::Arc;
use std::time::Duration;

struct Scenario {
    changes: Vec<(&'static str, Value)>,
}
impl Scenario {
    fn new(change: Option<(&'static str, Value)>) -> Self {
        Self {
            changes: change.into_iter().collect(),
        }
    }
    fn with_ue_positions(position: Value) -> Self {
        Self {
            changes: vec![
                ("/ticks/0/ue/position_m", position.clone()),
                ("/ticks/1/ue/position_m", position),
            ],
        }
    }
    fn case(&self) -> EndpointCase {
        let mut configuration = Scenario::wire();
        for (path, value) in &self.changes {
            if let Some(target) = configuration.pointer_mut(path) {
                *target = value.clone();
            } else {
                let (parent, key) = path.rsplit_once('/').expect("fixture pointer");
                configuration.pointer_mut(parent).expect("fixture parent")[key] = value.clone();
            }
        }
        EndpointCase::new(configuration)
    }
    fn admission(&self) -> (u16, Value) {
        let (status, job) = self.case().admission().expect("observe timeline admission");
        (status, job["configuration"].clone())
    }
    fn failure_evidence(&self) -> Result<Value, Failure> {
        let case = self.case();
        let terminal = case.terminal()?;
        let problem = case.result()?;
        Ok(json!([
            terminal["state"].clone(),
            terminal["error"]["code"].clone(),
            terminal["result"].is_null(),
            problem["status"].clone(),
            problem["code"].clone(),
        ]))
    }
    fn series(&self) -> Result<Value, Failure> {
        let result = self.case().result()?;
        let rows = result["observation"]["rows"]
            .as_array()
            .ok_or("timeline rows")?;
        Ok(json!(
            rows.iter()
                .map(|row| {
                    json!({
                        "tick": row["tick"],
                        "t_s": row["t_s"],
                        "gnb_position_m": row["gnb_position_m"],
                        "ue_position_m": row["ue_position_m"],
                        "gnb_orientation": row["gnb_orientation"],
                        "ue_orientation": row["ue_orientation"],
                    })
                })
                .collect::<Vec<_>>()
        ))
    }
    fn wire() -> Value {
        json!({"schema_version":1,"kind":"link.uma-los.timeline","carrier_hz":3.5e9,
            "model":{"id":"uma-los-link-budget"},
            "nodes":{
                "gnb":{"position_m":[0,0,25],
                    "orientation":{"bearing_deg":0,"downtilt_deg":0,"slant_deg":0},
                    "panel":{"rows":4,"columns":4,"horizontal_spacing_wavelengths":0.5,
                        "vertical_spacing_wavelengths":0.5}},
                "ue":{"panel":{"rows":1,"columns":1,"horizontal_spacing_wavelengths":0.5,
                    "vertical_spacing_wavelengths":0.5}}},
            "ticks":[
                {"ue":{"position_m":[100,0,1.5],
                    "orientation":{"bearing_deg":180,"downtilt_deg":0,"slant_deg":0}}},
                {"ue":{"position_m":[100.005,0,1.5],
                    "orientation":{"bearing_deg":180,"downtilt_deg":0,"slant_deg":0}}}]})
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
                    "panel":{"rows":1,"columns":1,"horizontal_spacing_wavelengths":0.5,"vertical_spacing_wavelengths":0.5}}},
            "ticks":[
                {"ue":{"position_m":[100.0,0.0,1.5],
                    "orientation":{"bearing_deg":180.0,"downtilt_deg":0.0,"slant_deg":0.0}}},
                {"ue":{"position_m":[100.005,0.0,1.5],
                    "orientation":{"bearing_deg":180.0,"downtilt_deg":0.0,"slant_deg":0.0}}}]})
    }
}

#[test]
fn admits_a_valid_timeline_scenario_with_the_frozen_snapshot() {
    assert_eq!(
        Scenario::new(None).admission(),
        (202, Scenario::frozen_snapshot()),
        "a valid timeline scenario must be admitted with its frozen resolved snapshot"
    );
}

#[test]
fn rejects_an_invalid_timeline_scenario_with_422() {
    let (status, problem) = Scenario::new(Some(("/nodes/relay", json!({}))))
        .case()
        .admission()
        .expect("observe timeline rejection");
    assert_eq!(
        (status, problem["code"].clone()),
        (422, json!("invalid_configuration")),
        "an unknown node must fail admission before queueing with invalid_configuration"
    );
}

#[test]
fn rejects_an_out_of_range_tick_position_with_422() {
    let (status, problem) =
        Scenario::new(Some(("/ticks/0/ue/position_m", json!([-20000, 0, 1.5]))))
            .case()
            .admission()
            .expect("observe timeline rejection");
    assert_eq!(
        (status, problem["code"].clone()),
        (422, json!("invalid_configuration")),
        "an out-of-range tick position must fail admission before queueing with invalid_configuration"
    );
}

#[test]
fn runs_a_tiny_timeline_to_completion() {
    let terminal = Scenario::new(None)
        .case()
        .terminal()
        .expect("run a tiny timeline to completion");
    assert_eq!(
        terminal["state"].clone(),
        json!("succeeded"),
        "a tiny admitted timeline must run to completion"
    );
}

fn expected_series() -> Value {
    json!([
        {"tick":0,"t_s":0.0,"gnb_position_m":[0.0,0.0,25.0],"ue_position_m":[100.0,0.0,1.5],
         "gnb_orientation":{"bearing_deg":0.0,"downtilt_deg":0.0,"slant_deg":0.0},
         "ue_orientation":{"bearing_deg":180.0,"downtilt_deg":0.0,"slant_deg":0.0}},
        {"tick":1,"t_s":0.0005,"gnb_position_m":[0.0,0.0,25.0],"ue_position_m":[100.005,0.0,1.5],
         "gnb_orientation":{"bearing_deg":0.0,"downtilt_deg":0.0,"slant_deg":0.0},
         "ue_orientation":{"bearing_deg":180.0,"downtilt_deg":0.0,"slant_deg":0.0}}])
}

#[test]
fn returns_the_full_time_series_from_result() {
    assert_eq!(
        Scenario::new(None)
            .series()
            .expect("read the completed timeline series"),
        expected_series(),
        "result must contain the full ordered time series with the effective node state per tick"
    );
}

struct BoundaryVisit {
    permit: std::sync::mpsc::Sender<()>,
}
impl BoundaryVisit {
    fn new(permit: std::sync::mpsc::Sender<()>) -> Self {
        Self { permit }
    }
}
struct BoundaryEvaluation {
    visits: std::sync::mpsc::Sender<BoundaryVisit>,
    numerical: NumericalEvaluation<'static>,
}
impl BoundaryEvaluation {
    fn new(
        visits: std::sync::mpsc::Sender<BoundaryVisit>,
        numerical: NumericalEvaluation<'static>,
    ) -> Self {
        Self { visits, numerical }
    }
}
impl JobEvaluation for BoundaryEvaluation {
    fn evaluate(
        &self,
        job: &Value,
        progress: &dyn EvaluationProgress,
    ) -> Result<EvaluationOutcome, EvaluationFailure> {
        self.numerical
            .evaluate(job, &GatedBoundary::new(progress, &self.visits))
    }
}
struct GatedBoundary<'a> {
    progress: &'a dyn EvaluationProgress,
    visits: &'a std::sync::mpsc::Sender<BoundaryVisit>,
}
impl<'a> GatedBoundary<'a> {
    fn new(
        progress: &'a dyn EvaluationProgress,
        visits: &'a std::sync::mpsc::Sender<BoundaryVisit>,
    ) -> Self {
        Self { progress, visits }
    }
}
impl EvaluationProgress for GatedBoundary<'_> {
    fn checkpoint(&self, completed: u64) -> Result<bool, Failure> {
        let proceed = self.progress.checkpoint(completed)?;
        let (permit, gate) = std::sync::mpsc::channel();
        self.visits.send(BoundaryVisit::new(permit))?;
        gate.recv_timeout(Duration::from_secs(1))?;
        Ok(proceed)
    }
}
struct GatedTimeline {
    configuration: Value,
}
impl GatedTimeline {
    fn new(configuration: Value) -> Self {
        Self { configuration }
    }
    fn launch(&self) -> Result<BoundRun, Failure> {
        let runtime = RuntimeSpace::new("sls timeline runtime ").directory()?;
        let project = RuntimeSpace::new("sls timeline project ").directory()?;
        let path = runtime.path().to_owned();
        let (ready, readiness) = std::sync::mpsc::channel();
        let (sender, visits) = std::sync::mpsc::channel();
        let evaluation = Arc::new(BoundaryEvaluation::new(
            sender,
            NumericalEvaluation::new(env!("CARGO_PKG_VERSION")),
        ));
        let thread = std::thread::spawn(move || {
            HttpService::with_evaluation(&path, evaluation).serve(&mut Readiness::new(ready))
        });
        let server = OwnedServer::new(runtime, thread, readiness);
        let client = HttpClient::new(server.record()?.port);
        let (_, opened) = client.exchange(
            "POST",
            "/v1/projects",
            Some(&json!({"root":project.path()})),
        )?;
        let project_id = opened["id"].as_str().ok_or("project ID missing")?;
        let path = format!("/v1/projects/{project_id}/jobs");
        let (status, admitted) = client.exchange(
            "POST",
            &path,
            Some(&json!({"configuration":self.configuration})),
        )?;
        if status != 202 {
            return Err(format!("timeline admission failed ({status}): {admitted}").into());
        }
        Ok(BoundRun {
            client,
            _server: server,
            _project: project,
            path,
            admitted,
            visits,
        })
    }
    fn cancelled_result(&self) -> Result<(u16, Value), Failure> {
        let run = self.launch()?;
        let first = run.visit()?;
        run.release(&first)?;
        let second = run.visit()?;
        run.cancel()?;
        run.release(&second)?;
        let third = run.visit()?;
        run.release(&third)?;
        run.terminal()?;
        run.result_exchange()
    }
    fn completed_run(&self) -> Result<BoundRun, Failure> {
        let run = self.launch()?;
        let ticks = self.configuration["ticks"]
            .as_array()
            .ok_or("wire ticks")?
            .len();
        run.gated_progress(ticks + 1)?;
        run.terminal()?;
        Ok(run)
    }
}
struct BoundRun {
    client: HttpClient,
    _server: OwnedServer,
    _project: tempfile::TempDir,
    path: String,
    admitted: Value,
    visits: std::sync::mpsc::Receiver<BoundaryVisit>,
}
impl BoundRun {
    fn visit(&self) -> Result<BoundaryVisit, Failure> {
        Ok(self.visits.recv_timeout(Duration::from_secs(1))?)
    }
    fn release(&self, visit: &BoundaryVisit) -> Result<(), Failure> {
        visit.permit.send(())?;
        Ok(())
    }
    fn gated_progress(&self, count: usize) -> Result<Vec<(u64, u64)>, Failure> {
        let mut progress = Vec::with_capacity(count);
        for _ in 0..count {
            let visit = self.visit()?;
            let job = self.job_snapshot()?;
            progress.push((
                job["progress"]["completed_points"]
                    .as_u64()
                    .ok_or("completed_points missing")?,
                job["progress"]["total_points"]
                    .as_u64()
                    .ok_or("total_points missing")?,
            ));
            self.release(&visit)?;
        }
        Ok(progress)
    }
    fn job_snapshot(&self) -> Result<Value, Failure> {
        let id = self.admitted["id"].as_str().ok_or("admitted ID missing")?;
        Ok(self
            .client
            .exchange("GET", &format!("{}/{id}", self.path), None)?
            .1)
    }
    fn persisted(&self) -> Result<Value, Failure> {
        let id = self.admitted["id"].as_str().ok_or("admitted ID missing")?;
        Ok(serde_json::from_slice(&std::fs::read(
            self._project.path().join(".sls/jobs").join(id),
        )?)?)
    }
    fn missing_row_reason(&self) -> Result<String, Failure> {
        let mut rows = self.persisted()?["result"]["rows"].clone();
        rows.as_array_mut().ok_or("persisted rows")?.pop();
        self.rejection("/result/rows", rows)
    }
    fn rejection(&self, pointer: &str, replacement: Value) -> Result<String, Failure> {
        let mut record = self.persisted()?;
        *record
            .pointer_mut(pointer)
            .ok_or("fixture mutation path missing")? = replacement;
        match sls_server::RunRecord::new(&serde_json::to_vec(&record)?).validated() {
            Ok(record) => Err(format!("unexpectedly accepted damaged record: {record}").into()),
            Err(cause) => Ok(cause.source().ok_or("missing validity cause")?.to_string()),
        }
    }
    fn cancel(&self) -> Result<u16, Failure> {
        let id = self.admitted["id"].as_str().ok_or("admitted ID missing")?;
        Ok(self
            .client
            .exchange(
                "POST",
                &format!("{}/{id}/cancel", self.path),
                Some(&json!({})),
            )?
            .0)
    }
    fn terminal(&self) -> Result<Value, Failure> {
        let id = self.admitted["id"].as_str().ok_or("admitted ID missing")?;
        let deadline = std::time::Instant::now() + Duration::from_secs(1);
        loop {
            let (status, job) =
                self.client
                    .exchange("GET", &format!("{}/{id}", self.path), None)?;
            if status != 200 {
                return Err(format!("timeline inspection failed ({status}): {job}").into());
            }
            if !matches!(job["state"].as_str(), Some("queued" | "running")) {
                return Ok(job);
            }
            if std::time::Instant::now() >= deadline {
                return Err(format!("timeline did not reach a terminal state: {job}").into());
            }
        }
    }
    fn result_exchange(&self) -> Result<(u16, Value), Failure> {
        let id = self.admitted["id"].as_str().ok_or("admitted ID missing")?;
        Ok(self
            .client
            .exchange("GET", &format!("{}/{id}/result", self.path), None)?)
    }
}
impl Drop for BoundRun {
    fn drop(&mut self) {
        for visit in self.visits.try_iter() {
            let _ = visit.permit.send(());
        }
    }
}

#[test]
fn reports_progress_per_tick() {
    let run = GatedTimeline::new(Scenario::wire())
        .launch()
        .expect("launch a gated timeline");
    assert_eq!(
        run.gated_progress(3).expect("per-tick progress snapshots"),
        vec![(0, 2), (1, 2), (2, 2)],
        "each published checkpoint must read back as completed_ticks/total_points through the public job route"
    );
}

#[test]
fn rejects_a_persisted_timeline_with_a_missing_row() {
    let run = GatedTimeline::new(Scenario::wire())
        .completed_run()
        .expect("complete a timeline");
    assert_eq!(
        run.missing_row_reason().expect("reject the damaged record"),
        "persisted result row count differs from snapshot",
        "a persisted timeline with fewer rows than ticks must be rejected"
    );
}

#[test]
fn rejects_a_persisted_timeline_with_an_out_of_order_tick() {
    let run = GatedTimeline::new(Scenario::wire())
        .completed_run()
        .expect("complete a timeline");
    assert_eq!(
        run.rejection("/result/rows/1/tick", json!(0))
            .expect("reject the damaged record"),
        "persisted result row tick mismatch",
        "a persisted timeline whose row ticks do not match their indices must be rejected"
    );
}

fn expected_zero_distance_failure() -> Value {
    json!([
        json!("failed"),
        json!("invalid_link_budget_input"),
        true,
        json!(409),
        json!("result_not_available"),
    ])
}

#[test]
fn classifies_zero_distance_ticks_as_invalid_link_budget_input() {
    assert_eq!(
        Scenario::with_ue_positions(json!([0, 0, 1.5]))
            .failure_evidence()
            .expect("observe the failed timeline"),
        expected_zero_distance_failure(),
        "a zero-distance tick must fail as an invalid budget input with no result anywhere"
    );
}

fn expected_height_failure() -> Value {
    json!([
        json!("failed"),
        json!("unsupported_link_budget_input"),
        true,
        json!(409),
        json!("result_not_available"),
    ])
}

#[test]
fn classifies_out_of_domain_heights_as_unsupported_link_budget_input() {
    assert_eq!(
        Scenario::with_ue_positions(json!([100, 0, 13.5]))
            .failure_evidence()
            .expect("observe the failed timeline"),
        expected_height_failure(),
        "an out-of-domain UT height must fail as an unsupported budget input with no result"
    );
}

#[test]
fn returns_409_for_a_cancelled_timeline() {
    let (status, problem) = GatedTimeline::new(Scenario::wire())
        .cancelled_result()
        .expect("cancel a timeline at a tick boundary");
    assert_eq!(
        (status, problem["code"].clone()),
        (409, json!("result_not_available")),
        "a timeline cancelled at a tick boundary must not expose a partial result"
    );
}

fn expected_timeline_columns() -> Value {
    json!([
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
    ])
}

struct ExportedTimeline;
impl ExportedTimeline {
    fn observation(&self) -> Result<Value, Failure> {
        let job = ExportCase::new(Scenario::wire()).job()?;
        let csv = job.export("?format=csv")?;
        let json = job.export("")?.value()?;
        let rows = csv.csv_rows()?;
        let cells = |row: usize| -> Result<Value, Failure> {
            let row = rows.get(row).ok_or("CSV row missing")?;
            Ok(json!({
                "tick": row["tick"],
                "t_s": row["t_s"],
                "gnb_position_m_x": row["gnb_position_m_x"],
                "gnb_position_m_y": row["gnb_position_m_y"],
                "gnb_position_m_z": row["gnb_position_m_z"],
                "ue_position_m_x": row["ue_position_m_x"],
                "ue_position_m_y": row["ue_position_m_y"],
                "ue_position_m_z": row["ue_position_m_z"],
                "gnb_orientation_bearing_deg": row["gnb_orientation_bearing_deg"],
                "gnb_orientation_downtilt_deg": row["gnb_orientation_downtilt_deg"],
                "gnb_orientation_slant_deg": row["gnb_orientation_slant_deg"],
                "ue_orientation_bearing_deg": row["ue_orientation_bearing_deg"],
                "ue_orientation_downtilt_deg": row["ue_orientation_downtilt_deg"],
                "ue_orientation_slant_deg": row["ue_orientation_slant_deg"],
                "gnb_total_gain_dbi": row["gnb_total_gain_dbi"],
                "propagation_path_loss_db": row["propagation_path_loss_db"],
                "snr_db": row["snr_db"],
            }))
        };
        Ok(json!({
            "header": csv.csv_header()?,
            "agree": super::export_support::normalized_numbers(&json["rows"]) == super::export_support::normalized_numbers(&rows),
            "first": cells(0)?,
            "second": cells(1)?,
        }))
    }
}

fn expected_export() -> Value {
    json!({
        "header": expected_timeline_columns(),
        "agree": true,
        "first": {
            "tick": 0.0,
            "t_s": 0.0,
            "gnb_position_m_x": 0.0,
            "gnb_position_m_y": 0.0,
            "gnb_position_m_z": 25.0,
            "ue_position_m_x": 100.0,
            "ue_position_m_y": 0.0,
            "ue_position_m_z": 1.5,
            "gnb_orientation_bearing_deg": 0.0,
            "gnb_orientation_downtilt_deg": 0.0,
            "gnb_orientation_slant_deg": 0.0,
            "ue_orientation_bearing_deg": 180.0,
            "ue_orientation_downtilt_deg": 0.0,
            "ue_orientation_slant_deg": 0.0,
            "gnb_total_gain_dbi": 19.54447437074251,
            "propagation_path_loss_db": 83.13815667685238,
            "snr_db": 83.87447947566167,
        },
        "second": {
            "tick": 1.0,
            "t_s": 0.0005,
            "gnb_position_m_x": 0.0,
            "gnb_position_m_y": 0.0,
            "gnb_position_m_z": 25.0,
            "ue_position_m_x": 100.005,
            "ue_position_m_y": 0.0,
            "ue_position_m_z": 1.5,
            "gnb_orientation_bearing_deg": 0.0,
            "gnb_orientation_downtilt_deg": 0.0,
            "gnb_orientation_slant_deg": 0.0,
            "ue_orientation_bearing_deg": 180.0,
            "ue_orientation_downtilt_deg": 0.0,
            "ue_orientation_slant_deg": 0.0,
            "gnb_total_gain_dbi": 19.544522294387733,
            "propagation_path_loss_db": 83.13860938905819,
            "snr_db": 83.87412261074631,
        },
    })
}

#[test]
fn exports_the_timeline_as_json_and_csv() {
    assert_eq!(
        ExportedTimeline
            .observation()
            .expect("export the timeline both ways"),
        expected_export(),
        "JSON and CSV must expose the same two-row timeline with the contracted columns and values"
    );
}
