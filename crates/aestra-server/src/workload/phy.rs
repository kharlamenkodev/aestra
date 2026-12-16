//! Server-side PHY integration for the bidirectional timeline workload.
//!
//! This module owns the three server concerns of the full-duplex PHY seam:
//! the bundled versioned BLER curve document (parsed on demand from the
//! committed offline Sionna artifact, never from Python at runtime), the
//! admitted per-direction PHY and traffic configuration (downlink PDSCH and
//! uplink PUSCH, each with its own `mcs`, `tbs_bits`, `seed`, `bitrate_bps`),
//! and the per-tick drive of the full-duplex gNodeB and UE nodes through
//! their core tick-simulation contract. The seeded draw is deterministic given
//! the recorded seeds: the UE's PDSCH receive half draws from its per-node
//! stream derived from the downlink seed and node identity, and the gNodeB's
//! PUSCH receive half for each UE draws from a per-link stream derived from
//! the uplink seed and the `(gnb, ue_id)` endpoint pair, so a re-run
//! reproduces the identical verdicts from the recorded seeds.
//!
//! A BLER lookup outside the generated curve grid is a rejected lookup, never
//! a fabricated verdict: the core `PhyError` propagates and fails the job, so
//! an out-of-range link can never report an apparently valid delivery.

use super::NonfiniteValue;
use crate::Failure;
use crate::jobs::AdmissionError;
use aestra_core::{
    BlerCurve, BlerCurveRepository, CbrTrafficSource, CurveFamilies, DataPhy, LinkBudget,
    LinkDirection, Node, PhyChannel, PhyLayer, PhyMessage, Prng, Stack, TickEvaluation,
    TrafficLoad, Verdict,
};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;

/// The authored per-job PHY and traffic configuration of one timeline
/// scenario: the physical channel, the TS 38.214 Table 1 MCS index, the
/// transport-block size, the seeded-draw seed and the constant bitrate.
/// Every field is immutable per job and resolved into the admitted
/// configuration.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::workload) struct PhyInput {
    channel: String,
    mcs: u8,
    tbs_bits: u64,
    seed: u64,
    bitrate_bps: f64,
}

