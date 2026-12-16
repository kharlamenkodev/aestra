//! Binding a Vega-Lite plot spec to a result's field catalog.
//!
//! A spec's field references and filter expressions are validated against the
//! catalog before anything renders: an unknown field is rejected by name, a
//! dimension never lands on an axis, a measure never filters by equality or
//! groups a series, and filters compose with logical `&&`. A spec may be a
//! single mark or a `layer` of marks, each validated against the catalog. The
//! bound spec is the renderer-facing view: field keys stay as written, and
//! every axis title carries its field's `[unit]` so the plot stays
//! interpretable without a schema lookup. This module depends on neither the
//! renderer nor the numerical engine.

use serde_json::{Map, Value};

use super::catalog::{Field, FieldCatalog, FieldKind};
use crate::Failure;

/// The channels that plot numeric measures on axes.
const AXIS_CHANNELS: [&str; 2] = ["x", "y"];
/// The channels that split one series per text dimension.
const GROUP_CHANNELS: [&str; 2] = ["color", "detail"];

/// A plot spec whose field references and filters are validated against a
/// field catalog; the resolved view the renderer consumes.
#[derive(Debug)]
pub(crate) struct BoundSpec {
    /// The spec with unit-bearing axis titles resolved. Field keys and filter
    /// expressions are untouched, so the renderer evaluates them as written.
    pub(crate) spec: Value,
}

/// Validate a Vega-Lite spec against the catalog and bind it to field keys.
///
/// Every encoding channel and every `&&`-separated filter clause is checked:
/// every field reference, in any channel, must exist in the catalog; axis
/// fields must be known measures, grouping fields must be known dimensions,
/// equality filters apply only to dimensions, range filters only to measures.
/// When the result carries more than one `ue_id` and the spec sets neither
/// grouping channel, `color` and `detail` default to `ue_id`, one series per
/// UE. On success the returned spec carries unit-bearing axis titles; on
/// failure the error names the offending field or clause.
pub(crate) fn bind_spec(
    spec: &Value,
    catalog: &FieldCatalog,
    rows: &[Vec<String>],
) -> Result<BoundSpec, Failure> {
    let mut bound = spec.clone();
    if bound.get("layer").is_some() {
        bind_layered(&mut bound, catalog)?;
    } else {
        defaulted_grouping(&mut bound, catalog, rows)?;
        bind_axis_titles(&mut bound, catalog)?;
        validated_field_references(&bound, catalog)?;
        validated_grouping(&bound, catalog)?;
    }
    validated_filters(&bound, catalog)?;
    Ok(BoundSpec { spec: bound })
}

/// Validate a layered spec: each layer is a single-mark sub-spec whose `x` and
/// `y` are known measures. A layered spec carries no top-level `encoding`, so
/// the single-mark defaulting is skipped; the author controls grouping. The
/// shared `transform` filters still validate at the top level.
fn bind_layered(spec: &mut Value, catalog: &FieldCatalog) -> Result<(), Failure> {
    let layers = spec
        .get_mut("layer")
        .and_then(Value::as_array_mut)
        .ok_or_else(|| Failure::from("plot spec's `layer` must be an array"))?;
    for layer in layers {
        bind_axis_titles(layer, catalog)?;
        validated_field_references(layer, catalog)?;
        validated_grouping(layer, catalog)?;
    }
    Ok(())
}

/// Bind raw result rows to JSON objects keyed by field key, the row view the
/// renderer consumes.
///
/// A measure cell that is empty or `NaN` binds to JSON `null`, so the renderer
/// draws a gap rather than an interpolated or synthetic point. A dimension
/// cell that is empty, a measure cell that is not a number, or a row whose
/// width does not match the catalog is rejected loudly.
pub(crate) fn bind_rows(
    rows: &[Vec<String>],
    catalog: &FieldCatalog,
) -> Result<Vec<Value>, Failure> {
    rows.iter().map(|row| bound_row(row, catalog)).collect()
}

/// Default the `color` and `detail` channels to `ue_id` when the result
/// carries more than one UE, so a multi-UE plot shows one series per UE
/// without author input. An author-supplied grouping channel always wins.
fn defaulted_grouping(
    spec: &mut Value,
    catalog: &FieldCatalog,
    rows: &[Vec<String>],
) -> Result<(), Failure> {
    let Some(index) = catalog
        .fields
        .iter()
        .position(|field| field.key == "ue_id" && field.kind == FieldKind::Dimension)
    else {
        return Ok(());
    };
    let distinct_ids = rows
        .iter()
        .filter_map(|row| row.get(index))
        .collect::<std::collections::BTreeSet<_>>();
    let Some(encoding) = spec.get_mut("encoding").and_then(Value::as_object_mut) else {
        return Ok(());
    };
    if distinct_ids.len() > 1 && !encoding.contains_key("color") && !encoding.contains_key("detail")
    {
        for channel in GROUP_CHANNELS {
            encoding.insert(
                channel.to_owned(),
                serde_json::json!({ "field": "ue_id", "type": "nominal" }),
            );
        }
    }
    Ok(())
}

