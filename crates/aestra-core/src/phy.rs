//! Per-node protocol stacks whose bottom layer is a channel-agnostic data PHY.
//!
//! Every node — the gNodeB and each UE — encapsulates exactly one [`Stack`];
//! the timeline drives a node only through its tick-simulation contract and
//! never reaches into the layers. The receiving PHY demultiplexes an incoming
//! [`PhyMessage`] on its channel tag, runs the channel-aware BLER lookup
//! against the immutable curve repository, and draws a seeded pass/fail
//! verdict: the block errors when a uniform `u` in `[0, 1)` satisfies
//! `u < BLER`. BLER is a probability, never a hard SNR threshold, and the
//! effective SNR equals the deterministic link-budget SNR — no
//! effective-SINR aggregation is introduced for the single-path LOS link.
//! Each full-duplex stack adds a direction-parameterized [`TrafficLoad`]
//! layer above its PHY: the first traffic model is constant bitrate, emitting
//! whole PDSCH (downlink) or PUSCH (uplink) transport blocks per tick and
//! saturating at the one-block-per-slot capacity.

mod bler;
mod prng;
mod traffic;

pub use bler::{BlerCurve, BlerCurveRepository, CurveFamilies, PhyError};
pub use prng::{DrawStream, Prng};
pub use traffic::{CbrTrafficSource, TrafficSource};

use crate::LinkBudget;
use std::sync::Arc;

/// A physical channel selecting its own BLER curve family.
///
/// PDSCH and PUSCH are LDPC data channels while PDCCH and PUCCH are polar
/// control channels, so their AWGN BLER families differ and are never
/// shared. Only the PDSCH family is generated offline; the server resolves
/// PUSCH to a load-time copy of the PDSCH curves under the TS 38.214 Table
/// 5.1.3.1-1 equivalence. The control-channel tags have no curve family and
/// exist so the demultiplexer rejects them explicitly instead of guessing
/// from the payload or the SNR.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PhyChannel {
    /// The downlink shared data channel; the only offline-generated family.
    Pdsch,
    /// The uplink shared data channel; resolved by the server's load-time
    /// copy of the PDSCH curves.
    Pusch,
    /// The downlink control channel; no curve family.
    Pdcch,
    /// The uplink control channel; no curve family.
    Pucch,
}
impl std::fmt::Display for PhyChannel {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Pdsch => write!(output, "PDSCH"),
            Self::Pusch => write!(output, "PUSCH"),
            Self::Pdcch => write!(output, "PDCCH"),
            Self::Pucch => write!(output, "PUCCH"),
        }
    }
}

/// One physical-layer message carrying its channel identity on the tag.
///
/// In a real NR receiver the demultiplexing reads the resource grid; this
/// system-level model has no waveform or resource grid, so the discriminator
/// rides on the message itself and is never inferred from the payload or the
/// SNR.
#[derive(Clone, Debug, PartialEq)]
pub struct PhyMessage {
    /// The physical channel the message belongs to.
    pub channel: PhyChannel,
    /// The TS 38.214 Table 1 MCS index.
    pub mcs: u8,
    /// The transport-block size in bits.
    pub tbs: u64,
    /// The carried payload; the error model never inspects it.
    pub payload: Vec<u8>,
}

/// The direction of one full-duplex link exchange: the gNodeB transmits
/// PDSCH to the UE on the downlink and receives PUSCH from the UE on the
/// uplink. Both directions run independently at every tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkDirection {
    /// gNodeB-to-UE shared data transmission (PDSCH).
    Downlink,
    /// UE-to-gNodeB shared data transmission (PUSCH).
    Uplink,
}
impl LinkDirection {
    /// The data channel a traffic load in this direction emits.
    fn channel(self) -> PhyChannel {
        match self {
            Self::Downlink => PhyChannel::Pdsch,
            Self::Uplink => PhyChannel::Pusch,
        }
    }
}
impl std::fmt::Display for LinkDirection {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Downlink => write!(output, "downlink"),
            Self::Uplink => write!(output, "uplink"),
        }
    }
}

