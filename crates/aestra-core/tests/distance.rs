//! Independent deterministic reference geometry and complete sweep checks.
use aestra_core::{
    Antenna, BudgetRadio, BudgetReport, DistanceError, DistanceEvaluation, DistanceGrid,
    DistanceReport, DistanceResolution, DistanceSweep, DistanceTrack, LosBranch, Orientation,
    Panel, Parameters, Steering, SweepEndpoint,
};
use serde_json::{Value, json};

struct Reference {
    quantity: &'static str,
    relative: bool,
}
impl Reference {
    fn new(quantity: &'static str, relative: bool) -> Self {
        Self { quantity, relative }
    }
    fn agreement(&self, tolerance: f64) -> Result<(), String> {
        self.comparison(
            &format!("/expected{}", self.quantity),
            self.quantity,
            tolerance,
        )
    }
    fn geometry(&self, observed_path: &str, tolerance: f64) -> Result<(), String> {
        self.comparison(self.quantity, observed_path, tolerance)
    }
    fn comparison(
        &self,
        expected_path: &str,
        observed_path: &str,
        tolerance: f64,
    ) -> Result<(), String> {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../docs/science/reference/distance/independent.json"
        ))
        .map_err(|e| e.to_string())?;
        let mut maximum = 0.0_f64;
        for row in fixture["rows"].as_array().ok_or("reference rows")? {
            let distance = row["distance_m"].as_f64().ok_or("distance")?;
            let observed = Trial::new(
                DistanceGrid::new(distance, distance, 1),
                DistanceTrack::new(
                    [0.0, 0.0, 25.0],
                    row["height_m"].as_f64().ok_or("height")?,
                    row["azimuth_deg"].as_f64().ok_or("azimuth")?,
                ),
                [4, 1],
                Steering::Geometric,
            )
            .rows(self)
            .map_err(|e| e.to_string())?;
            let reference = row
                .pointer(expected_path)
                .ok_or("expected reference quantity")?;
            let expected = if let Some(decimal) = reference.as_str() {
                decimal.parse::<f64>().map_err(|e| e.to_string())?
            } else {
                reference.as_f64().ok_or("numeric geometry reference")?
            };
            let actual = observed[0]
                .pointer(observed_path)
                .and_then(Value::as_f64)
                .ok_or("observed quantity")?;
            let error =
                (actual - expected).abs() / if self.relative { expected.abs() } else { 1.0 };
            maximum = maximum.max(error);
            if error > tolerance {
                return Err(format!(
                    "{} at {distance} m: expected {expected}, observed {actual}, error {error}, budget {tolerance}",
                    self.quantity
                ));
            }
        }
        eprintln!("{} max error {maximum:.16e}", self.quantity);
        Ok(())
    }
}
impl BudgetReport for Reference {
    type Observation = Value;
    fn observation(
        &self,
        gains: [[f64; 3]; 2],
        ([loss, horizontal, spatial, breakpoint], branch): ([f64; 4], LosBranch),
        [[signal_w, signal_dbm], [noise_w, noise_dbm]]: [[f64; 2]; 2],
        snr_db: f64,
    ) -> Value {
        json!({"path_loss_db":loss,"horizontal":horizontal,"spatial":spatial,"breakpoint":breakpoint,
            "branch":match branch {LosBranch::BeforeOrAtBreakpoint=>"pl1", LosBranch::AfterBreakpoint=>"pl2"},
            "gnb":{"element_gain_dbi":gains[0][0],"array_power_gain_linear":gains[0][1],"total_gain_dbi":gains[0][2]},
            "ue":{"element_gain_dbi":gains[1][0],"array_power_gain_linear":gains[1][1],"total_gain_dbi":gains[1][2]},
            "received_signal_w":signal_w,"received_signal_dbm":signal_dbm,"noise_w":noise_w,"noise_dbm":noise_dbm,"snr_db":snr_db})
    }
}
impl DistanceReport for Reference {
    fn row(
        &self,
        index: usize,
        distance: f64,
        positions: [[f64; 3]; 2],
        global: [f64; 2],
        local: [[f64; 3]; 2],
        mut budget: Value,
    ) -> Value {
        budget["index"] = json!(index);
        budget["sample"] = json!(distance);
        budget["positions"] = json!(positions);
        budget["global"] = json!(global);
        budget["local"] = json!(local);
        budget
    }
}
struct Trial {
    grid: DistanceGrid,
    track: DistanceTrack,
    dimensions: [u32; 2],
    steering: Steering,
}
impl Trial {
    fn new(
        grid: DistanceGrid,
        track: DistanceTrack,
        dimensions: [u32; 2],
        steering: Steering,
    ) -> Self {
        Self {
            grid,
            track,
            dimensions,
            steering,
        }
    }
    fn rows(&self, report: &Reference) -> Result<Vec<Value>, DistanceError> {
        let endpoints = std::array::from_fn(|i| {
            SweepEndpoint::new(
                Antenna::new(
                    Orientation::new(0.0, 0.0, 0.0),
                    Parameters::new(65.0, 65.0, 8.0, 30.0, 30.0),
                ),
                Panel::new(self.dimensions[i], self.dimensions[i], 0.5, 0.5),
                if i == 0 {
                    self.steering.clone()
                } else {
                    Steering::LocalBoresight
                },
            )
        });
        self.evaluation(endpoints).rows(report)
    }
    fn evaluation(&self, endpoints: [SweepEndpoint; 2]) -> DistanceSweep {
        DistanceSweep::new(
            self.grid.clone(),
            self.track.clone(),
            3.5e9,
            endpoints,
            BudgetRadio::new(46.0, 20e6, 30e3, 290.0, 7.0),
        )
    }
    fn field(&self, row: usize, path: &str) -> Value {
        self.rows(&Reference::new("/snr_db", false))
            .expect("complete core sweep")[row]
            .pointer(path)
            .expect("reported row field")
            .clone()
    }
    fn failure(&self, expected: &str) -> Result<(), String> {
        match self.rows(&Reference::new("/snr_db", false)) {
            Err(error)
                if error.to_string().contains(expected)
                    && std::error::Error::source(&error).is_some() =>
            {
                Ok(())
            }
            observed => Err(format!(
                "expected causal failure naming {expected}, observed {observed:?}"
            )),
        }
    }
}

