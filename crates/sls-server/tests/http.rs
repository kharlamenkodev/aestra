//! Public HTTP contracts exercised against owned loopback resources.
#[path = "support/export.rs"]
mod export_support;
mod support;
use serde_json::json;
use support::{ApiCase, Observation};
macro_rules! assert_equivalent {
    ($observation:expr) => {{
        let observation = $observation.expect("observe public numerical equivalence");
        assert_eq!(
            observation.get("observed").expect("actual gain required"),
            observation
                .get("expected")
                .expect("reference gain required"),
            "public HTTP gain must equal the standalone engine gain"
        );
    }};
}

#[test]
fn reports_boot_readiness() {
    assert_eq!(
        ApiCase::new("health").observe().expect("query health"),
        json!("ready"),
        "a ready service must report its readiness state"
    );
}

#[test]
fn advertises_only_supported_capabilities() {
    assert_eq!(
        ApiCase::new("features")
            .observe()
            .expect("query capabilities"),
        json!({"job_submission":true,"cancellation":true,"durable_jobs":true,"exports":true}),
        "the skeleton must advertise only implemented capabilities"
    );
}

#[test]
fn publishes_the_running_openapi_contract() {
    assert_eq!(
        ApiCase::new("openapi").observe().expect("query OpenAPI"),
        json!("3.1.0"),
        "the external endpoint must serve a real OpenAPI document"
    );
}

#[test]
fn reopens_a_canonical_project_with_its_original_identity() {
    assert_eq!(
        ApiCase::new("reopen").observe().expect("reopen project"),
        json!({"status":200,"same":true}),
        "opening the same canonical root must reuse its project identity"
    );
}

#[test]
fn reads_registered_project_metadata() {
    assert_eq!(
        ApiCase::new("project").observe().expect("read project"),
        json!(true),
        "project reads must return the metadata supplied at registration"
    );
}

#[test]
fn lists_an_empty_job_page_with_valid_filters() {
    assert_eq!(
        ApiCase::new("jobs").observe().expect("list jobs"),
        json!({"items":[],"next_cursor":null}),
        "a newly opened project has no fabricated work"
    );
}

#[test]
fn rejects_unknown_projects() {
    assert_eq!(
        ApiCase::new("unknown")
            .observe()
            .expect("query unknown project"),
        json!([404, "project_not_found"]),
        "unknown project identities must produce a structured 404"
    );
}

#[test]
fn rejects_unknown_routes() {
    assert_eq!(
        ApiCase::new("route")
            .observe()
            .expect("query unknown route"),
        json!([404, "route_not_found"]),
        "unknown routes must not masquerade as implemented behavior"
    );
}

#[test]
fn rejects_relative_project_roots() {
    assert_eq!(
        ApiCase::new("relative")
            .observe()
            .expect("post relative root"),
        json!([422, "invalid_project_root"]),
        "project selection must not depend on server working directory"
    );
}

#[test]
fn rejects_nonexistent_project_roots() {
    assert_eq!(
        ApiCase::new("missing")
            .observe()
            .expect("post missing root"),
        json!([422, "invalid_project_root"]),
        "missing directories must not be implicitly created"
    );
}

#[test]
fn rejects_unknown_request_fields() {
    assert_eq!(
        ApiCase::new("fields")
            .observe()
            .expect("post unknown fields"),
        json!([400, "invalid_request"]),
        "unknown project fields must fail rather than being ignored"
    );
}

#[test]
fn rejects_nonempty_shutdown_actions() {
    assert_eq!(
        ApiCase::new("action")
            .observe()
            .expect("post invalid shutdown"),
        json!([400, "invalid_action"]),
        "shutdown must require an empty JSON object"
    );
}

#[test]
fn rejects_missing_job_configuration() {
    assert_eq!(
        ApiCase::new("submission")
            .observe()
            .expect("post unimplemented work"),
        json!([422, "invalid_configuration"]),
        "the service must require a real supported configuration"
    );
}

#[test]
fn rejects_out_of_range_page_limits() {
    assert_eq!(
        ApiCase::new("limit")
            .observe()
            .expect("query invalid limit"),
        json!([400, "invalid_query"]),
        "job pages must enforce the documented bounds"
    );
}