/// The delivery decision for one received transport block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Verdict {
    /// The block passed the seeded draw; goodput is the delivered TBS in bits.
    Delivered {
        /// The looked-up BLER that drove the draw.
        bler: f64,
        /// The delivered transport-block size in bits.
        goodput: u64,
    },
    /// The block failed the seeded draw.
    Errored {
        /// The looked-up BLER that drove the draw.
        bler: f64,
    },
}

/// The PHY-layer contract: a transmit half and a receive half, both carried
/// by every full-duplex node (the gNodeB and each UE).
pub trait PhyLayer {
    /// The transmit half: emit a transport block offered by the layer above
    /// as the message this PHY puts on the channel.
    fn transmit(&self, block: PhyMessage) -> PhyMessage;
    /// The receive half: demultiplex the message on its channel tag, look up
    /// the BLER, and decide delivery with the seeded draw.
    fn receive(&mut self, message: &PhyMessage, snr_db: f64) -> Result<Verdict, PhyError>;
}

/// The channel-agnostic data PHY layer: transmit and receive halves on any
/// generated data channel.
///
/// The miss-detection decision belongs to the receive half: it demultiplexes
/// on the message's channel tag, runs the channel-aware BLER lookup (which
/// rejects channels without a generated family), and draws from its own
/// per-instance seeded PRNG stream. The immutable curve repository is shared
/// by every PHY layer in a job.
pub struct DataPhy {
    curves: Arc<dyn BlerCurveRepository>,
    draw: Box<dyn DrawStream>,
}
impl DataPhy {
    /// Bind the shared curve repository and this layer's seeded draw stream.
    pub fn new(curves: Arc<dyn BlerCurveRepository>, draw: Box<dyn DrawStream>) -> Self {
        Self { curves, draw }
    }
}
impl PhyLayer for DataPhy {
    fn transmit(&self, block: PhyMessage) -> PhyMessage {
        // The system-level model has no waveform: emitting the channel-tagged
        // message is the whole transmission.
        block
    }
    fn receive(&mut self, message: &PhyMessage, snr_db: f64) -> Result<Verdict, PhyError> {
        let bler = self
            .curves
            .bler(message.channel, snr_db, message.mcs, message.tbs)?;
        Ok(if self.draw.next_uniform() < bler {
            Verdict::Errored { bler }
        } else {
            Verdict::Delivered {
                bler,
                goodput: message.tbs,
            }
        })
    }
}

/// One node's protocol stack; its first layer is the channel-agnostic data PHY.
///
/// A full-duplex stack owns one [`DataPhy`] (receiving the peer's data
/// channel) plus one [`TrafficLoad`] above it (emitting this node's own data
/// channel). A receive-only stack leaves the load absent as an explicit
/// configuration choice, not a missing dependency.
pub struct Stack {
    phy: Box<dyn PhyLayer>,
    load: Option<TrafficLoad>,
}
impl Stack {
    /// Bind a receive-only stack without a traffic load, without evaluating it.
    pub fn new(phy: Box<dyn PhyLayer>) -> Self {
        Self { phy, load: None }
    }
    /// Bind a full-duplex stack with a directional traffic load above the PHY,
    /// without evaluating either half.
    pub fn transmitting(phy: Box<dyn PhyLayer>, load: TrafficLoad) -> Self {
        Self {
            phy,
            load: Some(load),
        }
    }
}
impl PhyLayer for Stack {
    fn transmit(&self, block: PhyMessage) -> PhyMessage {
        self.phy.transmit(block)
    }
    fn receive(&mut self, message: &PhyMessage, snr_db: f64) -> Result<Verdict, PhyError> {
        self.phy.receive(message, snr_db)
    }
}
impl TickEvaluation for Stack {
    fn simulate_tick<F>(
        &mut self,
        _frame: &F,
        _link: &LinkBudget,
    ) -> Result<Vec<PhyMessage>, PhyError> {
        let Some(load) = &mut self.load else {
            return Ok(Vec::new());
        };
        let offered = load.offer()?;
        Ok(offered
            .into_iter()
            .map(|block| self.phy.transmit(block))
            .collect())
    }
}

