//! Public sweep behavior and independently executed Sionna reference comparisons.
use aestra_core::{
    AngularAxis, AngularGrid, AngularSweep, Antenna, ArrayLink, ArrayResponse, AxisEnd, Direction,
    Orientation, Panel, Parameters, PointResponse, PositionedArray, Steering, SweepEndpoint,
    SweepResponse,
};
use serde_json::Value;
use std::error::Error;

struct Reference {
    case: usize,
    metric: Metric,
}
#[derive(Debug)]
enum Metric {
    Angles,
    Gain,
    Factor,
    Power,
    Spatial,
}
impl Reference {
    fn new(case: usize, metric: Metric) -> Self {
        Self { case, metric }
    }
    fn endpoint(&self, definition: &Value, index: usize) -> SweepEndpoint {
        let rotation = &definition["rotations"][index];
        let dimensions = &definition["dimensions"][index];
        let mode = &definition["steering"][index];
        SweepEndpoint::new(
            Antenna::new(
                Orientation::new(
                    rotation[0].as_f64().expect("bearing"),
                    rotation[1].as_f64().expect("tilt"),
                    rotation[2].as_f64().expect("slant"),
                ),
                Parameters::new(65.0, 65.0, 8.0, 30.0, 30.0),
            ),
            Panel::new(
                u32::try_from(dimensions[0].as_u64().expect("rows")).expect("bounded rows"),
                u32::try_from(dimensions[1].as_u64().expect("columns")).expect("bounded columns"),
                0.5,
                0.5,
            ),
            match mode.as_str() {
                Some("geometric") => Steering::Geometric,
                Some("local-boresight") => Steering::LocalBoresight,
                _ => Steering::GlobalDirection(Direction::new(
                    mode[0].as_f64().expect("aim theta"),
                    mode[1].as_f64().expect("aim phi"),
                )),
            },
        )
    }
    fn error(&self) -> f64 {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../docs/science/reference/sweep/sionna-1.2.1.json"
        ))
        .expect("pinned Sionna artifact");
        let case = &fixture["cases"][self.case];
        let mut maximum = 0.0_f64;
        for row in case["rows"].as_array().expect("reference rows") {
            let t = row["direction_deg"][0].as_f64().expect("theta");
            let p = row["direction_deg"][1].as_f64().expect("phi");
            let points = AngularSweep::new(
                AngularGrid::new(
                    AngularAxis::new(t, t, 1, AxisEnd::Included),
                    AngularAxis::new(p, p, 1, AxisEnd::Included),
                ),
                599584916.0,
                [0.0; 3],
                100.0,
                self.endpoint(&case["definition"], 0),
                self.endpoint(&case["definition"], 1),
            )
            .points()
            .expect("evaluate reference point");
            let point = &points[0];
            let actual: Vec<f64>;
            let expected: Vec<f64>;
            match self.metric {
                Metric::Angles | Metric::Gain => {
                    let observed = point.element_observations().expect("local elements");
                    let indices: &[usize] = if matches!(self.metric, Metric::Angles) {
                        &[0, 1]
                    } else {
                        &[2]
                    };
                    actual = observed
                        .iter()
                        .flat_map(|e| indices.iter().map(move |i| e[*i]))
                        .collect();
                    expected = row["elements"]
                        .as_array()
                        .expect("elements")
                        .iter()
                        .flat_map(|e| {
                            indices
                                .iter()
                                .map(move |i| e[*i].as_f64().expect("reference element"))
                        })
                        .collect();
                }
                Metric::Factor | Metric::Power => {
                    let factors = point.array_factors().expect("factors");
                    if matches!(self.metric, Metric::Power) {
                        actual = factors.iter().map(|[re, im]| re * re + im * im).collect();
                        expected = row["factors"]
                            .as_array()
                            .expect("factors")
                            .iter()
                            .map(|f| {
                                f[0].as_f64().expect("real").powi(2)
                                    + f[1].as_f64().expect("imag").powi(2)
                            })
                            .collect();
                    } else {
                        actual = factors.into_iter().flatten().collect();
                        expected = row["factors"]
                            .as_array()
                            .expect("factors")
                            .iter()
                            .flat_map(|f| {
                                f.as_array()
                                    .expect("complex")
                                    .iter()
                                    .map(|v| v.as_f64().expect("component"))
                            })
                            .collect();
                    }
                }
                Metric::Spatial => {
                    let (_, phases) = point.wave_response().expect("phase response");
                    let (_, positions) = point.geometry();
                    let [x, y, z] = positions[1];
                    let center =
                        -std::f64::consts::TAU * ((x.hypot(y).hypot(z) / 0.5).rem_euclid(1.0));
                    actual = phases
                        .into_iter()
                        .flatten()
                        .flat_map(|phase| [(phase - center).cos(), (phase - center).sin()])
                        .collect();
                    expected = row["spatial_phasors"]
                        .as_array()
                        .expect("matrix")
                        .iter()
                        .flat_map(|r| {
                            r.as_array().expect("matrix row").iter().flat_map(|z| {
                                z.as_array()
                                    .expect("phasor")
                                    .iter()
                                    .map(|v| v.as_f64().expect("phasor component"))
                            })
                        })
                        .collect();
                }
            }
            for (a, e) in actual.iter().zip(&expected) {
                maximum = maximum.max((a - e).abs());
            }
        }
        println!(
            "Sionna case {} {:?}: maximum absolute error {maximum:e}",
            case["definition"]["name"], self.metric
        );
        maximum
    }
}
macro_rules! compares {
    ($name:ident,$case:expr,$metric:expr,$tolerance:expr) => {
        #[test]
        fn $name() {
            assert!(
                Reference::new($case, $metric).error() <= $tolerance,
                "Sionna {} {:?} exceeds absolute tolerance {}",
                $case,
                $metric,
                $tolerance
            );
        }
    };
}
compares!(
    matches_horizontal_angles_against_executed_sionna,
    0,
    Metric::Angles,
    1e-10
);
compares!(
    matches_horizontal_gain_against_executed_sionna,
    0,
    Metric::Gain,
    1e-9
);
compares!(
    matches_horizontal_factor_against_executed_sionna,
    0,
    Metric::Factor,
    1e-11
);
compares!(
    matches_horizontal_power_against_executed_sionna,
    0,
    Metric::Power,
    1e-9
);
compares!(
    matches_horizontal_spatial_against_executed_sionna,
    0,
    Metric::Spatial,
    2e-7
);
compares!(
    matches_vertical_angles_against_executed_sionna,
    1,
    Metric::Angles,
    1e-10
);
compares!(
    matches_vertical_gain_against_executed_sionna,
    1,
    Metric::Gain,
    1e-9
);
compares!(
    matches_vertical_factor_against_executed_sionna,
    1,
    Metric::Factor,
    1e-11
);
compares!(
    matches_vertical_power_against_executed_sionna,
    1,
    Metric::Power,
    1e-9
);
compares!(
    matches_vertical_spatial_against_executed_sionna,
    1,
    Metric::Spatial,
    2e-7
);
compares!(
    matches_compound_angles_against_executed_sionna,
    2,
    Metric::Angles,
    1e-10
);
compares!(
    matches_compound_gain_against_executed_sionna,
    2,
    Metric::Gain,
    1e-9
);
compares!(
    matches_compound_factor_against_executed_sionna,
    2,
    Metric::Factor,
    1e-11
);
compares!(
    matches_compound_power_against_executed_sionna,
    2,
    Metric::Power,
    1e-9
);
compares!(
    matches_compound_spatial_against_executed_sionna,
    2,
    Metric::Spatial,
    2e-7
);
compares!(
    matches_geometric_angles_against_executed_sionna,
    3,
    Metric::Angles,
    1e-10
);
compares!(
    matches_geometric_gain_against_executed_sionna,
    3,
    Metric::Gain,
    1e-9
);
compares!(
    matches_geometric_factor_against_executed_sionna,
    3,
    Metric::Factor,
    1e-11
);
compares!(
    matches_geometric_power_against_executed_sionna,
    3,
    Metric::Power,
    1e-9
);
compares!(
    matches_geometric_spatial_against_executed_sionna,
    3,
    Metric::Spatial,
    2e-7
);
compares!(
    matches_global_angles_against_executed_sionna,
    4,
    Metric::Angles,
    1e-10
);
compares!(
    matches_global_gain_against_executed_sionna,
    4,
    Metric::Gain,
    1e-9
);
compares!(
    matches_global_factor_against_executed_sionna,
    4,
    Metric::Factor,
    1e-11
);
compares!(
    matches_global_power_against_executed_sionna,
    4,
    Metric::Power,
    1e-9
);
compares!(
    matches_global_spatial_against_executed_sionna,
    4,
    Metric::Spatial,
    2e-7
);