#[test]
fn rejects_unissued_job_cursors() {
    assert_eq!(
        ApiCase::new("cursor")
            .observe()
            .expect("query invalid cursor"),
        json!([400, "invalid_cursor"]),
        "an empty job collection has no valid cursors"
    );
}

#[test]
fn rejects_malformed_query_parameters() {
    assert_eq!(
        ApiCase::new("query")
            .observe()
            .expect("query malformed parameter"),
        json!([400, "invalid_query"]),
        "job parameters must have key=value syntax"
    );
}

#[test]
fn rejects_unknown_query_parameters() {
    assert_eq!(
        ApiCase::new("query-name")
            .observe()
            .expect("query unknown parameter"),
        json!([400, "invalid_query"]),
        "unknown parameters must not silently alter a job list"
    );
}

#[test]
fn rejects_non_json_mutations() {
    assert_eq!(
        ApiCase::new("content-type")
            .observe()
            .expect("send text body"),
        json!([415, "json_required"]),
        "mutations must require JSON content type"
    );
}

#[test]
fn rejects_malformed_json_bodies() {
    assert_eq!(
        ApiCase::new("json").observe().expect("send malformed JSON"),
        json!([400, "invalid_json"]),
        "malformed JSON must remain a structured request failure"
    );
}

#[test]
fn rejects_oversized_json_bodies() {
    assert_eq!(
        ApiCase::new("size").observe().expect("send oversized body"),
        json!([413, "request_too_large"]),
        "mutations must enforce the 64 KiB request limit"
    );
}

#[test]
fn correlates_problem_headers_and_bodies() {
    assert_eq!(
        ApiCase::new("request-id")
            .observe()
            .expect("read problem metadata"),
        json!(true),
        "every problem must have matching UUID request identifiers and a problem media type"
    );
}

#[test]
fn refuses_to_reuse_a_different_boot_at_the_recorded_port() {
    assert_eq!(
        ApiCase::new("mismatch")
            .observe()
            .expect("probe a different identity"),
        json!(false),
        "a live port alone must not establish discovery ownership"
    );
}
#[test]
fn rejects_requests_addressed_to_unconfigured_hosts() {
    assert_eq!(
        ApiCase::new("host")
            .observe()
            .expect("send a foreign Host header"),
        json!([400, "invalid_host"]),
        "loopback access must validate the configured Host instead of accepting DNS rebinding names"
    );
}

#[test]
fn rejects_trailing_slashes_as_unknown_routes() {
    assert_eq!(
        ApiCase::new("trailing")
            .observe()
            .expect("request a noncanonical path"),
        json!([404, "route_not_found"]),
        "a trailing slash must not turn an unknown path into an unavailable feature"
    );
}
#[test]
fn rejects_unknown_job_subpaths() {
    assert_eq!(
        ApiCase::new("unknown-job-route")
            .observe()
            .expect("request an unknown job operation"),
        json!([404, "route_not_found"]),
        "only documented deferred job routes may report feature_not_available"
    );
}

#[test]
fn retains_health_and_reuse_after_an_admitted_http_client_aborts() {
    assert_eq!(
        ApiCase::new("abort")
            .observe()
            .expect("abort after 100-continue"),
        json!({"status":200,"same_boot":true,"reusable":true}),
        "a disconnected peer must not end the shared service or replace its boot"
    );
}
#[test]
fn ignores_unpublished_partial_project_records() {
    assert_eq!(
        ApiCase::new("pending")
            .observe()
            .expect("reopen beside a partial publication"),
        json!({"status":200,"same":true}),
        "an incomplete pending write must never corrupt a visible project lookup"
    );
}
#[test]
fn reclaims_owned_crashed_boot_artifacts_before_readiness() {
    assert_eq!(
        ApiCase::new("artifacts")
            .observe()
            .expect("restart over isolated crash artifacts"),
        json!({"old_boot":false,"pending":false,"unowned":true}),
        "only recognized boot-local artifacts may be reclaimed under the service lifetime lock"
    );
}

#[test]
fn rejects_unknown_job_reads() {
    assert_eq!(
        ApiCase::new("deferred-read")
            .observe()
            .expect("request a documented deferred operation"),
        json!([404, "job_not_found"]),
        "unknown jobs must be rejected without a fabricated observation"
    );
}