#[test]
fn matches_independent_path_loss_db_across_explicit_geometry_samples() {
    assert_eq!(
        Reference::new("/path_loss_db", false).agreement(1e-8),
        Ok(()),
        "deterministic scientific comparison must preserve the pinned error budget"
    );
}

#[test]
fn matches_independent_gnb_element_gain_dbi_across_explicit_geometry_samples() {
    assert_eq!(
        Reference::new("/gnb/element_gain_dbi", false).agreement(1e-8),
        Ok(()),
        "deterministic scientific comparison must preserve the pinned error budget"
    );
}

#[test]
fn matches_independent_gnb_array_power_gain_linear_across_explicit_geometry_samples() {
    assert_eq!(
        Reference::new("/gnb/array_power_gain_linear", false).agreement(1e-9),
        Ok(()),
        "deterministic scientific comparison must preserve the pinned error budget"
    );
}

#[test]
fn matches_independent_gnb_total_gain_dbi_across_explicit_geometry_samples() {
    assert_eq!(
        Reference::new("/gnb/total_gain_dbi", false).agreement(1e-8),
        Ok(()),
        "deterministic scientific comparison must preserve the pinned error budget"
    );
}

#[test]
fn matches_independent_ue_element_gain_dbi_across_explicit_geometry_samples() {
    assert_eq!(
        Reference::new("/ue/element_gain_dbi", false).agreement(1e-8),
        Ok(()),
        "deterministic scientific comparison must preserve the pinned error budget"
    );
}

