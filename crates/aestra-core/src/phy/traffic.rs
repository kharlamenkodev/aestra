use super::{PhyChannel, PhyMessage};

/// The traffic-source contract of the layer above a full-duplex node's
/// transmit PHY (the gNodeB's PDSCH load or a UE's PUSCH load).
///
/// The source turns the per-job immutable load into the transport blocks one
/// tick carries. It keeps no queue and no buffer: the block count is a pure
/// function of the configured bitrate, the slot duration, and the block
/// size, so the source is deterministic and reproducible, and bits above the
/// per-slot capacity are simply not offered.
pub trait TrafficSource {
    /// The transport blocks this source offers for one tick at the
    /// configured TBS.
    fn blocks_for_tick(&self, tick_index: u64, slot_s: f64, tbs: u64) -> Vec<PhyMessage>;
}

/// A constant-bitrate source with a configurable bitrate and channel.
///
/// Capacity formula (documented for the saturation tests): one tick is one
/// slot, and one slot at the configured MCS/TBS carries exactly one
/// transport block — single codeword, single layer, with RB/RE accounting
/// out of scope. The per-tick capacity is therefore `tbs` bits, i.e. one
/// block, and the capacity bitrate is `tbs / slot_s`. Every tick offers
/// `floor(bitrate_bps * slot_s / tbs)` whole transport blocks capped at that
/// capacity, so a configured bitrate above capacity saturates at one block
/// per tick: full buffer is exactly this saturation limit, not a separate
/// model.
pub struct CbrTrafficSource {
    bitrate_bps: f64,
    mcs: u8,
    channel: PhyChannel,
}
impl CbrTrafficSource {
    /// Bind the immutable per-job bitrate, MCS and channel without emitting.
    pub fn new(bitrate_bps: f64, mcs: u8, channel: PhyChannel) -> Self {
        Self {
            bitrate_bps,
            mcs,
            channel,
        }
    }
}
impl TrafficSource for CbrTrafficSource {
    fn blocks_for_tick(&self, _tick_index: u64, slot_s: f64, tbs: u64) -> Vec<PhyMessage> {
        let offered = (self.bitrate_bps * slot_s / tbs as f64).floor() as u64;
        let capacity_blocks: u64 = 1;
        (0..offered.min(capacity_blocks))
            .map(|_| PhyMessage {
                channel: self.channel,
                mcs: self.mcs,
                tbs,
                payload: Vec::new(),
            })
            .collect()
    }
}
