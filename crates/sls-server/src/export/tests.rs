use super::{
    Column, ConfigurationHash, Csv, CsvEncoding, Fingerprinting, Flattened, Recording, Rows,
    Selecting,
};
use crate::Failure;
use serde_json::{Value, json};

struct FlattenFixture {
    configuration: Value,
    result: Value,
}
impl FlattenFixture {
    fn new(configuration: Value, result: Value) -> Self {
        Self {
            configuration,
            result,
        }
    }
    fn columns(&self) -> Result<Value, Failure> {
        let selection = Flattened::new(&self.configuration, &self.result).selection()?;
        Ok(serde_json::to_value(selection.columns()?)?)
    }
    fn entries(&self) -> Result<Value, Failure> {
        let selection = Flattened::new(&self.configuration, &self.result).selection()?;
        Ok(Value::Array(
            selection
                .columns()?
                .into_iter()
                .map(|column| {
                    Ok(json!([
                        column.key,
                        column.unit,
                        serde_json::to_value(column.kind)?
                    ]))
                })
                .collect::<Result<Vec<_>, Failure>>()?,
        ))
    }
    fn phase_keys(&self) -> Result<Value, Failure> {
        let selection = Flattened::new(&self.configuration, &self.result).selection()?;
        Ok(Value::Array(
            selection
                .columns()?
                .into_iter()
                .filter(|column| column.key.starts_with("direct_path_phases_rad_"))
                .map(|column| Value::String(column.key))
                .collect(),
        ))
    }
    fn records(&self) -> Result<Value, Failure> {
        let selection = Flattened::new(&self.configuration, &self.result).selection()?;
        selection.rows()?.records()
    }
    fn csv(&self) -> Result<String, Failure> {
        let selection = Flattened::new(&self.configuration, &self.result).selection()?;
        let columns = selection.columns()?;
        let rows = selection.rows()?;
        Ok(String::from_utf8(Csv::new(columns).encode(&rows)?)?)
    }
    fn indexes(&self) -> Result<Value, Failure> {
        let records = self.records()?;
        Ok(Value::Array(
            records
                .as_array()
                .ok_or("flattened records missing")?
                .iter()
                .map(|record| record["index"].clone())
                .collect(),
        ))
    }
}