#[test]
fn matches_independent_ue_array_power_gain_linear_across_explicit_geometry_samples() {
    assert_eq!(
        Reference::new("/ue/array_power_gain_linear", false).agreement(1e-9),
        Ok(()),
        "deterministic scientific comparison must preserve the pinned error budget"
    );
}

#[test]
fn matches_independent_ue_total_gain_dbi_across_explicit_geometry_samples() {
    assert_eq!(
        Reference::new("/ue/total_gain_dbi", false).agreement(1e-8),
        Ok(()),
        "deterministic scientific comparison must preserve the pinned error budget"
    );
}

#[test]
fn matches_independent_received_signal_dbm_across_explicit_geometry_samples() {
    assert_eq!(
        Reference::new("/received_signal_dbm", false).agreement(1e-8),
        Ok(()),
        "deterministic scientific comparison must preserve the pinned error budget"
    );
}

#[test]
fn matches_independent_noise_dbm_across_explicit_geometry_samples() {
    assert_eq!(
        Reference::new("/noise_dbm", false).agreement(1e-8),
        Ok(()),
        "deterministic scientific comparison must preserve the pinned error budget"
    );
}

#[test]
fn matches_independent_snr_db_across_explicit_geometry_samples() {
    assert_eq!(
        Reference::new("/snr_db", false).agreement(1e-8),
        Ok(()),
        "deterministic scientific comparison must preserve the pinned error budget"
    );
}

#[test]
fn matches_independent_received_signal_w_across_explicit_geometry_samples() {
    assert_eq!(
        Reference::new("/received_signal_w", true).agreement(1e-12),
        Ok(()),
        "deterministic scientific comparison must preserve the pinned error budget"
    );
}

#[test]
fn matches_independent_noise_w_across_explicit_geometry_samples() {
    assert_eq!(
        Reference::new("/noise_w", true).agreement(1e-12),
        Ok(()),
        "deterministic scientific comparison must preserve the pinned error budget"
    );
}

#[test]
fn retains_reference_sample_count() {
    assert_eq!(
        DistanceGrid::new(35.0, 1000.0, 194)
            .distances_m()
            .expect("valid distance grid")
            .len(),
        194,
        "resolved count grid must preserve its explicit sampling contract"
    );
}

#[test]
fn retains_exact_lower_endpoint() {
    assert_eq!(
        DistanceGrid::new(35.0, 1000.0, 194)
            .distances_m()
            .expect("valid distance grid")
            .first()
            .copied(),
        Some(35.0),
        "resolved count grid must preserve its explicit sampling contract"
    );
}

#[test]
fn retains_exact_upper_endpoint() {
    assert_eq!(
        DistanceGrid::new(35.0, 1000.0, 194)
            .distances_m()
            .expect("valid distance grid")
            .last()
            .copied(),
        Some(1000.0),
        "resolved count grid must preserve its explicit sampling contract"
    );
}

#[test]
fn includes_the_rounded_breakpoint() {
    assert_eq!(
        DistanceGrid::new(35.0, 1000.0, 194)
            .distances_m()
            .expect("valid distance grid")
            .get(105)
            .copied(),
        Some(560.0),
        "resolved count grid must preserve its explicit sampling contract"
    );
}

#[test]
fn resolves_an_included_singleton() {
    assert_eq!(
        DistanceGrid::new(35.0, 35.0, 1)
            .distances_m()
            .expect("valid distance grid")
            .len(),
        1,
        "resolved count grid must preserve its explicit sampling contract"
    );
}

#[test]
fn supports_the_bounded_complete_grid() {
    assert_eq!(
        DistanceGrid::new(35.0, 1000.0, 256)
            .distances_m()
            .expect("valid distance grid")
            .len(),
        256,
        "resolved count grid must preserve its explicit sampling contract"
    );
}

