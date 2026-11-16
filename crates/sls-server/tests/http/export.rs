//! Public HTTP export contracts for completed scalar and sweep runs.
use super::export_support::{
    CrossProjectObservation, ExportCase, ExportObservation, MissingObservation, normalized_numbers,
};
use serde_json::{Value, json};

struct ScalarJob {
    configuration: serde_json::Value,
}
impl ScalarJob {
    fn new() -> Self {
        Self {
            configuration: serde_json::from_str::<Value>(r#"{"schema_version":1,"kind":"antenna.element.evaluate","model":{"id":"3gpp-element"},"direction":{"zenith_deg":122.5,"azimuth_deg":32.5}}"#).expect("decode independent JSON reference"),
        }
    }
    fn case(&self) -> ExportCase {
        ExportCase::new(self.configuration.clone())
    }
}

struct ArrayJob {
    configuration: serde_json::Value,
}
impl ArrayJob {
    fn new() -> Self {
        Self {
            configuration: serde_json::from_str::<Value>(r#"{"schema_version":1,"kind":"antenna.array.evaluate","model":{"id":"3gpp-array"},"carrier_hz":3500000000.0,"gnb":{"position_m":[0,0,25],"panel":{"rows":1,"columns":1,"horizontal_spacing_wavelengths":0.5,"vertical_spacing_wavelengths":0.5}},"ue":{"position_m":[100,0,1.5],"panel":{"rows":1,"columns":1,"horizontal_spacing_wavelengths":0.5,"vertical_spacing_wavelengths":0.5}}}"#).expect("decode independent JSON reference"),
        }
    }
    fn case(&self) -> ExportCase {
        ExportCase::new(self.configuration.clone())
    }
}

struct SweepJob {
    configuration: serde_json::Value,
}
impl SweepJob {
    fn new() -> Self {
        Self {
            configuration: serde_json::from_str::<Value>(r#"{"schema_version":1,"kind":"antenna.array.sweep","carrier_hz":599584916,"origin_m":[0,0,0],"distance_m":100,"model":{"id":"3gpp-array"},"grid":{"zenith":{"start_deg":90,"end_deg":90,"samples":1,"end":"included"},"azimuth":{"start_deg":-30,"end_deg":30,"samples":3,"end":"included"}},"gnb":{"steering":{"mode":"local-boresight"},"panel":{"rows":1,"columns":2,"horizontal_spacing_wavelengths":0.5,"vertical_spacing_wavelengths":0.5}},"ue":{"orientation":{"bearing_deg":180,"downtilt_deg":0,"slant_deg":0}}}"#).expect("decode independent JSON reference"),
        }
    }
    fn case(&self) -> ExportCase {
        ExportCase::new(self.configuration.clone())
    }
}

struct ExportsAScalarManifestWithInterpretableUnitsCase;
impl ExportsAScalarManifestWithInterpretableUnitsCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        let job = ScalarJob::new().case().job().expect("submit scalar job");
        (json!(job.manifest().expect("read scalar manifest")["columns"]), json!(serde_json::from_str::<Value>(r#"[{"key":"gain_dbi","unit":"dBi","kind":"number"},{"key":"zenith_deg","unit":"deg","kind":"number"},{"key":"azimuth_deg","unit":"deg","kind":"number"}]"#).expect("decode independent JSON reference")))
    }
}

#[test]
fn exports_a_scalar_manifest_with_interpretable_units() {
    let (observed, expected) = ExportsAScalarManifestWithInterpretableUnitsCase.observation();
    assert_eq!(
        observed, expected,
        "the manifest must name every scalar column with its unit and kind"
    );
}

struct ExportsScalarJsonRowsFromTheSameResultCase;
impl ExportsScalarJsonRowsFromTheSameResultCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        let job = ScalarJob::new().case().job().expect("submit scalar job");
        (
            json!(
                job.export("")
                    .expect("read scalar JSON export")
                    .value()
                    .expect("decode scalar export")["rows"][0]["gain_dbi"]
            ),
            json!(job.result().expect("read scalar result")["observation"]["gain_dbi"]),
        )
    }
}

#[test]
fn exports_scalar_json_rows_from_the_same_result() {
    let (observed, expected) = ExportsScalarJsonRowsFromTheSameResultCase.observation();
    assert_eq!(
        observed, expected,
        "the flattened JSON row must carry the stored scalar gain"
    );
}

struct ExportsAScalarCsvWithAUnitBearingHeaderCase;
impl ExportsAScalarCsvWithAUnitBearingHeaderCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        let job = ScalarJob::new().case().job().expect("submit scalar job");
        (
            json!(
                job.export("?format=csv")
                    .expect("read scalar CSV")
                    .text()
                    .expect("decode scalar CSV")
            ),
            json!("gain_dbi [dBi],zenith_deg [deg],azimuth_deg [deg]\r\n2,122.5,32.5\r\n"),
        )
    }
}

