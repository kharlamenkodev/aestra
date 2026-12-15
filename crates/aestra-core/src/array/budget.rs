use super::{ArrayLink, ArrayResponse};
use crate::{InputValidity, InvalidInput, LosBranch, LosError, Propagation};

/// Aggregate radio assumptions; bandwidth is the common rectangular signal/noise passband.
#[derive(Clone)]
pub struct Radio {
    tx_power_dbm: f64,
    bandwidth: f64,
    scs: f64,
    temperature: f64,
    rx_noise_figure_db: f64,
}
impl Radio {
    /// Bind transmit power dBm, bandwidth Hz, metadata SCS Hz, source kelvin and receiver NF dB.
    pub fn new(
        tx_power_dbm: f64,
        bandwidth: f64,
        scs: f64,
        temperature: f64,
        rx_noise_figure_db: f64,
    ) -> Self {
        Self {
            tx_power_dbm,
            bandwidth,
            scs,
            temperature,
            rx_noise_figure_db,
        }
    }
}

impl InputValidity for Radio {
    type Error = BudgetError;
    fn validity(&self) -> Result<(), Self::Error> {
        for (field, value, minimum, maximum) in [
            ("tx_power_dbm", self.tx_power_dbm, -100.0, 100.0),
            ("channel_bandwidth_hz", self.bandwidth, 1e6, 400e6),
            ("source_temperature_k", self.temperature, 1.0, 2000.0),
            ("rx_noise_figure_db", self.rx_noise_figure_db, 0.0, 40.0),
        ] {
            if !value.is_finite() || !(minimum..=maximum).contains(&value) {
                return Err(BudgetError::Radio(InvalidInput {
                    field,
                    value,
                    minimum,
                    maximum,
                }));
            }
        }
        if ![15000.0, 30000.0, 60000.0, 120000.0, 240000.0].contains(&self.scs) {
            return Err(BudgetError::SubcarrierSpacing(self.scs));
        }
        Ok(())
    }
}
impl Radio {
    fn noise_w(&self) -> Result<f64, BudgetError> {
        self.validity()?;
        Ok(1.380649e-23
            * self.bandwidth
            * (self.temperature + 290.0 * (10.0_f64.powf(self.rx_noise_figure_db / 10.0) - 1.0)))
    }
}

/// A static outdoor link whose antenna and propagation geometry share the same centers.
pub struct LinkBudget {
    link: ArrayLink,
    radio: Radio,
}
impl LinkBudget {
    /// Bind the accepted antenna link and aggregate radio assumptions.
    pub fn new(link: ArrayLink, radio: Radio) -> Self {
        Self { link, radio }
    }
}
/// A caller-owned representation at the numerical evaluation boundary.
///
/// Implementations turn validated quantities into their own report or observation;
/// the core neither stores a result data bag nor depends on a serialization format.
pub trait BudgetReport {
    /// The caller's representation, independent of the numerical engine.
    type Observation;
    /// Represent the complete budget only after every numerical check succeeds.
    ///
    /// Endpoint gains follow the link's transmit-then-receive order (gNodeB then
    /// UE on the downlink, UE then gNodeB on the uplink):
    /// [element dBi, array power linear, total dBi].
    /// Propagation is [loss dB, horizontal m, spatial m, breakpoint m] and branch.
    /// Powers are received signal then input-referred noise, each [watts, dBm],
    /// over the common passband. SNR is the noise-only power ratio in dB.
    fn observation(
        &self,
        endpoint_gains: [[f64; 3]; 2],
        propagation: ([f64; 4], LosBranch),
        powers: [[f64; 2]; 2],
        snr_db: f64,
    ) -> Self::Observation;
}

