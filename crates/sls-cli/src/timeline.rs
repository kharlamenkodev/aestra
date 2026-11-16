use crate::Table;
use serde::Deserialize;
use serde_json::{Value, json};
use sls_server::Failure;
use std::fmt::Write;

pub(crate) struct TimelineTable<'a> {
    result: &'a Value,
    page: usize,
}
impl<'a> TimelineTable<'a> {
    pub(crate) fn new(result: &'a Value, page: usize) -> Self {
        Self { result, page }
    }
}
#[derive(Deserialize)]
struct Row {
    tick: usize,
    t_s: f64,
    gnb_position_m: [f64; 3],
    ue_position_m: [f64; 3],
    gnb_orientation: Orientation,
    ue_orientation: Orientation,
}
#[derive(Deserialize)]
struct Orientation {
    bearing_deg: f64,
    downtilt_deg: f64,
    slant_deg: f64,
}
impl Table for TimelineTable<'_> {
    fn text(&self) -> Result<String, Failure> {
        let rows = self.result["observation"]["rows"]
            .as_array()
            .ok_or("timeline rows missing")?;
        let ticks = self.result["configuration"]["ticks"]
            .as_array()
            .ok_or("resolved timeline ticks missing")?;
        if rows.is_empty() || rows.len() != ticks.len() {
            return Err("timeline table is empty or incomplete".into());
        }
        let parsed: Vec<Row> = serde_json::from_value(json!(rows))?;
        if parsed.iter().enumerate().any(|(i, row)| row.tick != i) {
            return Err("timeline table is out of order".into());
        }
        let pages = rows.len().div_ceil(8);
        let page = self.page.min(pages - 1);
        let start = page * 8;
        let mut text = format!(
            "LOS UMa timeline; rows {}-{} of {}; page {}/{}\nConfiguration: {}\nProvenance (all rows): {}\n",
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
                "TICK {} t_s {:.9} s; gNodeB {:?} m; UE {:?} m; gNB orientation {:.9}/{:.9}/{:.9} deg; UE orientation {:.9}/{:.9}/{:.9} deg",
                row.tick,
                row.t_s,
                row.gnb_position_m,
                row.ue_position_m,
                row.gnb_orientation.bearing_deg,
                row.gnb_orientation.downtilt_deg,
                row.gnb_orientation.slant_deg,
                row.ue_orientation.bearing_deg,
                row.ue_orientation.downtilt_deg,
                row.ue_orientation.slant_deg
            )?;
            text.push_str(&crate::budget::BudgetTable::new(&json!({"observation":value})).text()?);
        }
        Ok(text)
    }
}

#[cfg(test)]
mod tests {
    use super::TimelineTable;
    use crate::Table;

    struct PagedTimeline {
        page: usize,
    }
    impl PagedTimeline {
        fn new(page: usize) -> Self {
            Self { page }
        }
        fn windows() -> Result<(String, String, String), sls_server::Failure> {
            Ok((
                Self::new(0).window().expect("first page"),
                Self::new(1).window().expect("second page"),
                Self::new(9).window().expect("clamped page"),
            ))
        }
        fn window(&self) -> Result<String, sls_server::Failure> {
            let row = |tick: usize| {
                serde_json::json!({"tick":tick,"t_s":tick as f64 * 0.0005,
                    "gnb_position_m":[0,0,25],"ue_position_m":[100,0,1.5],
                    "gnb_orientation":{"bearing_deg":0,"downtilt_deg":0,"slant_deg":0},
                    "ue_orientation":{"bearing_deg":180,"downtilt_deg":0,"slant_deg":0},
                    "gnb":{"element_gain_dbi":5,"array_power_gain_linear":16,"total_gain_dbi":17},
                    "ue":{"element_gain_dbi":-22,"array_power_gain_linear":1,"total_gain_dbi":-22},
                    "propagation":{"path_loss_db":75,"horizontal_distance_m":100,"spatial_distance_m":102,
                        "breakpoint_m":560,"branch":"pl1"},
                    "received_signal_dbm":-30,"received_signal_w":1e-9,"noise_dbm":-90,"noise_w":1e-13,
                    "snr_db":60,"signal_integration_bandwidth_hz":20e6,"noise_equivalent_bandwidth_hz":20e6,
                    "bandwidth_convention":"matched-rectangular-channel-v1",
                    "noise_convention":"source-plus-fixed-receiver-temperature-v1"})
            };
            let result = serde_json::json!({
                "configuration":{"kind":"link.uma-los.timeline",
                    "ticks":(0..9).map(|_| serde_json::json!({"ue":{"position_m":[100,0,1.5],
                        "orientation":{"bearing_deg":180,"downtilt_deg":0,"slant_deg":0}}})).collect::<Vec<_>>()},
                "provenance":{"model_revision":"uma-los-timeline-v1"},
                "observation":{"rows":(0..9).map(row).collect::<Vec<_>>()}});
            let text = TimelineTable::new(&result, self.page).text()?;
            Ok(text
                .lines()
                .next()
                .ok_or("timeline window missing")?
                .to_owned())
        }
    }

    #[test]
    fn pages_nine_rows_and_clamps_beyond_the_last_page() {
        assert_eq!(
            PagedTimeline::windows().expect("render nine-row pages"),
            (
                "LOS UMa timeline; rows 0-7 of 9; page 1/2".to_owned(),
                "LOS UMa timeline; rows 8-8 of 9; page 2/2".to_owned(),
                "LOS UMa timeline; rows 8-8 of 9; page 2/2".to_owned(),
            ),
            "a nine-row timeline must page at eight rows and clamp pages beyond the last"
        );
    }
}
