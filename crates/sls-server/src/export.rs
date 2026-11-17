//! Canonical JSON/CSV flattening, manifest and configuration fingerprint for completed runs.

use crate::Failure;
use crate::result_store::ResultStore;
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

/// A manifest column representation.
#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ColumnKind {
    /// A finite binary64 cell rendered with round-trip precision.
    Number,
    /// A textual cell rendered with RFC 4180 quoting.
    String,
}

/// A named export column with its physical unit and cell kind.
#[derive(Clone, Serialize)]
pub(crate) struct Column {
    pub(crate) key: String,
    pub(crate) unit: String,
    pub(crate) kind: ColumnKind,
}
impl Column {
    pub(crate) fn number(key: impl Into<String>, unit: &str) -> Self {
        Self {
            key: key.into(),
            unit: unit.to_owned(),
            kind: ColumnKind::Number,
        }
    }
    pub(crate) fn string(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            unit: String::new(),
            kind: ColumnKind::String,
        }
    }
}

/// Renders a manifest as its public JSON representation.
pub(crate) trait Rendering {
    fn render(&self) -> Result<Value, Failure>;
}

/// The interpretation and provenance of one flattened run.
#[derive(Serialize)]
pub(crate) struct Manifest<'a> {
    schema_version: u32,
    job_id: &'a str,
    configuration_hash: &'a str,
    row_count: usize,
    columns: Vec<Column>,
    configuration: &'a Value,
    provenance: &'a Value,
}
impl<'a> Manifest<'a> {
    pub(crate) fn new(
        job_id: &'a str,
        configuration_hash: &'a str,
        row_count: usize,
        columns: Vec<Column>,
        configuration: &'a Value,
        provenance: &'a Value,
    ) -> Self {
        Self {
            schema_version: 1,
            job_id,
            configuration_hash,
            row_count,
            columns,
            configuration,
            provenance,
        }
    }
}
impl Rendering for Manifest<'_> {
    fn render(&self) -> Result<Value, Failure> {
        Ok(serde_json::to_value(self)?)
    }
}

/// A deterministic SHA-256 fingerprint of a resolved configuration snapshot.
pub(crate) struct ConfigurationHash<'a> {
    configuration: &'a Value,
}
impl<'a> ConfigurationHash<'a> {
    pub(crate) fn new(configuration: &'a Value) -> Self {
        Self { configuration }
    }
}

/// Produces the stable configuration fingerprint.
pub(crate) trait Fingerprinting {
    fn sha256(&self) -> Result<String, Failure>;
}
impl Fingerprinting for ConfigurationHash<'_> {
    fn sha256(&self) -> Result<String, Failure> {
        let serialized = serde_json::to_vec(self.configuration)?;
        let digest = Sha256::digest(serialized);
        Ok(digest.iter().map(|byte| format!("{byte:02x}")).collect())
    }
}

/// The ordered columns and aligned values of one flattened result.
pub(crate) struct Rows {
    pub(crate) columns: Vec<Column>,
    pub(crate) values: Vec<Vec<Value>>,
}
impl Rows {
    pub(crate) fn new(columns: Vec<Column>, values: Vec<Vec<Value>>) -> Self {
        Self { columns, values }
    }
}

/// Renders aligned rows as JSON objects keyed by their column names.
pub(crate) trait Recording {
    fn records(&self) -> Result<Value, Failure>;
}

/// One flattened row rendered as its column-keyed JSON object.
pub(crate) struct Record<'a> {
    columns: &'a [Column],
    values: &'a [Value],
}
impl<'a> Record<'a> {
    pub(crate) fn new(columns: &'a [Column], values: &'a [Value]) -> Self {
        Self { columns, values }
    }
}
impl Rendering for Record<'_> {
    fn render(&self) -> Result<Value, Failure> {
        if self.values.len() != self.columns.len() {
            return Err("flattened row width differs from its columns".into());
        }
        let mut record = serde_json::Map::new();
        for (column, value) in self.columns.iter().zip(self.values) {
            record.insert(column.key.clone(), value.clone());
        }
        Ok(Value::Object(record))
    }
}
impl Recording for Rows {
    fn records(&self) -> Result<Value, Failure> {
        let mut records = Vec::with_capacity(self.values.len());
        for row in &self.values {
            records.push(Record::new(&self.columns, row).render()?);
        }
        Ok(Value::Array(records))
    }
}

