use crate::Table;
use serde::Deserialize;
use sls_server::Failure;

pub(crate) struct BudgetTable<'a> {
    result: &'a serde_json::Value,
}
impl<'a> BudgetTable<'a> {
    pub(crate) fn new(result: &'a serde_json::Value) -> Self {
        Self { result }
    }
}
#[derive(Deserialize)]
struct Endpoint {
    element_gain_dbi: f64,
    array_power_gain_linear: f64,
    total_gain_dbi: f64,
}
#[derive(Deserialize)]
struct Path {
    path_loss_db: f64,
    horizontal_distance_m: f64,
    spatial_distance_m: f64,
    breakpoint_m: f64,
    branch: String,
}
#[derive(Deserialize)]
struct Observation {
    gnb: Endpoint,
    ue: Endpoint,
    propagation: Path,
    received_signal_dbm: f64,
    received_signal_w: f64,
    noise_dbm: f64,
    noise_w: f64,
    snr_db: f64,
    signal_integration_bandwidth_hz: f64,
    noise_equivalent_bandwidth_hz: f64,
    bandwidth_convention: String,
    noise_convention: String,
}
impl Table for BudgetTable<'_> {
    fn text(&self) -> Result<String, Failure> {
        let r: Observation = serde_json::from_value(self.result["observation"].clone())?;
        Ok(format!(
            "UMa LOS link budget: aggregate received signal {:.9} dBm ({:.9e} W); noise {:.9} dBm ({:.9e} W); SNR {:.9} dB\nPropagation loss {:.9} dB; horizontal {:.9} m, 3D {:.9} m, breakpoint {:.9} m ({})\ngNodeB element {:.9} dBi, array {:.9} linear, total {:.9} dBi\nUE element {:.9} dBi, array {:.9} linear, total {:.9} dBi\nSignal integration {} Hz; noise equivalent {} Hz; {}; {} (NF reference 290 K)\n",
            r.received_signal_dbm,
            r.received_signal_w,
            r.noise_dbm,
            r.noise_w,
            r.snr_db,
            r.propagation.path_loss_db,
            r.propagation.horizontal_distance_m,
            r.propagation.spatial_distance_m,
            r.propagation.breakpoint_m,
            r.propagation.branch,
            r.gnb.element_gain_dbi,
            r.gnb.array_power_gain_linear,
            r.gnb.total_gain_dbi,
            r.ue.element_gain_dbi,
            r.ue.array_power_gain_linear,
            r.ue.total_gain_dbi,
            r.signal_integration_bandwidth_hz,
            r.noise_equivalent_bandwidth_hz,
            r.bandwidth_convention,
            r.noise_convention
        ))
    }
}