#[test]
fn rejects_cancellation_of_unknown_jobs() {
    assert_eq!(
        ApiCase::new("deferred-cancel")
            .observe()
            .expect("request a documented deferred operation"),
        json!([404, "job_not_found"]),
        "cancellation must reject unknown identities without inventing a job"
    );
}

#[test]
fn rejects_unknown_result_reads() {
    assert_eq!(
        ApiCase::new("deferred-result")
            .observe()
            .expect("request a documented deferred operation"),
        json!([404, "job_not_found"]),
        "unknown jobs must be rejected without a fabricated observation"
    );
}

#[test]
fn rejects_undocumented_actions_on_well_formed_job_paths() {
    assert_eq!(
        ApiCase::new("unknown-action")
            .observe()
            .expect("request an undocumented operation"),
        json!([404, "route_not_found"]),
        "an unknown route must not resolve a project or masquerade as a deferred feature"
    );
}

#[test]
fn classifies_unknown_routes_before_resolving_project_identity() {
    assert_eq!(
        ApiCase::new("unknown-project-route")
            .observe()
            .expect("request an undocumented operation"),
        json!([404, "route_not_found"]),
        "an unknown route must not resolve a project or masquerade as a deferred feature"
    );
}

#[test]
fn observes_queued_admission() {
    assert_eq!(
        ApiCase::new("element-admission")
            .observe()
            .expect("observe isolated element HTTP contract"),
        json!([202,"queued",{"completed_points":0,"total_points":1}]),
        "verify admission public element contract"
    );
}

#[test]
fn retrieves_scalar_observation() {
    assert_eq!(
        ApiCase::new("element-result")
            .observe()
            .expect("observe isolated element HTTP contract"),
        json!({"gain_dbi":2.0,"zenith_deg":122.5,"azimuth_deg":32.5}),
        "verify result public element contract"
    );
}

#[test]
fn matches_standalone_core_through_http() {
    assert_equivalent!(ApiCase::new("element-equivalence").observe());
}

#[test]
fn reproduces_exact_resolved_snapshot() {
    assert_eq!(
        ApiCase::new("element-reproduce")
            .observe()
            .expect("observe isolated element HTTP contract"),
        json!({"configuration":true,"provenance":true,"result":true}),
        "verify reproduce public element contract"
    );
}

#[test]
fn records_invalid_numerical_failure() {
    assert_eq!(
        ApiCase::new("element-range")
            .observe()
            .expect("observe isolated element HTTP contract"),
        json!(["failed", "invalid_element_input", true]),
        "verify range public element contract"
    );
}

#[test]
fn rejects_results_for_failed_jobs() {
    assert_eq!(
        ApiCase::new("element-failed-result")
            .observe()
            .expect("observe isolated element HTTP contract"),
        json!([409, "result_not_available"]),
        "verify failed-result public element contract"
    );
}

#[test]
fn rejects_unknown_element_model() {
    assert_eq!(
        ApiCase::new("element-model")
            .observe()
            .expect("observe isolated element HTTP contract"),
        json!([422, "invalid_configuration"]),
        "verify model public element contract"
    );
}

#[test]
fn rejects_unknown_model_revision() {
    assert_eq!(
        ApiCase::new("element-revision")
            .observe()
            .expect("observe isolated element HTTP contract"),
        json!([422, "invalid_configuration"]),
        "verify revision public element contract"
    );
}

#[test]
fn rejects_unsupported_schema() {
    assert_eq!(
        ApiCase::new("element-schema")
            .observe()
            .expect("observe isolated element HTTP contract"),
        json!([422, "invalid_configuration"]),
        "verify schema public element contract"
    );
}

#[test]
fn rejects_sweep_workload() {
    assert_eq!(
        ApiCase::new("element-sweep")
            .observe()
            .expect("observe isolated element HTTP contract"),
        json!([422, "invalid_configuration"]),
        "verify sweep public element contract"
    );
}

#[test]
fn rejects_array_parameters() {
    assert_eq!(
        ApiCase::new("element-array")
            .observe()
            .expect("observe isolated element HTTP contract"),
        json!([422, "invalid_configuration"]),
        "verify array public element contract"
    );
}

#[test]
fn filters_real_jobs_by_state() {
    assert_eq!(
        ApiCase::new("element-filter")
            .observe()
            .expect("observe isolated element HTTP contract"),
        json!({"items":[],"next_cursor":null}),
        "verify filter public element contract"
    );
}

