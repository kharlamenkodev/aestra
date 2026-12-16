use serde_json::{Value, json};

use super::super::catalog::{FieldCatalog, field_catalog};
use super::{bind_rows, bind_spec};

fn catalog() -> FieldCatalog {
    field_catalog(
        &["tick [1]", "ue_id", "horizontal_distance [m]", "snr [dB]"]
            .iter()
            .map(|cell| (*cell).to_owned())
            .collect::<Vec<_>>(),
    )
    .expect("a self-describing header")
}

fn spec() -> Value {
    json!({
        "data": { "url": "result.csv", "format": { "type": "csv" } },
        "mark": { "type": "line" },
        "encoding": {
            "x": { "field": "horizontal_distance", "type": "quantitative" },
            "y": { "field": "snr", "type": "quantitative" },
            "color": { "field": "ue_id", "type": "nominal" },
            "tooltip": { "field": "ue_id", "type": "nominal" }
        },
        "transform": [
            { "filter": "datum.ue_id == 'ue_1'" },
            { "filter": "datum.horizontal_distance >= 120 && datum.horizontal_distance <= 180" }
        ]
    })
}

#[test]
fn binds_a_spec_that_pairs_measures_and_filters_by_kind() {
    let bound = bind_spec(&spec(), &catalog(), &[]).expect("a valid spec must bind");
    assert_eq!(
        (
            bound.spec["encoding"]["x"]["title"].as_str(),
            bound.spec["encoding"]["y"]["title"].as_str(),
            bound.spec["transform"][1]["filter"].as_str()
        ),
        (
            Some("horizontal_distance [m]"),
            Some("snr [dB]"),
            Some("datum.horizontal_distance >= 120 && datum.horizontal_distance <= 180")
        ),
        "composed equality and range filters must bind with unit-bearing axis titles"
    );
}

#[test]
fn keeps_an_author_supplied_axis_title() {
    let authored = json!({
        "encoding": {
            "x": { "field": "horizontal_distance", "type": "quantitative", "title": "Distance [m]" },
            "y": { "field": "snr", "type": "quantitative" }
        }
    });
    assert_eq!(
        bind_spec(&authored, &catalog(), &[])
            .expect("a spec with its own titles must bind")
            .spec["encoding"]["x"]["title"]
            .as_str(),
        Some("Distance [m]"),
        "an author-supplied title must survive binding untouched"
    );
}

#[test]
fn rejects_unknown_field_on_an_axis() {
    let typo = json!({
        "encoding": {
            "x": { "field": "horizontal_distance_m", "type": "quantitative" },
            "y": { "field": "snr", "type": "quantitative" }
        }
    });
    assert_eq!(
        bind_spec(&typo, &catalog(), &[])
            .expect_err("an unknown axis field must not bind")
            .to_string(),
        "plot spec references unknown field: horizontal_distance_m",
        "an unknown field reference must be rejected by name"
    );
}

#[test]
fn rejects_unknown_field_in_a_filter() {
    let typo = json!({
        "encoding": {
            "x": { "field": "horizontal_distance", "type": "quantitative" },
            "y": { "field": "snr", "type": "quantitative" }
        },
        "transform": [{ "filter": "datum.banana == 'ue_1'" }]
    });
    assert_eq!(
        bind_spec(&typo, &catalog(), &[])
            .expect_err("an unknown filter field must not bind")
            .to_string(),
        "plot spec references unknown field: banana",
        "an unknown filter field must be rejected by name"
    );
}

#[test]
fn rejects_unknown_field_in_a_tooltip_channel() {
    let typo = json!({
        "encoding": {
            "x": { "field": "horizontal_distance", "type": "quantitative" },
            "y": { "field": "snr", "type": "quantitative" },
            "tooltip": { "field": "banana", "type": "nominal" }
        }
    });
    assert_eq!(
        bind_spec(&typo, &catalog(), &[])
            .expect_err("an unknown tooltip field must not bind")
            .to_string(),
        "plot spec references unknown field: banana",
        "an unknown field in any channel must be rejected by name"
    );
}

#[test]
fn rejects_unknown_field_in_a_tooltip_channel_array() {
    let typo = json!({
        "encoding": {
            "x": { "field": "horizontal_distance", "type": "quantitative" },
            "y": { "field": "snr", "type": "quantitative" },
            "tooltip": [
                { "field": "ue_id", "type": "nominal" },
                { "field": "banana", "type": "nominal" }
            ]
        }
    });
    assert_eq!(
        bind_spec(&typo, &catalog(), &[])
            .expect_err("an unknown field in a tooltip array must not bind")
            .to_string(),
        "plot spec references unknown field: banana",
        "every entry of a channel array must be validated against the catalog"
    );
}