/// RFC 4180 encoding over one canonical flattened table.
pub(crate) struct Csv {
    columns: Vec<Column>,
}
impl Csv {
    pub(crate) fn new(columns: Vec<Column>) -> Self {
        Self { columns }
    }
    fn header(&self) -> Vec<u8> {
        let mut encoded = String::new();
        for (index, column) in self.columns.iter().enumerate() {
            if index > 0 {
                encoded.push(',');
            }
            if column.unit.is_empty() {
                encoded.push_str(&column.key);
            } else {
                encoded.push_str(&format!("{} [{}]", column.key, column.unit));
            }
        }
        encoded.push_str("\r\n");
        encoded.into_bytes()
    }
    fn record(&self, values: &[Value]) -> Result<Vec<u8>, Failure> {
        if values.len() != self.columns.len() {
            return Err("CSV row width differs from its columns".into());
        }
        let mut encoded = String::new();
        for (index, (column, value)) in self.columns.iter().zip(values).enumerate() {
            if index > 0 {
                encoded.push(',');
            }
            let field = match column.kind {
                ColumnKind::Number => Reading::new(value, &column.key).number_text()?,
                ColumnKind::String => Reading::new(value, &column.key).string_text()?.to_owned(),
            };
            let quoted = field.contains([',', '"', '\r', '\n']);
            if quoted {
                encoded.push('"');
                for character in field.chars() {
                    if character == '"' {
                        encoded.push('"');
                    }
                    encoded.push(character);
                }
                encoded.push('"');
            } else {
                encoded.push_str(&field);
            }
        }
        encoded.push_str("\r\n");
        Ok(encoded.into_bytes())
    }
}

/// Encodes one canonical table as RFC 4180 CSV, incrementally or buffered.
pub(crate) trait CsvEncoding {
    fn encode(&self, rows: &Rows) -> Result<Vec<u8>, Failure>;
    /// The RFC 4180 `key [unit]` header record with its CRLF terminator.
    fn header(&self) -> Vec<u8>;
    /// One RFC 4180 record for a row aligned with these columns, with its CRLF terminator.
    fn record(&self, values: &[Value]) -> Result<Vec<u8>, Failure>;
}
impl CsvEncoding for Csv {
    fn encode(&self, rows: &Rows) -> Result<Vec<u8>, Failure> {
        if rows.columns.len() != self.columns.len()
            || self.columns.iter().zip(&rows.columns).any(|(left, right)| {
                left.key != right.key || left.unit != right.unit || left.kind != right.kind
            })
        {
            return Err("CSV columns differ from the flattened table".into());
        }
        let mut encoded = self.header();
        for row in &rows.values {
            encoded.extend_from_slice(&self.record(row)?);
        }
        Ok(encoded)
    }
    fn header(&self) -> Vec<u8> {
        self.header()
    }
    fn record(&self, values: &[Value]) -> Result<Vec<u8>, Failure> {
        self.record(values)
    }
}

/// One completed run rendered as JSON or CSV from one flattened source.
pub(crate) struct Export<'a> {
    job_id: &'a str,
    configuration: &'a Value,
    provenance: &'a Value,
    flatten: &'a dyn Flatten,
}
impl<'a> Export<'a> {
    pub(crate) fn new(
        job_id: &'a str,
        configuration: &'a Value,
        provenance: &'a Value,
        flatten: &'a dyn Flatten,
    ) -> Self {
        Self {
            job_id,
            configuration,
            provenance,
            flatten,
        }
    }
}

/// Renders one completed run's manifest and its two shared-row representations.
pub(crate) trait Exporting {
    fn manifest(&self) -> Result<Value, Failure>;
    fn json(&self) -> Result<Value, Failure>;
    fn csv(&self) -> Result<Vec<u8>, Failure>;
}
impl Exporting for Export<'_> {
    fn manifest(&self) -> Result<Value, Failure> {
        let rows = self.flatten.rows()?;
        let columns = self.flatten.columns()?;
        let hash = ConfigurationHash::new(self.configuration).sha256()?;
        Manifest::new(
            self.job_id,
            &hash,
            rows.values.len(),
            columns,
            self.configuration,
            self.provenance,
        )
        .render()
    }
    fn json(&self) -> Result<Value, Failure> {
        let rows = self.flatten.rows()?;
        Ok(json!({"manifest":self.manifest()?,"rows":rows.records()?}))
    }
    fn csv(&self) -> Result<Vec<u8>, Failure> {
        let columns = self.flatten.columns()?;
        let rows = self.flatten.rows()?;
        Csv::new(columns).encode(&rows)
    }
}

/// The result-to-table contract shared by both export representations.
pub(crate) trait Flatten {
    fn rows(&self) -> Result<Rows, Failure>;
    fn columns(&self) -> Result<Vec<Column>, Failure>;
}

/// Selects the schema-validated workload flattener for a succeeded result.
pub(crate) struct Flattened<'a> {
    configuration: &'a Value,
    result: &'a Value,
}
impl<'a> Flattened<'a> {
    pub(crate) fn new(configuration: &'a Value, result: &'a Value) -> Self {
        Self {
            configuration,
            result,
        }
    }
}

