use crate::Table;
use serde::Deserialize;
use sls_server::Failure;

pub(crate) struct PropagationTable<'a> {
    result: &'a serde_json::Value,
}
impl<'a> PropagationTable<'a> {
    pub(crate) fn new(result: &'a serde_json::Value) -> Self {
        Self { result }
    }
}
#[derive(Deserialize)]
struct Observation {
    path_loss_db: f64,
    horizontal_distance_m: f64,
    spatial_distance_m: f64,
    breakpoint_m: f64,
    branch: Branch,
}
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Branch {
    Pl1,
    Pl2,
}
impl Table for PropagationTable<'_> {
    fn text(&self) -> Result<String, Failure> {
        let row: Observation = serde_json::from_value(self.result["observation"].clone())?;
        let branch = match row.branch {
            Branch::Pl1 => "PL1",
            Branch::Pl2 => "PL2",
        };
        Ok(format!(
            "UMa outdoor LOS propagation attenuation {:.9} dB; horizontal {:.9} m; 3D {:.9} m; breakpoint {:.9} m ({branch}); no shadow fading; antenna gains separate\n",
            row.path_loss_db, row.horizontal_distance_m, row.spatial_distance_m, row.breakpoint_m
        ))
    }
}