/// Resolve the `x` and `y` channels to known measures and give each a
/// unit-bearing title when the spec does not supply one.
fn bind_axis_titles(spec: &mut Value, catalog: &FieldCatalog) -> Result<(), Failure> {
    let encoding = spec
        .get_mut("encoding")
        .ok_or_else(|| Failure::from("plot spec lacks an `encoding` object"))?;
    for channel in AXIS_CHANNELS {
        let channel_spec = encoding
            .get_mut(channel)
            .ok_or_else(|| format!("plot spec lacks the `{channel}` encoding"))?;
        let field = known_field(channel_spec, channel, catalog)?;
        if field.kind != FieldKind::Measure {
            return Err(format!(
                "plot spec puts the dimension `{}` on the `{channel}` axis; only measures plot on axes",
                field.key
            )
            .into());
        }
        if channel_spec.get("title").is_none() {
            let title = format!("{} [{}]", field.key, field.unit.as_deref().unwrap_or("1"));
            let channel_object = channel_spec
                .as_object_mut()
                .ok_or_else(|| format!("plot spec's `{channel}` encoding must be an object"))?;
            channel_object.insert("title".to_owned(), Value::String(title));
        }
    }
    Ok(())
}

/// Validate every field reference in every encoding channel against the
/// catalog, so a typo in any channel — `tooltip`, `size`, `opacity`, `shape`,
/// `row`, `column` included — fails loudly instead of drawing a wrong plot.
fn validated_field_references(spec: &Value, catalog: &FieldCatalog) -> Result<(), Failure> {
    let encoding = spec
        .get("encoding")
        .ok_or_else(|| Failure::from("plot spec lacks an `encoding` object"))?;
    let channels = encoding
        .as_object()
        .ok_or_else(|| Failure::from("plot spec's `encoding` must be an object"))?;
    for (channel, channel_spec) in channels {
        validated_channel_fields(channel_spec, channel, catalog)?;
    }
    Ok(())
}

/// Validate the field references of one channel, which may be a single
/// channel object or an array of them, as `tooltip` allows.
fn validated_channel_fields(
    channel_spec: &Value,
    channel: &str,
    catalog: &FieldCatalog,
) -> Result<(), Failure> {
    if let Some(entries) = channel_spec.as_array() {
        for entry in entries {
            validated_channel_fields(entry, channel, catalog)?;
        }
        return Ok(());
    }
    let Some(field) = channel_spec.get("field") else {
        return Ok(());
    };
    let key = field
        .as_str()
        .ok_or_else(|| format!("plot spec's `{channel}` encoding has a non-string `field`"))?;
    if catalog.fields.iter().any(|field| field.key == key) {
        Ok(())
    } else {
        Err(format!("plot spec references unknown field: {key}").into())
    }
}

/// Validate the `color` and `detail` grouping channels against the catalog.
///
/// A grouping channel must bind a known dimension, or carry a constant
/// (`value`/`datum`) with no field so a layer can colour one series without a
/// dimension to group by.
fn validated_grouping(spec: &Value, catalog: &FieldCatalog) -> Result<(), Failure> {
    let Some(encoding) = spec.get("encoding") else {
        return Err(Failure::from("plot spec lacks an `encoding` object"));
    };
    for channel in GROUP_CHANNELS {
        if let Some(channel_spec) = encoding.get(channel) {
            let Some(key) = channel_spec.get("field").and_then(Value::as_str) else {
                continue;
            };
            let field = catalog
                .fields
                .iter()
                .find(|field| field.key == key)
                .ok_or_else(|| {
                    Failure::from(format!("plot spec references unknown field: {key}"))
                })?;
            if field.kind != FieldKind::Dimension {
                return Err(format!(
                    "plot spec groups by the measure `{}`; only dimensions split a series",
                    field.key
                )
                .into());
            }
        }
    }
    Ok(())
}

