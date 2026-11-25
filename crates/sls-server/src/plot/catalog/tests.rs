use super::{FieldKind, field_catalog, field_keys};

fn header(cells: &[&str]) -> Vec<String> {
    cells.iter().map(|cell| (*cell).to_owned()).collect()
}

#[test]
fn strips_unit_suffix_from_measure() {
    let catalog = field_catalog(&header(&["distance [m]"])).expect("a self-describing header");
    let field = &catalog.fields[0];
    assert_eq!(
        (field.key.as_str(), field.unit.as_deref(), field.kind),
        ("distance", Some("m"), FieldKind::Measure),
        "a `key [unit]` cell must decode to its bare key, its unit, and the measure kind"
    );
}

#[test]
fn classifies_bare_key_as_dimension() {
    let catalog = field_catalog(&header(&["ue_id"])).expect("a self-describing header");
    let field = &catalog.fields[0];
    assert_eq!(
        (field.key.as_str(), field.unit.as_deref(), field.kind),
        ("ue_id", None, FieldKind::Dimension),
        "a bare key must decode to itself, no unit, and the dimension kind"
    );
}

#[test]
fn treats_explicit_unity_unit_as_measure() {
    let catalog = field_catalog(&header(&["gain [1]"])).expect("a self-describing header");
    let field = &catalog.fields[0];
    assert_eq!(
        (field.key.as_str(), field.unit.as_deref(), field.kind),
        ("gain", Some("1"), FieldKind::Measure),
        "an explicit `[1]` unit must stay a numeric measure, not collapse to a bare key"
    );
}

#[test]
fn maps_unit_bearing_header_to_bare_keys() {
    assert_eq!(
        field_keys(&header(&["tick", "ue_id", "distance [m]"])).expect("a self-describing header"),
        vec!["tick", "ue_id", "distance"],
        "the data binding must strip every unit suffix and keep header order"
    );
}

#[test]
fn rejects_numeric_looking_bare_key() {
    assert_eq!(
        field_catalog(&header(&["42"]))
            .expect_err("a bare numeric-looking key must not become a dimension")
            .to_string(),
        "result header cell `42` is a bare numeric-looking key, not a self-describing label",
        "a numeric-looking bare key must be rejected, not classified"
    );
}

#[test]
fn rejects_empty_unit_bracket() {
    assert_eq!(
        field_catalog(&header(&["distance []"]))
            .expect_err("an empty unit bracket must not become a unitless measure")
            .to_string(),
        "result header cell `distance []` carries an empty unit",
        "an empty unit bracket must be rejected loudly"
    );
}

#[test]
fn rejects_unclosed_unit_bracket() {
    assert_eq!(
        field_catalog(&header(&["distance [m"]))
            .expect_err("an unclosed unit bracket must not be guessed at")
            .to_string(),
        "result header cell `distance [m` has malformed unit brackets",
        "an unclosed unit bracket must be rejected loudly"
    );
}

#[test]
fn rejects_key_without_space_before_bracket() {
    assert_eq!(
        field_catalog(&header(&["distance[m]"]))
            .expect_err("a bracket without the separating space is not the convention")
            .to_string(),
        "result header cell `distance[m]` lacks the space before its unit bracket",
        "a missing space before the unit bracket must be rejected loudly"
    );
}

#[test]
fn rejects_empty_header_cell() {
    assert_eq!(
        field_catalog(&header(&[""]))
            .expect_err("an empty header cell must not become an empty dimension")
            .to_string(),
        "result header cell `` has an empty field key",
        "an empty header cell must be rejected loudly"
    );
}

#[test]
fn rejects_repeated_field_key() {
    assert_eq!(
        field_catalog(&header(&["distance [m]", "distance [km]"]))
            .expect_err("two cells binding one field key must not merge silently")
            .to_string(),
        "result header repeats the field key: distance",
        "a repeated field key must be rejected loudly"
    );
}

#[test]
fn rejects_repeated_field_key_in_the_binding() {
    assert_eq!(
        field_keys(&header(&["distance [m]", "distance [km]"]))
            .expect_err("the binding must not alias two columns to one field key")
            .to_string(),
        "result header repeats the field key: distance",
        "a repeated field key must be rejected by the data binding as loudly as by the catalog"
    );
}

#[test]
fn rejects_invalid_cell_in_the_binding() {
    assert_eq!(
        field_keys(&header(&["42"]))
            .expect_err("the binding must reject an invalid cell as loudly as the catalog")
            .to_string(),
        "result header cell `42` is a bare numeric-looking key, not a self-describing label",
        "an invalid header cell must be rejected by the data binding as loudly as by the catalog"
    );
}

#[test]
fn rejects_padded_key_in_label() {
    assert_eq!(
        field_catalog(&header(&["distance  [m]"]))
            .expect_err("a padded key is not a valid bare key")
            .to_string(),
        "result header cell `distance  [m]` is not a valid bare field key",
        "a padded key must be rejected loudly"
    );
}