/// The bundled, committed PDSCH BLER curve document: the versioned offline
/// Sionna artifact consumed by the runtime through the typed core contract.
/// Python generated it offline; loading it here is plain JSON parsing.
pub(in crate::workload) struct PdschCurves {
    document: Value,
}
impl PdschCurves {
    /// Bind the parsed curve document without reading it.
    fn new(document: Value) -> Self {
        Self { document }
    }
    /// Parse the committed embedded curve document. An unreadable artifact
    /// is a recoverable failure of the calling operation, never a panic.
    pub(in crate::workload) fn load() -> Result<Self, Failure> {
        let document = serde_json::from_str(include_str!(
            "../../../../docs/science/reference/pdsch-bler/bler-curves.json"
        ))
        .map_err(|cause| -> Failure {
            format!("the committed PDSCH BLER curve document is unreadable: {cause}").into()
        })?;
        Ok(Self::new(document))
    }
    /// The generator version recorded in the curve provenance.
    fn version(&self) -> Result<&str, Failure> {
        self.document["provenance"]["generator_version"]
            .as_str()
            .ok_or_else(|| -> Failure {
                "the committed curve document records no generator version".into()
            })
    }
    /// The curve-source provenance recorded with every run that uses these
    /// curves: the physical channel, the generator version and the complete
    /// offline generator provenance, so a result can be traced to its
    /// error-model source.
    pub(in crate::workload) fn provenance(&self) -> Result<Value, Failure> {
        Ok(json!({
            "channel": self.document["channel"],
            "version": self.version()?,
            "source": "docs/science/reference/pdsch-bler/bler-curves.json",
            "generator": self.document["provenance"],
        }))
    }
    /// Whether the generated family covers this MCS index.
    fn supports_mcs(&self, mcs: u8) -> bool {
        self.document["provenance"]["mcs_indices"]
            .as_array()
            .is_some_and(|indices| {
                indices
                    .iter()
                    .any(|index| index.as_u64() == Some(u64::from(mcs)))
            })
    }
    /// Whether the generated family covers this transport-block size.
    fn supports_tbs(&self, tbs: u64) -> bool {
        self.document["provenance"]["tbs_set_bits"]
            .as_array()
            .is_some_and(|sizes| sizes.iter().any(|size| size.as_u64() == Some(tbs)))
    }
    /// The immutable typed curve repository shared by every PHY layer of one
    /// job, built from the committed document: every PDSCH curve is emitted
    /// once for PDSCH and once for PUSCH under the TS 38.214 Table 5.1.3.1-1
    /// equivalence, without regenerating curve data.
    pub(in crate::workload) fn repository(&self) -> Result<Arc<dyn BlerCurveRepository>, Failure> {
        let entries = self.document["curves"]
            .as_array()
            .ok_or("the committed curve document has no curve list")?;
        let mut curves = Vec::with_capacity(entries.len() * 2);
        for entry in entries {
            let channel = match entry["channel"].as_str() {
                Some("PDSCH") => PhyChannel::Pdsch,
                other => {
                    return Err(format!(
                        "the committed curve document declares an unknown channel: {other:?}"
                    )
                    .into());
                }
            };
            let snr = entry["snr_db"]
                .as_array()
                .ok_or("a committed curve has no SNR grid")?;
            let bler = entry["bler"]
                .as_array()
                .ok_or("a committed curve has no BLER points")?;
            if snr.len() != bler.len() {
                return Err("a committed curve has misaligned SNR and BLER points".into());
            }
            let points = snr
                .iter()
                .zip(bler)
                .map(|(snr, bler)| {
                    Ok((
                        snr.as_f64().ok_or("a committed SNR point is not numeric")?,
                        bler.as_f64()
                            .ok_or("a committed BLER point is not numeric")?,
                    ))
                })
                .collect::<Result<Vec<(f64, f64)>, Failure>>()?;
            let mcs = u8::try_from(
                entry["mcs"]
                    .as_u64()
                    .ok_or("a committed curve has no MCS index")?,
            )?;
            let tbs = entry["tbs_bits"]
                .as_u64()
                .ok_or("a committed curve has no transport-block size")?;
            curves.push(BlerCurve::new(channel, mcs, tbs, points.clone()));
            // CP-OFDM PUSCH (transform precoding disabled) falls back to MCS
            // Table 5.1.3.1-1 (TS 38.214 6.1.4.1) with the same LDPC/QAM
            // coding as PDSCH, so its AWGN BLER is numerically identical.
            curves.push(BlerCurve::new(PhyChannel::Pusch, mcs, tbs, points));
        }
        Ok(Arc::new(CurveFamilies::new(curves)))
    }
}

/// The authored per-direction PHY scopes of schema v3: the gNodeB-to-UE
/// downlink load (PDSCH) and the UE-to-gNodeB uplink load (PUSCH).
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::workload) struct DirectionalPhyInput {
    downlink: PhyInput,
    uplink: PhyInput,
}

/// The admitted, validated PHY and traffic configuration of one direction:
/// every value checked against the generated curve family at admission,
/// immutable afterwards.
pub(in crate::workload) struct ResolvedPhy {
    direction: LinkDirection,
    mcs: u8,
    tbs: u64,
    seed: u64,
    bitrate_bps: f64,
}
impl ResolvedPhy {
    /// Validate one authored PHY scope against the generated curve family:
    /// only the direction's shared data channel, a generated MCS index, a
    /// generated transport-block size and a finite positive bitrate are admitted.
    pub(in crate::workload) fn admitted(
        direction: LinkDirection,
        input: &PhyInput,
        curves: &PdschCurves,
    ) -> Result<Self, AdmissionError> {
        let expected_channel = match direction {
            LinkDirection::Downlink => "pdsch",
            LinkDirection::Uplink => "pusch",
        };
        if input.channel != expected_channel {
            return Err(AdmissionError::Unsupported(match direction {
                LinkDirection::Downlink => "supported phy channel: pdsch",
                LinkDirection::Uplink => "supported phy channel: pusch",
            }));
        }
        if !curves.supports_mcs(input.mcs) {
            return Err(AdmissionError::Unsupported(
                "supported phy mcs: a generated TS 38.214 Table 1 index",
            ));
        }
        if !curves.supports_tbs(input.tbs_bits) {
            return Err(AdmissionError::Unsupported(
                "supported phy tbs_bits: a generated transport-block size",
            ));
        }
        if !input.bitrate_bps.is_finite() {
            let field = match direction {
                LinkDirection::Downlink => "phy.downlink.bitrate_bps",
                LinkDirection::Uplink => "phy.uplink.bitrate_bps",
            };
            return Err(AdmissionError::Nonfinite(NonfiniteValue::new(
                None,
                field,
                input.bitrate_bps,
            )));
        }
        if input.bitrate_bps <= 0.0 {
            return Err(AdmissionError::Unsupported(
                "supported phy bitrate_bps: positive",
            ));
        }
        Ok(Self {
            direction,
            mcs: input.mcs,
            tbs: input.tbs_bits,
            seed: input.seed,
            bitrate_bps: input.bitrate_bps,
        })
    }
    /// The resolved direction's `phy` section, exactly as it round-trips
    /// through the persisted record.
    pub(in crate::workload) fn resolved(&self) -> Value {
        let channel = match self.direction {
            LinkDirection::Downlink => "pdsch",
            LinkDirection::Uplink => "pusch",
        };
        json!({
            "channel": channel,
            "mcs": self.mcs,
            "tbs_bits": self.tbs,
            "seed": self.seed,
            "bitrate_bps": self.bitrate_bps,
        })
    }
}