/// Selects the flattening contract for a stored workload configuration.
pub(crate) trait Selecting<'a> {
    fn selection(&self) -> Result<Box<dyn Flatten + 'a>, Failure>;
}
impl<'a> Selecting<'a> for Flattened<'a> {
    fn selection(&self) -> Result<Box<dyn Flatten + 'a>, Failure> {
        let kind = self.configuration["kind"]
            .as_str()
            .ok_or("resolved configuration kind missing")?;
        Ok(match kind {
            "antenna.element.evaluate" => Box::new(ElementFlatten::new(self.result)),
            "antenna.endpoints.evaluate" => Box::new(EndpointFlatten::new(self.result)),
            "antenna.array.evaluate" => {
                Box::new(ArrayFlatten::new(self.configuration, self.result))
            }
            "antenna.array.sweep" => {
                Box::new(AngularSweepFlatten::new(self.configuration, self.result))
            }
            "propagation.uma-los.evaluate" => Box::new(LosFlatten::new(self.result)),
            "link.uma-los.evaluate" => Box::new(BudgetFlatten::new(self.result)),
            "link.uma-los.sweep" => Box::new(DistanceFlatten::new(self.result)),
            "link.uma-los.timeline" => {
                return Err("timeline results stream from the job-owned result store".into());
            }
            other => return Err(format!("unsupported export workload kind: {other}").into()),
        })
    }
}

struct Reading<'a> {
    value: &'a Value,
    name: &'a str,
}
impl<'a> Reading<'a> {
    fn new(value: &'a Value, name: &'a str) -> Self {
        Self { value, name }
    }
    fn number(&self) -> Result<Value, Failure> {
        if self.value.is_number() {
            Ok(self.value.clone())
        } else {
            Err(format!("flattened {} is not a number", self.name).into())
        }
    }
    fn number_text(&self) -> Result<String, Failure> {
        self.value
            .as_f64()
            .map(|value| value.to_string())
            .ok_or_else(|| format!("flattened {} is not a number", self.name).into())
    }
    fn string(&self) -> Result<Value, Failure> {
        if self.value.is_string() {
            Ok(self.value.clone())
        } else {
            Err(format!("flattened {} is not text", self.name).into())
        }
    }
    fn string_text(&self) -> Result<&'a str, Failure> {
        self.value
            .as_str()
            .ok_or_else(|| format!("flattened {} is not text", self.name).into())
    }
    fn vector(&self) -> Result<&'a [Value], Failure> {
        self.value
            .as_array()
            .map(Vec::as_slice)
            .ok_or_else(|| format!("flattened {} is not an array", self.name).into())
    }
}

struct ElementFlatten<'a> {
    result: &'a Value,
}
impl<'a> ElementFlatten<'a> {
    fn new(result: &'a Value) -> Self {
        Self { result }
    }
}
impl Flatten for ElementFlatten<'_> {
    fn columns(&self) -> Result<Vec<Column>, Failure> {
        Ok(vec![
            Column::number("gain_dbi", "dBi"),
            Column::number("zenith_deg", "deg"),
            Column::number("azimuth_deg", "deg"),
        ])
    }
    fn rows(&self) -> Result<Rows, Failure> {
        Ok(Rows::new(
            self.columns()?,
            vec![vec![
                Reading::new(&self.result["gain_dbi"], "gain_dbi").number()?,
                Reading::new(&self.result["zenith_deg"], "zenith_deg").number()?,
                Reading::new(&self.result["azimuth_deg"], "azimuth_deg").number()?,
            ]],
        ))
    }
}

struct EndpointFlatten<'a> {
    result: &'a Value,
}
impl<'a> EndpointFlatten<'a> {
    fn new(result: &'a Value) -> Self {
        Self { result }
    }
}
impl Flatten for EndpointFlatten<'_> {
    fn columns(&self) -> Result<Vec<Column>, Failure> {
        Ok(vec![
            Column::number("gnb_zenith_deg", "deg"),
            Column::number("gnb_azimuth_deg", "deg"),
            Column::number("gnb_gain_dbi", "dBi"),
            Column::number("ue_zenith_deg", "deg"),
            Column::number("ue_azimuth_deg", "deg"),
            Column::number("ue_gain_dbi", "dBi"),
            Column::number("global_direction_zenith_deg", "deg"),
            Column::number("global_direction_azimuth_deg", "deg"),
            Column::number("gnb_global_look_direction_zenith_deg", "deg"),
            Column::number("gnb_global_look_direction_azimuth_deg", "deg"),
            Column::number("ue_global_look_direction_zenith_deg", "deg"),
            Column::number("ue_global_look_direction_azimuth_deg", "deg"),
        ])
    }
    fn rows(&self) -> Result<Rows, Failure> {
        let mut values = Vec::new();
        for endpoint in ["gnb", "ue"] {
            for field in ["zenith_deg", "azimuth_deg", "gain_dbi"] {
                let name = format!("{endpoint}_{field}");
                values.push(Reading::new(&self.result[endpoint][field], &name).number()?);
            }
        }
        for direction in [
            "global_direction",
            "gnb_global_look_direction",
            "ue_global_look_direction",
        ] {
            for field in ["zenith_deg", "azimuth_deg"] {
                let name = format!("{direction}_{field}");
                values.push(Reading::new(&self.result[direction][field], &name).number()?);
            }
        }
        Ok(Rows::new(self.columns()?, vec![values]))
    }
}