#[test]
fn exports_a_scalar_csv_with_a_unit_bearing_header() {
    let (observed, expected) = ExportsAScalarCsvWithAUnitBearingHeaderCase.observation();
    assert_eq!(
        observed, expected,
        "the CSV must retain units in its header and round-trip the stored values"
    );
}

struct DescribesACsvExportWithItsManifestLinkAndAttachmentNameCase;
impl DescribesACsvExportWithItsManifestLinkAndAttachmentNameCase {
    fn observation(&self) -> (serde_json::Value, String, String) {
        let job = ScalarJob::new().case().job().expect("submit scalar job");
        let id = job.result().expect("read scalar result")["job_id"]
            .as_str()
            .expect("result job ID")
            .to_owned();
        let link = format!(
            "</v1/projects/{}/jobs/{id}/manifest>; rel=\"describedby\"",
            job.project_id()
        );
        let disposition = format!("attachment; filename=\"{id}.csv\"");
        (
            job.export("?format=csv")
                .expect("read scalar CSV")
                .headers(),
            disposition,
            link,
        )
    }
}

#[test]
fn uses_csv_media_type_and_no_store_cache() {
    let (headers, _, _) = DescribesACsvExportWithItsManifestLinkAndAttachmentNameCase.observation();
    assert_eq!(
        (
            headers["content_type"].as_str(),
            headers["cache_control"].as_str()
        ),
        (Some("text/csv"), Some("no-store")),
        "CSV responses must use text/csv with no-store caching"
    );
}

#[test]
fn names_the_csv_attachment_and_manifest_link() {
    let (headers, disposition, link) =
        DescribesACsvExportWithItsManifestLinkAndAttachmentNameCase.observation();
    assert_eq!(
        (
            headers["content_disposition"].as_str(),
            headers["link"].as_str()
        ),
        (Some(disposition.as_str()), Some(link.as_str())),
        "CSV responses must name their attachment and manifest relation"
    );
}

#[test]
fn correlates_a_csv_export_with_a_uuid_request_id() {
    let (headers, _, _) = DescribesACsvExportWithItsManifestLinkAndAttachmentNameCase.observation();
    let request_id = headers["request_id"].as_str().expect("X-Request-Id");
    assert!(
        uuid::Uuid::parse_str(request_id).is_ok(),
        "expected a UUID X-Request-Id header, observed {request_id}"
    );
}

struct CountsEverySweepRowInTheManifestCase;
impl CountsEverySweepRowInTheManifestCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        let job = SweepJob::new().case().job().expect("submit sweep job");
        (
            json!(job.manifest().expect("read sweep manifest")["row_count"]),
            json!(
                serde_json::from_str::<Value>(r#"3"#).expect("decode independent JSON reference")
            ),
        )
    }
}

#[test]
fn counts_every_sweep_row_in_the_manifest() {
    let (observed, expected) = CountsEverySweepRowInTheManifestCase.observation();
    assert_eq!(
        observed, expected,
        "a sweep manifest must count one row per stored evaluation point"
    );
}

struct ExportsOneSweepRowPerStoredResultRowCase;
impl ExportsOneSweepRowPerStoredResultRowCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        let job = SweepJob::new().case().job().expect("submit sweep job");
        (
            json!(
                job.export("")
                    .expect("read sweep JSON export")
                    .value()
                    .expect("decode sweep export")["rows"]
                    .as_array()
                    .map(Vec::len)
            ),
            json!(
                job.result().expect("read sweep result")["observation"]["rows"]
                    .as_array()
                    .map(Vec::len)
            ),
        )
    }
}

#[test]
fn exports_one_sweep_row_per_stored_result_row() {
    let (observed, expected) = ExportsOneSweepRowPerStoredResultRowCase.observation();
    assert_eq!(
        observed, expected,
        "the JSON export must not drop or duplicate stored sweep rows"
    );
}

struct EmbedsTheSameSweepManifestInTheJsonExportCase;
impl EmbedsTheSameSweepManifestInTheJsonExportCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        let job = SweepJob::new().case().job().expect("submit sweep job");
        (
            json!(
                job.export("")
                    .expect("read sweep JSON export")
                    .value()
                    .expect("decode sweep export")["manifest"]
            ),
            json!(job.manifest().expect("read sweep manifest")),
        )
    }
}

#[test]
fn embeds_the_same_sweep_manifest_in_the_json_export() {
    let (observed, expected) = EmbedsTheSameSweepManifestInTheJsonExportCase.observation();
    assert_eq!(
        observed, expected,
        "the embedded manifest must be identical to the standalone manifest"
    );
}

struct AgreesBetweenSweepCsvAndFlattenedJsonValuesCase;
impl AgreesBetweenSweepCsvAndFlattenedJsonValuesCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        let job = SweepJob::new().case().job().expect("submit sweep job");
        (
            json!(
                job.export("?format=csv")
                    .expect("read sweep CSV")
                    .cell(2, "global_direction_azimuth_deg")
                    .expect("read the final CSV row")
                    .as_f64()
            ),
            json!(
                job.export("")
                    .expect("read sweep JSON export")
                    .value()
                    .expect("decode sweep export")["rows"][2]["global_direction_azimuth_deg"]
                    .as_f64()
            ),
        )
    }
}

