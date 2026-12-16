//! PHY stack, channel-aware BLER lookup, seeded verdict, and CBR load contracts.
use aestra_core::{
    Antenna, ArrayLink, BlerCurve, BlerCurveRepository, CbrTrafficSource, CurveFamilies, DataPhy,
    DrawStream, LinkBudget, LinkDirection, Node, Orientation, Panel, Parameters, PhyChannel,
    PhyError, PhyLayer, PhyMessage, PositionedArray, Prng, Radio, Stack, Steering, TickEvaluation,
    TrafficLoad, TrafficSource, Verdict,
};
use serde_json::{Value, json};
use std::sync::Arc;

struct CommittedCurves;
impl CommittedCurves {
    fn data() -> Value {
        serde_json::from_str(include_str!(
            "../../../docs/science/reference/pdsch-bler/bler-curves.json"
        ))
        .expect("committed curve data")
    }
    fn repository() -> CurveFamilies {
        let curves = Self::data()["curves"]
            .as_array()
            .expect("curve list")
            .iter()
            .map(|curve| {
                let points = curve["snr_db"]
                    .as_array()
                    .expect("snr grid")
                    .iter()
                    .zip(curve["bler"].as_array().expect("bler points"))
                    .map(|(snr, bler)| {
                        (
                            snr.as_f64().expect("numeric snr"),
                            bler.as_f64().expect("numeric bler"),
                        )
                    })
                    .collect();
                BlerCurve::new(
                    PhyChannel::Pdsch,
                    u8::try_from(curve["mcs"].as_u64().expect("mcs")).expect("bounded mcs"),
                    curve["tbs_bits"].as_u64().expect("tbs"),
                    points,
                )
            })
            .collect();
        CurveFamilies::new(curves)
    }
    fn committed_bler(mcs: u64, tbs: u64, snr_db: f64) -> f64 {
        let data = Self::data();
        let curve = data["curves"]
            .as_array()
            .expect("curve list")
            .iter()
            .find(|curve| curve["mcs"] == mcs && curve["tbs_bits"] == tbs)
            .expect("committed curve");
        let index = curve["snr_db"]
            .as_array()
            .expect("snr grid")
            .iter()
            .position(|snr| snr.as_f64().expect("numeric snr") == snr_db)
            .expect("grid point");
        curve["bler"].as_array().expect("bler points")[index]
            .as_f64()
            .expect("numeric bler")
    }
}

struct Receiver {
    seed: u64,
}
impl Receiver {
    fn new(seed: u64) -> Self {
        Self { seed }
    }
    fn phy(&self) -> DataPhy {
        DataPhy::new(
            Arc::new(CommittedCurves::repository()),
            Box::new(Prng::new(self.seed)),
        )
    }
    fn verdict(&self, message: &PhyMessage, snr_db: f64) -> Result<Verdict, PhyError> {
        self.phy().receive(message, snr_db)
    }
    fn verdicts(&self, message: &PhyMessage, snr_db: f64, draws: usize) -> Vec<Verdict> {
        let mut phy = self.phy();
        (0..draws)
            .map(|_| phy.receive(message, snr_db).expect("in-range lookup"))
            .collect()
    }
}

fn pdsch(payload_bytes: u64) -> PhyMessage {
    PhyMessage {
        channel: PhyChannel::Pdsch,
        mcs: 3,
        tbs: 1024,
        payload: vec![0; usize::try_from(payload_bytes).expect("small payload")],
    }
}

#[test]
fn bler_lookup_returns_the_committed_value() {
    assert_eq!(
        CommittedCurves::repository().bler(PhyChannel::Pdsch, -3.0, 3, 1024),
        Ok(CommittedCurves::committed_bler(3, 1024, -3.0)),
        "an in-range lookup must return the exact committed BLER point"
    );
}

#[test]
fn bler_lookup_rejects_snr_below_the_grid() {
    assert_eq!(
        CommittedCurves::repository().bler(PhyChannel::Pdsch, -11.0, 3, 1024),
        Err(PhyError::Snr {
            observed: -11.0,
            minimum: -10.0,
            maximum: 30.0,
        }),
        "an SNR below the generated grid must be rejected, never extrapolated"
    );
}