struct ArrayEndpoint<'a> {
    name: &'a str,
    observation: &'a Value,
}
impl<'a> ArrayEndpoint<'a> {
    fn new(name: &'a str, observation: &'a Value) -> Self {
        Self { name, observation }
    }
    fn columns(&self) -> Vec<Column> {
        let prefix = self.name;
        vec![
            Column::number(format!("{prefix}_element_zenith_deg"), "deg"),
            Column::number(format!("{prefix}_element_azimuth_deg"), "deg"),
            Column::number(format!("{prefix}_element_gain_dbi"), "dBi"),
            Column::number(format!("{prefix}_array_factor_real"), "1"),
            Column::number(format!("{prefix}_array_factor_imaginary"), "1"),
            Column::number(format!("{prefix}_array_power_gain"), "1"),
        ]
    }
    fn values(&self) -> Result<Vec<Value>, Failure> {
        let mut values = Vec::new();
        for field in ["zenith_deg", "azimuth_deg", "gain_dbi"] {
            let name = format!("{}_element_{field}", self.name);
            values.push(Reading::new(&self.observation["element"][field], &name).number()?);
        }
        for field in ["real", "imaginary"] {
            let name = format!("{}_array_factor_{field}", self.name);
            values.push(Reading::new(&self.observation["array_factor"][field], &name).number()?);
        }
        let name = format!("{}_array_power_gain", self.name);
        values.push(Reading::new(&self.observation["array_power_gain"], &name).number()?);
        Ok(values)
    }
}

struct Coefficient<'a> {
    observation: &'a Value,
}
impl<'a> Coefficient<'a> {
    fn new(observation: &'a Value) -> Self {
        Self { observation }
    }
    fn columns(&self) -> Vec<Column> {
        vec![
            Column::number("coefficient_real", "1"),
            Column::number("coefficient_imaginary", "1"),
        ]
    }
    fn values(&self) -> Result<Vec<Value>, Failure> {
        Ok(vec![
            Reading::new(&self.observation["coefficient"]["real"], "coefficient_real").number()?,
            Reading::new(
                &self.observation["coefficient"]["imaginary"],
                "coefficient_imaginary",
            )
            .number()?,
        ])
    }
}

struct PhaseMatrix<'a> {
    configuration: &'a Value,
    observation: &'a Value,
}
impl<'a> PhaseMatrix<'a> {
    fn new(configuration: &'a Value, observation: &'a Value) -> Self {
        Self {
            configuration,
            observation,
        }
    }
    fn shape(&self) -> Result<(usize, usize), Failure> {
        let panel = |endpoint: &str| -> Result<(usize, usize), Failure> {
            let rows = self.configuration[endpoint]["panel"]["rows"]
                .as_u64()
                .ok_or("resolved panel rows missing")?;
            let columns = self.configuration[endpoint]["panel"]["columns"]
                .as_u64()
                .ok_or("resolved panel columns missing")?;
            let rows = usize::try_from(rows).map_err(|cause| cause.to_string())?;
            let columns = usize::try_from(columns).map_err(|cause| cause.to_string())?;
            Ok((rows, columns))
        };
        let (ue_rows, ue_columns) = panel("ue")?;
        let (gnb_rows, gnb_columns) = panel("gnb")?;
        Ok((ue_rows * ue_columns, gnb_rows * gnb_columns))
    }
    fn columns(&self) -> Result<Vec<Column>, Failure> {
        let (ue, gnb) = self.shape()?;
        let matrix = Reading::new(
            &self.observation["direct_path_phases_rad"],
            "direct_path_phases_rad",
        )
        .vector()?;
        if matrix.len() != ue
            || matrix
                .iter()
                .any(|row| row.as_array().is_none_or(|values| values.len() != gnb))
        {
            return Err("direct-path phase matrix differs from resolved panel dimensions".into());
        }
        let mut columns = Vec::with_capacity(ue * gnb);
        for row in 0..ue {
            for column in 0..gnb {
                columns.push(Column::number(
                    format!("direct_path_phases_rad_{row}_{column}"),
                    "rad",
                ));
            }
        }
        Ok(columns)
    }
    fn values(&self) -> Result<Vec<Value>, Failure> {
        let mut values = Vec::new();
        for row in Reading::new(
            &self.observation["direct_path_phases_rad"],
            "direct_path_phases_rad",
        )
        .vector()?
        {
            for (column, value) in Reading::new(row, "direct_path_phases_rad")
                .vector()?
                .iter()
                .enumerate()
            {
                let name = format!("direct_path_phases_rad_{column}");
                values.push(Reading::new(value, &name).number()?);
            }
        }
        Ok(values)
    }
}