/// The admitted per-direction PHY configurations of one bidirectional job.
pub(in crate::workload) struct DirectionalResolvedPhy {
    downlink: ResolvedPhy,
    uplink: ResolvedPhy,
}
impl DirectionalResolvedPhy {
    /// Validate both directions against the committed curve family.
    pub(in crate::workload) fn admitted(
        input: &DirectionalPhyInput,
        curves: &PdschCurves,
    ) -> Result<Self, AdmissionError> {
        Ok(Self {
            downlink: ResolvedPhy::admitted(LinkDirection::Downlink, &input.downlink, curves)?,
            uplink: ResolvedPhy::admitted(LinkDirection::Uplink, &input.uplink, curves)?,
        })
    }
    /// The resolved `phy` section of the admitted configuration, with both
    /// per-direction objects preserved.
    pub(in crate::workload) fn resolved(&self) -> Value {
        json!({
            "downlink": self.downlink.resolved(),
            "uplink": self.uplink.resolved(),
        })
    }
    /// Construct the job's full-duplex node ensemble: the gNodeB node emits
    /// PDSCH from its downlink load; each UE node emits PUSCH from its own
    /// uplink load and receives PDSCH on its per-node stream derived from the
    /// downlink seed; and the gNodeB receives each UE's PUSCH on a dedicated
    /// receive-only stack seeded per link from the uplink seed and the
    /// `(gnb, ue_id)` endpoints. Transmit halves never draw, and no two UEs
    /// share a gNodeB receive draw stream.
    pub(in crate::workload) fn drive(
        &self,
        curves: &PdschCurves,
        slot_s: f64,
        ue_ids: &[&str],
    ) -> Result<PhyDrive, Failure> {
        let repository = curves.repository()?;
        let mut ue_nodes = BTreeMap::new();
        let mut uplink_receivers = BTreeMap::new();
        for ue_id in ue_ids {
            ue_nodes.insert(
                (*ue_id).to_owned(),
                Node::new(
                    ue_id,
                    Stack::transmitting(
                        Box::new(DataPhy::new(
                            repository.clone(),
                            Box::new(Prng::for_node(self.downlink.seed, ue_id)),
                        )),
                        TrafficLoad::new(
                            LinkDirection::Uplink,
                            Box::new(CbrTrafficSource::new(
                                self.uplink.bitrate_bps,
                                self.uplink.mcs,
                                PhyChannel::Pusch,
                            )),
                            slot_s,
                            self.uplink.tbs,
                        ),
                    ),
                ),
            );
            uplink_receivers.insert(
                (*ue_id).to_owned(),
                Node::new(
                    "gnb",
                    Stack::new(Box::new(DataPhy::new(
                        repository.clone(),
                        Box::new(Prng::for_link(self.uplink.seed, "gnb", ue_id)),
                    ))),
                ),
            );
        }
        Ok(PhyDrive {
            gnb: Node::new(
                "gnb",
                Stack::transmitting(
                    Box::new(DataPhy::new(
                        repository,
                        Box::new(Prng::for_node(self.downlink.seed, "gnb")),
                    )),
                    TrafficLoad::new(
                        LinkDirection::Downlink,
                        Box::new(CbrTrafficSource::new(
                            self.downlink.bitrate_bps,
                            self.downlink.mcs,
                            PhyChannel::Pdsch,
                        )),
                        slot_s,
                        self.downlink.tbs,
                    ),
                ),
            ),
            ue_nodes,
            uplink_receivers,
            downlink_tbs: self.downlink.tbs,
            uplink_tbs: self.uplink.tbs,
        })
    }
}