#[test]
fn bler_lookup_rejects_snr_above_the_grid() {
    assert_eq!(
        CommittedCurves::repository().bler(PhyChannel::Pdsch, 31.0, 3, 1024),
        Err(PhyError::Snr {
            observed: 31.0,
            minimum: -10.0,
            maximum: 30.0,
        }),
        "an SNR above the generated grid must be rejected, never extrapolated"
    );
}

#[test]
fn bler_lookup_rejects_an_ungenerated_mcs() {
    assert_eq!(
        CommittedCurves::repository().bler(PhyChannel::Pdsch, 0.0, 2, 1024),
        Err(PhyError::Mcs(2)),
        "an MCS below the generated Table 1 rows must be rejected"
    );
}

#[test]
fn bler_lookup_rejects_an_ungenerated_tbs() {
    assert_eq!(
        CommittedCurves::repository().bler(PhyChannel::Pdsch, 0.0, 3, 4096),
        Err(PhyError::Tbs(4096)),
        "a TBS outside the generated block-size set must be rejected"
    );
}

/// The committed analytic anchor observations: one saturated BLER point per
/// generated curve at each SNR grid endpoint, produced by the independent
/// capacity route of `docs/science/reference/pdsch-bler/reference.py`.
struct IndependentReference;
impl IndependentReference {
    fn data() -> Value {
        serde_json::from_str(include_str!(
            "../../../docs/science/reference/pdsch-bler/reference-observations.json"
        ))
        .expect("committed reference observations")
    }
    /// The number of committed anchor points: one per generated curve at each
    /// of the two SNR grid endpoints.
    fn point_count() -> usize {
        Self::data()["points"].as_array().expect("points").len()
    }
    /// Every anchor point where the production lookup disagrees with the
    /// independent observation beyond the committed tolerance.
    fn disagreements() -> Vec<Value> {
        let data = Self::data();
        let tolerance = data["tolerance"]["bler_abs"]
            .as_f64()
            .expect("absolute tolerance");
        let repository = CommittedCurves::repository();
        data["points"]
            .as_array()
            .expect("points")
            .iter()
            .filter_map(|point| {
                let mcs = u8::try_from(point["mcs"].as_u64().expect("mcs")).expect("bounded mcs");
                let tbs = point["tbs"].as_u64().expect("tbs");
                let snr_db = point["snr_db"].as_f64().expect("snr");
                let expected = point["bler"].as_f64().expect("bler");
                match repository.bler(PhyChannel::Pdsch, snr_db, mcs, tbs) {
                    Ok(observed) if (observed - expected).abs() <= tolerance => None,
                    observed => Some(json!({
                        "mcs": mcs,
                        "tbs": tbs,
                        "snr_db": snr_db,
                        "expected": expected,
                        "observed": format!("{observed:?}"),
                    })),
                }
            })
            .collect()
    }
}

#[test]
fn bler_lookup_matches_the_independent_reference() {
    assert_eq!(
        json!({
            "points": IndependentReference::point_count(),
            "disagreements": IndependentReference::disagreements(),
        }),
        json!({"points": 156, "disagreements": []}),
        "every one of the 26 x 3 generated curves must agree with the independent analytic \
         capacity anchors at both SNR grid endpoints within the committed tolerance, so a \
         lookup against a wrong curve, axis, or grid cannot pass by self-comparison"
    );
}

#[test]
fn bler_lookup_rejects_snr_just_outside_the_grid() {
    assert_eq!(
        (
            CommittedCurves::repository().bler(PhyChannel::Pdsch, -10.0000000001, 3, 1024),
            CommittedCurves::repository().bler(PhyChannel::Pdsch, 30.0000000001, 28, 3072),
        ),
        (
            Err(PhyError::Snr {
                observed: -10.0000000001,
                minimum: -10.0,
                maximum: 30.0,
            }),
            Err(PhyError::Snr {
                observed: 30.0000000001,
                minimum: -10.0,
                maximum: 30.0,
            }),
        ),
        "an SNR one ten-billionth of a decibel beyond either grid endpoint must be \
         rejected, so the accepted boundary is exactly the generated grid"
    );
}

