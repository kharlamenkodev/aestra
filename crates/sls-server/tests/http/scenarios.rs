//! HTTP contract for the scenario catalog listing.

use serde_json::Value;
use sls_server::{Failure, HttpService, Service};
use std::time::Duration;

use super::support::resources::{Boot, OwnedServer, Readiness};
use super::support::space::{RuntimeSpace, TemporaryStorage};

struct CatalogService {
    port: u16,
    _server: OwnedServer,
}

impl CatalogService {
    fn launch() -> Result<Self, Failure> {
        let runtime = RuntimeSpace::new("sls scenarios runtime ").directory()?;
        let path = runtime.path().to_owned();
        let (ready, readiness) = std::sync::mpsc::channel();
        let home = tempfile::tempdir()?;
        let home_path = home.path().to_owned();
        let thread = std::thread::spawn(move || {
            HttpService::new(&path, &sls_ui::StaticAssets, &home_path)
                .serve(&mut Readiness::new(ready))
        });
        let server = OwnedServer::new(runtime, home, thread, readiness);
        let port = server.record()?.port;
        Ok(Self {
            port,
            _server: server,
        })
    }

    fn list(&self) -> Result<Value, Failure> {
        let agent = ureq::Agent::config_builder()
            .proxy(None)
            .max_redirects(0)
            .timeout_global(Some(Duration::from_secs(60)))
            .http_status_as_error(false)
            .build()
            .new_agent();
        let mut response = agent
            .get(&format!("http://127.0.0.1:{}/v1/scenarios", self.port))
            .call()?;
        Ok(response.body_mut().read_json()?)
    }
}

#[test]
fn lists_exactly_two_scenarios() {
    let service = CatalogService::launch().expect("launch catalog service");
    let body = service.list().expect("list scenarios");
    let items = body.as_array().expect("scenario list array");
    assert_eq!(
        items.len(),
        2,
        "the catalog must list exactly two scenarios"
    );
}

#[test]
fn carries_every_required_metadata_field() {
    let service = CatalogService::launch().expect("launch catalog service");
    let body = service.list().expect("list scenarios");
    let items = body.as_array().expect("scenario list array");
    let all_fields_present = items.iter().all(|item| {
        [
            "id",
            "label",
            "description",
            "tags",
            "trajectory",
            "tick_count",
        ]
        .iter()
        .all(|key| item.get(key).is_some())
    });
    assert!(
        all_fields_present,
        "every scenario must carry id, label, description, tags, trajectory and tick_count"
    );
}

#[test]
fn never_exposes_configuration_or_tick_content() {
    let service = CatalogService::launch().expect("launch catalog service");
    let body = service.list().expect("list scenarios");
    let items = body.as_array().expect("scenario list array");
    let no_content = items
        .iter()
        .all(|item| item.get("configuration").is_none() && item.get("ticks").is_none());
    assert!(
        no_content,
        "scenario metadata must never expose configuration or tick content"
    );
}

#[test]
fn lists_both_bundled_scenario_ids() {
    let service = CatalogService::launch().expect("launch catalog service");
    let body = service.list().expect("list scenarios");
    let items = body.as_array().expect("scenario list array");
    let ids: Vec<&str> = items
        .iter()
        .filter_map(|item| item["id"].as_str())
        .collect();
    assert!(
        ids.contains(&"move-away") && ids.contains(&"perpendicular-crossing"),
        "both bundled scenario ids must be present; observed {ids:?}"
    );
}

#[test]
fn reports_the_committed_tick_counts() {
    let service = CatalogService::launch().expect("launch catalog service");
    let body = service.list().expect("list scenarios");
    let items = body.as_array().expect("scenario list array");
    let tick_counts: Vec<u64> = items
        .iter()
        .filter_map(|item| item["tick_count"].as_u64())
        .collect();
    assert!(
        tick_counts.contains(&20_000) && tick_counts.contains(&30_000),
        "the committed tick counts 20000 and 30000 must be reported; observed {tick_counts:?}"
    );
}

#[test]
fn returns_identical_responses_across_repeated_requests() {
    let service = CatalogService::launch().expect("launch catalog service");
    let first = service.list().expect("first list scenarios");
    let second = service.list().expect("second list scenarios");
    assert_eq!(
        first, second,
        "repeated GET /v1/scenarios must return identical responses"
    );
}
