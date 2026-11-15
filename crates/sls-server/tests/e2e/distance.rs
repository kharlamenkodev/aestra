use super::endpoints::{EndpointCase, EndpointObservation};
use serde_json::{Value, json};

struct Input {
    change: Option<(&'static str, Value)>,
}
impl Input {
    fn new(change: Option<(&'static str, Value)>) -> Self {
        Self { change }
    }
    fn case(&self) -> EndpointCase {
        let mut configuration: Value = serde_json::from_str(include_str!(
            "../../../../docs/science/reference/distance/configuration.json"
        ))
        .expect("independent distance input");
        if let Some((path, value)) = &self.change {
            *configuration
                .pointer_mut(path)
                .expect("fixture change path") = value.clone();
        }
        EndpointCase::new(configuration)
    }
    fn field(&self, path: &str) -> Value {
        self.case()
            .result()
            .expect("successful HTTP distance job")
            .pointer(path)
            .expect("distance result field")
            .clone()
    }
    fn terminal(&self, path: &str) -> Value {
        self.case()
            .terminal()
            .expect("terminal distance job")
            .pointer(path)
            .expect("terminal field")
            .clone()
    }
    fn replay<T>(
        &self,
        path: &str,
        report: impl FnOnce(&Value, &Value) -> T,
    ) -> Result<T, sls_server::Failure> {
        self.case().replay(path, report)
    }
}
struct Comparison {
    source: &'static str,
    expected_path: &'static str,
    observed_path: &'static str,
    tolerance: f64,
}
impl Comparison {
    fn new(
        source: &'static str,
        [expected_path, observed_path]: [&'static str; 2],
        tolerance: f64,
    ) -> Self {
        Self {
            source,
            expected_path,
            observed_path,
            tolerance,
        }
    }
    fn agreement(&self) -> Result<(), String> {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../../docs/science/reference/distance/independent.json"
        ))
        .map_err(|e| e.to_string())?;
        let observed = Input::new(None).field("/observation/rows");
        let rows = observed.as_array().ok_or("observed rows")?;
        if rows.len() != 194 {
            return Err(format!("expected 194 rows, observed {}", rows.len()));
        }
        let mut maximum = 0.0_f64;
        for (i, row) in rows.iter().enumerate() {
            let expected = &fixture["rows"][i][self.source]
                .pointer(self.expected_path)
                .ok_or("reference field")?;
            let expected = if let Some(s) = expected.as_str() {
                s.parse::<f64>().map_err(|e| e.to_string())?
            } else {
                expected.as_f64().ok_or("numeric tool field")?
            };
            let actual = row
                .pointer(self.observed_path)
                .and_then(Value::as_f64)
                .ok_or("numeric HTTP row field")?;
            let error = (actual - expected).abs()
                / if self.expected_path.ends_with("_w") {
                    expected.abs()
                } else {
                    1.0
                };
            maximum = maximum.max(error);
            if error > self.tolerance {
                return Err(format!(
                    "row {i} {} {}: expected {expected}, observed {actual}, error {error}, budget {}",
                    self.source, self.expected_path, self.tolerance
                ));
            }
        }
        eprintln!(
            "HTTP {} {} maximum {maximum:.16e}",
            self.source, self.expected_path
        );
        Ok(())
    }
}

#[test]
fn matches_expected_path_loss_db_through_the_full_http_sweep() {
    assert_eq!(
        Comparison::new(
            "expected",
            ["/path_loss_db", "/propagation/path_loss_db"],
            1e-8
        )
        .agreement(),
        Ok(()),
        "HTTP distance table must meet the pinned independent scientific budget"
    );
}

#[test]
fn matches_expected_gnb_total_gain_dbi_through_the_full_http_sweep() {
    assert_eq!(
        Comparison::new(
            "expected",
            ["/gnb/total_gain_dbi", "/gnb/total_gain_dbi"],
            1e-8
        )
        .agreement(),
        Ok(()),
        "HTTP distance table must meet the pinned independent scientific budget"
    );
}

#[test]
fn matches_expected_ue_total_gain_dbi_through_the_full_http_sweep() {
    assert_eq!(
        Comparison::new(
            "expected",
            ["/ue/total_gain_dbi", "/ue/total_gain_dbi"],
            1e-8
        )
        .agreement(),
        Ok(()),
        "HTTP distance table must meet the pinned independent scientific budget"
    );
}

#[test]
fn matches_expected_received_signal_dbm_through_the_full_http_sweep() {
    assert_eq!(
        Comparison::new(
            "expected",
            ["/received_signal_dbm", "/received_signal_dbm"],
            1e-8
        )
        .agreement(),
        Ok(()),
        "HTTP distance table must meet the pinned independent scientific budget"
    );
}

#[test]
fn matches_expected_noise_dbm_through_the_full_http_sweep() {
    assert_eq!(
        Comparison::new("expected", ["/noise_dbm", "/noise_dbm"], 1e-8).agreement(),
        Ok(()),
        "HTTP distance table must meet the pinned independent scientific budget"
    );
}

#[test]
fn matches_expected_snr_db_through_the_full_http_sweep() {
    assert_eq!(
        Comparison::new("expected", ["/snr_db", "/snr_db"], 1e-8).agreement(),
        Ok(()),
        "HTTP distance table must meet the pinned independent scientific budget"
    );
}

#[test]
fn matches_expected_received_signal_w_through_the_full_http_sweep() {
    assert_eq!(
        Comparison::new(
            "expected",
            ["/received_signal_w", "/received_signal_w"],
            1e-12
        )
        .agreement(),
        Ok(()),
        "HTTP distance table must meet the pinned independent scientific budget"
    );
}

#[test]
fn matches_expected_noise_w_through_the_full_http_sweep() {
    assert_eq!(
        Comparison::new("expected", ["/noise_w", "/noise_w"], 1e-12).agreement(),
        Ok(()),
        "HTTP distance table must meet the pinned independent scientific budget"
    );
}

#[test]
fn matches_tool_rounded_adapted_loss_db_through_the_full_http_sweep() {
    assert_eq!(
        Comparison::new(
            "tool",
            ["/rounded_adapted_loss_db", "/propagation/path_loss_db"],
            1e-8
        )
        .agreement(),
        Ok(()),
        "HTTP distance table must meet the pinned independent scientific budget"
    );
}

#[test]
fn matches_tool_received_signal_dbm_through_the_full_http_sweep() {
    assert_eq!(
        Comparison::new(
            "tool",
            ["/received_signal_dbm", "/received_signal_dbm"],
            1e-8
        )
        .agreement(),
        Ok(()),
        "HTTP distance table must meet the pinned independent scientific budget"
    );
}

#[test]
fn matches_tool_noise_dbm_through_the_full_http_sweep() {
    assert_eq!(
        Comparison::new("tool", ["/noise_dbm", "/noise_dbm"], 1e-8).agreement(),
        Ok(()),
        "HTTP distance table must meet the pinned independent scientific budget"
    );
}

#[test]
fn matches_tool_snr_db_through_the_full_http_sweep() {
    assert_eq!(
        Comparison::new("tool", ["/snr_db", "/snr_db"], 1e-8).agreement(),
        Ok(()),
        "HTTP distance table must meet the pinned independent scientific budget"
    );
}

#[test]
fn matches_tool_received_signal_w_through_the_full_http_sweep() {
    assert_eq!(
        Comparison::new("tool", ["/received_signal_w", "/received_signal_w"], 1e-12).agreement(),
        Ok(()),
        "HTTP distance table must meet the pinned independent scientific budget"
    );
}

#[test]
fn matches_tool_noise_w_through_the_full_http_sweep() {
    assert_eq!(
        Comparison::new("tool", ["/noise_w", "/noise_w"], 1e-12).agreement(),
        Ok(()),
        "HTTP distance table must meet the pinned independent scientific budget"
    );
}

#[test]
fn matches_tool_antenna_elements_0_0_through_the_full_http_sweep() {
    assert_eq!(
        Comparison::new("tool", ["/antenna/elements/0/0", "/gnb/zenith_deg"], 1e-10).agreement(),
        Ok(()),
        "HTTP distance table must meet the pinned independent scientific budget"
    );
}

#[test]
fn matches_tool_antenna_elements_1_0_through_the_full_http_sweep() {
    assert_eq!(
        Comparison::new("tool", ["/antenna/elements/1/0", "/ue/zenith_deg"], 1e-10).agreement(),
        Ok(()),
        "HTTP distance table must meet the pinned independent scientific budget"
    );
}

#[test]
fn matches_tool_antenna_elements_0_2_through_the_full_http_sweep() {
    assert_eq!(
        Comparison::new(
            "tool",
            ["/antenna/elements/0/2", "/gnb/element_gain_dbi"],
            1e-8
        )
        .agreement(),
        Ok(()),
        "HTTP distance table must meet the pinned independent scientific budget"
    );
}

#[test]
fn matches_tool_antenna_elements_1_2_through_the_full_http_sweep() {
    assert_eq!(
        Comparison::new(
            "tool",
            ["/antenna/elements/1/2", "/ue/element_gain_dbi"],
            1e-8
        )
        .agreement(),
        Ok(()),
        "HTTP distance table must meet the pinned independent scientific budget"
    );
}

#[test]
fn retains_the_final_complete_row() {
    assert_eq!(
        Input::new(None).field("/observation/rows/193/index"),
        json!(193),
        "distance job must preserve its complete scientific snapshot or causal failure"
    );
}

#[test]
fn retains_last_point_position() {
    assert_eq!(
        Input::new(None).field("/observation/rows/193/ue_position_m"),
        json!([1000.0, 0.0, 1.5]),
        "distance job must preserve its complete scientific snapshot or causal failure"
    );
}

#[test]
fn reports_complete_progress() {
    assert_eq!(
        Input::new(None).terminal("/progress/completed_points"),
        json!(194),
        "distance job must preserve its complete scientific snapshot or causal failure"
    );
}

#[test]
fn retains_failed_point_index() {
    assert_eq!(
        Input::new(Some(("/grid/end_m", json!(5001)))).terminal("/error/index"),
        json!(193),
        "distance job must preserve its complete scientific snapshot or causal failure"
    );
}

#[test]
fn preserves_snapshot_of_the_full_sweep() {
    Input::new(None)
        .replay("snapshot", |before, after| {
            assert_eq!(after, before, "full distance sweep must preserve snapshot")
        })
        .expect("observe complete 194-row job replay records");
}

#[test]
fn preserves_provenance_of_the_full_sweep() {
    Input::new(None)
        .replay("provenance", |before, after| {
            assert_eq!(
                after, before,
                "full distance sweep must preserve provenance"
            )
        })
        .expect("observe complete 194-row job replay records");
}

#[test]
fn preserves_replayed_configuration_of_the_full_sweep() {
    Input::new(None)
        .replay("replayed_configuration", |before, after| {
            assert_eq!(
                after, before,
                "full distance sweep must preserve replayed_configuration"
            )
        })
        .expect("observe complete 194-row job replay records");
}

#[test]
fn preserves_replayed_provenance_of_the_full_sweep() {
    Input::new(None)
        .replay("replayed_provenance", |before, after| {
            assert_eq!(
                after, before,
                "full distance sweep must preserve replayed_provenance"
            )
        })
        .expect("observe complete 194-row job replay records");
}

#[test]
fn preserves_replayed_result_of_the_full_sweep() {
    Input::new(None)
        .replay("replayed_result", |before, after| {
            assert_eq!(
                after, before,
                "full distance sweep must preserve replayed_result"
            )
        })
        .expect("observe complete 194-row job replay records");
}

#[test]
fn admits_the_full_grid_with_the_resolved_workload_count() {
    assert_eq!(
        Input::new(None)
            .case()
            .admission()
            .expect("admit full distance job")
            .1["progress"]["total_points"],
        json!(194),
        "admission must retain the full resolved grid count before completion"
    );
}

#[test]
fn rejects_oversized_endpoint_phase_workload_at_admission() {
    assert_eq!(Input::new(Some(("/ue", json!({"panel":{"rows":8,"columns":8,"horizontal_spacing_wavelengths":0.5,"vertical_spacing_wavelengths":0.5}})))).case().admission().expect("full workload admission").0,422,"bounded rows must also respect the combined antenna phase-entry cap");
}