struct ArrayFlatten<'a> {
    configuration: &'a Value,
    result: &'a Value,
}
impl<'a> ArrayFlatten<'a> {
    fn new(configuration: &'a Value, result: &'a Value) -> Self {
        Self {
            configuration,
            result,
        }
    }
}
impl Flatten for ArrayFlatten<'_> {
    fn columns(&self) -> Result<Vec<Column>, Failure> {
        let mut columns = ArrayEndpoint::new("gnb", self.result).columns();
        columns.extend(ArrayEndpoint::new("ue", self.result).columns());
        columns.push(Column::number("wavelength_m", "m"));
        for endpoint in ["gnb", "ue"] {
            for axis in ["horizontal", "vertical"] {
                columns.push(Column::number(format!("{endpoint}_spacing_m_{axis}"), "m"));
            }
        }
        columns.extend(Coefficient::new(self.result).columns());
        columns.extend(PhaseMatrix::new(self.configuration, self.result).columns()?);
        Ok(columns)
    }
    fn rows(&self) -> Result<Rows, Failure> {
        let mut values = ArrayEndpoint::new("gnb", &self.result["gnb"]).values()?;
        values.extend(ArrayEndpoint::new("ue", &self.result["ue"]).values()?);
        values.push(Reading::new(&self.result["wavelength_m"], "wavelength_m").number()?);
        for endpoint in ["gnb", "ue"] {
            for axis in ["horizontal", "vertical"] {
                let name = format!("{endpoint}_spacing_m_{axis}");
                values.push(
                    Reading::new(&self.result[format!("{endpoint}_spacing_m")][axis], &name)
                        .number()?,
                );
            }
        }
        values.extend(Coefficient::new(self.result).values()?);
        values.extend(PhaseMatrix::new(self.configuration, self.result).values()?);
        Ok(Rows::new(self.columns()?, vec![values]))
    }
}

struct AngularSweepFlatten<'a> {
    configuration: &'a Value,
    result: &'a Value,
}
impl<'a> AngularSweepFlatten<'a> {
    fn new(configuration: &'a Value, result: &'a Value) -> Self {
        Self {
            configuration,
            result,
        }
    }
    fn table_columns(&self) -> Vec<Column> {
        let mut columns = vec![Column::number("wavelength_m", "m")];
        for endpoint in ["gnb", "ue"] {
            for axis in ["horizontal", "vertical"] {
                columns.push(Column::number(format!("{endpoint}_spacing_m_{axis}"), "m"));
            }
        }
        columns
    }
    fn row_values(&self, row: &Value) -> Result<Vec<Value>, Failure> {
        let mut values = vec![
            Reading::new(&row["index"], "index").number()?,
            Reading::new(
                &row["global_direction"]["zenith_deg"],
                "global_direction_zenith_deg",
            )
            .number()?,
            Reading::new(
                &row["global_direction"]["azimuth_deg"],
                "global_direction_azimuth_deg",
            )
            .number()?,
        ];
        for position in ["gnb_position_m", "ue_position_m"] {
            let vector = Reading::new(&row[position], position).vector()?;
            if vector.len() != 3 {
                return Err(format!("{position} must contain three components").into());
            }
            for (axis, value) in ["x", "y", "z"].into_iter().zip(vector) {
                values.push(Reading::new(value, &format!("{position}_{axis}")).number()?);
            }
        }
        values.extend(ArrayEndpoint::new("gnb", &row["gnb"]).values()?);
        values.extend(ArrayEndpoint::new("ue", &row["ue"]).values()?);
        values.extend(Coefficient::new(row).values()?);
        values.extend(PhaseMatrix::new(self.configuration, row).values()?);
        values.push(Reading::new(&self.result["wavelength_m"], "wavelength_m").number()?);
        for endpoint in ["gnb", "ue"] {
            for axis in ["horizontal", "vertical"] {
                let name = format!("{endpoint}_spacing_m_{axis}");
                values.push(
                    Reading::new(&self.result[format!("{endpoint}_spacing_m")][axis], &name)
                        .number()?,
                );
            }
        }
        Ok(values)
    }
}
impl Flatten for AngularSweepFlatten<'_> {
    fn columns(&self) -> Result<Vec<Column>, Failure> {
        let mut columns = vec![
            Column::number("index", "1"),
            Column::number("global_direction_zenith_deg", "deg"),
            Column::number("global_direction_azimuth_deg", "deg"),
        ];
        for position in ["gnb_position_m", "ue_position_m"] {
            for axis in ["x", "y", "z"] {
                columns.push(Column::number(format!("{position}_{axis}"), "m"));
            }
        }
        columns.extend(ArrayEndpoint::new("gnb", self.result).columns());
        columns.extend(ArrayEndpoint::new("ue", self.result).columns());
        columns.extend(Coefficient::new(self.result).columns());
        let first = &self.result["rows"][0];
        columns.extend(PhaseMatrix::new(self.configuration, first).columns()?);
        columns.extend(self.table_columns());
        Ok(columns)
    }
    fn rows(&self) -> Result<Rows, Failure> {
        let rows = Reading::new(&self.result["rows"], "rows").vector()?;
        let mut values = Vec::with_capacity(rows.len());
        for row in rows {
            values.push(self.row_values(row)?);
        }
        Ok(Rows::new(self.columns()?, values))
    }
}