#[test]
fn pages_real_jobs_without_loss() {
    assert_eq!(
        ApiCase::new("element-pages")
            .observe()
            .expect("observe isolated element HTTP contract"),
        json!({"first":1,"second":1,"distinct":true,"end":true}),
        "verify pages public element contract"
    );
}

#[test]
fn finishes_admitted_work_after_client_abort() {
    assert_eq!(
        ApiCase::new("element-abort")
            .observe()
            .expect("observe isolated element HTTP contract"),
        json!(["succeeded", 2.0]),
        "verify abort public element contract"
    );
}

#[test]
fn freezes_default_parameters_and_revision() {
    assert_eq!(
        ApiCase::new("element-snapshot")
            .observe()
            .expect("observe isolated element HTTP contract"),
        json!({"schema_version":1,"kind":"antenna.element.evaluate","model":{"id":"3gpp-element","revision":"tr38901-19.1.0-v1"},"direction":{"zenith_deg":122.5,"azimuth_deg":32.5},"element_parameters":{"horizontal_3db_beamwidth_deg":65.0,"vertical_3db_beamwidth_deg":65.0,"peak_gain_dbi":8.0,"maximum_attenuation_db":30.0,"vertical_sidelobe_attenuation_db":30.0}}),
        "verify snapshot public element contract"
    );
}

#[test]
fn preserves_configured_element_parameters() {
    assert_eq!(
        ApiCase::new("element-parameters")
            .observe()
            .expect("observe isolated element HTTP contract"),
        json!({"horizontal_3db_beamwidth_deg":60.0,"vertical_3db_beamwidth_deg":30.0,"peak_gain_dbi":7.0,"maximum_attenuation_db":27.0,"vertical_sidelobe_attenuation_db":12.0}),
        "verify parameters public element contract"
    );
}

#[test]
fn reports_job_admission_storage_failures() {
    assert_eq!(
        ApiCase::new("element-storage")
            .observe()
            .expect("observe blocked record publication"),
        json!([500, "job_storage_error"]),
        "storage failure must retain its category rather than report a bad configuration"
    );
}

#[test]
fn isolates_jobs_between_projects() {
    assert_eq!(
        ApiCase::new("element-isolation")
            .observe()
            .expect("observe public job record contract"),
        json!([404, "job_not_found"]),
        "verify isolation job record contract"
    );
}

#[test]
fn canonicalizes_project_uuid_case_for_jobs() {
    assert_eq!(
        ApiCase::new("element-canonical")
            .observe()
            .expect("observe public job record contract"),
        json!({"gain_dbi":2.0,"zenith_deg":122.5,"azimuth_deg":32.5}),
        "verify canonical job record contract"
    );
}

#[test]
fn ignores_partial_job_record_publications() {
    assert_eq!(
        ApiCase::new("element-pending")
            .observe()
            .expect("observe public job record contract"),
        json!({"gain_dbi":2.0,"zenith_deg":122.5,"azimuth_deg":32.5}),
        "verify pending job record contract"
    );
}

#[test]
fn reports_job_listing_storage_failures() {
    assert_eq!(
        ApiCase::new("element-list-storage")
            .observe()
            .expect("observe public job record contract"),
        json!([500, "job_storage_error"]),
        "verify list-storage job record contract"
    );
}

use support::endpoints::{EndpointCase, EndpointObservation};
use support::oriented::{ConfigurationInput, OrientedInput};