#[test]
fn rejects_dimension_on_an_axis() {
    let misplaced = json!({
        "encoding": {
            "x": { "field": "ue_id", "type": "quantitative" },
            "y": { "field": "snr", "type": "quantitative" }
        }
    });
    assert_eq!(
        bind_spec(&misplaced, &catalog(), &[])
            .expect_err("a dimension must not plot on an axis")
            .to_string(),
        "plot spec puts the dimension `ue_id` on the `x` axis; only measures plot on axes",
        "a dimension on an axis must be rejected loudly"
    );
}

#[test]
fn rejects_measure_as_a_grouping_channel() {
    let misplaced = json!({
        "encoding": {
            "x": { "field": "horizontal_distance", "type": "quantitative" },
            "y": { "field": "snr", "type": "quantitative" },
            "color": { "field": "snr", "type": "nominal" }
        }
    });
    assert_eq!(
        bind_spec(&misplaced, &catalog(), &[])
            .expect_err("a measure must not split series")
            .to_string(),
        "plot spec groups by the measure `snr`; only dimensions split a series",
        "a measure in a grouping channel must be rejected loudly"
    );
}

#[test]
fn binds_a_layered_spec_with_constant_series_colours() {
    let layered = json!({
        "layer": [
            {
                "mark": { "type": "line" },
                "encoding": {
                    "x": { "field": "horizontal_distance", "type": "quantitative" },
                    "y": { "field": "snr", "type": "quantitative" },
                    "color": { "datum": "offered" }
                }
            },
            {
                "mark": { "type": "line" },
                "encoding": {
                    "x": { "field": "horizontal_distance", "type": "quantitative" },
                    "y": { "field": "snr", "type": "quantitative" },
                    "color": { "value": "#2E86C1" }
                }
            }
        ],
        "transform": [{ "filter": "datum.ue_id == 'ue_1'" }]
    });
    let bound = bind_spec(&layered, &catalog(), &[]).expect("a layered spec must bind");
    assert_eq!(
        bound.spec["layer"][1]["encoding"]["x"]["title"].as_str(),
        Some("horizontal_distance [m]"),
        "each layer's x axis must gain its unit-bearing title"
    );
}

#[test]
fn rejects_a_measure_as_a_layered_grouping_field() {
    let layered = json!({
        "layer": [
            {
                "mark": { "type": "line" },
                "encoding": {
                    "x": { "field": "horizontal_distance", "type": "quantitative" },
                    "y": { "field": "snr", "type": "quantitative" },
                    "color": { "field": "snr", "type": "nominal" }
                }
            }
        ]
    });
    assert_eq!(
        bind_spec(&layered, &catalog(), &[])
            .expect_err("a measure in a layered grouping must not bind")
            .to_string(),
        "plot spec groups by the measure `snr`; only dimensions split a series",
        "a layered color channel must still reject a measure field"
    );
}

#[test]
fn rejects_equality_filter_on_a_measure() {
    let misplaced = json!({
        "encoding": {
            "x": { "field": "horizontal_distance", "type": "quantitative" },
            "y": { "field": "snr", "type": "quantitative" }
        },
        "transform": [{ "filter": "datum.snr == 'ue_1'" }]
    });
    assert_eq!(
        bind_spec(&misplaced, &catalog(), &[])
            .expect_err("equality on a measure must not bind")
            .to_string(),
        "plot spec applies an equality filter to the measure `snr`; \
         equality filters only apply to dimensions",
        "an equality filter on a measure must be rejected loudly"
    );
}

#[test]
fn rejects_range_filter_on_a_dimension() {
    let misplaced = json!({
        "encoding": {
            "x": { "field": "horizontal_distance", "type": "quantitative" },
            "y": { "field": "snr", "type": "quantitative" }
        },
        "transform": [{ "filter": "datum.ue_id >= 120" }]
    });
    assert_eq!(
        bind_spec(&misplaced, &catalog(), &[])
            .expect_err("a range on a dimension must not bind")
            .to_string(),
        "plot spec applies a range filter to the dimension `ue_id`; \
         range filters only apply to measures",
        "a range filter on a dimension must be rejected loudly"
    );
}