struct LosFlatten<'a> {
    result: &'a Value,
}
impl<'a> LosFlatten<'a> {
    fn new(result: &'a Value) -> Self {
        Self { result }
    }
}
impl Flatten for LosFlatten<'_> {
    fn columns(&self) -> Result<Vec<Column>, Failure> {
        Ok(PropagationColumns::new("").columns())
    }
    fn rows(&self) -> Result<Rows, Failure> {
        Ok(Rows::new(
            self.columns()?,
            vec![PropagationObservation::new("", self.result).values()?],
        ))
    }
}

struct PropagationColumns<'a> {
    prefix: &'a str,
}
impl<'a> PropagationColumns<'a> {
    fn new(prefix: &'a str) -> Self {
        Self { prefix }
    }
    fn columns(&self) -> Vec<Column> {
        let key = |name: &str| {
            if self.prefix.is_empty() {
                name.to_owned()
            } else {
                format!("{}_{name}", self.prefix)
            }
        };
        vec![
            Column::number(key("path_loss_db"), "dB"),
            Column::number(key("horizontal_distance_m"), "m"),
            Column::number(key("spatial_distance_m"), "m"),
            Column::number(key("breakpoint_m"), "m"),
            Column::string(key("branch")),
        ]
    }
}

struct PropagationObservation<'a> {
    prefix: &'a str,
    observation: &'a Value,
}
impl<'a> PropagationObservation<'a> {
    fn new(prefix: &'a str, observation: &'a Value) -> Self {
        Self {
            prefix,
            observation,
        }
    }
    fn values(&self) -> Result<Vec<Value>, Failure> {
        let key = |name: &str| {
            if self.prefix.is_empty() {
                name.to_owned()
            } else {
                format!("{}_{name}", self.prefix)
            }
        };
        Ok(vec![
            Reading::new(&self.observation["path_loss_db"], &key("path_loss_db")).number()?,
            Reading::new(
                &self.observation["horizontal_distance_m"],
                &key("horizontal_distance_m"),
            )
            .number()?,
            Reading::new(
                &self.observation["spatial_distance_m"],
                &key("spatial_distance_m"),
            )
            .number()?,
            Reading::new(&self.observation["breakpoint_m"], &key("breakpoint_m")).number()?,
            Reading::new(&self.observation["branch"], &key("branch")).string()?,
        ])
    }
}

struct BudgetEndpointColumns<'a> {
    name: &'a str,
}
impl<'a> BudgetEndpointColumns<'a> {
    fn new(name: &'a str) -> Self {
        Self { name }
    }
    fn columns(&self) -> Vec<Column> {
        let prefix = self.name;
        vec![
            Column::number(format!("{prefix}_element_gain_dbi"), "dBi"),
            Column::number(format!("{prefix}_array_power_gain_linear"), "1"),
            Column::number(format!("{prefix}_total_gain_dbi"), "dBi"),
        ]
    }
}

struct BudgetEndpoint<'a> {
    observation: &'a Value,
}
impl<'a> BudgetEndpoint<'a> {
    fn new(observation: &'a Value) -> Self {
        Self { observation }
    }
    fn values(&self) -> Result<Vec<Value>, Failure> {
        Ok(vec![
            Reading::new(&self.observation["element_gain_dbi"], "element_gain_dbi").number()?,
            Reading::new(
                &self.observation["array_power_gain_linear"],
                "array_power_gain_linear",
            )
            .number()?,
            Reading::new(&self.observation["total_gain_dbi"], "total_gain_dbi").number()?,
        ])
    }
}