#[test]
fn rejects_nonfinite_start() {
    assert_ne!(
        DistanceGrid::new(f64::NAN, 1000.0, 194)
            .distances_m()
            .map(|_| ()),
        Ok(()),
        "expected invalid count grid, observed successful resolution"
    );
}

#[test]
fn rejects_nonfinite_end() {
    assert_ne!(
        DistanceGrid::new(35.0, f64::INFINITY, 194)
            .distances_m()
            .map(|_| ()),
        Ok(()),
        "expected invalid count grid, observed successful resolution"
    );
}

#[test]
fn rejects_negative_start() {
    assert_ne!(
        DistanceGrid::new(-1.0, 35.0, 2).distances_m().map(|_| ()),
        Ok(()),
        "expected invalid count grid, observed successful resolution"
    );
}

#[test]
fn rejects_negative_end() {
    assert_ne!(
        DistanceGrid::new(0.0, -1.0, 2).distances_m().map(|_| ()),
        Ok(()),
        "expected invalid count grid, observed successful resolution"
    );
}

#[test]
fn rejects_zero_count() {
    assert_ne!(
        DistanceGrid::new(35.0, 1000.0, 0).distances_m().map(|_| ()),
        Ok(()),
        "expected invalid count grid, observed successful resolution"
    );
}

#[test]
fn rejects_oversized_count() {
    assert_ne!(
        DistanceGrid::new(35.0, 1000.0, 257)
            .distances_m()
            .map(|_| ()),
        Ok(()),
        "expected invalid count grid, observed successful resolution"
    );
}

#[test]
fn rejects_unequal_singleton() {
    assert_ne!(
        DistanceGrid::new(35.0, 1000.0, 1).distances_m().map(|_| ()),
        Ok(()),
        "expected invalid count grid, observed successful resolution"
    );
}

#[test]
fn rejects_reversed_endpoints() {
    assert_ne!(
        DistanceGrid::new(1000.0, 35.0, 2).distances_m().map(|_| ()),
        Ok(()),
        "expected invalid count grid, observed successful resolution"
    );
}

#[test]
fn rejects_collapsed_samples() {
    assert_ne!(
        DistanceGrid::new(1.0, 1.0 + f64::EPSILON, 3)
            .distances_m()
            .map(|_| ()),
        Ok(()),
        "expected invalid count grid, observed successful resolution"
    );
}

#[test]
fn retains_changing_elevation_at_the_first_point() {
    assert_eq!(
        Trial::new(
            DistanceGrid::new(35.0, 1000.0, 194),
            DistanceTrack::new([0.0, 0.0, 25.0], 1.5, 0.0),
            [4, 1],
            Steering::Geometric
        )
        .field(0, "/positions/1"),
        json!([35.0, 0.0, 1.5]),
        "distance row must preserve explicit geometry and steering"
    );
}

#[test]
fn retains_the_last_point_geometry() {
    assert_eq!(
        Trial::new(
            DistanceGrid::new(35.0, 1000.0, 194),
            DistanceTrack::new([0.0, 0.0, 25.0], 1.5, 0.0),
            [4, 1],
            Steering::Geometric
        )
        .field(193, "/positions/1"),
        json!([1000.0, 0.0, 1.5]),
        "distance row must preserve explicit geometry and steering"
    );
}

#[test]
fn keeps_geometric_gain_at_the_near_endpoint() {
    assert_eq!(
        Trial::new(
            DistanceGrid::new(35.0, 1000.0, 194),
            DistanceTrack::new([0.0, 0.0, 25.0], 1.5, 0.0),
            [4, 1],
            Steering::Geometric
        )
        .field(0, "/gnb/array_power_gain_linear"),
        json!(16.0),
        "distance row must preserve explicit geometry and steering"
    );
}