/// The per-tick drive contract of one node.
///
/// The timeline loops over nodes and triggers each node's tick simulation;
/// it never reaches into the stack's layers directly.
pub trait TickEvaluation {
    /// Drive this node for one tick.
    ///
    /// A full-duplex tick runs the node's directional traffic load above its
    /// PHY and yields the channel-tagged data messages the caller routes to
    /// the peer; a load-less stack yields no messages. The peer's receive half
    /// is then driven per emitted block. The frame and link are the caller's
    /// per-tick inputs.
    fn simulate_tick<F>(
        &mut self,
        frame: &F,
        link: &LinkBudget,
    ) -> Result<Vec<PhyMessage>, PhyError>;
}

/// A full-duplex node's transmit half above the PHY: the direction-parameterized
/// traffic source bound to the immutable per-job slot duration and block size,
/// driven by the stack's tick clock.
///
/// The source is composed here, above the PHY, rather than per tick: the
/// direction, bitrate, MCS, slot duration, and TBS are per-job immutable inputs,
/// and the tick clock is the only state the load carries — never a queue.
pub struct TrafficLoad {
    direction: LinkDirection,
    source: Box<dyn TrafficSource>,
    slot_s: f64,
    tbs: u64,
    tick_index: u64,
}
impl TrafficLoad {
    /// Bind the load direction, traffic source and immutable per-job timing
    /// without emitting.
    pub fn new(
        direction: LinkDirection,
        source: Box<dyn TrafficSource>,
        slot_s: f64,
        tbs: u64,
    ) -> Self {
        Self {
            direction,
            source,
            slot_s,
            tbs,
            tick_index: 0,
        }
    }
    /// The transport blocks the source offers for the next tick, rejecting a
    /// source whose channel contradicts the load's link direction.
    fn offer(&mut self) -> Result<Vec<PhyMessage>, PhyError> {
        let blocks = self
            .source
            .blocks_for_tick(self.tick_index, self.slot_s, self.tbs);
        self.tick_index += 1;
        if let Some(block) = blocks
            .iter()
            .find(|block| block.channel != self.direction.channel())
        {
            return Err(PhyError::DirectionChannel {
                direction: self.direction,
                channel: block.channel,
            });
        }
        Ok(blocks)
    }
}

/// One endpoint of the scenario: the gNodeB or a UE.
///
/// The node owns its protocol machinery end to end: it encapsulates exactly
/// one full-duplex stack — including the directional traffic source layer
/// above the PHY (downlink on the gNodeB, uplink on the UE) — and per-tick
/// simulation is driven through the tick-simulation contract rather than by
/// reaching into the layers.
pub struct Node {
    node_id: String,
    stack: Stack,
}
impl Node {
    /// Bind the node identity and its encapsulated stack without evaluating.
    pub fn new(node_id: &str, stack: Stack) -> Self {
        Self {
            node_id: node_id.to_owned(),
            stack,
        }
    }
}
impl std::fmt::Display for Node {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(output, "{}", self.node_id)
    }
}
impl PhyLayer for Node {
    fn transmit(&self, block: PhyMessage) -> PhyMessage {
        self.stack.transmit(block)
    }
    fn receive(&mut self, message: &PhyMessage, snr_db: f64) -> Result<Verdict, PhyError> {
        self.stack.receive(message, snr_db)
    }
}
impl TickEvaluation for Node {
    fn simulate_tick<F>(
        &mut self,
        frame: &F,
        link: &LinkBudget,
    ) -> Result<Vec<PhyMessage>, PhyError> {
        self.stack.simulate_tick(frame, link)
    }
}
