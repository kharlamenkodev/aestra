//! The field catalog reconstructed from a result's self-describing header.
//!
//! The renderer-facing view of a result: every header cell becomes a bare
//! field key, its unit, and its kind. A bare key (`ue_id`,
//! `propagation_branch`) is a text **dimension** — filter/group only, never a
//! numeric axis; a `key [unit]` label (including the explicit `key [1]`) is a
//! numeric **measure**, plottable on an axis. A header that violates this
//! convention is rejected loudly, never guessed at. This module depends on
//! neither the renderer nor the numerical engine.

use crate::Failure;

/// One result field: its bare key, its unit when it carries one, and its kind.
#[derive(Debug)]
pub(crate) struct Field {
    /// The bare field key, with any `[unit]` suffix stripped.
    pub(crate) key: String,
    /// The bracketed unit, or `1` for a unitless measure; `None` for a dimension.
    pub(crate) unit: Option<String>,
    /// How the field may be used in a plot.
    pub(crate) kind: FieldKind,
}

/// A field's plotting role: text dimensions filter and group, numeric
/// measures plot on axes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum FieldKind {
    /// A bare text key: filter/group only, never a numeric axis.
    Dimension,
    /// A `key [unit]` label: numeric, plottable on an axis.
    Measure,
}

/// The ordered fields of one result, reconstructed from its unit-bearing header.
#[derive(Debug)]
pub(crate) struct FieldCatalog {
    /// One field per header cell, in header order.
    pub(crate) fields: Vec<Field>,
}

/// Reconstruct the field catalog from a result's unit-bearing header cells.
///
/// Every cell follows the writer's self-describing convention: a bare key for
/// a text dimension, or `key [unit]` (the explicit `key [1]` included) for a
/// numeric measure. Cells that deviate — a bare numeric-looking key, a
/// malformed or empty unit bracket, an invalid key, or a repeated key — are
/// rejected with a specific error rather than reinterpreted.
pub(crate) fn field_catalog(header: &[String]) -> Result<FieldCatalog, Failure> {
    let mut fields = Vec::with_capacity(header.len());
    let mut keys = Vec::with_capacity(header.len());
    for cell in header {
        let field = parse(cell)?;
        if keys.contains(&field.key) {
            return Err(format!("result header repeats the field key: {}", field.key).into());
        }
        keys.push(field.key.clone());
        fields.push(field);
    }
    Ok(FieldCatalog { fields })
}

/// Map every unit-bearing header cell to its bare field key, the header row
/// of the field-key data binding the renderer consumes.
///
/// Shares the header's loud rejection rules with [`field_catalog`], so the
/// binding never maps an invalid header to guessed keys.
pub(crate) fn field_keys(header: &[String]) -> Result<Vec<String>, Failure> {
    let mut bound = Vec::with_capacity(header.len());
    for cell in header {
        let key = parse(cell)?.key;
        if bound.contains(&key) {
            return Err(format!("result header repeats the field key: {key}").into());
        }
        bound.push(key);
    }
    Ok(bound)
}

/// Decode one header cell into its key, unit, and kind.
fn parse(cell: &str) -> Result<Field, Failure> {
    match cell.find('[') {
        Some(open) => labeled(cell, open),
        None => bare(cell),
    }
}

/// Decode a `key [unit]` label into a numeric measure.
fn labeled(cell: &str, open: usize) -> Result<Field, Failure> {
    if !cell.ends_with(']') || cell[open + 1..cell.len() - 1].contains('[') {
        return Err(format!("result header cell `{cell}` has malformed unit brackets").into());
    }
    let unit = &cell[open + 1..cell.len() - 1];
    let key = cell[..open].strip_suffix(' ').ok_or_else(|| {
        format!("result header cell `{cell}` lacks the space before its unit bracket")
    })?;
    checked_key(key, cell)?;
    let unit = unit.trim();
    if unit.is_empty() {
        return Err(format!("result header cell `{cell}` carries an empty unit").into());
    }
    Ok(Field {
        key: key.to_owned(),
        unit: Some(unit.to_owned()),
        kind: FieldKind::Measure,
    })
}

/// Decode a bare key into a text dimension.
fn bare(cell: &str) -> Result<Field, Failure> {
    if cell.parse::<f64>().is_ok() {
        return Err(format!(
            "result header cell `{cell}` is a bare numeric-looking key, not a self-describing label"
        )
        .into());
    }
    checked_key(cell, cell)?;
    Ok(Field {
        key: cell.to_owned(),
        unit: None,
        kind: FieldKind::Dimension,
    })
}

/// Reject any key that is empty, padded, whitespace-bearing, or bracketed.
fn checked_key(key: &str, cell: &str) -> Result<(), Failure> {
    if key.is_empty() {
        return Err(format!("result header cell `{cell}` has an empty field key").into());
    }
    if key != key.trim() || key.contains(char::is_whitespace) || key.contains(['[', ']']) {
        return Err(format!("result header cell `{cell}` is not a valid bare field key").into());
    }
    Ok(())
}

#[cfg(test)]
mod tests;