/// The channel's `field`, resolved against the catalog.
fn known_field<'c>(
    channel_spec: &Value,
    channel: &str,
    catalog: &'c FieldCatalog,
) -> Result<&'c Field, Failure> {
    let key = channel_spec
        .get("field")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("plot spec's `{channel}` encoding lacks a `field` string"))?;
    catalog
        .fields
        .iter()
        .find(|field| field.key == key)
        .ok_or_else(|| format!("plot spec references unknown field: {key}").into())
}

/// Validate every filter expression in the spec's `transform` array.
fn validated_filters(spec: &Value, catalog: &FieldCatalog) -> Result<(), Failure> {
    let Some(transform) = spec.get("transform") else {
        return Ok(());
    };
    let entries = transform
        .as_array()
        .ok_or_else(|| Failure::from("plot spec's `transform` must be an array"))?;
    for entry in entries {
        let expr = entry.get("filter").and_then(Value::as_str).ok_or_else(|| {
            Failure::from("plot spec has an unsupported transform; only `filter` is allowed")
        })?;
        validated_expression(expr, catalog)?;
    }
    Ok(())
}

/// Validate one filter expression: `&&`-separated clauses, each a comparison
/// chain over exactly one known field.
fn validated_expression(expr: &str, catalog: &FieldCatalog) -> Result<(), Failure> {
    let items = tokenized(expr)?;
    let mut start = 0;
    for (index, item) in items.iter().enumerate() {
        if matches!(item, Item::And) {
            validated_clause(&items[start..index], expr, catalog)?;
            start = index + 1;
        }
    }
    validated_clause(&items[start..], expr, catalog)
}

/// Validate one `&&` clause of a filter expression.
fn validated_clause(items: &[Item], expr: &str, catalog: &FieldCatalog) -> Result<(), Failure> {
    if items.is_empty() {
        return Err(format!("plot spec filter `{expr}` has an empty `&&` clause").into());
    }
    if items.len().is_multiple_of(2) {
        return Err(format!("plot spec filter `{expr}` is not a comparison chain").into());
    }
    let field = clause_field(items, expr, catalog)?;
    if items
        .iter()
        .any(|item| matches!(item, Item::Op(Operator::Eq | Operator::Ne)))
    {
        validated_equality(items, expr, field)
    } else {
        validated_range(items, expr, field)
    }
}

/// The single field a clause compares, which must exist in the catalog.
fn clause_field<'c>(
    items: &[Item],
    expr: &str,
    catalog: &'c FieldCatalog,
) -> Result<&'c Field, Failure> {
    let mut fields = items.iter().filter_map(|item| match item {
        Item::Field(key) => Some(*key),
        _ => None,
    });
    let Some(first) = fields.next() else {
        return Err(format!("plot spec filter `{expr}` compares no field").into());
    };
    if fields.any(|key| key != first) {
        return Err(
            format!("plot spec filter `{expr}` chains comparisons over different fields").into(),
        );
    }
    catalog
        .fields
        .iter()
        .find(|field| field.key == first)
        .ok_or_else(|| format!("plot spec references unknown field: {first}").into())
}

/// An equality clause `datum.field == 'value'` binds only a dimension.
fn validated_equality(items: &[Item], expr: &str, field: &Field) -> Result<(), Failure> {
    if items.len() != 3 {
        return Err(format!(
            "plot spec filter `{expr}` mixes equality with a range on `{}`",
            field.key
        )
        .into());
    }
    let literal = if matches!(items[0], Item::Field(_)) {
        &items[2]
    } else {
        &items[0]
    };
    if !matches!(literal, Item::Text) {
        return Err(format!(
            "plot spec filter `{expr}` compares the dimension `{}` to a non-text value",
            field.key
        )
        .into());
    }
    if field.kind != FieldKind::Dimension {
        return Err(format!(
            "plot spec applies an equality filter to the measure `{}`; equality filters only apply to dimensions",
            field.key
        )
        .into());
    }
    Ok(())
}

/// A range clause `low <= datum.field <= high` binds only a measure.
fn validated_range(items: &[Item], expr: &str, field: &Field) -> Result<(), Failure> {
    if field.kind != FieldKind::Measure {
        return Err(format!(
            "plot spec applies a range filter to the dimension `{}`; range filters only apply to measures",
            field.key
        )
        .into());
    }
    let operands_are_numbers = items
        .iter()
        .enumerate()
        .all(|(position, item)| position % 2 == 1 || matches!(item, Item::Field(_) | Item::Number));
    if !operands_are_numbers {
        return Err(format!(
            "plot spec filter `{expr}` compares the measure `{}` to a non-numeric value",
            field.key
        )
        .into());
    }
    Ok(())
}