#[test]
fn bler_lookup_rejects_the_neighbouring_mcs_and_tbs() {
    assert_eq!(
        (
            CommittedCurves::repository().bler(PhyChannel::Pdsch, 0.0, 29, 1024),
            CommittedCurves::repository().bler(PhyChannel::Pdsch, 0.0, 3, 3073),
        ),
        (Err(PhyError::Mcs(29)), Err(PhyError::Tbs(3073))),
        "the immediate neighbours of the generated MCS and TBS extremes must be rejected \
         explicitly, never silently mapped onto the boundary curves"
    );
}

#[test]
fn bler_lookup_rejects_a_channel_without_a_generated_family() {
    assert_eq!(
        (
            CommittedCurves::repository().bler(PhyChannel::Pdcch, 0.0, 3, 1024),
            CommittedCurves::repository().bler(PhyChannel::Pucch, 0.0, 3, 1024),
        ),
        (
            Err(PhyError::UnknownChannel(PhyChannel::Pdcch)),
            Err(PhyError::UnknownChannel(PhyChannel::Pucch)),
        ),
        "a control channel without a curve family must be rejected"
    );
}

/// One per-node draw stream derived from the job seed and the node identity.
struct NodeStream {
    seed: u64,
    node_id: &'static str,
}
impl NodeStream {
    /// Bind the job seed and node identity without drawing.
    fn new(seed: u64, node_id: &'static str) -> Self {
        Self { seed, node_id }
    }
    /// The bit patterns of this node's first draws, exactly comparable.
    fn draws(&self, count: usize) -> Vec<u64> {
        let mut stream = Prng::for_node(self.seed, self.node_id);
        (0..count)
            .map(|_| stream.next_uniform().to_bits())
            .collect()
    }
}

#[test]
fn each_ue_has_an_independent_stream() {
    assert_ne!(
        NodeStream::new(42, "ue_1").draws(32),
        NodeStream::new(42, "ue_2").draws(32),
        "two node identities under the same job seed must never share a draw stream"
    );
}

#[test]
fn a_node_stream_reproduces_from_its_inputs() {
    assert_eq!(
        NodeStream::new(42, "ue_1").draws(32),
        NodeStream::new(42, "ue_1").draws(32),
        "the same (job seed, node identity) pair must replay the identical draw sequence"
    );
}

/// One receiver's draw stream for a single transmitter link, derived from the
/// job seed and the two endpoint identities.
struct LinkStream {
    seed: u64,
    receiver: &'static str,
    transmitter: &'static str,
}
impl LinkStream {
    /// Bind the job seed and link endpoints without drawing.
    fn new(seed: u64, receiver: &'static str, transmitter: &'static str) -> Self {
        Self {
            seed,
            receiver,
            transmitter,
        }
    }
    /// The bit patterns of this link's first draws, exactly comparable.
    fn draws(&self, count: usize) -> Vec<u64> {
        let mut stream = Prng::for_link(self.seed, self.receiver, self.transmitter);
        (0..count)
            .map(|_| stream.next_uniform().to_bits())
            .collect()
    }
}

#[test]
fn for_link_streams_are_isolated_per_transmitter() {
    assert_ne!(
        LinkStream::new(42, "gnb", "ue_1").draws(32),
        LinkStream::new(42, "gnb", "ue_2").draws(32),
        "one receiver's streams for two transmitters must not share a draw sequence"
    );
}

#[test]
fn for_link_streams_reproduce_from_their_inputs() {
    assert_eq!(
        LinkStream::new(42, "gnb", "ue_1").draws(32),
        LinkStream::new(42, "gnb", "ue_1").draws(32),
        "the same (seed, receiver, transmitter) inputs must replay identical draws"
    );
}

#[test]
fn seeded_draw_is_reproducible() {
    assert_eq!(
        Receiver::new(42).verdicts(&pdsch(0), -3.0, 32),
        Receiver::new(42).verdicts(&pdsch(0), -3.0, 32),
        "a fixed seed must replay the identical verdict sequence"
    );
}

#[test]
fn draw_treats_bler_as_a_probability() {
    let errors = Receiver::new(7)
        .verdicts(&pdsch(0), -3.0, 2000)
        .iter()
        .filter(|verdict| matches!(verdict, Verdict::Errored { .. }))
        .count();
    assert!(
        (errors as f64 / 2000.0 - 0.52).abs() < 0.05,
        "the error fraction over 2000 seeded draws must approach the committed \
         BLER 0.52, not collapse to a hard threshold; observed {errors}/2000"
    );
}

