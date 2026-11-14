//! Public HTTP contracts exercised against owned loopback resources.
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
        json!({"job_submission":true,"cancellation":false,"durable_jobs":false,"exports":false}),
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
fn reports_cancellation_as_unavailable() {
    assert_eq!(
        ApiCase::new("deferred-cancel")
            .observe()
            .expect("request a documented deferred operation"),
        json!([501, "feature_not_available"]),
        "a documented deferred route must explicitly report unavailable behavior without inventing a job"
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
fn observes_running_admission() {
    assert_eq!(
        ApiCase::new("element-admission")
            .observe()
            .expect("observe isolated element HTTP contract"),
        json!([202,"running",{"completed_points":0,"total_points":1}]),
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
