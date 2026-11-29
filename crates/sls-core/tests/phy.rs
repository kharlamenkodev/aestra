//! PHY stack, channel-aware BLER lookup, and seeded verdict contracts.
use serde_json::Value;
use sls_core::{
    BlerCurve, BlerCurveRepository, CurveFamilies, DrawStream, Node, PdschPhy, PhyChannel,
    PhyError, PhyLayer, PhyMessage, Prng, Stack, Verdict,
};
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
    fn phy(&self) -> PdschPhy {
        PdschPhy::new(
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

#[test]
fn bler_lookup_rejects_a_channel_without_a_generated_family() {
    assert_eq!(
        CommittedCurves::repository().bler(PhyChannel::Pusch, 0.0, 3, 1024),
        Err(PhyError::UnknownChannel(PhyChannel::Pusch)),
        "a channel without a generated curve family must be rejected"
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
    let mut phy = PdschPhy::new(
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
    let mut phy = PdschPhy::new(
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
fn demux_rejects_a_non_pdsch_tag_before_any_lookup() {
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
        "a non-PDSCH tag must be rejected as a channel, not as a lookup miss"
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
