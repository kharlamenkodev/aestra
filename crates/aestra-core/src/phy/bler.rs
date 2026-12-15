use super::{LinkDirection, PhyChannel};
use std::collections::BTreeMap;

/// One versioned AWGN BLER-vs-SNR curve for a fixed (channel, MCS, TBS).
///
/// `points` are `(snr_db, bler)` pairs sorted ascending by SNR, generated
/// offline at exactly these block sizes; no interpolation across block
/// sizes or MCS indices is valid.
#[derive(Clone)]
pub struct BlerCurve {
    channel: PhyChannel,
    mcs: u8,
    tbs: u64,
    points: Vec<(f64, f64)>,
}
impl BlerCurve {
    /// Bind the curve identity and its SNR-sorted points without validation.
    pub fn new(channel: PhyChannel, mcs: u8, tbs: u64, points: Vec<(f64, f64)>) -> Self {
        Self {
            channel,
            mcs,
            tbs,
            points,
        }
    }
    /// The BLER at an SNR inside the generated grid: exact at grid points,
    /// linear in SNR between adjacent grid points, rejected outside the grid.
    fn bler_at(&self, snr_db: f64) -> Result<f64, PhyError> {
        let (Some((minimum, _)), Some((maximum, _))) = (self.points.first(), self.points.last())
        else {
            return Err(PhyError::EmptyCurve {
                channel: self.channel,
                mcs: self.mcs,
                tbs: self.tbs,
            });
        };
        if !snr_db.is_finite() || snr_db < *minimum || snr_db > *maximum {
            return Err(PhyError::Snr {
                observed: snr_db,
                minimum: *minimum,
                maximum: *maximum,
            });
        }
        match self
            .points
            .binary_search_by(|(point, _)| point.total_cmp(&snr_db))
        {
            Ok(index) => Ok(self.points[index].1),
            Err(upper) => {
                let (lower_snr, lower_bler) = self.points[upper - 1];
                let (upper_snr, upper_bler) = self.points[upper];
                Ok(lower_bler
                    + (upper_bler - lower_bler) * (snr_db - lower_snr) / (upper_snr - lower_snr))
            }
        }
    }
}

/// The channel-aware BLER lookup contract.
///
/// Each physical channel selects its own curve family, so LDPC data channels
/// and polar control channels never share a family. Only the PDSCH family is
/// generated offline; the server emits a load-time PUSCH copy of those curves
/// under the TS 38.214 Table 5.1.3.1-1 equivalence, while a lookup against a
/// channel without a curve family is rejected.
pub trait BlerCurveRepository {
    /// The transport-block BLER at `(channel, snr_db, mcs, tbs)`.
    ///
    /// Out-of-range inputs are rejected explicitly, never silently
    /// interpolated: an unknown channel, an SNR outside the generated grid
    /// (including non-finite), an MCS without a generated curve, or a TBS
    /// outside the generated block-size set.
    fn bler(&self, channel: PhyChannel, snr_db: f64, mcs: u8, tbs: u64) -> Result<f64, PhyError>;
}

/// The immutable, versioned curve repository shared by every PHY layer in a job.
pub struct CurveFamilies {
    curves: BTreeMap<(PhyChannel, u8, u64), BlerCurve>,
}
impl CurveFamilies {
    /// Bind the supplied typed curves without validation or calculation.
    pub fn new(curves: Vec<BlerCurve>) -> Self {
        Self {
            curves: curves
                .into_iter()
                .map(|curve| ((curve.channel, curve.mcs, curve.tbs), curve))
                .collect(),
        }
    }
}
impl BlerCurveRepository for CurveFamilies {
    fn bler(&self, channel: PhyChannel, snr_db: f64, mcs: u8, tbs: u64) -> Result<f64, PhyError> {
        if !self.curves.keys().any(|(family, _, _)| *family == channel) {
            return Err(PhyError::UnknownChannel(channel));
        }
        let Some(curve) = self.curves.get(&(channel, mcs, tbs)) else {
            return Err(
                if self
                    .curves
                    .keys()
                    .any(|(family, _, size)| *family == channel && *size == tbs)
                {
                    PhyError::Mcs(mcs)
                } else {
                    PhyError::Tbs(tbs)
                },
            );
        };
        curve.bler_at(snr_db)
    }
}

/// A rejected PHY lookup or an unroutable message.
#[derive(Debug, PartialEq)]
pub enum PhyError {
    /// The physical channel has no generated BLER curve family.
    UnknownChannel(PhyChannel),
    /// The SNR is non-finite or outside the generated grid.
    Snr {
        /// The rejected SNR in dB.
        observed: f64,
        /// The lowest generated grid point in dB.
        minimum: f64,
        /// The highest generated grid point in dB.
        maximum: f64,
    },
    /// The MCS index has no generated curve for the channel and TBS.
    Mcs(u8),
    /// The transport-block size is outside the generated block-size set.
    Tbs(u64),
    /// A traffic load emitted a channel that contradicts its link direction.
    DirectionChannel {
        /// The load's configured link direction.
        direction: LinkDirection,
        /// The emitted message's physical channel.
        channel: PhyChannel,
    },
    /// A curve carries no generated points and cannot answer any lookup.
    EmptyCurve {
        /// The curve's physical channel.
        channel: PhyChannel,
        /// The curve's MCS index.
        mcs: u8,
        /// The curve's transport-block size in bits.
        tbs: u64,
    },
}
impl std::fmt::Display for PhyError {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownChannel(channel) => write!(
                output,
                "unknown_channel: {channel} has no generated BLER curve family"
            ),
            Self::Snr {
                observed,
                minimum,
                maximum,
            } => write!(
                output,
                "snr_db: observed {observed}, expected finite [{minimum}, {maximum}]"
            ),
            Self::Mcs(mcs) => write!(
                output,
                "mcs: observed {mcs}, expected a generated TS 38.214 Table 1 index"
            ),
            Self::DirectionChannel { direction, channel } => write!(
                output,
                "direction_channel: {direction} load emitted {channel}, expected {}",
                match direction {
                    LinkDirection::Downlink => PhyChannel::Pdsch,
                    LinkDirection::Uplink => PhyChannel::Pusch,
                }
            ),
            Self::Tbs(tbs) => write!(
                output,
                "tbs_bits: observed {tbs}, expected a generated block size"
            ),
            Self::EmptyCurve { channel, mcs, tbs } => write!(
                output,
                "empty_curve: {channel} mcs {mcs} tbs {tbs} has no generated points"
            ),
        }
    }
}
impl std::error::Error for PhyError {}