macro_rules! assert_endpoint {
    ($input:expr, $endpoint:expr, $expected:expr) => {{
        let result = EndpointCase::new($input.configuration()).result().expect("retrieve oriented HTTP result");
        let actual = &result["observation"][$endpoint];
        let expected: [f64;3] = $expected;
        assert!(["zenith_deg","azimuth_deg","gain_dbi"].iter().zip(expected).zip([1e-10,1e-10,1e-9]).all(|((key,value),tolerance)| actual[key].as_f64().is_some_and(|observed| (observed-value).abs() <= tolerance)),
            "expected endpoint {} [zenith deg, azimuth deg, gain dBi] {expected:?}, observed {result}", $endpoint);
    }};
}
#[test]
fn evaluates_compound_endpoint_geometry_over_http() {
    assert_endpoint!(
        OrientedInput::new([90.0, 0.0], [[30.0; 3], [0.0; 3]]),
        "gnb",
        [51.31781254651056, -16.102113751986015, 3.0137097463608246]
    );
}
#[test]
fn evaluates_receiver_with_the_same_compound_behavior_over_http() {
    assert_endpoint!(
        OrientedInput::new([90.0, 180.0], [[0.0; 3], [30.0; 3]]),
        "ue",
        [51.31781254651056, -16.102113751986015, 3.0137097463608246]
    );
}
#[test]
fn preserves_default_receiver_rear_response_over_http() {
    assert_endpoint!(
        OrientedInput::new([90.0, 0.0], [[0.0; 3]; 2]),
        "ue",
        [90.0, -180.0, -22.0]
    );
}
#[test]
fn canonicalizes_global_pole_over_http() {
    assert_endpoint!(
        OrientedInput::new([0.0, 123.0], [[0.0; 3]; 2]),
        "gnb",
        [0.0, 0.0, -15.005917159763314]
    );
}
#[test]
fn canonicalizes_rotated_local_pole_over_http() {
    assert_endpoint!(
        OrientedInput::new([90.0, 0.0], [[0.0, 90.0, 0.0], [0.0; 3]]),
        "gnb",
        [0.0, 0.0, -15.005917159763314]
    );
}
#[test]
fn preserves_negative_seam_over_http() {
    assert_endpoint!(
        OrientedInput::new([90.0, -180.0], [[0.0; 3]; 2]),
        "gnb",
        [90.0, -180.0, -22.0]
    );
}
#[test]
fn preserves_positive_seam_equivalence_over_http() {
    assert_endpoint!(
        OrientedInput::new([90.0, 180.0], [[0.0; 3]; 2]),
        "gnb",
        [90.0, -180.0, -22.0]
    );
}
#[test]
fn preserves_near_pole_meridian_over_http() {
    assert_endpoint!(
        OrientedInput::new([0.000001, 65.0], [[0.0; 3]; 2]),
        "gnb",
        [0.000001, 65.0, -22.0]
    );
}
struct EndpointReplay<'a> {
    field: &'a str,
}
impl<'a> EndpointReplay<'a> {
    fn new(field: &'a str) -> Self {
        Self { field }
    }
    fn records<T>(
        &self,
        report: impl FnOnce(&serde_json::Value, &serde_json::Value) -> T,
    ) -> Result<T, sls_server::Failure> {
        EndpointCase::new(
            OrientedInput::new([90.0, 0.0], [[30.0; 3], [180.0, 0.0, 0.0]]).configuration(),
        )
        .replay(self.field, report)
    }
}
#[test]
fn freezes_endpoint_configuration_during_execution() {
    EndpointReplay::new("snapshot")
        .records(|before, after| assert_eq!(after, before, "endpoint must preserve snapshot"))
        .expect("observe both complete endpoint records");
}
#[test]
fn freezes_endpoint_provenance_during_execution() {
    EndpointReplay::new("provenance")
        .records(|before, after| assert_eq!(after, before, "endpoint must preserve provenance"))
        .expect("observe both complete endpoint records");
}
#[test]
fn replays_the_complete_endpoint_configuration() {
    EndpointReplay::new("replayed_configuration")
        .records(|before, after| {
            assert_eq!(
                after, before,
                "endpoint must preserve replayed_configuration"
            )
        })
        .expect("observe both complete endpoint records");
}
#[test]
fn replays_the_complete_endpoint_provenance() {
    EndpointReplay::new("replayed_provenance")
        .records(|before, after| {
            assert_eq!(after, before, "endpoint must preserve replayed_provenance")
        })
        .expect("observe both complete endpoint records");
}
#[test]
fn reproduces_the_complete_endpoint_observation() {
    EndpointReplay::new("replayed_result")
        .records(|before, after| {
            assert_eq!(after, before, "endpoint must preserve replayed_result")
        })
        .expect("observe both complete endpoint records");
}
macro_rules! assert_geometry_failure {
    ($input:expr, $field:expr) => {{
        let job = EndpointCase::new($input.configuration())
            .terminal()
            .expect("inspect failed geometry job");
        assert!(
            job["state"] == "failed"
                && job["error"]["code"] == "invalid_element_input"
                && job["error"]["message"]
                    .as_str()
                    .is_some_and(|message| message.starts_with($field))
                && job.get("result").is_none(),
            "expected failed job naming {} with no invented result; observed {job}",
            $field
        );
    }};
}
macro_rules! rejects_endpoint_geometry {
    ($name:ident, $direction:expr, $rotations:expr, $field:expr) => {
        #[test]
        fn $name() {
            assert_geometry_failure!(OrientedInput::new($direction, $rotations), $field);
        }
    };
}
rejects_endpoint_geometry!(
    rejects_endpoint_global_zenith_below_range,
    [-1.0, 0.0],
    [[0.0; 3]; 2],
    "zenith_deg"
);
rejects_endpoint_geometry!(
    rejects_endpoint_global_zenith_above_range,
    [181.0, 0.0],
    [[0.0; 3]; 2],
    "zenith_deg"
);
rejects_endpoint_geometry!(
    rejects_endpoint_global_azimuth_below_range,
    [90.0, -181.0],
    [[0.0; 3]; 2],
    "azimuth_deg"
);
rejects_endpoint_geometry!(
    rejects_endpoint_global_azimuth_above_range,
    [90.0, 181.0],
    [[0.0; 3]; 2],
    "azimuth_deg"
);
rejects_endpoint_geometry!(
    rejects_endpoint_bearing_below_range,
    [90.0, 0.0],
    [[-181.0, 0.0, 0.0], [0.0; 3]],
    "bearing_deg"
);
rejects_endpoint_geometry!(
    rejects_endpoint_bearing_above_range,
    [90.0, 0.0],
    [[181.0, 0.0, 0.0], [0.0; 3]],
    "bearing_deg"
);
rejects_endpoint_geometry!(
    rejects_endpoint_downtilt_below_range,
    [90.0, 0.0],
    [[0.0, -181.0, 0.0], [0.0; 3]],
    "downtilt_deg"
);
rejects_endpoint_geometry!(
    rejects_endpoint_downtilt_above_range,
    [90.0, 0.0],
    [[0.0, 181.0, 0.0], [0.0; 3]],
    "downtilt_deg"
);
rejects_endpoint_geometry!(
    rejects_endpoint_receiver_slant_below_range,
    [90.0, 0.0],
    [[0.0; 3], [0.0, 0.0, -181.0]],
    "slant_deg"
);
rejects_endpoint_geometry!(
    rejects_endpoint_receiver_slant_above_range,
    [90.0, 0.0],
    [[0.0; 3], [0.0, 0.0, 181.0]],
    "slant_deg"
);