struct SweepCase {
    distance: f64,
    origin: [f64; 3],
    dimensions: [u32; 2],
    count: u32,
}
impl SweepCase {
    fn new(distance: f64, origin: [f64; 3], dimensions: [u32; 2], count: u32) -> Self {
        Self {
            distance,
            origin,
            dimensions,
            count,
        }
    }
    fn endpoint(&self, bearing: f64) -> SweepEndpoint {
        SweepEndpoint::new(
            Antenna::new(
                Orientation::new(bearing, 0.0, 0.0),
                Parameters::new(65.0, 65.0, 8.0, 30.0, 30.0),
            ),
            Panel::new(self.dimensions[0], self.dimensions[1], 0.5, 0.5),
            Steering::LocalBoresight,
        )
    }
    fn sweep(&self) -> AngularSweep {
        AngularSweep::new(
            AngularGrid::new(
                AngularAxis::new(90.0, 90.0, 1, AxisEnd::Included),
                AngularAxis::new(0.0, 90.0, self.count, AxisEnd::Included),
            ),
            599584916.0,
            self.origin,
            self.distance,
            self.endpoint(0.0),
            self.endpoint(180.0),
        )
    }
    fn failure(&self) -> String {
        match self.sweep().points() {
            Ok(_) => panic!("expected sweep failure"),
            Err(error) => format!(
                "{error}; cause: {}",
                error.source().expect("preserved cause")
            ),
        }
    }
    fn scalar_agreement(&self) -> Vec<([f64; 2], [f64; 2])> {
        self.sweep()
            .points()
            .expect("valid sweep")
            .iter()
            .map(|p| {
                let (_, [tx, rx]) = p.geometry();
                let scalar = ArrayLink::new(
                    599584916.0,
                    PositionedArray::new(
                        tx,
                        Antenna::new(
                            Orientation::new(0.0, 0.0, 0.0),
                            Parameters::new(65.0, 65.0, 8.0, 30.0, 30.0),
                        ),
                        Panel::new(self.dimensions[0], self.dimensions[1], 0.5, 0.5),
                        Steering::LocalBoresight,
                    ),
                    PositionedArray::new(
                        rx,
                        Antenna::new(
                            Orientation::new(180.0, 0.0, 0.0),
                            Parameters::new(65.0, 65.0, 8.0, 30.0, 30.0),
                        ),
                        Panel::new(self.dimensions[0], self.dimensions[1], 0.5, 0.5),
                        Steering::LocalBoresight,
                    ),
                );
                (
                    p.wave_response().expect("sweep wave").0,
                    scalar.coefficient().expect("direct scalar"),
                )
            })
            .collect()
    }
    fn powers(&self) -> Vec<f64> {
        self.sweep()
            .points()
            .expect("analytic cut")
            .iter()
            .map(|p| {
                let [re, im] = p.array_factors().expect("factors")[0];
                re * re + im * im
            })
            .collect()
    }
}
#[test]
fn preserves_scalar_coefficients_for_every_retained_geometry() {
    assert_scalar_agreement!(SweepCase::new(100.0, [100.0, 200.0, 25.0], [2, 3], 31));
}
#[test]
fn reproduces_identical_ordered_results_on_repeat_evaluation() {
    assert_eq!(
        SweepCase::new(100.0, [0.0; 3], [2, 3], 31).powers(),
        SweepCase::new(100.0, [0.0; 3], [2, 3], 31).powers(),
        "repeat evaluation must exactly reproduce ordered binary64 powers"
    );
}
macro_rules! assert_powers {
    ($actual:expr,$expected:expr) => {{
        let actual = $actual;
        let expected = $expected;
        assert!(
            actual.len() == expected.len()
                && actual
                    .iter()
                    .zip(expected)
                    .all(|(a, e)| (a - e).abs() <= 1e-9),
            "expected ordered powers {expected:?}, observed {actual:?}; tolerance 1e-9 linear"
        );
    }};
}
macro_rules! assert_scalar_agreement {
    ($case:expr) => {{
        let (sweep, scalar): (Vec<_>, Vec<_>) = $case.scalar_agreement().into_iter().unzip();
        assert_eq!(
            sweep, scalar,
            "all sweep coefficients must exactly equal direct scalar samples at retained positions"
        );
    }};
}
use assert_scalar_agreement;
#[test]
fn follows_the_analytic_half_wave_array_cut() {
    assert_powers!(
        SweepCase::new(100.0, [0.0; 3], [1, 2], 4).powers(),
        [2.0, 1.0, 0.08727580189782183, 0.0]
    );
}

