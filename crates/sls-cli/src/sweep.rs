use crate::Table;
use serde::Deserialize;
use serde_json::Value;
use sls_server::Failure;
use std::fmt::Write;

pub(crate) struct SweepTable<'a> {
    result: &'a Value,
    page: usize,
}
impl<'a> SweepTable<'a> {
    pub(crate) fn new(result: &'a Value, page: usize) -> Self {
        Self { result, page }
    }
}
#[derive(Deserialize)]
struct Row {
    index: usize,
    global_direction: Angles,
    gnb: Endpoint,
    ue: Endpoint,
    coefficient: Complex,
}
#[derive(Deserialize)]
struct Angles {
    zenith_deg: f64,
    azimuth_deg: f64,
}
#[derive(Deserialize)]
struct Endpoint {
    element: Element,
    array_power_gain: f64,
}
#[derive(Deserialize)]
struct Element {
    gain_dbi: f64,
}
#[derive(Deserialize)]
struct Complex {
    real: f64,
    imaginary: f64,
}
impl Table for SweepTable<'_> {
    fn text(&self) -> Result<String, Failure> {
        let rows: Vec<Row> = serde_json::from_value(self.result["observation"]["rows"].clone())?;
        let count = self.result["configuration"]["grid"]["resolved_directions_deg"]
            .as_array()
            .ok_or("resolved sweep directions missing")?
            .len();
        if rows.is_empty()
            || rows.len() != count
            || rows.iter().enumerate().any(|(i, r)| i != r.index)
        {
            return Err("sweep table is empty, incomplete or out of order".into());
        }
        let revision = self.result["provenance"]["model_revision"]
            .as_str()
            .ok_or("sweep model revision missing")?;
        let pages = rows.len().div_ceil(8);
        let page = self.page.min(pages - 1);
        let start = page * 8;
        let mut text = format!(
            "antenna sweep {revision}; rows {}-{} of {}; page {}/{}\nROW  ZENITH deg  AZIMUTH deg  gNB dBi  UE dBi  gNB/UE array power linear  coefficient real/imag\n",
            start,
            (start + 7).min(rows.len() - 1),
            rows.len(),
            page + 1,
            pages
        );
        for row in rows.iter().skip(start).take(8) {
            writeln!(
                text,
                "{}  {:.6}  {:.6}  {:.6}  {:.6}  {:.6}/{:.6}  {:.6}/{:.6}",
                row.index,
                row.global_direction.zenith_deg,
                row.global_direction.azimuth_deg,
                row.gnb.element.gain_dbi,
                row.ue.element.gain_dbi,
                row.gnb.array_power_gain,
                row.ue.array_power_gain,
                row.coefficient.real,
                row.coefficient.imaginary
            )?;
        }
        Ok(text)
    }
}