struct FixedDraw {
    u: f64,
}
impl FixedDraw {
    fn new(u: f64) -> Self {
        Self { u }
    }
}
impl DrawStream for FixedDraw {
    fn next_uniform(&mut self) -> f64 {
        self.u
    }
}

#[test]
fn errors_when_the_draw_falls_below_the_bler() {
    let mut phy = DataPhy::new(
        Arc::new(CommittedCurves::repository()),
        Box::new(FixedDraw::new(0.4)),
    );
    assert_eq!(
        phy.receive(&pdsch(0), -3.0),
        Ok(Verdict::Errored {
            bler: CommittedCurves::committed_bler(3, 1024, -3.0),
        }),
        "a draw of 0.4 below the committed BLER 0.52 must error the block"
    );
}

#[test]
fn delivers_when_the_draw_reaches_the_bler() {
    let mut phy = DataPhy::new(
        Arc::new(CommittedCurves::repository()),
        Box::new(FixedDraw::new(0.6)),
    );
    assert_eq!(
        phy.receive(&pdsch(0), -3.0),
        Ok(Verdict::Delivered {
            bler: CommittedCurves::committed_bler(3, 1024, -3.0),
            goodput: 1024,
        }),
        "a draw of 0.6 at or above the committed BLER 0.52 must deliver the block"
    );
}

#[test]
fn demux_routes_a_pdsch_tag_to_the_pdsch_handler() {
    assert_eq!(
        Receiver::new(1).verdict(&pdsch(0), 30.0),
        Ok(Verdict::Delivered {
            bler: 0.0,
            goodput: 1024,
        }),
        "a PDSCH message at the top of the grid must deliver its whole block"
    );
}

#[test]
fn demux_rejects_an_unknown_channel() {
    assert_eq!(
        Receiver::new(1).verdict(
            &PhyMessage {
                channel: PhyChannel::Pdcch,
                mcs: 250,
                tbs: 999_999,
                payload: vec![],
            },
            5.0,
        ),
        Err(PhyError::UnknownChannel(PhyChannel::Pdcch)),
        "a channel without a generated family must be rejected as an unknown channel \
         before its MCS or TBS is checked"
    );
}

#[test]
fn node_owns_its_stack() {
    let mut node = Node::new("ue_1", Stack::new(Box::new(Receiver::new(1).phy())));
    assert_eq!(
        PhyLayer::receive(&mut node, &pdsch(0), 30.0),
        Ok(Verdict::Delivered {
            bler: 0.0,
            goodput: 1024,
        }),
        "the node must deliver a verdict through its encapsulated stack"
    );
}

struct Load {
    bitrate_bps: f64,
}
impl Load {
    const SLOT_S: f64 = 0.001;
    const TBS: u64 = 1024;
    fn new(bitrate_bps: f64) -> Self {
        Self { bitrate_bps }
    }
    fn source(&self) -> CbrTrafficSource {
        CbrTrafficSource::new(self.bitrate_bps, 3, PhyChannel::Pdsch)
    }
    fn blocks(&self) -> Vec<PhyMessage> {
        self.source().blocks_for_tick(0, Self::SLOT_S, Self::TBS)
    }
    fn gnb(&self) -> Node {
        Node::new(
            "gnb",
            Stack::transmitting(
                Box::new(MarkingPhy::new(Receiver::new(1).phy())),
                TrafficLoad::new(
                    LinkDirection::Downlink,
                    Box::new(self.source()),
                    Self::SLOT_S,
                    Self::TBS,
                ),
            ),
        )
    }
}

struct MarkingPhy {
    inner: DataPhy,
}
impl MarkingPhy {
    fn new(inner: DataPhy) -> Self {
        Self { inner }
    }
}
impl PhyLayer for MarkingPhy {
    fn transmit(&self, mut block: PhyMessage) -> PhyMessage {
        block.payload = b"transmitted".to_vec();
        block
    }
    fn receive(&mut self, message: &PhyMessage, snr_db: f64) -> Result<Verdict, PhyError> {
        self.inner.receive(message, snr_db)
    }
}