/// The short-panel cut across negative azimuths, carried over from the
/// retired server admission HTTP suite: a 1x2 gNodeB panel steered to local
/// boresight sweeps the receiver direction from -30 to +30 degrees through
/// boresight, so the coherent power peaks at exactly two elements in the
/// middle sample. Reference: analytic uniform-linear-array factor
/// |1 + e^(i pi sin(azimuth))|^2 / 4 at half-wave spacing; tolerance 1e-9 linear.
#[test]
fn follows_the_analytic_short_panel_cut_across_negative_azimuths() {
    let endpoint = |bearing: f64, rows: u32, columns: u32| {
        SweepEndpoint::new(
            Antenna::new(
                Orientation::new(bearing, 0.0, 0.0),
                Parameters::new(65.0, 65.0, 8.0, 30.0, 30.0),
            ),
            Panel::new(rows, columns, 0.5, 0.5),
            Steering::LocalBoresight,
        )
    };
    let points = AngularSweep::new(
        AngularGrid::new(
            AngularAxis::new(90.0, 90.0, 1, AxisEnd::Included),
            AngularAxis::new(-30.0, 30.0, 3, AxisEnd::Included),
        ),
        599584916.0,
        [0.0; 3],
        100.0,
        endpoint(0.0, 1, 2),
        endpoint(180.0, 1, 1),
    )
    .points()
    .expect("analytic negative-azimuth cut");
    let powers: Vec<f64> = points
        .iter()
        .map(|point| {
            let [re, im] = point.array_factors().expect("sweep factors")[0];
            re * re + im * im
        })
        .collect();
    assert_powers!(powers, [1.0, 2.0, 1.0]);
}
#[test]
fn reports_the_original_failure_at_a_later_point() {
    assert!(
        SweepCase::new(100.0, [0.0, 9950.0, 0.0], [1, 1], 4)
            .failure()
            .starts_with("sweep row 2: ue.position.y_m"),
        "failed later point must retain its index and cause"
    );
}
#[test]
fn rejects_a_negative_radius_without_reversing_the_ray() {
    assert!(
        SweepCase::new(-100.0, [0.0; 3], [1, 1], 4)
            .failure()
            .contains("distance_m: observed -100"),
        "negative radius must fail explicitly"
    );
}
#[test]
fn bounds_the_complete_phase_table_before_evaluation() {
    assert!(
        SweepCase::new(100.0, [0.0; 3], [8, 8], 17)
            .failure()
            .starts_with("invalid grid: sweep exceeds 65536"),
        "phase table resource bound must apply to the entire sweep"
    );
}
#[test]
fn preserves_a_grid_error_as_the_sweep_failure_cause() {
    assert!(
        SweepCase::new(100.0, [0.0; 3], [1, 1], 0)
            .failure()
            .starts_with("invalid grid: axis bounds"),
        "standalone sweep must reject the same invalid grids as public resolution"
    );
}