#[test]
fn updates_geometric_steering_at_the_far_endpoint() {
    assert_eq!(
        Trial::new(
            DistanceGrid::new(35.0, 1000.0, 194),
            DistanceTrack::new([0.0, 0.0, 25.0], 1.5, 0.0),
            [4, 1],
            Steering::Geometric
        )
        .field(193, "/gnb/array_power_gain_linear"),
        json!(16.0),
        "distance row must preserve explicit geometry and steering"
    );
}

#[test]
fn keeps_ue_rear_pattern_without_autosteering() {
    assert_eq!(
        Trial::new(
            DistanceGrid::new(35.0, 1000.0, 194),
            DistanceTrack::new([0.0, 0.0, 25.0], 1.5, 0.0),
            [4, 1],
            Steering::Geometric
        )
        .field(0, "/ue/element_gain_dbi"),
        json!(-22.0),
        "distance row must preserve explicit geometry and steering"
    );
}

#[test]
fn uses_pl1_at_the_breakpoint() {
    assert_eq!(
        Trial::new(
            DistanceGrid::new(559.999, 560.001, 3),
            DistanceTrack::new([0.0, 0.0, 25.0], 1.5, 0.0),
            [4, 1],
            Steering::Geometric
        )
        .field(1, "/branch"),
        json!("pl1"),
        "distance row must preserve explicit geometry and steering"
    );
}

#[test]
fn uses_pl2_after_the_breakpoint() {
    assert_eq!(
        Trial::new(
            DistanceGrid::new(559.999, 560.001, 3),
            DistanceTrack::new([0.0, 0.0, 25.0], 1.5, 0.0),
            [4, 1],
            Steering::Geometric
        )
        .field(2, "/branch"),
        json!("pl2"),
        "distance row must preserve explicit geometry and steering"
    );
}

#[test]
fn rejects_invalid_physical_sample_without_partial_success() {
    assert_eq!(
        Trial::new(
            DistanceGrid::new(0.0, 35.0, 2),
            DistanceTrack::new([0.0, 0.0, 25.0], 1.5, 0.0),
            [4, 1],
            Steering::Geometric
        )
        .failure("row 0"),
        Ok(()),
        "expected causal distance failure naming row 0"
    );
}

#[test]
fn rejects_a_later_failed_point_without_partial_success() {
    assert_eq!(
        Trial::new(
            DistanceGrid::new(35.0, 5001.0, 2),
            DistanceTrack::new([0.0, 0.0, 25.0], 1.5, 0.0),
            [4, 1],
            Steering::Geometric
        )
        .failure("row 1"),
        Ok(()),
        "expected causal distance failure naming row 1"
    );
}

#[test]
fn rejects_invalid_track_azimuth() {
    assert_eq!(
        Trial::new(
            DistanceGrid::new(35.0, 35.0, 1),
            DistanceTrack::new([0.0, 0.0, 25.0], 1.5, 180.0),
            [4, 1],
            Steering::Geometric
        )
        .failure("track_azimuth_deg"),
        Ok(()),
        "expected causal distance failure naming track_azimuth_deg"
    );
}

#[test]
fn rejects_nonfinite_track_azimuth() {
    assert_eq!(
        Trial::new(
            DistanceGrid::new(35.0, 35.0, 1),
            DistanceTrack::new([0.0, 0.0, 25.0], 1.5, f64::NAN),
            [4, 1],
            Steering::Geometric
        )
        .failure("track_azimuth_deg"),
        Ok(()),
        "expected causal distance failure naming track_azimuth_deg"
    );
}

#[test]
fn rejects_invalid_antenna_geometry() {
    assert_eq!(
        Trial::new(
            DistanceGrid::new(35.0, 35.0, 1),
            DistanceTrack::new([0.0, 0.0, 25.0], 1.5, 0.0),
            [0, 1],
            Steering::Geometric
        )
        .failure("rows"),
        Ok(()),
        "expected causal distance failure naming rows"
    );
}