fn idle_link() -> LinkBudget {
    let endpoint = |position: [f64; 3], steering: Steering| {
        PositionedArray::new(
            position,
            Antenna::new(
                Orientation::new(0.0, 0.0, 0.0),
                Parameters::new(65.0, 65.0, 8.0, 30.0, 30.0),
            ),
            Panel::new(1, 1, 0.5, 0.5),
            steering,
        )
    };
    LinkBudget::new(
        ArrayLink::new(
            3.5e9,
            endpoint([0.0, 0.0, 10.0], Steering::Geometric),
            endpoint([100.0, 0.0, 1.5], Steering::LocalBoresight),
        ),
        Radio::new(43.0, 20e6, 30_000.0, 290.0, 7.0),
    )
}

#[test]
fn cbr_emits_floor_of_bits_over_tbs() {
    assert_eq!(
        Load::new(768_000.0).blocks().len(),
        0,
        "three quarters of a block's bits per tick must emit no block; \
         the fractional remainder is dropped, never rounded up"
    );
}

#[test]
fn cbr_emits_a_whole_block_at_capacity() {
    assert_eq!(
        Load::new(1_100_000.0).blocks(),
        vec![PhyMessage {
            channel: PhyChannel::Pdsch,
            mcs: 3,
            tbs: 1024,
            payload: vec![],
        }],
        "a bitrate just above one block per slot must emit exactly one \
         whole PDSCH-tagged transport block at the configured MCS and TBS"
    );
}

#[test]
fn cbr_source_emits_the_configured_channel() {
    assert_eq!(
        CbrTrafficSource::new(1_100_000.0, 3, PhyChannel::Pusch).blocks_for_tick(0, 0.001, 1024),
        vec![PhyMessage {
            channel: PhyChannel::Pusch,
            mcs: 3,
            tbs: 1024,
            payload: vec![],
        }],
        "a CBR source constructed for PUSCH must emit a PUSCH-tagged transport block at the \
         configured MCS and TBS, never a hardcoded PDSCH tag"
    );
}

#[test]
fn cbr_saturates_at_capacity() {
    assert_eq!(
        Load::new(8_192_000.0).blocks().len(),
        1,
        "a bitrate eight times the one-block-per-slot capacity must \
         saturate at exactly one block per tick, never more"
    );
}

#[test]
fn cbr_is_deterministic() {
    assert_eq!(
        Load::new(1_100_000.0).blocks(),
        Load::new(1_100_000.0).blocks(),
        "the same bitrate, slot duration, and TBS must replay identical blocks"
    );
}

#[test]
fn gnb_node_composes_the_source_above_the_phy() {
    let mut gnb = Load::new(1_100_000.0).gnb();
    assert_eq!(
        gnb.simulate_tick(&(), &idle_link()),
        Ok(vec![PhyMessage {
            channel: PhyChannel::Pdsch,
            mcs: 3,
            tbs: 1024,
            payload: b"transmitted".to_vec(),
        }]),
        "a gNB tick must hand each sourced block to the stack PHY's transmit \
         half: only a PHY-transmitted message carries the marker payload, so \
         a tick that bypasses the PHY fails this assertion"
    );
}

#[test]
fn ue_node_transmits_nothing_on_the_downlink() {
    let mut ue = Node::new("ue_1", Stack::new(Box::new(Receiver::new(1).phy())));
    assert_eq!(
        ue.simulate_tick(&(), &idle_link()),
        Ok(Vec::new()),
        "a UE has no traffic source layer, so its tick must emit no messages"
    );
}

