use crate::Table;
use serde::Deserialize;
use serde_json::{Value, json};
use sls_server::Failure;
use std::fmt::Write;

pub(crate) struct DistanceTable<'a> {
    result: &'a Value,
    page: usize,
}
impl<'a> DistanceTable<'a> {
    pub(crate) fn new(result: &'a Value, page: usize) -> Self {
        Self { result, page }
    }
}
#[derive(Deserialize)]
struct Row {
    index: usize,
    sample_distance_m: f64,
    gnb_position_m: [f64; 3],
    ue_position_m: [f64; 3],
    global_direction: Angles,
    gnb: Angles,
    ue: Angles,
}
#[derive(Deserialize)]
struct Angles {
    zenith_deg: f64,
    azimuth_deg: f64,
}
impl Table for DistanceTable<'_> {
    fn text(&self) -> Result<String, Failure> {
        let rows = self.result["observation"]["rows"]
            .as_array()
            .ok_or("distance rows missing")?;
        let distances: Vec<f64> = serde_json::from_value(
            self.result["configuration"]["grid"]["resolved_distances_m"].clone(),
        )?;
        if rows.is_empty() || rows.len() > 256 || rows.len() != distances.len() {
            return Err("distance table is empty, oversized or incomplete".into());
        }
        let parsed: Vec<Row> = serde_json::from_value(json!(rows))?;
        if parsed
            .iter()
            .enumerate()
            .any(|(i, row)| row.index != i || row.sample_distance_m != distances[i])
        {
            return Err("distance table is out of order or disagrees with resolved grid".into());
        }
        let pages = rows.len().div_ceil(8);
        let page = self.page.min(pages - 1);
        let start = page * 8;
        let mut text = format!(
            "LOS distance sweep; rows {}-{} of {}; page {}/{}\nConfiguration: {}\nProvenance (all rows): {}\n",
            start,
            (start + 7).min(rows.len() - 1),
            rows.len(),
            page + 1,
            pages,
            self.result["configuration"],
            self.result["provenance"]
        );
        for (row, value) in parsed.iter().zip(rows).skip(start).take(8) {
            writeln!(
                text,
                "ROW {} horizontal sample {:.9} m; gNodeB {:?} m; UE {:?} m\nGlobal zenith {:.9} deg, azimuth {:.9} deg; local gNB {:.9}/{:.9} deg; UE {:.9}/{:.9} deg",
                row.index,
                row.sample_distance_m,
                row.gnb_position_m,
                row.ue_position_m,
                row.global_direction.zenith_deg,
                row.global_direction.azimuth_deg,
                row.gnb.zenith_deg,
                row.gnb.azimuth_deg,
                row.ue.zenith_deg,
                row.ue.azimuth_deg
            )?;
            text.push_str(&crate::budget::BudgetTable::new(&json!({"observation":value})).text()?);
        }
        Ok(text)
    }
}