#[test]
fn agrees_between_sweep_csv_and_flattened_json_values() {
    let (observed, expected) = AgreesBetweenSweepCsvAndFlattenedJsonValuesCase.observation();
    assert_eq!(
        observed, expected,
        "CSV and JSON must expose the same flattened value for the same sweep point"
    );
}

struct RejectsExportOfAFailedJobWithItsStateCase;
impl RejectsExportOfAFailedJobWithItsStateCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        let job = ExportCase::new(serde_json::from_str::<Value>(r#"{"schema_version":1,"kind":"antenna.element.evaluate","model":{"id":"3gpp-element"},"direction":{"zenith_deg":-1,"azimuth_deg":32.5}}"#).expect("decode independent JSON reference")).job().expect("submit failed job");
        let reply = job.export("").expect("read failed job export");
        let problem = reply.value().expect("decode export problem");
        (
            json!(json!([reply.status, problem["code"], problem["job_state"]])),
            json!(
                serde_json::from_str::<Value>(r#"[409,"result_not_available","failed"]"#)
                    .expect("decode independent JSON reference")
            ),
        )
    }
}

#[test]
fn rejects_export_of_a_failed_job_with_its_state() {
    let (observed, expected) = RejectsExportOfAFailedJobWithItsStateCase.observation();
    assert_eq!(
        observed, expected,
        "a failed job must not export a partial or fabricated table"
    );
}

struct RejectsManifestReadsForUnknownJobsCase;
impl RejectsManifestReadsForUnknownJobsCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        let (status, problem) = ScalarJob::new()
            .case()
            .missing()
            .expect("open a project without the requested job")
            .manifest()
            .expect("read a missing manifest");
        (
            json!(json!([status, problem["code"]])),
            json!(
                serde_json::from_str::<Value>(r#"[404,"job_not_found"]"#)
                    .expect("decode independent JSON reference")
            ),
        )
    }
}

struct RejectsExportOfACancelledJobCase;
impl RejectsExportOfACancelledJobCase {
    fn observation(&self) -> (u16, serde_json::Value) {
        let job = ScalarJob::new()
            .case()
            .cancelled()
            .expect("cancel an executing scalar job");
        let reply = job.export("").expect("read cancelled job export");
        (
            reply.status,
            reply.value().expect("decode cancelled export problem"),
        )
    }
}

#[test]
fn rejects_export_of_a_cancelled_job_with_its_state() {
    let (status, problem) = RejectsExportOfACancelledJobCase.observation();
    assert_eq!(
        (
            status,
            problem["code"].as_str(),
            problem["job_state"].as_str()
        ),
        (409, Some("result_not_available"), Some("cancelled")),
        "a cancelled job must not export a partial or fabricated table"
    );
}

struct RejectsManifestReadsForAJobOwnedByAnotherProjectCase;
impl RejectsManifestReadsForAJobOwnedByAnotherProjectCase {
    fn observation(&self) -> (u16, serde_json::Value) {
        ScalarJob::new()
            .case()
            .cross_project()
            .expect("submit a job in one project")
            .manifest()
            .expect("read its manifest under another project")
    }
}

#[test]
fn rejects_manifest_reads_for_a_job_owned_by_another_project() {
    let (status, problem) = RejectsManifestReadsForAJobOwnedByAnotherProjectCase.observation();
    assert_eq!(
        (status, problem["code"].as_str()),
        (404, Some("job_not_found")),
        "a job identity must remain scoped to its owning project"
    );
}

#[test]
fn rejects_manifest_reads_for_unknown_jobs() {
    let (observed, expected) = RejectsManifestReadsForUnknownJobsCase.observation();
    assert_eq!(
        observed, expected,
        "an unknown job must not receive an empty or fabricated manifest"
    );
}

struct RejectsAManifestWhenAStoredPhaseMatrixDisagreesWithPanelsCase;
impl RejectsAManifestWhenAStoredPhaseMatrixDisagreesWithPanelsCase {
    fn observation(&self) -> serde_json::Value {
        let job = ArrayJob::new()
            .case()
            .job()
            .expect("submit an array job for a tampered result");
        job.tamper_array_phase_width()
            .expect("modify the stored phase matrix width");
        let (status, problem) = job
            .manifest_response()
            .expect("read the rejected manifest response");
        serde_json::json!([
            status,
            problem["code"],
            problem["detail"],
            problem["causes"]
        ])
    }
}