#[test]
fn accepts_a_reversed_range_chain() {
    let reversed = json!({
        "encoding": {
            "x": { "field": "horizontal_distance", "type": "quantitative" },
            "y": { "field": "snr", "type": "quantitative" }
        },
        "transform": [{ "filter": "120 <= datum.horizontal_distance <= 180" }]
    });
    assert_eq!(
        bind_spec(&reversed, &catalog(), &[])
            .expect("a reversed range chain must bind")
            .spec["transform"][0]["filter"]
            .as_str(),
        Some("120 <= datum.horizontal_distance <= 180"),
        "a literal-bounded range chain must validate like a datum-first one"
    );
}

#[test]
fn rejects_a_range_chain_spanning_two_fields() {
    let crossed = json!({
        "encoding": {
            "x": { "field": "horizontal_distance", "type": "quantitative" },
            "y": { "field": "snr", "type": "quantitative" }
        },
        "transform": [{ "filter": "datum.tick <= datum.snr" }]
    });
    assert_eq!(
        bind_spec(&crossed, &catalog(), &[])
            .expect_err("a chain over two fields must not bind")
            .to_string(),
        "plot spec filter `datum.tick <= datum.snr` chains comparisons over different fields",
        "a comparison chain must stay on one field"
    );
}

/// A bidirectional two-row result bound through the JSON plot projection.
struct DirectionalPlotProjection;
impl DirectionalPlotProjection {
    fn observation(&self) -> Value {
        let header = [
            "tick [1]",
            "ue_id",
            "direction",
            "horizontal_distance [m]",
            "snr [dB]",
        ]
        .iter()
        .map(|cell| (*cell).to_owned())
        .collect::<Vec<_>>();
        let catalog = field_catalog(&header).expect("a header with the direction dimension");
        let rows = [
            ["0", "ue_1", "downlink", "100", "54.371"],
            ["0", "ue_1", "uplink", "100", "33.371"],
        ]
        .iter()
        .map(|cells| {
            cells
                .iter()
                .map(|cell| (*cell).to_owned())
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
        let bound = bind_rows(&rows, &catalog).expect("directional rows must bind");
        let directional_spec = json!({
            "encoding": {"x": {"field": "horizontal_distance"}, "y": {"field": "snr"}},
            "transform": [{"filter": "datum.direction == 'downlink'"}]
        });
        let filterable = bind_spec(&directional_spec, &catalog, &rows).is_ok();
        json!({
            "directions": bound.iter().map(|row| row["direction"].clone()).collect::<Vec<_>>(),
            "filterable": filterable,
        })
    }
}

#[test]
fn direction_dimension_projects_into_json_plot_rows() {
    assert_eq!(
        DirectionalPlotProjection.observation(),
        json!({"directions": ["downlink", "uplink"], "filterable": true}),
        "the JSON row projection must preserve the direction dimension and admit direction equality filters"
    );
}

#[test]
fn binds_a_nan_measure_cell_as_a_gap() {
    let rows = vec![vec![
        "3".to_owned(),
        "ue_1".to_owned(),
        "120".to_owned(),
        "NaN".to_owned(),
    ]];
    assert_eq!(
        bind_rows(&rows, &catalog()).expect("a NaN measure must bind")[0]["snr"],
        Value::Null,
        "a NaN measure cell must render as a gap, not a point"
    );
}

#[test]
fn binds_an_empty_measure_cell_as_a_gap() {
    let rows = vec![vec![
        "3".to_owned(),
        "ue_1".to_owned(),
        "120".to_owned(),
        "".to_owned(),
    ]];
    assert_eq!(
        bind_rows(&rows, &catalog()).expect("an empty measure must bind")[0]["snr"],
        Value::Null,
        "an empty measure cell must render as a gap, not an error"
    );
}

#[test]
fn binds_measure_cells_as_numbers() {
    let rows = vec![vec![
        "3".to_owned(),
        "ue_1".to_owned(),
        "120.5".to_owned(),
        "17".to_owned(),
    ]];
    assert_eq!(
        (
            bind_rows(&rows, &catalog()).expect("numeric measures must bind")[0]["snr"].as_f64(),
            bind_rows(&rows, &catalog()).expect("numeric measures must bind")[0]["horizontal_distance"]
                .as_f64()
        ),
        (Some(17.0), Some(120.5)),
        "numeric measure cells must bind to their parsed values"
    );
}

#[test]
fn defaults_color_and_detail_to_ue_id_for_a_multi_ue_result() {
    let rows = vec![
        vec![
            "0".to_owned(),
            "ue_1".to_owned(),
            "100".to_owned(),
            "12.5".to_owned(),
        ],
        vec![
            "0".to_owned(),
            "ue_2".to_owned(),
            "100".to_owned(),
            "8".to_owned(),
        ],
    ];
    let bare = json!({
        "encoding": {
            "x": { "field": "horizontal_distance", "type": "quantitative" },
            "y": { "field": "snr", "type": "quantitative" }
        }
    });
    let bound = bind_spec(&bare, &catalog(), &rows).expect("a multi-UE spec must bind");
    assert_eq!(
        (
            bound.spec["encoding"]["color"]["field"].as_str(),
            bound.spec["encoding"]["detail"]["field"].as_str()
        ),
        (Some("ue_id"), Some("ue_id")),
        "a multi-UE result must default the grouping channels to `ue_id`"
    );
}

#[test]
fn leaves_grouping_channels_out_for_a_single_ue_result() {
    let rows = vec![vec![
        "0".to_owned(),
        "ue_1".to_owned(),
        "100".to_owned(),
        "12.5".to_owned(),
    ]];
    let bare = json!({
        "encoding": {
            "x": { "field": "horizontal_distance", "type": "quantitative" },
            "y": { "field": "snr", "type": "quantitative" }
        }
    });
    let bound = bind_spec(&bare, &catalog(), &rows).expect("a single-UE spec must bind");
    assert_eq!(
        (
            bound.spec["encoding"].get("color"),
            bound.spec["encoding"].get("detail")
        ),
        (None, None),
        "a single-UE result must not gain grouping channels"
    );
}

#[test]
fn keeps_an_author_supplied_grouping_channel() {
    let rows = vec![
        vec![
            "0".to_owned(),
            "ue_1".to_owned(),
            "100".to_owned(),
            "12.5".to_owned(),
        ],
        vec![
            "0".to_owned(),
            "ue_2".to_owned(),
            "100".to_owned(),
            "8".to_owned(),
        ],
    ];
    let authored = json!({
        "encoding": {
            "x": { "field": "horizontal_distance", "type": "quantitative" },
            "y": { "field": "snr", "type": "quantitative" },
            "color": { "field": "ue_id", "type": "nominal" }
        }
    });
    let bound = bind_spec(&authored, &catalog(), &rows).expect("an authored grouping must bind");
    assert_eq!(
        bound.spec["encoding"].get("detail"),
        None,
        "an author-supplied grouping channel must suppress the default"
    );
}

#[test]
fn ignores_grouping_default_without_a_ue_id_dimension() {
    let catalog = field_catalog(
        &["tick [1]", "horizontal_distance [m]", "snr [dB]"]
            .iter()
            .map(|cell| (*cell).to_owned())
            .collect::<Vec<_>>(),
    )
    .expect("a self-describing header");
    let rows = vec![vec!["0".to_owned(), "100".to_owned(), "12.5".to_owned()]];
    let bare = json!({
        "encoding": {
            "x": { "field": "horizontal_distance", "type": "quantitative" },
            "y": { "field": "snr", "type": "quantitative" }
        }
    });
    let bound = bind_spec(&bare, &catalog, &rows).expect("a spec without `ue_id` must bind");
    assert_eq!(
        bound.spec["encoding"].get("color"),
        None,
        "no `ue_id` dimension must mean no grouping default"
    );
}

#[test]
fn rejects_a_non_numeric_measure_cell() {
    let rows = vec![vec![
        "3".to_owned(),
        "ue_1".to_owned(),
        "far".to_owned(),
        "17".to_owned(),
    ]];
    assert_eq!(
        bind_rows(&rows, &catalog())
            .expect_err("a text measure cell must not bind")
            .to_string(),
        "result row's measure `horizontal_distance` is not a number: `far`",
        "a non-numeric measure cell must be rejected loudly"
    );
}

#[test]
fn rejects_a_row_with_the_wrong_width() {
    let rows = vec![vec!["3".to_owned(), "ue_1".to_owned(), "120".to_owned()]];
    assert_eq!(
        bind_rows(&rows, &catalog())
            .expect_err("a misaligned row must not bind")
            .to_string(),
        "result row has 3 cells for 4 fields",
        "a row that does not match the catalog must be rejected loudly"
    );
}

#[test]
fn rejects_an_empty_dimension_cell() {
    let rows = vec![vec![
        "3".to_owned(),
        "".to_owned(),
        "120".to_owned(),
        "17".to_owned(),
    ]];
    assert_eq!(
        bind_rows(&rows, &catalog())
            .expect_err("an empty dimension must not bind")
            .to_string(),
        "result row leaves the dimension `ue_id` empty",
        "an empty dimension cell must be rejected loudly"
    );
}
