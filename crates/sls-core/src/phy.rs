//! Per-node protocol stacks whose bottom layer is a PDSCH-only PHY.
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

mod bler;
mod prng;

pub use bler::{BlerCurve, BlerCurveRepository, CurveFamilies, PhyError};
pub use prng::{DrawStream, Prng};

use crate::LinkBudget;
use std::sync::Arc;

/// A physical channel selecting its own BLER curve family.
///
/// PDSCH and PUSCH are LDPC data channels while PDCCH and PUCCH are polar
/// control channels, so their AWGN BLER families differ and are never
/// shared. Only the PDSCH family is generated in this milestone; the other
/// tags exist so the demultiplexer rejects them explicitly instead of
/// guessing from the payload or the SNR.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PhyChannel {
    /// The downlink shared data channel; the only generated family.
    Pdsch,
    /// The uplink shared data channel; no generated family yet.
    Pusch,
    /// The downlink control channel; no generated family yet.
    Pdcch,
    /// The uplink control channel; no generated family yet.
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

/// The receiving PHY contract: message plus link-budget SNR in, verdict out.
pub trait PhyLayer {
    /// Demultiplex the message on its channel tag, look up the BLER, and
    /// decide delivery with the seeded draw.
    fn receive(&mut self, message: &PhyMessage, snr_db: f64) -> Result<Verdict, PhyError>;
}

/// The PDSCH-only PHY layer: transmit half on the gNodeB, receive half on a UE.
///
/// The miss-detection decision belongs to the receive half: it demultiplexes
/// on the message's channel tag, runs the channel-aware BLER lookup, and
/// draws from its own per-instance seeded PRNG stream. The immutable curve
/// repository is shared by every PHY layer in a job.
pub struct PdschPhy {
    curves: Arc<dyn BlerCurveRepository>,
    draw: Box<dyn DrawStream>,
}
impl PdschPhy {
    /// Bind the shared curve repository and this layer's seeded draw stream.
    pub fn new(curves: Arc<dyn BlerCurveRepository>, draw: Box<dyn DrawStream>) -> Self {
        Self { curves, draw }
    }
}
impl PhyLayer for PdschPhy {
    fn receive(&mut self, message: &PhyMessage, snr_db: f64) -> Result<Verdict, PhyError> {
        if message.channel != PhyChannel::Pdsch {
            return Err(PhyError::UnknownChannel(message.channel));
        }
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

/// One node's protocol stack; its first layer is the PDSCH-only PHY.
///
/// The gNodeB stack gains a traffic source layer above the PHY in a later
/// milestone; the UE stacks stay PHY-only.
pub struct Stack {
    phy: Box<dyn PhyLayer>,
}
impl Stack {
    /// Bind the stack's first layer without evaluating it.
    pub fn new(phy: Box<dyn PhyLayer>) -> Self {
        Self { phy }
    }
}
impl PhyLayer for Stack {
    fn receive(&mut self, message: &PhyMessage, snr_db: f64) -> Result<Verdict, PhyError> {
        self.phy.receive(message, snr_db)
    }
}

/// The per-tick drive contract of one node.
///
/// The timeline loops over nodes and triggers each node's tick simulation;
/// it never reaches into the stack's layers directly.
pub trait TickEvaluation {
    /// Drive this node for one tick.
    ///
    /// The gNB transmit half (traffic source, then PDSCH transmission) and
    /// the UE receive half are both reached through this one method; the
    /// frame and link are the caller's per-tick inputs. A later milestone
    /// composes the gNB traffic source here.
    fn simulate_tick<F>(
        &mut self,
        frame: &F,
        link: &LinkBudget,
    ) -> Result<Vec<PhyMessage>, PhyError>;
}

/// One endpoint of the scenario: the gNodeB or a UE.
///
/// The node owns its protocol machinery end to end: it encapsulates exactly
/// one stack, and per-tick simulation is driven through the tick-simulation
/// contract rather than by reaching into the layers.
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
    fn receive(&mut self, message: &PhyMessage, snr_db: f64) -> Result<Verdict, PhyError> {
        self.stack.receive(message, snr_db)
    }
}
impl TickEvaluation for Node {
    fn simulate_tick<F>(
        &mut self,
        _frame: &F,
        _link: &LinkBudget,
    ) -> Result<Vec<PhyMessage>, PhyError> {
        todo!("a later milestone composes the gNB traffic source and the timeline wiring")
    }
}