#[test]
fn rejects_a_manifest_when_a_stored_phase_matrix_disagrees_with_panels() {
    let observed = RejectsAManifestWhenAStoredPhaseMatrixDisagreesWithPanelsCase.observation();
    let expected = serde_json::from_str::<Value>(r#"[500,"invalid_run_record","direct-path phase matrix differs from resolved panel dimensions",[{"message":"direct-path phase matrix differs from resolved panel dimensions"}]]"#).expect("decode independent phase-matrix failure reference");
    assert_eq!(
        observed, expected,
        "the stored phase-matrix mismatch must be reported with its preserved cause chain"
    );
}

struct RejectsAJsonExportWhenAStoredPhaseMatrixDisagreesWithPanelsCase;
impl RejectsAJsonExportWhenAStoredPhaseMatrixDisagreesWithPanelsCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        let job = ArrayJob::new()
            .case()
            .job()
            .expect("submit an array job for a tampered result");
        job.tamper_array_phase_width()
            .expect("modify the stored phase matrix width");
        let reply = job.export("").expect("read the rejected JSON export");
        (
            json!(json!([
                reply.status,
                reply.value().expect("decode export problem")["code"]
            ])),
            json!(
                serde_json::from_str::<Value>(r#"[500,"invalid_run_record"]"#)
                    .expect("decode independent JSON reference")
            ),
        )
    }
}

#[test]
fn rejects_a_json_export_when_a_stored_phase_matrix_disagrees_with_panels() {
    let (observed, expected) =
        RejectsAJsonExportWhenAStoredPhaseMatrixDisagreesWithPanelsCase.observation();
    assert_eq!(
        observed, expected,
        "an inconsistent stored result must not fabricate a JSON table"
    );
}

struct RejectsACsvExportWhenAStoredPhaseMatrixDisagreesWithPanelsCase;
impl RejectsACsvExportWhenAStoredPhaseMatrixDisagreesWithPanelsCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        let job = ArrayJob::new()
            .case()
            .job()
            .expect("submit an array job for a tampered result");
        job.tamper_array_phase_width()
            .expect("modify the stored phase matrix width");
        let reply = job
            .export("?format=csv")
            .expect("read the rejected CSV export");
        (
            json!(json!([
                reply.status,
                reply.value().expect("decode export problem")["code"]
            ])),
            json!(
                serde_json::from_str::<Value>(r#"[500,"invalid_run_record"]"#)
                    .expect("decode independent JSON reference")
            ),
        )
    }
}

#[test]
fn rejects_a_csv_export_when_a_stored_phase_matrix_disagrees_with_panels() {
    let (observed, expected) =
        RejectsACsvExportWhenAStoredPhaseMatrixDisagreesWithPanelsCase.observation();
    assert_eq!(
        observed, expected,
        "an inconsistent stored result must not fabricate a CSV table"
    );
}

struct SelectsJsonForAValuelessFormatQueryCase;
impl SelectsJsonForAValuelessFormatQueryCase {
    fn observation(&self) -> (u16, String) {
        let job = ScalarJob::new().case().job().expect("submit scalar job");
        let reply = job.export("?format").expect("request a valueless query");
        (reply.status, reply.content_type)
    }
}

#[test]
fn selects_json_for_a_valueless_format_query() {
    let (status, content_type) = SelectsJsonForAValuelessFormatQueryCase.observation();
    assert_eq!(
        (status, content_type.as_str()),
        (200, "application/json"),
        "a missing format value must select the default JSON representation"
    );
}

struct IgnoresAnUnknownExportQueryParameterCase;
impl IgnoresAnUnknownExportQueryParameterCase {
    fn observation(&self) -> (u16, String) {
        let job = ScalarJob::new().case().job().expect("submit scalar job");
        let reply = job
            .export("?sample=1")
            .expect("request an unknown parameter");
        (reply.status, reply.content_type)
    }
}

#[test]
fn ignores_an_unknown_export_query_parameter() {
    let (status, content_type) = IgnoresAnUnknownExportQueryParameterCase.observation();
    assert_eq!(
        (status, content_type.as_str()),
        (200, "application/json"),
        "an uncontracted query parameter must not alter the JSON representation"
    );
}

struct RejectsAnUnsupportedExportFormatCase;
impl RejectsAnUnsupportedExportFormatCase {
    fn observation(&self) -> (u16, serde_json::Value) {
        let job = ScalarJob::new().case().job().expect("submit scalar job");
        let reply = job
            .export("?format=xml")
            .expect("request an invalid format");
        (reply.status, reply.value().expect("decode format problem"))
    }
}

#[test]
fn rejects_an_unsupported_export_format() {
    let (status, problem) = RejectsAnUnsupportedExportFormatCase.observation();
    assert_eq!(
        (status, problem["code"].as_str()),
        (400, Some("invalid_query")),
        "an unsupported export format must be a structured query error"
    );
}
struct CompleteScalarExportCase;
impl CompleteScalarExportCase {
    fn observation(&self) -> serde_json::Value {
        let job = ScalarJob::new().case().job().expect("submit scalar job");
        let result = job.result().expect("read scalar result");
        let export = job.export("").expect("read scalar JSON export");
        let json = export.value().expect("decode scalar export");
        let csv = job.export("?format=csv").expect("read scalar CSV");
        serde_json::json!({
            "columns": job.manifest().expect("read scalar manifest")["columns"],
            "json_rows": normalized_numbers(&json["rows"]),
            "csv_header": csv.csv_header().expect("read scalar CSV header"),
            "csv_rows": csv.csv_rows().expect("parse scalar CSV rows"),
            "result": normalized_numbers(&result["observation"])
        })
    }
}

