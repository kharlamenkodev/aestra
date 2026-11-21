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
fn advertises_only_supported_capabilities() {
    assert_eq!(
        ApiCase::new("features")
            .observe()
            .expect("query capabilities"),
        json!({"job_submission":true,"cancellation":true,"durable_jobs":true}),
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
fn rejects_retired_configuration_submission() {
    assert_eq!(
        ApiCase::new("submission")
            .observe()
            .expect("post retired submission"),
        json!([404, "route_not_found"]),
        "the retired jobs-collection admission must answer the unknown-route contract"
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
            .expect("request a retired operation"),
        json!([404, "route_not_found"]),
        "retired result routes must fall through to the unknown-route contract"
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
fn finishes_admitted_work_after_client_abort() {
    assert_eq!(
        ApiCase::new("scenario-abort")
            .observe()
            .expect("observe scenario launch contract"),
        json!(["succeeded", 20000]),
        "the launched scenario must complete after its submitting client disconnects"
    );
}

#[test]
fn canonicalizes_project_uuid_case_for_scenario_launches() {
    assert_eq!(
        ApiCase::new("scenario-canonical")
            .observe()
            .expect("observe scenario launch contract"),
        json!(20000),
        "a noncanonical project UUID must canonicalize for the scenario launch route"
    );
}

#[test]
fn isolates_jobs_between_projects() {
    assert_eq!(
        ApiCase::new("scenario-isolation")
            .observe()
            .expect("observe public job record contract"),
        json!([404, "job_not_found"]),
        "verify isolation job record contract"
    );
}

#[test]
fn pages_real_jobs_without_loss() {
    assert_eq!(
        ApiCase::new("scenario-pages")
            .observe()
            .expect("observe public job record contract"),
        json!({"first":1,"second":1,"distinct":true,"end":true}),
        "verify pages public job record contract"
    );
}

#[test]
fn filters_real_jobs_by_state() {
    assert_eq!(
        ApiCase::new("scenario-filter")
            .observe()
            .expect("observe public job record contract"),
        json!({"failed":{"items":[],"next_cursor":null},"cancelled":1}),
        "verify filter public job record contract"
    );
}

#[test]
fn ignores_partial_job_record_publications() {
    assert_eq!(
        ApiCase::new("scenario-pending")
            .observe()
            .expect("observe public job record contract"),
        json!(20000),
        "an unrelated partial publication must not corrupt the admitted job record"
    );
}

#[test]
fn reports_job_admission_storage_failures() {
    assert_eq!(
        ApiCase::new("scenario-storage")
            .observe()
            .expect("observe blocked record publication"),
        json!([[500, "job_storage_error"], [500, "job_storage_error"]]),
        "storage failure must retain its category rather than report a bad launch"
    );
}

#[test]
fn rejects_every_retired_ingredient_submission() {
    assert_eq!(
        ApiCase::new("retired-admission")
            .observe()
            .expect("post retired ingredient submissions"),
        json!({
            "outcomes":[
                [404, "route_not_found"],[404, "route_not_found"],
                [404, "route_not_found"],[404, "route_not_found"],
                [404, "route_not_found"],[404, "route_not_found"],
                [404, "route_not_found"],[404, "route_not_found"]
            ],
            "page":{"items":[],"next_cursor":null}
        }),
        "all eight retired admission kinds must answer 404 route_not_found and admit no job"
    );
}

#[test]
fn rejects_the_retired_tick_upload() {
    assert_eq!(
        ApiCase::new("retired-upload")
            .observe()
            .expect("upload retired tick frames"),
        json!([404, "route_not_found"]),
        "the retired upload route must answer the route problem with its original media type"
    );
}

#[test]
fn classifies_retired_routes_before_body_and_identity_checks() {
    assert_eq!(
        ApiCase::new("retired-malformed")
            .observe()
            .expect("post malformed retired requests"),
        json!([
            [404, "route_not_found"],
            [404, "route_not_found"],
            [404, "route_not_found"],
            [404, "route_not_found"]
        ]),
        "retired routes must answer the route problem before media type, JSON and project checks"
    );
}

#[path = "http/scenarios.rs"]
mod scenarios;

#[path = "http/fs.rs"]
mod fs;

#[path = "http/web.rs"]
mod web;

#[test]
fn advertises_only_the_timeline_scenario_workload() {
    assert_eq!(
        ApiCase::new("capabilities")
            .observe()
            .expect("read public capabilities")["supported_workloads"],
        json!([{"kind":"link.uma-los.timeline","schema_versions":[1]}]),
        "public discovery must advertise only the server-owned timeline scenario admission"
    );
}
#[test]
fn advertises_all_model_revisions_including_the_timeline_scenario() {
    assert_eq!(
        ApiCase::new("capabilities")
            .observe()
            .expect("read public capabilities")["model_revisions"],
        json!([{"model_id":"uma-los-link-budget","revision":"uma-los-budget-v1"},{"model_id":"3gpp-element","revision":"tr38901-19.1.0-v1"},{"model_id":"3gpp-element","revision":"tr38901-19.1.0-orientation-v1"},{"model_id":"3gpp-array","revision":"tr38901-19.1.0-array-v1"},{"model_id":"3gpp-uma-los","revision":"tr38901-19.1.0-uma-los-v1"},{"model_id":"uma-los-link-budget","revision":"uma-los-distance-v1"},{"model_id":"uma-los-link-budget","revision":"uma-los-timeline-v1"}]),
        "public discovery must retain every implemented scientific model revision"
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
fn documents_only_the_timeline_scenario_in_the_served_server_workload_enum() {
    assert_eq!(
        CapabilitySchema::new("/properties/supported_workloads/items/properties/kind/enum")
            .agreement("link.uma-los.timeline"),
        Ok(()),
        "served capability schema must expose only the timeline scenario admission"
    );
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

/// The operation methods of every API path, in canonical (sorted) order.
/// The constructor binds only; each contract source is an explicit behavior.
struct OperationIndex {
    by_path: std::collections::BTreeMap<String, Vec<String>>,
}
impl OperationIndex {
    fn bind(by_path: std::collections::BTreeMap<String, Vec<String>>) -> Self {
        Self { by_path }
    }
    /// The operation index of the served OpenAPI document.
    fn served() -> Self {
        let paths = ApiCase::new("operations")
            .observe()
            .expect("read the served operation paths");
        let mut by_path: std::collections::BTreeMap<String, Vec<String>> =
            std::collections::BTreeMap::new();
        for (path, operations) in paths
            .as_object()
            .expect("the served paths must be an object")
        {
            let mut methods: Vec<String> = operations
                .as_object()
                .expect("each path must carry its operations")
                .keys()
                .cloned()
                .collect();
            methods.sort();
            by_path.insert(path.clone(), methods);
        }
        Self::bind(by_path)
    }
    /// The operation index of the versioned YAML contract.
    fn yaml() -> Self {
        let text = include_str!("../../../docs/api/openapi.yaml");
        let mut by_path: std::collections::BTreeMap<String, Vec<String>> =
            std::collections::BTreeMap::new();
        let mut current: Option<String> = None;
        for line in text.lines() {
            if line == "paths:" {
                current = Some(String::new());
                continue;
            }
            if current.is_none() {
                continue;
            }
            if let Some(rest) = line.strip_prefix("  /") {
                current = Some(format!("/{}", rest.trim_end_matches(':')));
                continue;
            }
            if line.starts_with(' ') {
                if let (Some(path), Some(method)) =
                    (current.as_ref(), line.trim_start().split(':').next())
                    && ["get", "post", "put", "delete", "patch"].contains(&method)
                {
                    by_path
                        .entry(path.clone())
                        .or_default()
                        .push(method.to_owned());
                }
                continue;
            }
            break;
        }
        for methods in by_path.values_mut() {
            methods.sort();
        }
        Self::bind(by_path)
    }
    /// The expected operation index of the reduced admission contract.
    fn expected() -> Self {
        Self::bind(
            [
                ("/v1/health", vec!["get"]),
                ("/v1/server", vec!["get"]),
                ("/v1/openapi.json", vec!["get"]),
                ("/v1/scenarios", vec!["get"]),
                ("/v1/fs", vec!["get"]),
                ("/v1/projects", vec!["post"]),
                ("/v1/projects/{project_id}", vec!["get"]),
                ("/v1/projects/{project_id}/jobs", vec!["get"]),
                (
                    "/v1/projects/{project_id}/scenarios/{scenario_id}/jobs",
                    vec!["post"],
                ),
                (
                    "/v1/projects/{project_id}/jobs/{job_id}/cancel",
                    vec!["post"],
                ),
                ("/v1/server/shutdown", vec!["post"]),
                ("/v1/projects/{project_id}/jobs/{job_id}", vec!["get"]),
                (
                    "/v1/projects/{project_id}/jobs/{job_id}/result",
                    vec!["get"],
                ),
                (
                    "/v1/projects/{project_id}/jobs/{job_id}/manifest",
                    vec!["get"],
                ),
                (
                    "/v1/projects/{project_id}/jobs/{job_id}/export",
                    vec!["get"],
                ),
            ]
            .into_iter()
            .map(|(path, methods)| {
                (
                    path.to_owned(),
                    methods.iter().map(|method| method.to_string()).collect(),
                )
            })
            .collect(),
        )
    }
}

#[test]
fn documents_only_the_live_admission_operations() {
    assert_eq!(
        OperationIndex::served().by_path,
        OperationIndex::expected().by_path,
        "the jobs collection must expose GET only and the retired /ticks \
         operation must be absent from the served contract"
    );
}

#[test]
fn serves_the_same_operations_as_the_yaml_contract() {
    assert_eq!(
        OperationIndex::served().by_path,
        OperationIndex::yaml().by_path,
        "the served OpenAPI document and its YAML counterpart must agree \
         about every admission-relevant operation"
    );
}