#[test]
fn rejects_oversized_phase_workload() {
    assert_eq!(
        Trial::new(
            DistanceGrid::new(35.0, 1000.0, 256),
            DistanceTrack::new([0.0, 0.0, 25.0], 1.5, 0.0),
            [8, 8],
            Steering::Geometric
        )
        .failure("65536"),
        Ok(()),
        "expected causal distance failure naming 65536"
    );
}

#[test]
fn preserves_unresolved_null_failure() {
    assert_eq!(
        Trial::new(
            DistanceGrid::new(35.0, 35.0, 1),
            DistanceTrack::new([0.0, 0.0, 25.0], 1.5, 0.0),
            [2, 1],
            Steering::GlobalDirection(aestra_core::Direction::new(90.0, -90.0))
        )
        .failure("unresolved_array_response"),
        Ok(()),
        "expected causal distance failure naming unresolved_array_response"
    );
}

#[test]
fn preserves_the_grid_failure_source_through_sweep_evaluation() {
    assert_eq!(
        Trial::new(
            DistanceGrid::new(35.0, 1000.0, 0),
            DistanceTrack::new([0.0, 0.0, 25.0], 1.5, 0.0),
            [4, 1],
            Steering::Geometric
        )
        .failure("invalid distance grid"),
        Ok(()),
        "core sweep must preserve the original grid rejection"
    );
}

#[test]
fn matches_independent_signed_ue_x_positions() {
    assert_eq!(
        Reference::new("/configuration/ue/position_m/0", false).geometry("/positions/1/0", 1e-9),
        Ok(()),
        "signed distance-track geometry must agree with the independent replayable inputs"
    );
}

#[test]
fn matches_independent_signed_ue_y_positions() {
    assert_eq!(
        Reference::new("/configuration/ue/position_m/1", false).geometry("/positions/1/1", 1e-9),
        Ok(()),
        "signed distance-track geometry must agree with the independent replayable inputs"
    );
}

#[test]
fn matches_independent_ue_heights() {
    assert_eq!(
        Reference::new("/configuration/ue/position_m/2", false).geometry("/positions/1/2", 1e-9),
        Ok(()),
        "signed distance-track geometry must agree with the independent replayable inputs"
    );
}

#[test]
fn matches_independent_global_zenith_for_changing_elevation() {
    assert_eq!(
        Reference::new("/tool/antenna/direction_deg/0", false).geometry("/global/0", 1e-10),
        Ok(()),
        "signed distance-track geometry must agree with the independent replayable inputs"
    );
}

#[test]
fn matches_independent_signed_global_azimuth() {
    assert_eq!(
        Reference::new("/tool/antenna/direction_deg/1", false).geometry("/global/1", 1e-10),
        Ok(()),
        "signed distance-track geometry must agree with the independent replayable inputs"
    );
}

#[test]
fn matches_independent_local_gnb_azimuth() {
    assert_eq!(
        Reference::new("/tool/antenna/elements/0/1", false).geometry("/local/0/1", 1e-10),
        Ok(()),
        "signed distance-track geometry must agree with the independent replayable inputs"
    );
}

#[test]
fn matches_independent_opposite_ue_azimuth() {
    assert_eq!(
        Reference::new("/tool/antenna/elements/1/1", false).geometry("/local/1/1", 1e-10),
        Ok(()),
        "signed distance-track geometry must agree with the independent replayable inputs"
    );
}