/// One lexical item of a filter expression.
enum Item<'a> {
    /// A `datum.field` reference.
    Field(&'a str),
    /// A numeric literal, validated at tokenization.
    Number,
    /// A single-quoted text literal.
    Text,
    /// A comparison operator.
    Op(Operator),
    /// A logical `&&`.
    And,
}

/// A comparison operator in a filter expression.
enum Operator {
    Eq,
    Ne,
    Gt,
    Lt,
    Ge,
    Le,
}

/// Split a filter expression into fields, literals, operators, and `&&`.
fn tokenized(expr: &str) -> Result<Vec<Item<'_>>, Failure> {
    let mut items = Vec::new();
    let mut rest = expr;
    while let Some(ch) = rest.chars().next() {
        if ch.is_whitespace() {
            rest = &rest[ch.len_utf8()..];
        } else if let Some(tail) = rest.strip_prefix("datum.") {
            let len = tail
                .find(|c: char| !(c.is_alphanumeric() || c == '_'))
                .unwrap_or(tail.len());
            if len == 0 {
                return Err(
                    format!("plot spec filter `{expr}` has a bare `datum.` reference").into(),
                );
            }
            items.push(Item::Field(&tail[..len]));
            rest = &tail[len..];
        } else if ch == '\'' {
            let tail = &rest[1..];
            let len = tail.find('\'').ok_or_else(|| {
                format!("plot spec filter `{expr}` has an unterminated text literal")
            })?;
            items.push(Item::Text);
            rest = &tail[len + 1..];
        } else if ch.is_ascii_digit()
            || (ch == '-' && rest[1..].starts_with(|c: char| c.is_ascii_digit() || c == '.'))
        {
            let len = rest
                .find(|c: char| !(c.is_ascii_digit() || matches!(c, '-' | '+' | '.' | 'e' | 'E')))
                .unwrap_or(rest.len());
            rest[..len].parse::<f64>().map_err(|_| {
                format!(
                    "plot spec filter `{expr}` has a malformed number `{}`",
                    &rest[..len]
                )
            })?;
            items.push(Item::Number);
            rest = &rest[len..];
        } else {
            let (op, len) = operator(rest).ok_or_else(|| {
                format!("plot spec filter `{expr}` has an unexpected character `{ch}`")
            })?;
            items.push(op);
            rest = &rest[len..];
        }
    }
    Ok(items)
}

/// Decode a comparison operator or `&&` at the start of the remaining input.
fn operator(rest: &str) -> Option<(Item<'static>, usize)> {
    for (symbol, item) in [
        ("&&", Item::And),
        ("==", Item::Op(Operator::Eq)),
        ("!=", Item::Op(Operator::Ne)),
        (">=", Item::Op(Operator::Ge)),
        ("<=", Item::Op(Operator::Le)),
        (">", Item::Op(Operator::Gt)),
        ("<", Item::Op(Operator::Lt)),
    ] {
        if rest.starts_with(symbol) {
            return Some((item, symbol.len()));
        }
    }
    None
}

/// Bind one raw result row to a JSON object keyed by field key.
fn bound_row(row: &[String], catalog: &FieldCatalog) -> Result<Value, Failure> {
    if row.len() != catalog.fields.len() {
        return Err(format!(
            "result row has {} cells for {} fields",
            row.len(),
            catalog.fields.len()
        )
        .into());
    }
    let mut object = Map::with_capacity(row.len());
    for (cell, field) in row.iter().zip(&catalog.fields) {
        object.insert(field.key.clone(), bound_cell(cell, field)?);
    }
    Ok(Value::Object(object))
}

/// Bind one cell: measures become numbers or `null` gaps, dimensions text.
fn bound_cell(cell: &str, field: &Field) -> Result<Value, Failure> {
    match field.kind {
        FieldKind::Dimension => {
            if cell.is_empty() {
                return Err(
                    format!("result row leaves the dimension `{}` empty", field.key).into(),
                );
            }
            Ok(Value::String(cell.to_owned()))
        }
        FieldKind::Measure => match cell.trim() {
            "" | "NaN" => Ok(Value::Null),
            numeric => {
                let number = numeric.parse::<f64>().map_err(|_| {
                    format!(
                        "result row's measure `{}` is not a number: `{cell}`",
                        field.key
                    )
                })?;
                let number = serde_json::Number::from_f64(number).ok_or_else(|| {
                    format!(
                        "result row's measure `{}` is not a finite number: `{cell}`",
                        field.key
                    )
                })?;
                Ok(Value::Number(number))
            }
        },
    }
}

#[cfg(test)]
mod tests;