struct BudgetFlatten<'a> {
    result: &'a Value,
}
impl<'a> BudgetFlatten<'a> {
    fn new(result: &'a Value) -> Self {
        Self { result }
    }
}
impl Flatten for BudgetFlatten<'_> {
    fn columns(&self) -> Result<Vec<Column>, Failure> {
        Ok(BudgetColumns::new().columns())
    }
    fn rows(&self) -> Result<Rows, Failure> {
        Ok(Rows::new(
            self.columns()?,
            vec![BudgetObservation::new(self.result).values()?],
        ))
    }
}

struct BudgetColumns;
impl BudgetColumns {
    fn new() -> Self {
        Self
    }
    fn columns(&self) -> Vec<Column> {
        let mut columns = BudgetEndpointColumns::new("gnb").columns();
        columns.extend(BudgetEndpointColumns::new("ue").columns());
        columns.extend(PropagationColumns::new("propagation").columns());
        for key in [
            "received_signal_w",
            "received_signal_dbm",
            "noise_w",
            "noise_dbm",
            "snr_db",
            "signal_integration_bandwidth_hz",
            "noise_equivalent_bandwidth_hz",
        ] {
            let unit = match key {
                "received_signal_w" | "noise_w" => "W",
                "received_signal_dbm" | "noise_dbm" => "dBm",
                "snr_db" => "dB",
                _ => "Hz",
            };
            columns.push(Column::number(key, unit));
        }
        columns
    }
}

struct BudgetObservation<'a> {
    observation: &'a Value,
}
impl<'a> BudgetObservation<'a> {
    fn new(observation: &'a Value) -> Self {
        Self { observation }
    }
    fn values(&self) -> Result<Vec<Value>, Failure> {
        let mut values = BudgetEndpoint::new(&self.observation["gnb"]).values()?;
        values.extend(BudgetEndpoint::new(&self.observation["ue"]).values()?);
        values.extend(
            PropagationObservation::new("propagation", &self.observation["propagation"])
                .values()?,
        );
        for key in [
            "received_signal_w",
            "received_signal_dbm",
            "noise_w",
            "noise_dbm",
            "snr_db",
            "signal_integration_bandwidth_hz",
            "noise_equivalent_bandwidth_hz",
        ] {
            values.push(Reading::new(&self.observation[key], key).number()?);
        }
        Ok(values)
    }
}

struct DistanceFlatten<'a> {
    result: &'a Value,
}
impl<'a> DistanceFlatten<'a> {
    fn new(result: &'a Value) -> Self {
        Self { result }
    }
    fn column_list(&self) -> Vec<Column> {
        let mut columns = vec![
            Column::number("index", "1"),
            Column::number("sample_distance_m", "m"),
        ];
        for position in ["gnb_position_m", "ue_position_m"] {
            for axis in ["x", "y", "z"] {
                columns.push(Column::number(format!("{position}_{axis}"), "m"));
            }
        }
        for key in [
            "global_direction_zenith_deg",
            "global_direction_azimuth_deg",
            "gnb_zenith_deg",
            "gnb_azimuth_deg",
            "ue_zenith_deg",
            "ue_azimuth_deg",
        ] {
            columns.push(Column::number(key, "deg"));
        }
        columns.extend(BudgetColumns::new().columns());
        columns
    }
    fn values(&self, row: &Value) -> Result<Vec<Value>, Failure> {
        let mut values = vec![
            Reading::new(&row["index"], "index").number()?,
            Reading::new(&row["sample_distance_m"], "sample_distance_m").number()?,
        ];
        for position in ["gnb_position_m", "ue_position_m"] {
            let vector = Reading::new(&row[position], position).vector()?;
            if vector.len() != 3 {
                return Err(format!("{position} must contain three components").into());
            }
            for (axis, value) in ["x", "y", "z"].into_iter().zip(vector) {
                values.push(Reading::new(value, &format!("{position}_{axis}")).number()?);
            }
        }
        for (key, value) in [
            (
                "global_direction_zenith_deg",
                &row["global_direction"]["zenith_deg"],
            ),
            (
                "global_direction_azimuth_deg",
                &row["global_direction"]["azimuth_deg"],
            ),
        ] {
            values.push(Reading::new(value, key).number()?);
        }
        for endpoint in ["gnb", "ue"] {
            for field in ["zenith_deg", "azimuth_deg"] {
                let name = format!("{endpoint}_{field}");
                values.push(Reading::new(&row[endpoint][field], &name).number()?);
            }
        }
        values.extend(BudgetObservation::new(row).values()?);
        Ok(values)
    }
}
impl Flatten for DistanceFlatten<'_> {
    fn columns(&self) -> Result<Vec<Column>, Failure> {
        Ok(self.column_list())
    }
    fn rows(&self) -> Result<Rows, Failure> {
        let rows = Reading::new(&self.result["rows"], "rows").vector()?;
        let mut values = Vec::with_capacity(rows.len());
        for row in rows {
            values.push(self.values(row)?);
        }
        Ok(Rows::new(self.column_list(), values))
    }
}