/// The committed tool reference quantities over the full 194-row sweep.
/// These comparisons moved here from the retired server admission E2E when
/// the scenario route became the only public job admission; the reference
/// document, observed paths and tolerances are unchanged.
struct ToolComparison {
    quantity: &'static str,
    observed: &'static str,
    relative: bool,
}
impl ToolComparison {
    fn new(quantity: &'static str, observed: &'static str, relative: bool) -> Self {
        Self {
            quantity,
            observed,
            relative,
        }
    }
    fn agreement(&self, tolerance: f64) -> Result<(), String> {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../docs/science/reference/distance/independent.json"
        ))
        .map_err(|e| e.to_string())?;
        let rows = Trial::new(
            DistanceGrid::new(35.0, 1000.0, 194),
            DistanceTrack::new([0.0, 0.0, 25.0], 1.5, 0.0),
            [4, 1],
            Steering::Geometric,
        )
        .rows(&Reference::new("/snr_db", false))
        .map_err(|e| e.to_string())?;
        if rows.len() != 194 {
            return Err(format!("expected 194 rows, observed {}", rows.len()));
        }
        let mut maximum = 0.0_f64;
        for (index, row) in rows.iter().enumerate() {
            let reference = fixture["rows"][index]["tool"]
                .pointer(self.quantity)
                .ok_or("reference tool quantity")?;
            let expected = if let Some(decimal) = reference.as_str() {
                decimal.parse::<f64>().map_err(|e| e.to_string())?
            } else {
                reference.as_f64().ok_or("numeric tool reference")?
            };
            let actual = row
                .pointer(self.observed)
                .and_then(Value::as_f64)
                .ok_or("observed quantity")?;
            let error =
                (actual - expected).abs() / if self.relative { expected.abs() } else { 1.0 };
            maximum = maximum.max(error);
            if error > tolerance {
                return Err(format!(
                    "row {index} tool {}: expected {expected}, observed {actual}, error {error}, budget {tolerance}",
                    self.quantity
                ));
            }
        }
        eprintln!("tool {} maximum {maximum:.16e}", self.quantity);
        Ok(())
    }
}

macro_rules! assert_tool_agreement {
    ($name:ident, $quantity:expr, $observed:expr, $relative:expr, $tolerance:expr) => {
        #[test]
        fn $name() {
            assert_eq!(
                ToolComparison::new($quantity, $observed, $relative).agreement($tolerance),
                Ok(()),
                "the committed tool reference must meet the pinned scientific budget"
            );
        }
    };
}

assert_tool_agreement!(
    matches_tool_rounded_adapted_loss_db_across_the_full_sweep,
    "/rounded_adapted_loss_db",
    "/path_loss_db",
    false,
    1e-8
);
assert_tool_agreement!(
    matches_tool_received_signal_dbm_across_the_full_sweep,
    "/received_signal_dbm",
    "/received_signal_dbm",
    false,
    1e-8
);
assert_tool_agreement!(
    matches_tool_noise_dbm_across_the_full_sweep,
    "/noise_dbm",
    "/noise_dbm",
    false,
    1e-8
);
assert_tool_agreement!(
    matches_tool_snr_db_across_the_full_sweep,
    "/snr_db",
    "/snr_db",
    false,
    1e-8
);
assert_tool_agreement!(
    matches_tool_received_signal_w_across_the_full_sweep,
    "/received_signal_w",
    "/received_signal_w",
    true,
    1e-12
);
assert_tool_agreement!(
    matches_tool_noise_w_across_the_full_sweep,
    "/noise_w",
    "/noise_w",
    true,
    1e-12
);
assert_tool_agreement!(
    matches_tool_gnb_element_zenith_across_the_full_sweep,
    "/antenna/elements/0/0",
    "/local/0/0",
    false,
    1e-10
);
assert_tool_agreement!(
    matches_tool_ue_element_zenith_across_the_full_sweep,
    "/antenna/elements/1/0",
    "/local/1/0",
    false,
    1e-10
);
assert_tool_agreement!(
    matches_tool_gnb_element_gain_across_the_full_sweep,
    "/antenna/elements/0/2",
    "/gnb/element_gain_dbi",
    false,
    1e-8
);
assert_tool_agreement!(
    matches_tool_ue_element_gain_across_the_full_sweep,
    "/antenna/elements/1/2",
    "/ue/element_gain_dbi",
    false,
    1e-8
);