/// The job-owned full-duplex node ensemble of one timeline evaluation: the
/// gNodeB (downlink load plus one PUSCH receive-only stack per UE link) and
/// one full-duplex node per UE (uplink load plus PDSCH receive half). The
/// timeline drives it through explicit mutable calls at the tick loop; it
/// never reaches into the stacks' layers.
pub(in crate::workload) struct PhyDrive {
    gnb: Node,
    ue_nodes: BTreeMap<String, Node>,
    uplink_receivers: BTreeMap<String, Node>,
    downlink_tbs: u64,
    uplink_tbs: u64,
}
impl PhyDrive {
    /// Run the gNodeB tick once: the downlink load above the transmit half
    /// offers this tick's constant-bitrate PDSCH messages.
    pub(in crate::workload) fn dl_tick<F>(
        &mut self,
        frame: &F,
        link: &LinkBudget,
    ) -> Result<Vec<PhyMessage>, Failure> {
        self.gnb
            .simulate_tick(frame, link)
            .map_err(|cause| -> Failure { Box::new(cause) })
    }
    /// Run one UE node's uplink tick once: the UE's own constant-bitrate
    /// source offers this tick's PUSCH messages.
    pub(in crate::workload) fn ul_tick<F>(
        &mut self,
        ue_id: &str,
        frame: &F,
        link: &LinkBudget,
    ) -> Result<Vec<PhyMessage>, Failure> {
        self.ue(ue_id)?
            .simulate_tick(frame, link)
            .map_err(|cause| -> Failure { Box::new(cause) })
    }
    /// Run one UE node's receive half on the downlink observation: every PDSCH
    /// block the gNodeB tick emitted is decided against this link's budget SNR
    /// by that UE's own node, drawing from its own per-node stream. A rejected
    /// lookup — including an SNR outside the generated grid — propagates and
    /// fails the evaluation; no verdict is fabricated.
    pub(in crate::workload) fn receive(
        &mut self,
        ue_id: &str,
        blocks: &[PhyMessage],
        snr_db: f64,
    ) -> Result<PhyObservation, Failure> {
        self.receive_on(ue_id, LinkDirection::Downlink, blocks, snr_db)
    }
    /// Run the gNodeB's receive half on the uplink observation: every PUSCH
    /// block this UE emitted is decided against the uplink budget SNR on that
    /// UE link's dedicated gNodeB draw stream.
    pub(in crate::workload) fn receive_ul(
        &mut self,
        ue_id: &str,
        blocks: &[PhyMessage],
        snr_db: f64,
    ) -> Result<PhyObservation, Failure> {
        self.receive_on(ue_id, LinkDirection::Uplink, blocks, snr_db)
    }
    /// Borrow the mutable UE node for the bound identity, or report the
    /// missing ensemble entry as an operational failure.
    fn ue(&mut self, ue_id: &str) -> Result<&mut Node, Failure> {
        self.ue_nodes.get_mut(ue_id).ok_or_else(|| -> Failure {
            format!("the PHY node ensemble has no node for UE {ue_id}").into()
        })
    }
    /// Borrow the gNodeB's receive-only stack for the bound UE link, or report
    /// the missing ensemble entry as an operational failure.
    fn uplink_receiver(&mut self, ue_id: &str) -> Result<&mut Node, Failure> {
        self.uplink_receivers
            .get_mut(ue_id)
            .ok_or_else(|| -> Failure {
                format!("the PHY node ensemble has no uplink receiver for UE {ue_id}").into()
            })
    }
    /// Decide every received block on the receiving node's own draw stream,
    /// summing the direction's offered bits, delivered/errored counts and goodput.
    fn receive_on(
        &mut self,
        ue_id: &str,
        direction: LinkDirection,
        blocks: &[PhyMessage],
        snr_db: f64,
    ) -> Result<PhyObservation, Failure> {
        let tbs = match direction {
            LinkDirection::Downlink => self.downlink_tbs,
            LinkDirection::Uplink => self.uplink_tbs,
        };
        let offered = u64::try_from(blocks.len())?
            .checked_mul(tbs)
            .ok_or("offered PHY bits overflow")?;
        let receiver = match direction {
            LinkDirection::Downlink => self.ue(ue_id)?,
            LinkDirection::Uplink => self.uplink_receiver(ue_id)?,
        };
        let mut observation = PhyObservation::offered(offered);
        for block in blocks {
            let verdict = receiver
                .receive(block, snr_db)
                .map_err(|cause| -> Failure { Box::new(cause) })?;
            observation.absorb(&verdict);
        }
        Ok(observation)
    }
}