macro_rules! assert_rejected_endpoint {
    ($configuration:expr) => {{
        let (status, problem) = EndpointCase::new($configuration)
            .admission()
            .expect("observe configuration rejection");
        assert_eq!(
            (status, problem["code"].clone()),
            (422, json!("invalid_configuration")),
            "invalid endpoint shape/model must fail admission: {problem}"
        );
    }};
}
#[test]
fn rejects_nonfinite_endpoint_wire_numbers() {
    assert_rejected_endpoint!(
        json!({"schema_version":1,"kind":"antenna.endpoints.evaluate","model":{"id":"3gpp-element"},"direction":{"zenith_deg":null,"azimuth_deg":0},"gnb":{},"ue":{}})
    );
}
#[test]
fn rejects_incomplete_endpoint_orientation() {
    assert_rejected_endpoint!(
        json!({"schema_version":1,"kind":"antenna.endpoints.evaluate","model":{"id":"3gpp-element"},"direction":{"zenith_deg":90,"azimuth_deg":0},"gnb":{"orientation":{"bearing_deg":30}},"ue":{}})
    );
}
#[test]
fn rejects_cross_polarization_selection() {
    assert_rejected_endpoint!(
        json!({"schema_version":1,"kind":"antenna.endpoints.evaluate","model":{"id":"3gpp-element"},"direction":{"zenith_deg":90,"azimuth_deg":0},"gnb":{},"ue":{},"polarization":"cross"})
    );
}
#[test]
fn rejects_old_revision_for_endpoint_workload() {
    assert_rejected_endpoint!(
        json!({"schema_version":1,"kind":"antenna.endpoints.evaluate","model":{"id":"3gpp-element","revision":"tr38901-19.1.0-v1"},"direction":{"zenith_deg":90,"azimuth_deg":0},"gnb":{},"ue":{}})
    );
}
#[test]
fn rejects_unknown_endpoint_fields() {
    assert_rejected_endpoint!(
        json!({"schema_version":1,"kind":"antenna.endpoints.evaluate","model":{"id":"3gpp-element"},"direction":{"zenith_deg":90,"azimuth_deg":0},"gnb":{"steering":true},"ue":{}})
    );
}
#[test]
fn resolves_identity_orientation_and_matched_polarization_defaults() {
    assert_eq!(EndpointCase::new(json!({"schema_version":1,"kind":"antenna.endpoints.evaluate","model":{"id":"3gpp-element"},"direction":{"zenith_deg":90,"azimuth_deg":0},"gnb":{},"ue":{"orientation":null}})).result().expect("resolve omitted endpoint defaults")["configuration"],
        json!({"schema_version":1,"kind":"antenna.endpoints.evaluate","model":{"id":"3gpp-element","revision":"tr38901-19.1.0-orientation-v1"},"polarization":"matched-single","direction":{"zenith_deg":90.0,"azimuth_deg":0.0},
        "gnb":{"orientation":{"bearing_deg":0.0,"downtilt_deg":0.0,"slant_deg":0.0},"element_parameters":{"horizontal_3db_beamwidth_deg":65.0,"vertical_3db_beamwidth_deg":65.0,"peak_gain_dbi":8.0,"maximum_attenuation_db":30.0,"vertical_sidelobe_attenuation_db":30.0}},
        "ue":{"orientation":{"bearing_deg":0.0,"downtilt_deg":0.0,"slant_deg":0.0},"element_parameters":{"horizontal_3db_beamwidth_deg":65.0,"vertical_3db_beamwidth_deg":65.0,"peak_gain_dbi":8.0,"maximum_attenuation_db":30.0,"vertical_sidelobe_attenuation_db":30.0}}}),
        "each endpoint must freeze complete independent defaults and the new revision");
}
#[test]
fn records_opposite_endpoint_global_look_directions() {
    assert_eq!(
        EndpointCase::new(OrientedInput::new([122.5, 32.5], [[0.0; 3]; 2]).configuration())
            .result()
            .expect("retrieve global geometry")["observation"]["ue_global_look_direction"],
        json!({"zenith_deg":57.5,"azimuth_deg":-147.5}),
        "UE look direction must point toward gNodeB, opposite propagation"
    );
}
#[test]
fn records_the_endpoint_coordinate_convention_in_provenance() {
    assert_eq!(
        EndpointCase::new(OrientedInput::new([90.0, 0.0], [[0.0; 3]; 2]).configuration())
            .result()
            .expect("retrieve coordinate provenance")["provenance"]["coordinate_convention"],
        "right-handed-intrinsic-zyx-v1",
        "results must carry the versioned coordinate convention"
    );
}
#[test]
fn applies_independently_configured_receiver_pattern() {
    assert_eq!(EndpointCase::new(json!({"schema_version":1,"kind":"antenna.endpoints.evaluate","model":{"id":"3gpp-element"},"direction":{"zenith_deg":90,"azimuth_deg":0},"gnb":{},"ue":{"element_parameters":{"horizontal_3db_beamwidth_deg":65,"vertical_3db_beamwidth_deg":65,"peak_gain_dbi":3,"maximum_attenuation_db":0,"vertical_sidelobe_attenuation_db":0}}})).result().expect("evaluate receiver pattern")["observation"]["ue"]["gain_dbi"],
        3.0,"zero receiver attenuation must yield its own configured peak even at rear");
}