struct ListsTheElementColumnsInExportOrderCase;
impl ListsTheElementColumnsInExportOrderCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        (json!(FlattenFixture::new( serde_json::from_str::<Value>(r#"{"kind":"antenna.element.evaluate"}"#).expect("decode independent JSON reference"), serde_json::from_str::<Value>(r#"{"gain_dbi":2.0,"zenith_deg":122.5,"azimuth_deg":32.5}"#).expect("decode independent JSON reference"), ) .columns() .expect("observe element export columns")), json!(serde_json::from_str::<Value>(r#"[{"key":"gain_dbi","unit":"dBi","kind":"number"},{"key":"zenith_deg","unit":"deg","kind":"number"},{"key":"azimuth_deg","unit":"deg","kind":"number"}]"#).expect("decode independent JSON reference")))
    }
}

#[test]
fn lists_the_element_columns_in_export_order() {
    let (observed, expected) = ListsTheElementColumnsInExportOrderCase.observation();
    assert_eq!(
        observed, expected,
        "element exports must expose gain and local angles in the documented order and units"
    );
}

struct ListsTheEndpointColumnsInExportOrderCase;
impl ListsTheEndpointColumnsInExportOrderCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        (json!(FlattenFixture::new( serde_json::from_str::<Value>(r#"{"kind":"antenna.endpoints.evaluate"}"#).expect("decode independent JSON reference"), serde_json::from_str::<Value>(r#"{"gnb":{"zenith_deg":90.0,"azimuth_deg":-32.5,"gain_dbi":5.0},"ue":{"zenith_deg":90.0,"azimuth_deg":0.0,"gain_dbi":8.0},"global_direction":{"zenith_deg":90.0,"azimuth_deg":0.0},"gnb_global_look_direction":{"zenith_deg":90.0,"azimuth_deg":0.0},"ue_global_look_direction":{"zenith_deg":90.0,"azimuth_deg":-180.0}}"#).expect("decode independent JSON reference"), ) .columns() .expect("observe endpoint export columns")), json!(serde_json::from_str::<Value>(r#"[{"key":"gnb_zenith_deg","unit":"deg","kind":"number"},{"key":"gnb_azimuth_deg","unit":"deg","kind":"number"},{"key":"gnb_gain_dbi","unit":"dBi","kind":"number"},{"key":"ue_zenith_deg","unit":"deg","kind":"number"},{"key":"ue_azimuth_deg","unit":"deg","kind":"number"},{"key":"ue_gain_dbi","unit":"dBi","kind":"number"},{"key":"global_direction_zenith_deg","unit":"deg","kind":"number"},{"key":"global_direction_azimuth_deg","unit":"deg","kind":"number"},{"key":"gnb_global_look_direction_zenith_deg","unit":"deg","kind":"number"},{"key":"gnb_global_look_direction_azimuth_deg","unit":"deg","kind":"number"},{"key":"ue_global_look_direction_zenith_deg","unit":"deg","kind":"number"},{"key":"ue_global_look_direction_azimuth_deg","unit":"deg","kind":"number"}]"#).expect("decode independent JSON reference")))
    }
}

#[test]
fn lists_the_endpoint_columns_in_export_order() {
    let (observed, expected) = ListsTheEndpointColumnsInExportOrderCase.observation();
    assert_eq!(
        observed, expected,
        "endpoint exports must flatten both endpoints and every global direction"
    );
}

struct SizesTheArrayPhaseColumnsFromTheResolvedPanelsCase;
impl SizesTheArrayPhaseColumnsFromTheResolvedPanelsCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        (json!(FlattenFixture::new( serde_json::from_str::<Value>(r#"{"kind":"antenna.array.evaluate","gnb":{"panel":{"rows":2,"columns":2}},"ue":{"panel":{"rows":1,"columns":2}}}"#).expect("decode independent JSON reference"), serde_json::from_str::<Value>(r#"{"direct_path_phases_rad":[[0.1,0.2,0.3,0.4],[0.5,0.6,0.7,0.8]]}"#).expect("decode independent JSON reference"), ) .phase_keys() .expect("size phase columns from resolved panels")), json!(serde_json::from_str::<Value>(r#"["direct_path_phases_rad_0_0","direct_path_phases_rad_0_1","direct_path_phases_rad_0_2","direct_path_phases_rad_0_3","direct_path_phases_rad_1_0","direct_path_phases_rad_1_1","direct_path_phases_rad_1_2","direct_path_phases_rad_1_3"]"#).expect("decode independent JSON reference")))
    }
}

#[test]
fn sizes_the_array_phase_columns_from_the_resolved_panels() {
    let (observed, expected) = SizesTheArrayPhaseColumnsFromTheResolvedPanelsCase.observation();
    assert_eq!(
        observed, expected,
        "phase columns must follow the resolved UE-by-gNodeB element counts, columns fastest"
    );
}

struct ListsTheArrayColumnsInExportOrderCase;
impl ListsTheArrayColumnsInExportOrderCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        (json!(FlattenFixture::new( serde_json::from_str::<Value>(r#"{"kind":"antenna.array.evaluate","gnb":{"panel":{"rows":1,"columns":1}},"ue":{"panel":{"rows":1,"columns":1}}}"#).expect("decode independent JSON reference"), serde_json::from_str::<Value>(r#"{"direct_path_phases_rad":[[0.0]]}"#).expect("decode independent JSON reference"), ) .entries() .expect("observe array export columns")), json!(serde_json::from_str::<Value>(r#"[["gnb_element_zenith_deg","deg","number"],["gnb_element_azimuth_deg","deg","number"],["gnb_element_gain_dbi","dBi","number"],["gnb_array_factor_real","1","number"],["gnb_array_factor_imaginary","1","number"],["gnb_array_power_gain","1","number"],["ue_element_zenith_deg","deg","number"],["ue_element_azimuth_deg","deg","number"],["ue_element_gain_dbi","dBi","number"],["ue_array_factor_real","1","number"],["ue_array_factor_imaginary","1","number"],["ue_array_power_gain","1","number"],["wavelength_m","m","number"],["gnb_spacing_m_horizontal","m","number"],["gnb_spacing_m_vertical","m","number"],["ue_spacing_m_horizontal","m","number"],["ue_spacing_m_vertical","m","number"],["coefficient_real","1","number"],["coefficient_imaginary","1","number"],["direct_path_phases_rad_0_0","rad","number"]]"#).expect("decode independent JSON reference")))
    }
}

#[test]
fn lists_the_array_columns_in_export_order() {
    let (observed, expected) = ListsTheArrayColumnsInExportOrderCase.observation();
    assert_eq!(
        observed, expected,
        "array exports must flatten both endpoints, physical spacing, coefficient and phases"
    );
}

struct ListsTheDistanceColumnsBeforeTheBudgetValuesCase;
impl ListsTheDistanceColumnsBeforeTheBudgetValuesCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        (json!(FlattenFixture::new(serde_json::from_str::<Value>(r#"{"kind":"link.uma-los.sweep"}"#).expect("decode independent JSON reference"), serde_json::from_str::<Value>(r#"{"rows":[]}"#).expect("decode independent JSON reference"),) .entries() .expect("observe distance export columns")), json!(serde_json::from_str::<Value>(r#"[["index","1","number"],["sample_distance_m","m","number"],["gnb_position_m_x","m","number"],["gnb_position_m_y","m","number"],["gnb_position_m_z","m","number"],["ue_position_m_x","m","number"],["ue_position_m_y","m","number"],["ue_position_m_z","m","number"],["global_direction_zenith_deg","deg","number"],["global_direction_azimuth_deg","deg","number"],["gnb_zenith_deg","deg","number"],["gnb_azimuth_deg","deg","number"],["ue_zenith_deg","deg","number"],["ue_azimuth_deg","deg","number"],["gnb_element_gain_dbi","dBi","number"],["gnb_array_power_gain_linear","1","number"],["gnb_total_gain_dbi","dBi","number"],["ue_element_gain_dbi","dBi","number"],["ue_array_power_gain_linear","1","number"],["ue_total_gain_dbi","dBi","number"],["propagation_path_loss_db","dB","number"],["propagation_horizontal_distance_m","m","number"],["propagation_spatial_distance_m","m","number"],["propagation_breakpoint_m","m","number"],["propagation_branch","","string"],["received_signal_w","W","number"],["received_signal_dbm","dBm","number"],["noise_w","W","number"],["noise_dbm","dBm","number"],["snr_db","dB","number"],["signal_integration_bandwidth_hz","Hz","number"],["noise_equivalent_bandwidth_hz","Hz","number"]]"#).expect("decode independent JSON reference")))
    }
}

#[test]
fn lists_the_distance_columns_before_the_budget_values() {
    let (observed, expected) = ListsTheDistanceColumnsBeforeTheBudgetValuesCase.observation();
    assert_eq!(
        observed, expected,
        "distance exports must keep geometry, local angles and every budget field in order"
    );
}

struct ListsTheLosColumnsWithTheBranchTextCellCase;
impl ListsTheLosColumnsWithTheBranchTextCellCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        (json!(FlattenFixture::new( serde_json::from_str::<Value>(r#"{"kind":"propagation.uma-los.evaluate"}"#).expect("decode independent JSON reference"), serde_json::from_str::<Value>(r#"{"path_loss_db":74.62859463890854,"horizontal_distance_m":35.0,"spatial_distance_m":35.01124998572009,"breakpoint_m":330.0,"branch":"pl1"}"#).expect("decode independent JSON reference"), ) .columns() .expect("observe LOS export columns")), json!(serde_json::from_str::<Value>(r#"[{"key":"path_loss_db","unit":"dB","kind":"number"},{"key":"horizontal_distance_m","unit":"m","kind":"number"},{"key":"spatial_distance_m","unit":"m","kind":"number"},{"key":"breakpoint_m","unit":"m","kind":"number"},{"key":"branch","unit":"","kind":"string"}]"#).expect("decode independent JSON reference")))
    }
}

#[test]
fn lists_the_los_columns_with_the_branch_text_cell() {
    let (observed, expected) = ListsTheLosColumnsWithTheBranchTextCellCase.observation();
    assert_eq!(
        observed, expected,
        "LOS exports must keep attenuation and geometry units with the textual branch"
    );
}

struct ListsTheBudgetColumnsWithoutMetadataConventionsCase;
impl ListsTheBudgetColumnsWithoutMetadataConventionsCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        (json!(FlattenFixture::new( serde_json::from_str::<Value>(r#"{"kind":"link.uma-los.evaluate"}"#).expect("decode independent JSON reference"), serde_json::from_str::<Value>(r#"{"gnb":{},"ue":{},"propagation":{}}"#).expect("decode independent JSON reference"), ) .columns() .expect("observe budget export columns")), json!(serde_json::from_str::<Value>(r#"[{"key":"gnb_element_gain_dbi","unit":"dBi","kind":"number"},{"key":"gnb_array_power_gain_linear","unit":"1","kind":"number"},{"key":"gnb_total_gain_dbi","unit":"dBi","kind":"number"},{"key":"ue_element_gain_dbi","unit":"dBi","kind":"number"},{"key":"ue_array_power_gain_linear","unit":"1","kind":"number"},{"key":"ue_total_gain_dbi","unit":"dBi","kind":"number"},{"key":"propagation_path_loss_db","unit":"dB","kind":"number"},{"key":"propagation_horizontal_distance_m","unit":"m","kind":"number"},{"key":"propagation_spatial_distance_m","unit":"m","kind":"number"},{"key":"propagation_breakpoint_m","unit":"m","kind":"number"},{"key":"propagation_branch","unit":"","kind":"string"},{"key":"received_signal_w","unit":"W","kind":"number"},{"key":"received_signal_dbm","unit":"dBm","kind":"number"},{"key":"noise_w","unit":"W","kind":"number"},{"key":"noise_dbm","unit":"dBm","kind":"number"},{"key":"snr_db","unit":"dB","kind":"number"},{"key":"signal_integration_bandwidth_hz","unit":"Hz","kind":"number"},{"key":"noise_equivalent_bandwidth_hz","unit":"Hz","kind":"number"}]"#).expect("decode independent JSON reference")))
    }
}

#[test]
fn lists_the_budget_columns_without_metadata_conventions() {
    let (observed, expected) = ListsTheBudgetColumnsWithoutMetadataConventionsCase.observation();
    assert_eq!(
        observed, expected,
        "budget exports must keep each numerical budget column and leave convention metadata to the manifest"
    );
}

struct QuotedCsv {
    value: &'static str,
}
impl QuotedCsv {
    fn text(&self) -> Result<String, Failure> {
        let columns = vec![Column::string("branch")];
        let rows = Rows::new(columns.clone(), vec![vec![json!(self.value)]]);
        Ok(String::from_utf8(Csv::new(columns).encode(&rows)?)?)
    }
}

struct QuotesCsvFieldsContainingCommasQuotesAndLineBreaksCase;
impl QuotesCsvFieldsContainingCommasQuotesAndLineBreaksCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        (
            json!(
                QuotedCsv {
                    value: "pl1, \"quoted\"\nnext"
                }
                .text()
                .expect("encode RFC 4180 text")
            ),
            json!("branch\r\n\"pl1, \"\"quoted\"\"\nnext\"\r\n"),
        )
    }
}

#[test]
fn quotes_csv_fields_containing_commas_quotes_and_line_breaks() {
    let (observed, expected) = QuotesCsvFieldsContainingCommasQuotesAndLineBreaksCase.observation();
    assert_eq!(
        observed, expected,
        "CSV text with commas, quotes or line breaks must be quoted with doubled quotes"
    );
}

struct NumberCell {
    value: f64,
}
impl NumberCell {
    fn text(&self) -> Result<String, Failure> {
        let columns = vec![Column::number("value", "1")];
        let rows = Rows::new(columns.clone(), vec![vec![json!(self.value)]]);
        let encoded = String::from_utf8(Csv::new(columns).encode(&rows)?)?;
        Ok(encoded
            .split("\r\n")
            .nth(1)
            .ok_or("CSV data row missing")?
            .to_owned())
    }
}

struct RoundTripsABinary64CsvCellCase;
impl RoundTripsABinary64CsvCellCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        (
            json!(
                NumberCell {
                    value: std::f64::consts::PI
                }
                .text()
                .expect("encode and read a CSV cell")
                .parse::<f64>()
                .expect("CSV cell must be a decimal number")
                .to_bits()
            ),
            json!(std::f64::consts::PI.to_bits()),
        )
    }
}

#[test]
fn round_trips_a_binary64_csv_cell() {
    let (observed, expected) = RoundTripsABinary64CsvCellCase.observation();
    assert_eq!(
        observed, expected,
        "CSV numbers must use the shortest decimal that round-trips to the same binary64"
    );
}

struct ConfigurationFixture {
    configuration: Value,
}
impl ConfigurationFixture {
    fn digest(&self) -> Result<String, Failure> {
        ConfigurationHash::new(&self.configuration).sha256()
    }
}

struct FingerprintsTheSortedKeyConfigurationSerializationCase;
impl FingerprintsTheSortedKeyConfigurationSerializationCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        (
            json!(
                ConfigurationFixture {
                    configuration: serde_json::from_str::<Value>(r#"{"b":2,"a":1}"#)
                        .expect("decode independent JSON reference")
                }
                .digest()
                .expect("fingerprint a resolved configuration")
            ),
            json!("43258cff783fe7036d8a43033f830adfc60ec037382473548ac742b888292777"),
        )
    }
}

#[test]
fn fingerprints_the_sorted_key_configuration_serialization() {
    let (observed, expected) = FingerprintsTheSortedKeyConfigurationSerializationCase.observation();
    assert_eq!(
        observed, expected,
        "the configuration hash must use the sorted-key JSON bytes"
    );
}

struct ChangesTheConfigurationHashWhenAResolvedInputChangesCase;
impl ChangesTheConfigurationHashWhenAResolvedInputChangesCase {
    fn observation(&self) -> (String, String) {
        let original = ConfigurationFixture {
            configuration: serde_json::from_str::<Value>(r#"{"a":1,"b":2}"#)
                .expect("decode independent JSON reference"),
        }
        .digest()
        .expect("fingerprint the original configuration");
        let changed = ConfigurationFixture {
            configuration: serde_json::from_str::<Value>(r#"{"a":1,"b":3}"#)
                .expect("decode independent JSON reference"),
        }
        .digest()
        .expect("fingerprint the changed configuration");
        (original, changed)
    }
}

#[test]
fn changes_the_configuration_hash_when_a_resolved_input_changes() {
    let (original, changed) =
        ChangesTheConfigurationHashWhenAResolvedInputChangesCase.observation();
    assert_eq!(
        (original.as_str(), changed.as_str()),
        (
            "43258cff783fe7036d8a43033f830adfc60ec037382473548ac742b888292777",
            "f9c6777fb86597920de313c707c2c0aa7b059e208a66e1f56f7a2b548e11453d"
        ),
        "each resolved input must produce its independent sorted-key fingerprint"
    );
}

struct FlattensTheEndpointObservationCase;
impl FlattensTheEndpointObservationCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        (json!(FlattenFixture::new( serde_json::from_str::<Value>(r#"{"kind":"antenna.endpoints.evaluate"}"#).expect("decode independent JSON reference"), serde_json::from_str::<Value>(r#"{"gnb":{"zenith_deg":90,"azimuth_deg":-32.5,"gain_dbi":5},"ue":{"zenith_deg":90,"azimuth_deg":0,"gain_dbi":8},"global_direction":{"zenith_deg":90,"azimuth_deg":0},"gnb_global_look_direction":{"zenith_deg":90,"azimuth_deg":0},"ue_global_look_direction":{"zenith_deg":90,"azimuth_deg":-180}}"#).expect("decode independent JSON reference"), ) .records() .expect("flatten endpoint observation")), json!(serde_json::from_str::<Value>(r#"[{"gnb_zenith_deg":90,"gnb_azimuth_deg":-32.5,"gnb_gain_dbi":5,"ue_zenith_deg":90,"ue_azimuth_deg":0,"ue_gain_dbi":8,"global_direction_zenith_deg":90,"global_direction_azimuth_deg":0,"gnb_global_look_direction_zenith_deg":90,"gnb_global_look_direction_azimuth_deg":0,"ue_global_look_direction_zenith_deg":90,"ue_global_look_direction_azimuth_deg":-180}]"#).expect("decode independent JSON reference")))
    }
}

#[test]
fn flattens_the_endpoint_observation() {
    let (observed, expected) = FlattensTheEndpointObservationCase.observation();
    assert_eq!(
        observed, expected,
        "endpoint rows must map both local responses and every global direction"
    );
}

struct FlattensTheArrayObservationCase;
impl FlattensTheArrayObservationCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        let endpoint = serde_json::from_str::<Value>(r#"{"element":{"zenith_deg":90,"azimuth_deg":0,"gain_dbi":8},"array_factor":{"real":1,"imaginary":0},"array_power_gain":1}"#).expect("decode independent JSON reference");
        (json!(FlattenFixture::new( serde_json::from_str::<Value>(r#"{"kind":"antenna.array.evaluate","gnb":{"panel":{"rows":1,"columns":1}},"ue":{"panel":{"rows":1,"columns":1}}}"#).expect("decode independent JSON reference"), json!({"gnb":endpoint,"ue":endpoint,"wavelength_m":0.5, "gnb_spacing_m":{"horizontal":0.25,"vertical":0.25}, "ue_spacing_m":{"horizontal":0.25,"vertical":0.25}, "direct_path_phases_rad":[[0.125]],"coefficient":{"real":1,"imaginary":0}}), ) .records() .expect("flatten array observation")), json!(serde_json::from_str::<Value>(r#"[{"gnb_element_zenith_deg":90,"gnb_element_azimuth_deg":0,"gnb_element_gain_dbi":8,"gnb_array_factor_real":1,"gnb_array_factor_imaginary":0,"gnb_array_power_gain":1,"ue_element_zenith_deg":90,"ue_element_azimuth_deg":0,"ue_element_gain_dbi":8,"ue_array_factor_real":1,"ue_array_factor_imaginary":0,"ue_array_power_gain":1,"wavelength_m":0.5,"gnb_spacing_m_horizontal":0.25,"gnb_spacing_m_vertical":0.25,"ue_spacing_m_horizontal":0.25,"ue_spacing_m_vertical":0.25,"coefficient_real":1,"coefficient_imaginary":0,"direct_path_phases_rad_0_0":0.125}]"#).expect("decode independent JSON reference")))
    }
}

#[test]
fn flattens_the_array_observation() {
    let (observed, expected) = FlattensTheArrayObservationCase.observation();
    assert_eq!(
        observed, expected,
        "array rows must retain element, factor, spacing, coefficient and phase values"
    );
}

struct FlattensTheLosObservationCase;
impl FlattensTheLosObservationCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        (json!(FlattenFixture::new( serde_json::from_str::<Value>(r#"{"kind":"propagation.uma-los.evaluate"}"#).expect("decode independent JSON reference"), serde_json::from_str::<Value>(r#"{"path_loss_db":74.5,"horizontal_distance_m":35.0,"spatial_distance_m":35.01,"breakpoint_m":330.0,"branch":"pl1"}"#).expect("decode independent JSON reference"), ) .records() .expect("flatten LOS observation")), json!(serde_json::from_str::<Value>(r#"[{"path_loss_db":74.5,"horizontal_distance_m":35.0,"spatial_distance_m":35.01,"breakpoint_m":330.0,"branch":"pl1"}]"#).expect("decode independent JSON reference")))
    }
}

#[test]
fn flattens_the_los_observation() {
    let (observed, expected) = FlattensTheLosObservationCase.observation();
    assert_eq!(
        observed, expected,
        "LOS rows must retain loss, distances, breakpoint and branch"
    );
}

struct FlattensTheBudgetObservationCase;
impl FlattensTheBudgetObservationCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        let endpoint = serde_json::from_str::<Value>(
            r#"{"element_gain_dbi":8,"array_power_gain_linear":1,"total_gain_dbi":8}"#,
        )
        .expect("decode independent JSON reference");
        (json!(FlattenFixture::new( serde_json::from_str::<Value>(r#"{"kind":"link.uma-los.evaluate"}"#).expect("decode independent JSON reference"), json!({"gnb":endpoint,"ue":endpoint, "propagation":{"path_loss_db":74.5,"horizontal_distance_m":35.0,"spatial_distance_m":35.01,"breakpoint_m":330.0,"branch":"pl1"}, "received_signal_w":0.001,"received_signal_dbm":0.0,"noise_w":0.0000001, "noise_dbm":-70.0,"snr_db":60.0,"signal_integration_bandwidth_hz":20000000.0, "noise_equivalent_bandwidth_hz":20000000.0}), ) .records() .expect("flatten budget observation")), json!(serde_json::from_str::<Value>(r#"[{"gnb_element_gain_dbi":8,"gnb_array_power_gain_linear":1,"gnb_total_gain_dbi":8,"ue_element_gain_dbi":8,"ue_array_power_gain_linear":1,"ue_total_gain_dbi":8,"propagation_path_loss_db":74.5,"propagation_horizontal_distance_m":35.0,"propagation_spatial_distance_m":35.01,"propagation_breakpoint_m":330.0,"propagation_branch":"pl1","received_signal_w":0.001,"received_signal_dbm":0.0,"noise_w":1e-07,"noise_dbm":-70.0,"snr_db":60.0,"signal_integration_bandwidth_hz":20000000.0,"noise_equivalent_bandwidth_hz":20000000.0}]"#).expect("decode independent JSON reference")))
    }
}

#[test]
fn flattens_the_budget_observation() {
    let (observed, expected) = FlattensTheBudgetObservationCase.observation();
    assert_eq!(
        observed, expected,
        "budget rows must retain every numerical budget field and the branch"
    );
}

struct FlattensTheDistanceObservationCase;
impl FlattensTheDistanceObservationCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        let endpoint = serde_json::from_str::<Value>(r#"{"element_gain_dbi":8,"array_power_gain_linear":1,"total_gain_dbi":8,"zenith_deg":90,"azimuth_deg":0}"#).expect("decode independent JSON reference");
        (json!(FlattenFixture::new( serde_json::from_str::<Value>(r#"{"kind":"link.uma-los.sweep"}"#).expect("decode independent JSON reference"), json!({"rows":[{"index":0,"sample_distance_m":35.0, "gnb_position_m":[0,0,25],"ue_position_m":[35,0,1.5], "global_direction":{"zenith_deg":90,"azimuth_deg":0}, "gnb":endpoint,"ue":endpoint, "propagation":{"path_loss_db":74.5,"horizontal_distance_m":35.0,"spatial_distance_m":35.01,"breakpoint_m":330.0,"branch":"pl1"}, "received_signal_w":0.001,"received_signal_dbm":0.0,"noise_w":0.0000001, "noise_dbm":-70.0,"snr_db":60.0,"signal_integration_bandwidth_hz":20000000.0, "noise_equivalent_bandwidth_hz":20000000.0}]}), ) .records() .expect("flatten distance observation")), json!(serde_json::from_str::<Value>(r#"[{"index":0,"sample_distance_m":35.0,"gnb_position_m_x":0,"gnb_position_m_y":0,"gnb_position_m_z":25,"ue_position_m_x":35,"ue_position_m_y":0,"ue_position_m_z":1.5,"global_direction_zenith_deg":90,"global_direction_azimuth_deg":0,"gnb_zenith_deg":90,"gnb_azimuth_deg":0,"ue_zenith_deg":90,"ue_azimuth_deg":0,"gnb_element_gain_dbi":8,"gnb_array_power_gain_linear":1,"gnb_total_gain_dbi":8,"ue_element_gain_dbi":8,"ue_array_power_gain_linear":1,"ue_total_gain_dbi":8,"propagation_path_loss_db":74.5,"propagation_horizontal_distance_m":35.0,"propagation_spatial_distance_m":35.01,"propagation_breakpoint_m":330.0,"propagation_branch":"pl1","received_signal_w":0.001,"received_signal_dbm":0.0,"noise_w":1e-07,"noise_dbm":-70.0,"snr_db":60.0,"signal_integration_bandwidth_hz":20000000.0,"noise_equivalent_bandwidth_hz":20000000.0}]"#).expect("decode independent JSON reference")))
    }
}

#[test]
fn flattens_the_distance_observation() {
    let (observed, expected) = FlattensTheDistanceObservationCase.observation();
    assert_eq!(
        observed, expected,
        "distance rows must retain geometry, local angles and the complete budget"
    );
}

struct RejectsANonNumericFlattenedCellCase;
impl RejectsANonNumericFlattenedCellCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        (
            json!(
                FlattenFixture::new(
                    serde_json::from_str::<Value>(r#"{"kind":"antenna.element.evaluate"}"#)
                        .expect("decode independent JSON reference"),
                    serde_json::from_str::<Value>(
                        r#"{"gain_dbi":"two","zenith_deg":90,"azimuth_deg":0}"#
                    )
                    .expect("decode independent JSON reference"),
                )
                .records()
                .expect_err("reject a non-numeric gain")
                .to_string()
            ),
            json!("flattened gain_dbi is not a number"),
        )
    }
}

#[test]
fn rejects_a_non_numeric_flattened_cell() {
    let (observed, expected) = RejectsANonNumericFlattenedCellCase.observation();
    assert_eq!(
        observed, expected,
        "a stored shape mismatch must be an error rather than a fabricated cell"
    );
}

struct RejectsANonTextFlattenedCellCase;
impl RejectsANonTextFlattenedCellCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        (json!(FlattenFixture::new( serde_json::from_str::<Value>(r#"{"kind":"propagation.uma-los.evaluate"}"#).expect("decode independent JSON reference"), serde_json::from_str::<Value>(r#"{"path_loss_db":74.5,"horizontal_distance_m":35.0,"spatial_distance_m":35.01,"breakpoint_m":330.0,"branch":1}"#).expect("decode independent JSON reference"), ) .records() .expect_err("reject a numeric branch") .to_string()), json!("flattened branch is not text"))
    }
}

#[test]
fn rejects_a_non_text_flattened_cell() {
    let (observed, expected) = RejectsANonTextFlattenedCellCase.observation();
    assert_eq!(
        observed, expected,
        "text columns must reject a numerical stored cell"
    );
}

struct RejectsAPhaseMatrixThatDiffersFromTheResolvedPanelsCase;
impl RejectsAPhaseMatrixThatDiffersFromTheResolvedPanelsCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        (json!(FlattenFixture::new( serde_json::from_str::<Value>(r#"{"kind":"antenna.array.evaluate","gnb":{"panel":{"rows":1,"columns":2}},"ue":{"panel":{"rows":1,"columns":1}}}"#).expect("decode independent JSON reference"), serde_json::from_str::<Value>(r#"{"direct_path_phases_rad":[[0.0]]}"#).expect("decode independent JSON reference"), ) .phase_keys() .expect_err("reject a too-small phase matrix") .to_string()), json!("direct-path phase matrix differs from resolved panel dimensions"))
    }
}

#[test]
fn rejects_a_phase_matrix_that_differs_from_the_resolved_panels() {
    let (observed, expected) =
        RejectsAPhaseMatrixThatDiffersFromTheResolvedPanelsCase.observation();
    assert_eq!(
        observed, expected,
        "the phase column count must agree with the stored matrix and resolved panels"
    );
}

struct RejectsAnUnsupportedExportWorkloadKindCase;
impl RejectsAnUnsupportedExportWorkloadKindCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        (
            json!(
                Flattened::new(
                    &serde_json::from_str::<Value>(r#"{"kind":"phy.pdsch.evaluate"}"#)
                        .expect("decode independent JSON reference"),
                    &serde_json::from_str::<Value>(r#"{}"#)
                        .expect("decode independent JSON reference")
                )
                .selection()
                .err()
                .expect("reject an unimplemented export workload")
                .to_string()
            ),
            json!("unsupported export workload kind: phy.pdsch.evaluate"),
        )
    }
}

#[test]
fn rejects_an_unsupported_export_workload_kind() {
    let (observed, expected) = RejectsAnUnsupportedExportWorkloadKindCase.observation();
    assert_eq!(
        observed, expected,
        "export must not invent a table for a workload without a flattening contract"
    );
}

struct RejectsACsvRowWithADifferentWidthCase;
impl RejectsACsvRowWithADifferentWidthCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        let columns = vec![Column::number("index", "1")];
        let rows = Rows::new(
            columns.clone(),
            vec![vec![
                serde_json::from_str::<Value>(r#"0"#).expect("decode independent JSON reference"),
                serde_json::from_str::<Value>(r#"1"#).expect("decode independent JSON reference"),
            ]],
        );
        (
            json!(
                Csv::new(columns)
                    .encode(&rows)
                    .expect_err("reject an over-wide CSV row")
                    .to_string()
            ),
            json!("CSV row width differs from its columns"),
        )
    }
}

#[test]
fn rejects_a_csv_row_with_a_different_width() {
    let (observed, expected) = RejectsACsvRowWithADifferentWidthCase.observation();
    assert_eq!(
        observed, expected,
        "the CSV encoder must reject misaligned rows instead of truncating values"
    );
}

struct RejectsCsvColumnsThatDifferFromTheTableCase;
impl RejectsCsvColumnsThatDifferFromTheTableCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        (
            json!(
                Csv::new(vec![Column::number("index", "1")])
                    .encode(&Rows::new(
                        vec![Column::number("other", "1")],
                        vec![vec![
                            serde_json::from_str::<Value>(r#"0"#)
                                .expect("decode independent JSON reference")
                        ]]
                    ))
                    .expect_err("reject differing CSV headers")
                    .to_string()
            ),
            json!("CSV columns differ from the flattened table"),
        )
    }
}

#[test]
fn rejects_csv_columns_that_differ_from_the_table() {
    let (observed, expected) = RejectsCsvColumnsThatDifferFromTheTableCase.observation();
    assert_eq!(
        observed, expected,
        "CSV output must use exactly the manifest column contract"
    );
}

struct PreservesTheStoredSweepRowOrderCase;
impl PreservesTheStoredSweepRowOrderCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        (json!(FlattenFixture::new( serde_json::from_str::<Value>(r#"{"kind":"antenna.array.sweep","gnb":{"panel":{"rows":1,"columns":1}},"ue":{"panel":{"rows":1,"columns":1}}}"#).expect("decode independent JSON reference"), serde_json::from_str::<Value>(r#"{"rows":[{"index":0,"global_direction":{"zenith_deg":90.0,"azimuth_deg":0.0},"gnb_position_m":[0.0,0.0,25.0],"ue_position_m":[100.0,0.0,1.5],"gnb":{"element":{"zenith_deg":90.0,"azimuth_deg":0.0,"gain_dbi":8.0},"array_factor":{"real":1.0,"imaginary":0.0},"array_power_gain":1.0},"ue":{"element":{"zenith_deg":90.0,"azimuth_deg":0.0,"gain_dbi":8.0},"array_factor":{"real":1.0,"imaginary":0.0},"array_power_gain":1.0},"coefficient":{"real":1.0,"imaginary":0.0},"direct_path_phases_rad":[[0.0]]},{"index":1,"global_direction":{"zenith_deg":90.0,"azimuth_deg":1.0},"gnb_position_m":[0.0,0.0,25.0],"ue_position_m":[100.0,0.0,1.5],"gnb":{"element":{"zenith_deg":90.0,"azimuth_deg":0.0,"gain_dbi":8.0},"array_factor":{"real":1.0,"imaginary":0.0},"array_power_gain":1.0},"ue":{"element":{"zenith_deg":90.0,"azimuth_deg":0.0,"gain_dbi":8.0},"array_factor":{"real":1.0,"imaginary":0.0},"array_power_gain":1.0},"coefficient":{"real":1.0,"imaginary":0.0},"direct_path_phases_rad":[[0.0]]},{"index":2,"global_direction":{"zenith_deg":90.0,"azimuth_deg":2.0},"gnb_position_m":[0.0,0.0,25.0],"ue_position_m":[100.0,0.0,1.5],"gnb":{"element":{"zenith_deg":90.0,"azimuth_deg":0.0,"gain_dbi":8.0},"array_factor":{"real":1.0,"imaginary":0.0},"array_power_gain":1.0},"ue":{"element":{"zenith_deg":90.0,"azimuth_deg":0.0,"gain_dbi":8.0},"array_factor":{"real":1.0,"imaginary":0.0},"array_power_gain":1.0},"coefficient":{"real":1.0,"imaginary":0.0},"direct_path_phases_rad":[[0.0]]}],"wavelength_m":0.0857,"gnb_spacing_m":{"horizontal":0.04285,"vertical":0.04285},"ue_spacing_m":{"horizontal":0.04285,"vertical":0.04285}}"#).expect("decode independent JSON reference"), ) .indexes() .expect("observe flattened sweep order")), json!(serde_json::from_str::<Value>(r#"[0,1,2]"#).expect("decode independent JSON reference")))
    }
}

#[test]
fn preserves_the_stored_sweep_row_order() {
    let (observed, expected) = PreservesTheStoredSweepRowOrderCase.observation();
    assert_eq!(
        observed, expected,
        "flattened sweep rows must keep the stored zero-based point order"
    );
}

struct AngularSweepCase {
    fixture: FlattenFixture,
}
impl AngularSweepCase {
    fn new() -> Self {
        Self {
            fixture: FlattenFixture::new(
                serde_json::from_str::<Value>(r#"{"kind":"antenna.array.sweep","gnb":{"panel":{"rows":1,"columns":2}},"ue":{"panel":{"rows":1,"columns":1}}}"#).expect("decode sweep config"),
                serde_json::from_str::<Value>(r#"{"rows":[{"index":0,"global_direction":{"zenith_deg":90.0,"azimuth_deg":-30.0},"gnb_position_m":[0.0,0.0,0.0],"ue_position_m":[86.60254037844388,-49.99999999999999,0.0],"gnb":{"element":{"zenith_deg":90.0,"azimuth_deg":-29.999999999999993,"gain_dbi":5.443786982248522},"array_factor":{"real":1.0,"imaginary":0.0},"array_power_gain":1.0},"ue":{"element":{"zenith_deg":90.0,"azimuth_deg":-29.999999999999986,"gain_dbi":5.443786982248523},"array_factor":{"real":1.0,"imaginary":0.0},"array_power_gain":1.0},"coefficient":{"real":3.5025044700580534,"imaginary":0.0},"direct_path_phases_rad":[[0.7853981633974483,-0.7853981633974483]]}],"wavelength_m":0.5,"gnb_spacing_m":{"horizontal":0.25,"vertical":0.25},"ue_spacing_m":{"horizontal":0.25,"vertical":0.25}}"#).expect("decode sweep row"),
            ),
        }
    }
    fn columns(&self) -> Result<Value, Failure> {
        self.fixture.entries()
    }
    fn first_record(&self) -> Result<Value, Failure> {
        Ok(self
            .fixture
            .records()?
            .as_array()
            .and_then(|rows| rows.first())
            .cloned()
            .ok_or("sweep row missing")?)
    }
    fn csv(&self) -> Result<String, Failure> {
        self.fixture.csv()
    }
}

#[test]
fn lists_the_angular_sweep_columns_and_constant_columns() {
    let expected = serde_json::from_str::<Value>(r#"[["index","1","number"],["global_direction_zenith_deg","deg","number"],["global_direction_azimuth_deg","deg","number"],["gnb_position_m_x","m","number"],["gnb_position_m_y","m","number"],["gnb_position_m_z","m","number"],["ue_position_m_x","m","number"],["ue_position_m_y","m","number"],["ue_position_m_z","m","number"],["gnb_element_zenith_deg","deg","number"],["gnb_element_azimuth_deg","deg","number"],["gnb_element_gain_dbi","dBi","number"],["gnb_array_factor_real","1","number"],["gnb_array_factor_imaginary","1","number"],["gnb_array_power_gain","1","number"],["ue_element_zenith_deg","deg","number"],["ue_element_azimuth_deg","deg","number"],["ue_element_gain_dbi","dBi","number"],["ue_array_factor_real","1","number"],["ue_array_factor_imaginary","1","number"],["ue_array_power_gain","1","number"],["coefficient_real","1","number"],["coefficient_imaginary","1","number"],["direct_path_phases_rad_0_0","rad","number"],["direct_path_phases_rad_0_1","rad","number"],["wavelength_m","m","number"],["gnb_spacing_m_horizontal","m","number"],["gnb_spacing_m_vertical","m","number"],["ue_spacing_m_horizontal","m","number"],["ue_spacing_m_vertical","m","number"]]"#).expect("decode independent sweep columns");
    assert_eq!(
        AngularSweepCase::new()
            .columns()
            .expect("observe sweep columns"),
        expected,
        "sweep columns must include per-point axes, phase columns and repeated table constants"
    );
}

#[test]
fn flattens_the_first_angular_sweep_row_with_its_constants() {
    let expected = serde_json::from_str::<Value>(r#"{"coefficient_imaginary":0.0,"coefficient_real":3.5025044700580534,"direct_path_phases_rad_0_0":0.7853981633974483,"direct_path_phases_rad_0_1":-0.7853981633974483,"global_direction_azimuth_deg":-30.0,"global_direction_zenith_deg":90.0,"gnb_array_factor_imaginary":0.0,"gnb_array_factor_real":1.0,"gnb_array_power_gain":1.0,"gnb_element_azimuth_deg":-29.999999999999993,"gnb_element_gain_dbi":5.443786982248522,"gnb_element_zenith_deg":90.0,"gnb_position_m_x":0.0,"gnb_position_m_y":0.0,"gnb_position_m_z":0.0,"gnb_spacing_m_horizontal":0.25,"gnb_spacing_m_vertical":0.25,"index":0,"ue_array_factor_imaginary":0.0,"ue_array_factor_real":1.0,"ue_array_power_gain":1.0,"ue_element_azimuth_deg":-29.999999999999986,"ue_element_gain_dbi":5.443786982248523,"ue_element_zenith_deg":90.0,"ue_position_m_x":86.60254037844388,"ue_position_m_y":-49.99999999999999,"ue_position_m_z":0.0,"ue_spacing_m_horizontal":0.25,"ue_spacing_m_vertical":0.25,"wavelength_m":0.5}"#).expect("decode independent sweep row");
    assert_eq!(
        AngularSweepCase::new()
            .first_record()
            .expect("observe first sweep row"),
        expected,
        "the first sweep row must expose every flattened axis, array, phase and constant value"
    );
}

#[test]
fn encodes_the_angular_sweep_csv_header_and_row() {
    let expected = "index [1],global_direction_zenith_deg [deg],global_direction_azimuth_deg [deg],gnb_position_m_x [m],gnb_position_m_y [m],gnb_position_m_z [m],ue_position_m_x [m],ue_position_m_y [m],ue_position_m_z [m],gnb_element_zenith_deg [deg],gnb_element_azimuth_deg [deg],gnb_element_gain_dbi [dBi],gnb_array_factor_real [1],gnb_array_factor_imaginary [1],gnb_array_power_gain [1],ue_element_zenith_deg [deg],ue_element_azimuth_deg [deg],ue_element_gain_dbi [dBi],ue_array_factor_real [1],ue_array_factor_imaginary [1],ue_array_power_gain [1],coefficient_real [1],coefficient_imaginary [1],direct_path_phases_rad_0_0 [rad],direct_path_phases_rad_0_1 [rad],wavelength_m [m],gnb_spacing_m_horizontal [m],gnb_spacing_m_vertical [m],ue_spacing_m_horizontal [m],ue_spacing_m_vertical [m]\r\n0,90,-30,0,0,0,86.60254037844388,-49.99999999999999,0,90,-29.999999999999993,5.443786982248522,1,0,1,90,-29.999999999999986,5.443786982248523,1,0,1,3.5025044700580534,0,0.7853981633974483,-0.7853981633974483,0.5,0.25,0.25,0.25,0.25\r\n";
    assert_eq!(
        AngularSweepCase::new().csv().expect("encode sweep CSV"),
        expected,
        "sweep CSV must use the same columns, units and CRLF row contract"
    );
}

struct RejectsATimelinePositionWithoutThreeComponentsCase;
impl RejectsATimelinePositionWithoutThreeComponentsCase {
    fn observation(&self) -> (serde_json::Value, serde_json::Value) {
        (
            json!(
                FlattenFixture::new(
                    serde_json::from_str::<Value>(r#"{"kind":"link.uma-los.timeline"}"#)
                        .expect("decode independent JSON reference"),
                    serde_json::from_str::<Value>(
                        r#"{"rows":[{"tick":0,"t_s":0.0,"gnb_position_m":[0,0],
                            "ue_position_m":[100,0,1.5],
                            "gnb_orientation":{"bearing_deg":0,"downtilt_deg":0,"slant_deg":0},
                            "ue_orientation":{"bearing_deg":180,"downtilt_deg":0,"slant_deg":0}}]}"#
                    )
                    .expect("decode independent JSON reference"),
                )
                .records()
                .expect_err("reject a two-component position")
                .to_string()
            ),
            json!("gnb_position_m must contain three components"),
        )
    }
}

#[test]
fn rejects_a_timeline_position_without_three_components() {
    let (observed, expected) = RejectsATimelinePositionWithoutThreeComponentsCase.observation();
    assert_eq!(
        observed, expected,
        "a stored timeline position without three components must fail with its field named"
    );
}