/// A PHY drive failure located at its scenario, tick and directed link,
/// retaining the original typed cause.
#[derive(Debug)]
pub(in crate::workload) struct PhyTickFailure {
    scenario_id: String,
    tick: u64,
    ue_id: String,
    direction: LinkDirection,
    cause: Failure,
}
impl PhyTickFailure {
    /// Bind the failure context, link direction and its original cause.
    pub(in crate::workload) fn new(
        scenario_id: &str,
        tick: u64,
        ue_id: &str,
        direction: LinkDirection,
        cause: Failure,
    ) -> Self {
        Self {
            scenario_id: scenario_id.to_owned(),
            tick,
            ue_id: ue_id.to_owned(),
            direction,
            cause,
        }
    }
}
impl std::fmt::Display for PhyTickFailure {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let link = match self.direction {
            LinkDirection::Downlink => format!("gnb -> {}", self.ue_id),
            LinkDirection::Uplink => format!("{} -> gnb", self.ue_id),
        };
        write!(
            output,
            "scenario {}, tick {}, link {link}: {}",
            self.scenario_id, self.tick, self.cause
        )
    }
}
impl std::error::Error for PhyTickFailure {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(self.cause.as_ref())
    }
}

/// The summed PHY and traffic observation of one (tick, UE) row: the
/// delivered and errored block counts, the mean looked-up BLER, the offered
/// bits and the delivered goodput bits.
pub(in crate::workload) struct PhyObservation {
    delivered: u64,
    errored: u64,
    bler_sum: f64,
    offered_bits: u64,
    goodput_bits: u64,
}
impl PhyObservation {
    /// An empty observation of one tick's offered bits, before any verdict.
    fn offered(offered_bits: u64) -> Self {
        Self {
            delivered: 0,
            errored: 0,
            bler_sum: 0.0,
            offered_bits,
            goodput_bits: 0,
        }
    }
    /// Fold one block verdict into the summed observation.
    fn absorb(&mut self, verdict: &Verdict) {
        match verdict {
            Verdict::Delivered { bler, goodput } => {
                self.delivered += 1;
                self.bler_sum += bler;
                self.goodput_bits += goodput;
            }
            Verdict::Errored { bler } => {
                self.errored += 1;
                self.bler_sum += bler;
            }
        }
    }
    /// Write the `phy_*` fields of one flattened timeline row.
    pub(in crate::workload) fn decorate(&self, row: &mut Value) {
        let total = self.delivered + self.errored;
        row["phy_delivered"] = json!(self.delivered);
        row["phy_errored"] = json!(self.errored);
        row["phy_bler"] = json!(if total > 0 {
            self.bler_sum / total as f64
        } else {
            0.0
        });
        row["phy_offered_bits"] = json!(self.offered_bits);
        row["phy_goodput_bits"] = json!(self.goodput_bits);
    }
}

#[cfg(test)]
mod tests {
    use super::PdschCurves;
    use aestra_core::{BlerCurveRepository, PhyChannel, PhyError};
    use serde_json::{Value, json};
    use std::sync::Arc;