#[test]
fn rejects_nonfinite_receiver_orientation_wire_values() {
    assert_rejected_endpoint!(
        json!({"schema_version":1,"kind":"antenna.endpoints.evaluate","model":{"id":"3gpp-element"},"direction":{"zenith_deg":90,"azimuth_deg":0},"gnb":{},"ue":{"orientation":{"bearing_deg":0,"downtilt_deg":0,"slant_deg":null}}})
    );
}

#[path = "http/arrays.rs"]
mod arrays;

#[path = "http/sweeps.rs"]
mod sweeps;

#[path = "http/propagation.rs"]
mod propagation;

#[path = "http/budget.rs"]
mod budget;

#[path = "http/distance.rs"]
mod distance;

#[path = "http/timeline.rs"]
mod timeline;

#[path = "http/presets.rs"]
mod presets;

#[path = "http/scenarios.rs"]
mod scenarios;

#[path = "http/export.rs"]
mod export;

#[path = "http/fs.rs"]
mod fs;

#[path = "http/web.rs"]
mod web;

#[test]
fn advertises_all_supported_workloads_including_the_timeline_scenario() {
    assert_eq!(
        ApiCase::new("capabilities")
            .observe()
            .expect("read public capabilities")["supported_workloads"],
        json!([{"kind":"link.uma-los.evaluate","schema_versions":[1]},{"kind":"antenna.element.evaluate","schema_versions":[1]},{"kind":"antenna.endpoints.evaluate","schema_versions":[1]},{"kind":"antenna.array.evaluate","schema_versions":[1]},{"kind":"antenna.array.sweep","schema_versions":[1]},{"kind":"propagation.uma-los.evaluate","schema_versions":[1]},{"kind":"link.uma-los.sweep","schema_versions":[1]},{"kind":"link.uma-los.timeline","schema_versions":[1]}]),
        "public discovery must retain prior workloads and advertise the timeline scenario schema"
    );
}
#[test]
fn advertises_all_model_revisions_including_the_timeline_scenario() {
    assert_eq!(
        ApiCase::new("capabilities")
            .observe()
            .expect("read public capabilities")["model_revisions"],
        json!([{"model_id":"uma-los-link-budget","revision":"uma-los-budget-v1"},{"model_id":"3gpp-element","revision":"tr38901-19.1.0-v1"},{"model_id":"3gpp-element","revision":"tr38901-19.1.0-orientation-v1"},{"model_id":"3gpp-array","revision":"tr38901-19.1.0-array-v1"},{"model_id":"3gpp-uma-los","revision":"tr38901-19.1.0-uma-los-v1"},{"model_id":"uma-los-link-budget","revision":"uma-los-distance-v1"},{"model_id":"uma-los-link-budget","revision":"uma-los-timeline-v1"}]),
        "public discovery must retain prior model selections and advertise the timeline revision"
    );
}
struct CapabilitySchema {
    pointer: &'static str,
}
impl CapabilitySchema {
    fn new(pointer: &'static str) -> Self {
        Self { pointer }
    }
    fn agreement(&self, expected: &str) -> Result<(), String> {
        let schema = ApiCase::new("server-schema")
            .observe()
            .map_err(|e| e.to_string())?;
        let actual = schema
            .pointer(self.pointer)
            .ok_or("required capability enum")?;
        let expected = serde_json::Value::Array(
            expected
                .split_whitespace()
                .map(serde_json::Value::from)
                .collect(),
        );
        if *actual == expected {
            Ok(())
        } else {
            Err(format!(
                "expected capability enum {expected}, observed {actual}"
            ))
        }
    }
}
#[test]
fn documents_the_timeline_scenario_in_the_served_server_workload_enum() {
    assert_eq!(CapabilitySchema::new("/properties/supported_workloads/items/properties/kind/enum").agreement("antenna.element.evaluate antenna.endpoints.evaluate antenna.array.evaluate antenna.array.sweep propagation.uma-los.evaluate link.uma-los.evaluate link.uma-los.sweep link.uma-los.timeline"),Ok(()),"served capability schema must retain every supported workload including timeline scenarios");
}
#[test]
fn documents_the_timeline_revision_in_the_served_server_revision_enum() {
    assert_eq!(CapabilitySchema::new("/properties/model_revisions/items/properties/revision/enum").agreement("tr38901-19.1.0-v1 tr38901-19.1.0-orientation-v1 tr38901-19.1.0-array-v1 tr38901-19.1.0-uma-los-v1 uma-los-budget-v1 uma-los-distance-v1 uma-los-timeline-v1"),Ok(()),"served capability schema must retain every implemented revision including the timeline revision");
}

#[test]
fn advertises_the_exact_buffered_response_length() {
    ApiCase::new("response-length")
        .observe()
        .map(|response| {
            assert_eq!(
                response["content_length"], response["body_bytes"],
                "buffered JSON length must match the actual received bytes"
            )
        })
        .expect("read actual large API document framing");
}

#[path = "fixtures/observation.rs"]
mod stored;