/// One serialized row at a time, for a lazily assembled response body.
pub(crate) type StreamedRowBytes = Box<dyn Iterator<Item = Result<Vec<u8>, Failure>> + Send>;

/// One stored result row bound for flattening against the timeline columns.
pub(crate) struct StoredRow<'a> {
    row: &'a Value,
}
impl<'a> StoredRow<'a> {
    /// Bind one parsed store row without validating it.
    pub(crate) fn new(row: &'a Value) -> Self {
        Self { row }
    }
    /// Align this row with the flattened timeline columns.
    pub(crate) fn values(&self) -> Result<Vec<Value>, Failure> {
        let row = self.row;
        let mut values = vec![
            Reading::new(&row["tick"], "tick").number()?,
            Reading::new(&row["t_s"], "t_s").number()?,
        ];
        for position in ["gnb_position_m", "ue_position_m"] {
            let vector = Reading::new(&row[position], position).vector()?;
            if vector.len() != 3 {
                return Err(format!("{position} must contain three components").into());
            }
            for (axis, value) in ["x", "y", "z"].into_iter().zip(vector) {
                values.push(Reading::new(value, &format!("{position}_{axis}")).number()?);
            }
        }
        for orientation in ["gnb_orientation", "ue_orientation"] {
            for field in ["bearing_deg", "downtilt_deg", "slant_deg"] {
                let name = format!("{orientation}_{field}");
                values.push(Reading::new(&row[orientation][field], &name).number()?);
            }
        }
        values.extend(BudgetObservation::new(row).values()?);
        Ok(values)
    }
}

/// The flattened timeline table read one stored row at a time from the job-owned
/// result store, keeping arbitrarily large results out of server memory.
pub(crate) struct TimelineTable {
    path: PathBuf,
}
impl TimelineTable {
    /// Bind the job-owned result store path without touching the filesystem.
    pub(crate) fn new(path: PathBuf) -> Self {
        Self { path }
    }
    /// The ordered flattened columns shared by the JSON and CSV representations.
    pub(crate) fn columns(&self) -> Vec<Column> {
        let mut columns = vec![Column::number("tick", "1"), Column::number("t_s", "s")];
        for position in ["gnb_position_m", "ue_position_m"] {
            for axis in ["x", "y", "z"] {
                columns.push(Column::number(format!("{position}_{axis}"), "m"));
            }
        }
        for orientation in ["gnb_orientation", "ue_orientation"] {
            for field in ["bearing_deg", "downtilt_deg", "slant_deg"] {
                columns.push(Column::number(format!("{orientation}_{field}"), "deg"));
            }
        }
        columns.extend(BudgetColumns::new().columns());
        columns
    }
}

/// The streamed row representations of one flattened table.
pub(crate) trait StreamingRows {
    /// The stored rows serialized one JSON array element at a time.
    fn json_elements(&self) -> Result<StreamedRowBytes, Failure>;
    /// The flattened record objects serialized one JSON array element at a time.
    fn json_records(&self) -> Result<StreamedRowBytes, Failure>;
    /// The flattened rows encoded as RFC 4180 records one at a time.
    fn csv_records(&self) -> Result<StreamedRowBytes, Failure>;
}
impl StreamingRows for TimelineTable {
    fn json_elements(&self) -> Result<StreamedRowBytes, Failure> {
        Ok(Box::new(ResultStore::new(&self.path).reader()?.map(
            |row| row.and_then(|row| serde_json::to_vec(&row).map_err(Failure::from)),
        )))
    }
    fn json_records(&self) -> Result<StreamedRowBytes, Failure> {
        let columns = self.columns();
        Ok(Box::new(ResultStore::new(&self.path).reader()?.map(
            move |row| {
                row.and_then(|row| {
                    let values = StoredRow::new(&row).values()?;
                    serde_json::to_vec(&Record::new(&columns, &values).render()?)
                        .map_err(Failure::from)
                })
            },
        )))
    }
    fn csv_records(&self) -> Result<StreamedRowBytes, Failure> {
        let csv = Csv::new(self.columns());
        Ok(Box::new(ResultStore::new(&self.path).reader()?.map(
            move |row| {
                row.and_then(|row| CsvEncoding::record(&csv, &StoredRow::new(&row).values()?))
            },
        )))
    }
}

#[cfg(test)]
mod tests;