    /// The production curve document and its built repository, exercising the
    /// real `PdschCurves::load()` and `PdschCurves::repository()` boundary.
    struct LoadedCurves {
        curves: PdschCurves,
        repository: Arc<dyn BlerCurveRepository>,
    }
    impl LoadedCurves {
        /// Load the committed document and build the production repository.
        fn load() -> Result<Self, crate::Failure> {
            let curves = PdschCurves::load()?;
            let repository = curves.repository()?;
            Ok(Self { curves, repository })
        }
        /// The number of committed (MCS, TBS, SNR) points: 26 x 3 x 41.
        fn grid_point_count(&self) -> usize {
            self.curves.document["curves"]
                .as_array()
                .expect("committed curve list")
                .iter()
                .map(|curve| curve["snr_db"].as_array().expect("snr grid").len())
                .sum()
        }
        /// Every committed grid point where the production PUSCH lookup
        /// disagrees with the PDSCH lookup or the committed BLER value.
        fn copy_disagreements(&self) -> Vec<Value> {
            self.curves.document["curves"]
                .as_array()
                .expect("committed curve list")
                .iter()
                .flat_map(|curve| {
                    let repository = &self.repository;
                    let mcs =
                        u8::try_from(curve["mcs"].as_u64().expect("mcs")).expect("bounded mcs");
                    let tbs = curve["tbs_bits"].as_u64().expect("tbs");
                    curve["snr_db"]
                        .as_array()
                        .expect("snr grid")
                        .iter()
                        .zip(curve["bler"].as_array().expect("bler points"))
                        .filter_map(move |(snr, bler)| {
                            let snr_db = snr.as_f64().expect("numeric snr");
                            let expected = bler.as_f64().expect("numeric bler");
                            let pdsch = repository.bler(PhyChannel::Pdsch, snr_db, mcs, tbs);
                            let pusch = repository.bler(PhyChannel::Pusch, snr_db, mcs, tbs);
                            (pusch != pdsch || pdsch != Ok(expected)).then(|| {
                                json!({
                                    "mcs": mcs,
                                    "tbs": tbs,
                                    "snr_db": snr_db,
                                    "expected": expected,
                                    "pdsch": format!("{pdsch:?}"),
                                    "pusch": format!("{pusch:?}"),
                                })
                            })
                        })
                })
                .collect()
        }
        /// The production PUSCH lookups one decibel below and above the grid.
        fn out_of_grid_pusch(&self) -> (Result<f64, PhyError>, Result<f64, PhyError>) {
            (
                self.repository.bler(PhyChannel::Pusch, -11.0, 3, 1024),
                self.repository.bler(PhyChannel::Pusch, 31.0, 3, 1024),
            )
        }
        /// The production lookups for both control channels at a valid MCS/TBS.
        fn control_channel_lookups(&self) -> Vec<Result<f64, PhyError>> {
            [PhyChannel::Pdcch, PhyChannel::Pucch]
                .into_iter()
                .map(|channel| self.repository.bler(channel, 0.0, 3, 1024))
                .collect()
        }
    }

    #[test]
    fn resolves_pusch_lookups_to_pdsch_at_every_committed_point() {
        let loaded = LoadedCurves::load().expect("load committed curves");
        assert_eq!(
            json!({
                "points": loaded.grid_point_count(),
                "disagreements": loaded.copy_disagreements(),
            }),
            json!({"points": 3198, "disagreements": []}),
            "the production repository must return the identical PDSCH and committed \
             BLER values for PUSCH at every committed (MCS, TBS, SNR) point"
        );
    }

    #[test]
    fn rejects_out_of_grid_pusch_lookups() {
        let loaded = LoadedCurves::load().expect("load committed curves");
        assert_eq!(
            loaded.out_of_grid_pusch(),
            (
                Err(PhyError::Snr {
                    observed: -11.0,
                    minimum: -10.0,
                    maximum: 30.0,
                }),
                Err(PhyError::Snr {
                    observed: 31.0,
                    minimum: -10.0,
                    maximum: 30.0,
                }),
            ),
            "an out-of-grid PUSCH lookup on the production repository must be \
             rejected with the same envelope as PDSCH"
        );
    }

    #[test]
    fn rejects_control_channels_without_a_curve_family() {
        let loaded = LoadedCurves::load().expect("load committed curves");
        assert_eq!(
            loaded.control_channel_lookups(),
            vec![
                Err(PhyError::UnknownChannel(PhyChannel::Pdcch)),
                Err(PhyError::UnknownChannel(PhyChannel::Pucch)),
            ],
            "PDCCH and PUCCH must remain rejected by the production repository"
        );
    }
}