#[test]
fn exports_the_complete_scalar_rows_columns_and_result() {
    let expected = serde_json::from_str::<Value>(r#"{"columns":[{"key":"gain_dbi","unit":"dBi","kind":"number"},{"key":"zenith_deg","unit":"deg","kind":"number"},{"key":"azimuth_deg","unit":"deg","kind":"number"}],"json_rows":[{"gain_dbi":2.0,"zenith_deg":122.5,"azimuth_deg":32.5}],"csv_header":["gain_dbi [dBi]","zenith_deg [deg]","azimuth_deg [deg]"],"csv_rows":[{"gain_dbi":2.0,"zenith_deg":122.5,"azimuth_deg":32.5}],"result":{"gain_dbi":2.0,"zenith_deg":122.5,"azimuth_deg":32.5}}"#).expect("decode independent scalar export reference");
    assert_eq!(
        CompleteScalarExportCase.observation(),
        expected,
        "scalar JSON, CSV and /result must expose the same complete rows and units"
    );
}

struct CompleteSweepExportCase;
impl CompleteSweepExportCase {
    fn observation(&self) -> serde_json::Value {
        let job = SweepJob::new().case().job().expect("submit sweep job");
        let result = job.result().expect("read sweep result");
        let export = job.export("").expect("read sweep JSON export");
        let json = export.value().expect("decode sweep export");
        let csv = job.export("?format=csv").expect("read sweep CSV");
        serde_json::json!({
            "columns": job.manifest().expect("read sweep manifest")["columns"],
            "json_rows": normalized_numbers(&json["rows"]),
            "csv_header": csv.csv_header().expect("read sweep CSV header"),
            "csv_rows": csv.csv_rows().expect("parse sweep CSV rows"),
            "result_rows": normalized_numbers(&result["observation"]["rows"]),
            "result_constants": normalized_numbers(&serde_json::json!({
                "wavelength_m": result["observation"]["wavelength_m"],
                "gnb_spacing_m": result["observation"]["gnb_spacing_m"],
                "ue_spacing_m": result["observation"]["ue_spacing_m"]
            }))
        })
    }
}

#[test]
fn exports_the_complete_sweep_rows_columns_and_result() {
    let expected = serde_json::from_str::<Value>(r#"{"columns":[{"key":"index","kind":"number","unit":"1"},{"key":"global_direction_zenith_deg","kind":"number","unit":"deg"},{"key":"global_direction_azimuth_deg","kind":"number","unit":"deg"},{"key":"gnb_position_m_x","kind":"number","unit":"m"},{"key":"gnb_position_m_y","kind":"number","unit":"m"},{"key":"gnb_position_m_z","kind":"number","unit":"m"},{"key":"ue_position_m_x","kind":"number","unit":"m"},{"key":"ue_position_m_y","kind":"number","unit":"m"},{"key":"ue_position_m_z","kind":"number","unit":"m"},{"key":"gnb_element_zenith_deg","kind":"number","unit":"deg"},{"key":"gnb_element_azimuth_deg","kind":"number","unit":"deg"},{"key":"gnb_element_gain_dbi","kind":"number","unit":"dBi"},{"key":"gnb_array_factor_real","kind":"number","unit":"1"},{"key":"gnb_array_factor_imaginary","kind":"number","unit":"1"},{"key":"gnb_array_power_gain","kind":"number","unit":"1"},{"key":"ue_element_zenith_deg","kind":"number","unit":"deg"},{"key":"ue_element_azimuth_deg","kind":"number","unit":"deg"},{"key":"ue_element_gain_dbi","kind":"number","unit":"dBi"},{"key":"ue_array_factor_real","kind":"number","unit":"1"},{"key":"ue_array_factor_imaginary","kind":"number","unit":"1"},{"key":"ue_array_power_gain","kind":"number","unit":"1"},{"key":"coefficient_real","kind":"number","unit":"1"},{"key":"coefficient_imaginary","kind":"number","unit":"1"},{"key":"direct_path_phases_rad_0_0","kind":"number","unit":"rad"},{"key":"direct_path_phases_rad_0_1","kind":"number","unit":"rad"},{"key":"wavelength_m","kind":"number","unit":"m"},{"key":"gnb_spacing_m_horizontal","kind":"number","unit":"m"},{"key":"gnb_spacing_m_vertical","kind":"number","unit":"m"},{"key":"ue_spacing_m_horizontal","kind":"number","unit":"m"},{"key":"ue_spacing_m_vertical","kind":"number","unit":"m"}],"json_rows":[{"coefficient_imaginary":0.0,"coefficient_real":3.5025044700580534,"direct_path_phases_rad_0_0":0.7853981633974483,"direct_path_phases_rad_0_1":-0.7853981633974483,"global_direction_azimuth_deg":-30.0,"global_direction_zenith_deg":90.0,"gnb_array_factor_imaginary":0.0,"gnb_array_factor_real":1.0,"gnb_array_power_gain":1.0,"gnb_element_azimuth_deg":-29.999999999999993,"gnb_element_gain_dbi":5.443786982248522,"gnb_element_zenith_deg":90.0,"gnb_position_m_x":0.0,"gnb_position_m_y":0.0,"gnb_position_m_z":0.0,"gnb_spacing_m_horizontal":0.25,"gnb_spacing_m_vertical":0.25,"index":0.0,"ue_array_factor_imaginary":0.0,"ue_array_factor_real":1.0,"ue_array_power_gain":1.0,"ue_element_azimuth_deg":-29.999999999999986,"ue_element_gain_dbi":5.443786982248523,"ue_element_zenith_deg":90.0,"ue_position_m_x":86.60254037844388,"ue_position_m_y":-49.99999999999999,"ue_position_m_z":0.0,"ue_spacing_m_horizontal":0.25,"ue_spacing_m_vertical":0.25,"wavelength_m":0.5},{"coefficient_imaginary":0.0,"coefficient_real":8.923084338428023,"direct_path_phases_rad_0_0":0.0,"direct_path_phases_rad_0_1":0.0,"global_direction_azimuth_deg":0.0,"global_direction_zenith_deg":90.0,"gnb_array_factor_imaginary":0.0,"gnb_array_factor_real":1.414213562373095,"gnb_array_power_gain":1.9999999999999996,"gnb_element_azimuth_deg":0.0,"gnb_element_gain_dbi":8.0,"gnb_element_zenith_deg":90.0,"gnb_position_m_x":0.0,"gnb_position_m_y":0.0,"gnb_position_m_z":0.0,"gnb_spacing_m_horizontal":0.25,"gnb_spacing_m_vertical":0.25,"index":1.0,"ue_array_factor_imaginary":0.0,"ue_array_factor_real":1.0,"ue_array_power_gain":1.0,"ue_element_azimuth_deg":7.016709298534876e-15,"ue_element_gain_dbi":8.0,"ue_element_zenith_deg":90.0,"ue_position_m_x":100.0,"ue_position_m_y":0.0,"ue_position_m_z":0.0,"ue_spacing_m_horizontal":0.25,"ue_spacing_m_vertical":0.25,"wavelength_m":0.5},{"coefficient_imaginary":0.0,"coefficient_real":3.5025044700580534,"direct_path_phases_rad_0_0":-0.7853981633974483,"direct_path_phases_rad_0_1":0.7853981633974483,"global_direction_azimuth_deg":30.0,"global_direction_zenith_deg":90.0,"gnb_array_factor_imaginary":0.0,"gnb_array_factor_real":1.0,"gnb_array_power_gain":1.0,"gnb_element_azimuth_deg":29.999999999999993,"gnb_element_gain_dbi":5.443786982248522,"gnb_element_zenith_deg":90.0,"gnb_position_m_x":0.0,"gnb_position_m_y":0.0,"gnb_position_m_z":0.0,"gnb_spacing_m_horizontal":0.25,"gnb_spacing_m_vertical":0.25,"index":2.0,"ue_array_factor_imaginary":0.0,"ue_array_factor_real":1.0,"ue_array_power_gain":1.0,"ue_element_azimuth_deg":29.999999999999996,"ue_element_gain_dbi":5.443786982248521,"ue_element_zenith_deg":90.0,"ue_position_m_x":86.60254037844388,"ue_position_m_y":49.99999999999999,"ue_position_m_z":0.0,"ue_spacing_m_horizontal":0.25,"ue_spacing_m_vertical":0.25,"wavelength_m":0.5}],"csv_header":["index [1]","global_direction_zenith_deg [deg]","global_direction_azimuth_deg [deg]","gnb_position_m_x [m]","gnb_position_m_y [m]","gnb_position_m_z [m]","ue_position_m_x [m]","ue_position_m_y [m]","ue_position_m_z [m]","gnb_element_zenith_deg [deg]","gnb_element_azimuth_deg [deg]","gnb_element_gain_dbi [dBi]","gnb_array_factor_real [1]","gnb_array_factor_imaginary [1]","gnb_array_power_gain [1]","ue_element_zenith_deg [deg]","ue_element_azimuth_deg [deg]","ue_element_gain_dbi [dBi]","ue_array_factor_real [1]","ue_array_factor_imaginary [1]","ue_array_power_gain [1]","coefficient_real [1]","coefficient_imaginary [1]","direct_path_phases_rad_0_0 [rad]","direct_path_phases_rad_0_1 [rad]","wavelength_m [m]","gnb_spacing_m_horizontal [m]","gnb_spacing_m_vertical [m]","ue_spacing_m_horizontal [m]","ue_spacing_m_vertical [m]"],"csv_rows":[{"coefficient_imaginary":0.0,"coefficient_real":3.5025044700580534,"direct_path_phases_rad_0_0":0.7853981633974483,"direct_path_phases_rad_0_1":-0.7853981633974483,"global_direction_azimuth_deg":-30.0,"global_direction_zenith_deg":90.0,"gnb_array_factor_imaginary":0.0,"gnb_array_factor_real":1.0,"gnb_array_power_gain":1.0,"gnb_element_azimuth_deg":-29.999999999999993,"gnb_element_gain_dbi":5.443786982248522,"gnb_element_zenith_deg":90.0,"gnb_position_m_x":0.0,"gnb_position_m_y":0.0,"gnb_position_m_z":0.0,"gnb_spacing_m_horizontal":0.25,"gnb_spacing_m_vertical":0.25,"index":0.0,"ue_array_factor_imaginary":0.0,"ue_array_factor_real":1.0,"ue_array_power_gain":1.0,"ue_element_azimuth_deg":-29.999999999999986,"ue_element_gain_dbi":5.443786982248523,"ue_element_zenith_deg":90.0,"ue_position_m_x":86.60254037844388,"ue_position_m_y":-49.99999999999999,"ue_position_m_z":0.0,"ue_spacing_m_horizontal":0.25,"ue_spacing_m_vertical":0.25,"wavelength_m":0.5},{"coefficient_imaginary":0.0,"coefficient_real":8.923084338428023,"direct_path_phases_rad_0_0":0.0,"direct_path_phases_rad_0_1":0.0,"global_direction_azimuth_deg":0.0,"global_direction_zenith_deg":90.0,"gnb_array_factor_imaginary":0.0,"gnb_array_factor_real":1.414213562373095,"gnb_array_power_gain":1.9999999999999996,"gnb_element_azimuth_deg":0.0,"gnb_element_gain_dbi":8.0,"gnb_element_zenith_deg":90.0,"gnb_position_m_x":0.0,"gnb_position_m_y":0.0,"gnb_position_m_z":0.0,"gnb_spacing_m_horizontal":0.25,"gnb_spacing_m_vertical":0.25,"index":1.0,"ue_array_factor_imaginary":0.0,"ue_array_factor_real":1.0,"ue_array_power_gain":1.0,"ue_element_azimuth_deg":7.016709298534876e-15,"ue_element_gain_dbi":8.0,"ue_element_zenith_deg":90.0,"ue_position_m_x":100.0,"ue_position_m_y":0.0,"ue_position_m_z":0.0,"ue_spacing_m_horizontal":0.25,"ue_spacing_m_vertical":0.25,"wavelength_m":0.5},{"coefficient_imaginary":0.0,"coefficient_real":3.5025044700580534,"direct_path_phases_rad_0_0":-0.7853981633974483,"direct_path_phases_rad_0_1":0.7853981633974483,"global_direction_azimuth_deg":30.0,"global_direction_zenith_deg":90.0,"gnb_array_factor_imaginary":0.0,"gnb_array_factor_real":1.0,"gnb_array_power_gain":1.0,"gnb_element_azimuth_deg":29.999999999999993,"gnb_element_gain_dbi":5.443786982248522,"gnb_element_zenith_deg":90.0,"gnb_position_m_x":0.0,"gnb_position_m_y":0.0,"gnb_position_m_z":0.0,"gnb_spacing_m_horizontal":0.25,"gnb_spacing_m_vertical":0.25,"index":2.0,"ue_array_factor_imaginary":0.0,"ue_array_factor_real":1.0,"ue_array_power_gain":1.0,"ue_element_azimuth_deg":29.999999999999996,"ue_element_gain_dbi":5.443786982248521,"ue_element_zenith_deg":90.0,"ue_position_m_x":86.60254037844388,"ue_position_m_y":49.99999999999999,"ue_position_m_z":0.0,"ue_spacing_m_horizontal":0.25,"ue_spacing_m_vertical":0.25,"wavelength_m":0.5}],"result_rows":[{"coefficient":{"imaginary":0.0,"real":3.5025044700580534},"direct_path_phases_rad":[[0.7853981633974483,-0.7853981633974483]],"global_direction":{"azimuth_deg":-30.0,"zenith_deg":90.0},"gnb":{"array_factor":{"imaginary":0.0,"real":1.0},"array_power_gain":1.0,"element":{"azimuth_deg":-29.999999999999993,"gain_dbi":5.443786982248522,"zenith_deg":90.0}},"gnb_position_m":[0.0,0.0,0.0],"index":0.0,"ue":{"array_factor":{"imaginary":0.0,"real":1.0},"array_power_gain":1.0,"element":{"azimuth_deg":-29.999999999999986,"gain_dbi":5.443786982248523,"zenith_deg":90.0}},"ue_position_m":[86.60254037844388,-49.99999999999999,0.0]},{"coefficient":{"imaginary":0.0,"real":8.923084338428023},"direct_path_phases_rad":[[0.0,0.0]],"global_direction":{"azimuth_deg":0.0,"zenith_deg":90.0},"gnb":{"array_factor":{"imaginary":0.0,"real":1.414213562373095},"array_power_gain":1.9999999999999996,"element":{"azimuth_deg":0.0,"gain_dbi":8.0,"zenith_deg":90.0}},"gnb_position_m":[0.0,0.0,0.0],"index":1.0,"ue":{"array_factor":{"imaginary":0.0,"real":1.0},"array_power_gain":1.0,"element":{"azimuth_deg":7.016709298534876e-15,"gain_dbi":8.0,"zenith_deg":90.0}},"ue_position_m":[100.0,0.0,0.0]},{"coefficient":{"imaginary":0.0,"real":3.5025044700580534},"direct_path_phases_rad":[[-0.7853981633974483,0.7853981633974483]],"global_direction":{"azimuth_deg":30.0,"zenith_deg":90.0},"gnb":{"array_factor":{"imaginary":0.0,"real":1.0},"array_power_gain":1.0,"element":{"azimuth_deg":29.999999999999993,"gain_dbi":5.443786982248522,"zenith_deg":90.0}},"gnb_position_m":[0.0,0.0,0.0],"index":2.0,"ue":{"array_factor":{"imaginary":0.0,"real":1.0},"array_power_gain":1.0,"element":{"azimuth_deg":29.999999999999996,"gain_dbi":5.443786982248521,"zenith_deg":90.0}},"ue_position_m":[86.60254037844388,49.99999999999999,0.0]}],"result_constants":{"wavelength_m":0.5,"gnb_spacing_m":{"horizontal":0.25,"vertical":0.25},"ue_spacing_m":{"horizontal":0.25,"vertical":0.25}}}"#).expect("decode independent sweep export reference");
    assert_eq!(
        CompleteSweepExportCase.observation(),
        expected,
        "sweep JSON, CSV and /result must expose the same complete rows and units"
    );
}
struct ScalarManifestIdentityCase;
impl ScalarManifestIdentityCase {
    fn job_id(&self) -> (Option<String>, String) {
        let job = ScalarJob::new().case().job().expect("submit scalar job");
        let result_id = job.result().expect("read scalar result")["job_id"]
            .as_str()
            .expect("result job ID")
            .to_owned();
        let manifest_id = job.manifest().expect("read scalar manifest")["job_id"]
            .as_str()
            .map(str::to_owned);
        (manifest_id, result_id)
    }
    fn shape(&self) -> (Option<u64>, Option<u64>) {
        let job = ScalarJob::new().case().job().expect("submit scalar job");
        let manifest = job.manifest().expect("read scalar manifest");
        (
            manifest["schema_version"].as_u64(),
            manifest["row_count"].as_u64(),
        )
    }
}

#[test]
fn serves_the_scalar_manifest_job_identity() {
    let (manifest_id, result_id) = ScalarManifestIdentityCase.job_id();
    assert_eq!(
        manifest_id.as_deref(),
        Some(result_id.as_str()),
        "the manifest job identity must match the completed result"
    );
}

#[test]
fn serves_the_scalar_manifest_schema_and_row_count() {
    assert_eq!(
        ScalarManifestIdentityCase.shape(),
        (Some(1), Some(1)),
        "the manifest must declare schema 1 and count its single scalar row"
    );
}

#[test]
fn fingerprints_the_served_scalar_configuration_independently() {
    let job = ScalarJob::new().case().job().expect("submit scalar job");
    assert_eq!(
        job.manifest().expect("read scalar manifest")["configuration_hash"],
        "f088ef7abdcc373a910d622d90ea663bc0657749cc27d6a08f7ddb64e311fa97",
        "the servable hash must equal SHA-256 of the independent sorted-key configuration"
    );
}

#[test]
fn serves_the_complete_resolved_scalar_configuration() {
    let job = ScalarJob::new().case().job().expect("submit scalar job");
    let expected = serde_json::from_str::<Value>(r#"{"direction":{"azimuth_deg":32.5,"zenith_deg":122.5},"element_parameters":{"horizontal_3db_beamwidth_deg":65.0,"maximum_attenuation_db":30.0,"peak_gain_dbi":8.0,"vertical_3db_beamwidth_deg":65.0,"vertical_sidelobe_attenuation_db":30.0},"kind":"antenna.element.evaluate","model":{"id":"3gpp-element","revision":"tr38901-19.1.0-v1"},"schema_version":1}"#).expect("decode independent scalar configuration");
    assert_eq!(
        job.manifest().expect("read scalar manifest")["configuration"],
        expected,
        "the manifest must embed the complete immutable resolved configuration"
    );
}

#[test]
fn serves_the_complete_scalar_model_provenance() {
    let job = ScalarJob::new().case().job().expect("submit scalar job");
    let expected = serde_json::from_str::<Value>(r#"{"engine_version":"0.1.0","model_id":"3gpp-element","model_revision":"tr38901-19.1.0-v1","references":[{"clauses":["7.1","7.3.0 Table 7.3-1"],"document":"3GPP TR 38.901","release":19,"role":"baseline","version":"19.1.0"}]}"#).expect("decode independent scalar provenance");
    assert_eq!(
        job.manifest().expect("read scalar manifest")["provenance"],
        expected,
        "the manifest must embed the complete immutable model provenance"
    );
}