/// One full-duplex node pair whose gNB emits PDSCH and receives PUSCH on its
/// own draw stream while the UE emits PUSCH and receives PDSCH on its own.
struct DuplexPair {
    gnb: Node,
    ue: Node,
}
impl DuplexPair {
    fn new(seed: u64, uplink_bler: f64) -> Self {
        let curves = Arc::new(CurveFamilies::new(vec![
            BlerCurve::new(PhyChannel::Pdsch, 3, 1024, vec![(0.0, 0.5)]),
            BlerCurve::new(PhyChannel::Pusch, 3, 1024, vec![(0.0, uplink_bler)]),
        ]));
        let gnb = Node::new(
            "gnb",
            Stack::transmitting(
                Box::new(DataPhy::new(
                    curves.clone(),
                    Box::new(Prng::for_node(seed, "gnb")),
                )),
                TrafficLoad::new(
                    LinkDirection::Downlink,
                    Box::new(CbrTrafficSource::new(1_100_000.0, 3, PhyChannel::Pdsch)),
                    0.001,
                    1024,
                ),
            ),
        );
        let ue = Node::new(
            "ue_1",
            Stack::transmitting(
                Box::new(DataPhy::new(curves, Box::new(Prng::for_node(seed, "ue_1")))),
                TrafficLoad::new(
                    LinkDirection::Uplink,
                    Box::new(CbrTrafficSource::new(1_100_000.0, 3, PhyChannel::Pusch)),
                    0.001,
                    1024,
                ),
            ),
        );
        Self { gnb, ue }
    }
    /// The per-tick `[downlink, uplink]` verdict pairs over `ticks` exchanges
    /// at a mid-grid 0 dB link SNR, or the first rejected tick.
    fn exchange(&mut self, ticks: usize) -> Result<Vec<[Verdict; 2]>, PhyError> {
        (0..ticks)
            .map(|_| {
                let dl = self.gnb.simulate_tick(&(), &idle_link())?;
                let ul = self.ue.simulate_tick(&(), &idle_link())?;
                let downlink = self.ue.receive(&dl[0], 0.0)?;
                let uplink = self.gnb.receive(&ul[0], 0.0)?;
                Ok([downlink, uplink])
            })
            .collect()
    }
    /// Whether the observed trail mixes both delivered and errored blocks in
    /// both directions, so replay equality cannot pass on a constant stream.
    fn both_directions_drawn(trail: &[[Verdict; 2]]) -> bool {
        [0, 1].into_iter().all(|direction| {
            trail
                .iter()
                .any(|pair| matches!(pair[direction], Verdict::Delivered { .. }))
                && trail
                    .iter()
                    .any(|pair| matches!(pair[direction], Verdict::Errored { .. }))
        })
    }
}

/// Two identically seeded full-duplex node pairs replayed over the same tick count.
struct BidirectionalReplay {
    seed: u64,
    ticks: usize,
}
impl BidirectionalReplay {
    fn observation(&self) -> Value {
        let mut first = DuplexPair::new(self.seed, 0.5);
        let mut second = DuplexPair::new(self.seed, 0.5);
        let trail = first.exchange(self.ticks);
        let replay = second.exchange(self.ticks);
        json!({
            "replayed": trail == replay,
            "drawn": trail.as_ref().is_ok_and(|run| DuplexPair::both_directions_drawn(run)),
        })
    }
}

#[test]
fn bidirectional_tick_is_seed_deterministic() {
    assert_eq!(
        BidirectionalReplay {
            seed: 42,
            ticks: 64
        }
        .observation(),
        json!({"replayed": true, "drawn": true}),
        "two full-duplex runs from the same node seeds must replay identical PDSCH and PUSCH \
         verdicts at 0 dB SNR, with both directions genuinely exercising seeded draws"
    );
}

/// An uplink load whose traffic source emits a contradictory PDSCH tag.
struct MismatchedUplinkLoad;
impl MismatchedUplinkLoad {
    fn verdict(&self) -> Result<Vec<PhyMessage>, PhyError> {
        let mut mismatched = Node::new(
            "gnb",
            Stack::transmitting(
                Box::new(MarkingPhy::new(Receiver::new(1).phy())),
                TrafficLoad::new(
                    LinkDirection::Uplink,
                    Box::new(CbrTrafficSource::new(1_100_000.0, 3, PhyChannel::Pdsch)),
                    0.001,
                    1024,
                ),
            ),
        );
        mismatched.simulate_tick(&(), &idle_link())
    }
}

#[test]
fn traffic_load_rejects_a_channel_that_contradicts_its_direction() {
    assert_eq!(
        MismatchedUplinkLoad.verdict(),
        Err(PhyError::DirectionChannel {
            direction: LinkDirection::Uplink,
            channel: PhyChannel::Pdsch,
        }),
        "an uplink load whose source emits PDSCH must be rejected rather than mislabeled"
    );
}