struct OrderedReference {
    reference: Reference,
}
impl OrderedReference {
    fn new(reference: Reference) -> Self {
        Self { reference }
    }
    fn comparison(&self) -> (Vec<f64>, Vec<f64>) {
        let fixture: Value = serde_json::from_str(include_str!(
            "../../../docs/science/reference/sweep/sionna-1.2.1.json"
        ))
        .expect("pinned Sionna artifact");
        let case = &fixture["cases"][self.reference.case];
        let points = AngularSweep::new(
            AngularGrid::new(
                AngularAxis::new(90.0, 90.0, 1, AxisEnd::Included),
                AngularAxis::new(-90.0, 90.0, 3, AxisEnd::Included),
            ),
            599584916.0,
            [0.0; 3],
            100.0,
            self.reference.endpoint(&case["definition"], 0),
            self.reference.endpoint(&case["definition"], 1),
        )
        .points()
        .expect("evaluate ordered independent cut");
        let actual = points
            .iter()
            .flat_map(|p| {
                p.array_factors()
                    .expect("ordered endpoint factors")
                    .into_iter()
                    .flatten()
            })
            .collect();
        let expected = [1, 3, 6]
            .iter()
            .flat_map(|i| {
                case["rows"][*i]["factors"]
                    .as_array()
                    .expect("reference factors")
                    .iter()
                    .flat_map(|f| {
                        f.as_array()
                            .expect("complex factor")
                            .iter()
                            .map(|v| v.as_f64().expect("component"))
                    })
            })
            .collect();
        (actual, expected)
    }
}
macro_rules! assert_ordered_factors {
    ($case:expr) => {{
        let (actual,expected) = $case.comparison();
        assert!(actual.len()==expected.len() && actual.iter().zip(&expected).all(|(a,e)|(a-e).abs() <= 1e-11),
            "ordered Sionna factors expected {expected:?}, observed {actual:?}; tolerance 1e-11 absolute");
    }};
}
#[test]
fn matches_an_entire_ordered_sweep_against_the_independent_tool() {
    assert_ordered_factors!(OrderedReference::new(Reference::new(0, Metric::Factor)));
}
#[test]
fn admits_the_maximum_bounded_row_count() {
    assert_eq!(
        SweepCase::new(100.0, [0.0; 3], [1, 1], 256)
            .sweep()
            .points()
            .expect("evaluate maximum grid")
            .len(),
        256,
        "maximum supported grid must retain every point"
    );
}
#[test]
fn admits_the_exact_phase_entry_budget() {
    assert_eq!(
        SweepCase::new(100.0, [0.0; 3], [8, 8], 16)
            .sweep()
            .points()
            .expect("evaluate boundary phase budget")
            .len(),
        16,
        "65536 total phase entries must be supported at the sizing boundary"
    );
}
