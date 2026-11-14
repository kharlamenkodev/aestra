//! Public HTTP contracts exercised against owned loopback resources.
mod support;
use serde_json::json;
use support::{ApiCase, Observation};

#[test]
fn reports_boot_readiness() {
    assert_eq!(
        ApiCase::new("health").observe().expect("query health"),
        json!("ready"),
        "a ready service must report its readiness state"
    );
}

#[test]
fn advertises_no_unimplemented_scientific_capabilities() {
    assert_eq!(
        ApiCase::new("features")
            .observe()
            .expect("query capabilities"),
        json!({"job_submission":false,"cancellation":false,"durable_jobs":false,"exports":false}),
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
fn rejects_unavailable_job_submission() {
    assert_eq!(
        ApiCase::new("submission")
            .observe()
            .expect("post unimplemented work"),
        json!([501, "feature_not_available"]),
        "the service must not invent a numerical job"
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
fn reports_job_read_as_unavailable() {
    assert_eq!(
        ApiCase::new("deferred-read")
            .observe()
            .expect("request a documented deferred operation"),
        json!([501, "feature_not_available"]),
        "a documented deferred route must explicitly report unavailable behavior without inventing a job"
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
fn reports_result_reads_as_unavailable() {
    assert_eq!(
        ApiCase::new("deferred-result")
            .observe()
            .expect("request a documented deferred operation"),
        json!([501, "feature_not_available"]),
        "a documented deferred route must explicitly report unavailable behavior without inventing a job"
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