/// Complete budget evaluation, independent of serialization and transport.
pub trait BudgetEvaluation {
    /// Calculate once and represent the validated result through the supplied report.
    fn budget<R: BudgetReport>(&self, report: &R) -> Result<R::Observation, BudgetError>;
}
impl BudgetEvaluation for LinkBudget {
    fn budget<R: BudgetReport>(&self, report: &R) -> Result<R::Observation, BudgetError> {
        let noise = self.radio.noise_w()?;
        let path = self.link.outdoor_path();
        let loss = path.attenuation_db().map_err(BudgetError::Propagation)?;
        let elements = self
            .link
            .element_observations()
            .map_err(BudgetError::Antenna)?;
        let factors = self.link.array_factors().map_err(BudgetError::Antenna)?;
        let mut gains = [[0.0; 3]; 2];
        for (i, endpoint) in self.link.endpoint_names().into_iter().enumerate() {
            let [re, im] = factors[i];
            let array = re * re + im * im;
            if array == 0.0 {
                return Err(BudgetError::ZeroResponse(endpoint));
            }
            if array <= 1e-22 {
                return Err(BudgetError::UnresolvedResponse(endpoint, array));
            }
            if !array.is_finite() {
                return Err(BudgetError::Representation(endpoint, array));
            }
            gains[i] = [elements[i][2], array, elements[i][2] + 10.0 * array.log10()];
        }
        let received_dbm = self.radio.tx_power_dbm + gains[0][2] + gains[1][2] - loss;
        let received_w = 10.0_f64.powf((received_dbm - 30.0) / 10.0);
        if !received_w.is_normal() {
            return Err(BudgetError::Representation("received_signal_w", received_w));
        }
        let [horizontal, spatial] = path.distances_m().map_err(BudgetError::Propagation)?;
        let noise_dbm = 10.0 * noise.log10() + 30.0;
        Ok(report.observation(
            gains,
            (
                [
                    loss,
                    horizontal,
                    spatial,
                    path.breakpoint_m().map_err(BudgetError::Propagation)?,
                ],
                path.branch().map_err(BudgetError::Propagation)?,
            ),
            [[received_w, received_dbm], [noise, noise_dbm]],
            received_dbm - noise_dbm,
        ))
    }
}
/// Original scientific cause retained without fabricated finite output.
#[derive(Debug)]
pub enum BudgetError {
    /// Aggregate radio parameter outside the finite support envelope.
    Radio(InvalidInput),
    /// SCS is validated metadata from the documented discrete set.
    SubcarrierSpacing(f64),
    /// Accepted antenna model rejected its input.
    Antenna(InvalidInput),
    /// Accepted UMa LOS model rejected its input.
    Propagation(LosError),
    /// Exact zero array response has no finite logarithmic gain; endpoint named.
    ZeroResponse(&'static str),
    /// Nonzero residual below the accepted 1e-11 absolute array-factor resolution.
    UnresolvedResponse(&'static str, f64),
    /// Derived value cannot be represented as a finite positive normal binary64.
    Representation(&'static str, f64),
}
impl std::fmt::Display for BudgetError {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Radio(e) => write!(output, "radio: {e}"),
            Self::Antenna(e) => write!(output, "antenna: {e}"),
            Self::Propagation(e) => write!(output, "propagation: {e}"),
            Self::SubcarrierSpacing(v) => write!(
                output,
                "subcarrier_spacing_hz: observed {v}; expected 15000,30000,60000,120000,240000"
            ),
            Self::ZeroResponse(e) => write!(
                output,
                "zero_array_response at {e}: expected positive array power for finite logarithmic gain"
            ),
            Self::UnresolvedResponse(endpoint, v) => write!(
                output,
                "unresolved_array_response at {endpoint}: observed {v} linear; expected array power above 1e-22 for resolved logarithmic gain"
            ),
            Self::Representation(field, v) => write!(
                output,
                "unrepresentable {field}: observed {v}; expected finite positive normal power"
            ),
        }
    }
}
impl std::error::Error for BudgetError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Radio(e) | Self::Antenna(e) => Some(e),
            Self::Propagation(e) => Some(e),
            _ => None,
        }
    }
}
