//! Offline receipt/evidence/arbitration state machine for the SatsIsquorum lab.
//!
//! This deliberately separates fixture attestations from cryptographic signature
//! verification and physical truth. No payment, key ownership, identity proof,
//! real-world timestamps, media authenticity, or external receipt verification.
use nostr::hashes::{Hash, sha256};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

const PARTICIPANTS: u16 = 200;
const BUYER: u16 = 0;
const SELLER: u16 = 1;
const CARRIER_FIXTURE: u16 = PARTICIPANTS; // separate from the 200 participants
const COORDINATOR_FIXTURE: u16 = PARTICIPANTS + 1;
const CANDIDATES: u16 = PARTICIPANTS - 2;
const DAY: u64 = 24 * 60 * 60;
// Witnessed fixture terms use seven logical days from contract creation.
// This is an explicit test assumption, not a shipping standard.
const FIXTURE_DELIVERY_DEADLINE: u64 = 7 * DAY;
const HIGH_VALUE_THRESHOLD: u64 = 100_000_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Verdict {
    Seller,
    Buyer,
    Split,
}
impl Verdict {
    const fn label(self) -> &'static str {
        match self {
            Self::Seller => "SELLER",
            Self::Buyer => "BUYER",
            Self::Split => "SPLIT",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Fallback {
    ReceiptTimeout,
    EvidenceTimeout,
    NoQuorum,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum State {
    AwaitingReceipt,
    CollectingEvidence,
    Review,
    BuyerAccepted,
    VerdictPending(Verdict),
    FallbackPending(Fallback),
}
impl State {
    const fn label(self) -> &'static str {
        match self {
            Self::AwaitingReceipt => "AWAITING_SIGNED_RECEIPT",
            Self::CollectingEvidence => "COLLECTING_EVIDENCE",
            Self::Review => "REVIEW_OPEN",
            Self::BuyerAccepted => "BUYER_ACCEPTED_NO_VERDICT",
            Self::VerdictPending(_) => "JURY_VERDICT_PENDING_SETTLEMENT_REVIEW",
            Self::FallbackPending(Fallback::ReceiptTimeout) => {
                "NO_ACK_DELIVERY_DEADLINE_FALLBACK_PENDING"
            }
            Self::FallbackPending(Fallback::EvidenceTimeout) => "EVIDENCE_TIMEOUT_FALLBACK_PENDING",
            Self::FallbackPending(Fallback::NoQuorum) => "NO_QUORUM_FALLBACK_PENDING",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FlowError {
    InvalidStage,
    InvalidAuthor,
    InvalidAttestation,
    InvalidCommitment,
    WrongCase,
    TimeWentBackwards,
    DeadlineExpired,
    DuplicateEvidence,
    DuplicateVote,
    UnselectedJuror,
    MathOverflow,
    TooEarly,
    InvalidAmount,
    InvalidDeadline,
}
impl fmt::Display for FlowError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}
impl Error for FlowError {}
type FlowResult<T> = Result<T, FlowError>;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Purpose {
    ReceiptAcknowledgement,
    CarrierReceipt,
    SellerEvidenceReference,
    SellerConditionStatement,
    BuyerOpeningVideo,
    BuyerAcceptance,
    JurorVote,
}

/// Test harness assertion about an upstream signature check. This boolean is
/// intentionally not acceptable as a production authorization input. All
/// constructors and mutating state methods remain private to this experiment.
#[derive(Clone, Copy, Debug)]
struct FixtureAttestation {
    case_id: u64,
    author: u16,
    purpose: Purpose,
    digest: sha256::Hash,
    attestation_valid_in_fixture: bool,
}

fn fixture_hash(bytes: &[u8]) -> sha256::Hash {
    sha256::Hash::hash(bytes)
}
fn vote_digest(dossier: sha256::Hash, vote: Verdict) -> sha256::Hash {
    // Deliberately domain-separated model commitment. This is not a NIP or a
    // real cryptographic settlement authorization.
    fixture_hash(
        format!(
            "satsisquorum-dossier-vote-fixture-v1:{dossier}:{}",
            vote.label()
        )
        .as_bytes(),
    )
}
impl FixtureAttestation {
    fn check(&self, case_id: u64, author: u16, purpose: Purpose, bytes: &[u8]) -> FlowResult<()> {
        self.check_digest(case_id, author, purpose, fixture_hash(bytes))
    }
    fn check_digest(
        &self,
        case_id: u64,
        author: u16,
        purpose: Purpose,
        expected_digest: sha256::Hash,
    ) -> FlowResult<()> {
        if self.case_id != case_id {
            return Err(FlowError::WrongCase);
        }
        if self.author != author {
            return Err(FlowError::InvalidAuthor);
        }
        if self.purpose != purpose || !self.attestation_valid_in_fixture {
            return Err(FlowError::InvalidAttestation);
        }
        if self.digest != expected_digest {
            return Err(FlowError::InvalidCommitment);
        }
        Ok(())
    }
}

/// Statements about product condition are claims, not ground truth. A delivery
/// receipt alone is not a statement about what was inside the package.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ClaimedCondition {
    AsDescribed,
    NotAsDescribed,
}
impl ClaimedCondition {
    const fn label(self) -> &'static str {
        match self {
            Self::AsDescribed => "AS_DESCRIBED",
            Self::NotAsDescribed => "NOT_AS_DESCRIBED",
        }
    }
}
fn statement_digest(bytes: &[u8], condition: ClaimedCondition) -> sha256::Hash {
    // Bind both the binary fixture commitment and the observer's statement.
    // Domain and separator avoid ambiguity; this is not a new signature format.
    fixture_hash(
        format!(
            "satsisquorum-case-fixture-v1:{}:{}",
            fixture_hash(bytes),
            condition.label()
        )
        .as_bytes(),
    )
}

#[derive(Debug)]
struct Case {
    case_id: u64,
    principal_sat: u64,
    required_votes: usize,
    seats: usize,
    state: State,
    pre_agreed_referral: bool,
    delivery_deadline: u64,
    last_time: u64,
    receipt_at: Option<u64>,
    evidence_deadline: Option<u64>,
    review_started_at: Option<u64>,
    review_deadline: Option<u64>,
    frozen_dossier: Option<sha256::Hash>,
    selected: Vec<u16>,
    seller_receipt: Option<sha256::Hash>,
    seller_condition: Option<ClaimedCondition>,
    buyer_video: Option<sha256::Hash>,
    buyer_condition: Option<ClaimedCondition>,
    votes: BTreeMap<u16, Verdict>,
}

impl Case {
    fn new(
        case_id: u64,
        principal_sat: u64,
        pre_agreed_referral: bool,
        delivery_deadline: u64,
    ) -> FlowResult<Self> {
        if principal_sat == 0 {
            return Err(FlowError::InvalidAmount);
        }
        if delivery_deadline == 0 {
            return Err(FlowError::InvalidDeadline);
        }
        let (required_votes, seats) = if principal_sat >= HIGH_VALUE_THRESHOLD {
            (7, 10)
        } else {
            (5, 7)
        };
        Ok(Self {
            case_id,
            principal_sat,
            required_votes,
            seats,
            state: State::AwaitingReceipt,
            pre_agreed_referral,
            delivery_deadline,
            last_time: 0,
            receipt_at: None,
            evidence_deadline: None,
            review_started_at: None,
            review_deadline: None,
            frozen_dossier: None,
            selected: Vec::new(),
            seller_receipt: None,
            seller_condition: None,
            buyer_video: None,
            buyer_condition: None,
            votes: BTreeMap::new(),
        })
    }

    fn check_time(&self, now: u64) -> FlowResult<()> {
        if now < self.last_time {
            return Err(FlowError::TimeWentBackwards);
        }
        Ok(())
    }

    /// Deterministic permutation prefix; 5 and 198 are coprime. This provides
    /// exact reproducible, unique, party-excluding fixtures. NOT random draws,
    /// cryptographically fair elections, availability claims, or Sybil defense.
    fn fixture_panel(&self) -> FlowResult<Vec<u16>> {
        let start = u16::try_from(self.case_id % u64::from(CANDIDATES))
            .map_err(|_| FlowError::MathOverflow)?;
        (0..self.seats)
            .map(|index| {
                let offset = u16::try_from(index).map_err(|_| FlowError::MathOverflow)?;
                Ok(2 + (start + 5 * offset) % CANDIDATES)
            })
            .collect()
    }

    fn acknowledge_receipt(&mut self, now: u64, receipt: FixtureAttestation) -> FlowResult<()> {
        self.check_time(now)?;
        if self.state != State::AwaitingReceipt {
            return Err(FlowError::InvalidStage);
        }
        if now >= self.delivery_deadline {
            return Err(FlowError::DeadlineExpired);
        }
        receipt.check(
            self.case_id,
            BUYER,
            Purpose::ReceiptAcknowledgement,
            b"RECEIVED_NOT_ACCEPTED",
        )?;
        let evidence_deadline = now.checked_add(DAY).ok_or(FlowError::MathOverflow)?;
        let panel = self.fixture_panel()?;
        self.receipt_at = Some(now);
        self.evidence_deadline = Some(evidence_deadline);
        self.selected = panel;
        self.state = State::CollectingEvidence;
        self.last_time = now;
        Ok(())
    }

    fn check_evidence_window(&self, now: u64) -> FlowResult<()> {
        self.check_time(now)?;
        if self.state != State::CollectingEvidence {
            return Err(FlowError::InvalidStage);
        }
        if now >= self.evidence_deadline.ok_or(FlowError::InvalidStage)? {
            return Err(FlowError::DeadlineExpired);
        }
        Ok(())
    }

    fn receive_seller_receipt(
        &mut self,
        now: u64,
        bytes: &[u8],
        carrier_attestation: FixtureAttestation,
        seller_reference: FixtureAttestation,
        claim: Option<(ClaimedCondition, FixtureAttestation)>,
    ) -> FlowResult<()> {
        self.check_evidence_window(now)?;
        if self.seller_receipt.is_some() {
            return Err(FlowError::DuplicateEvidence);
        }
        // The seller forwards the original carrier commitment and references it
        // to the same case. A photo alone would need an upstream review gate.
        carrier_attestation.check(
            self.case_id,
            CARRIER_FIXTURE,
            Purpose::CarrierReceipt,
            bytes,
        )?;
        seller_reference.check(
            self.case_id,
            SELLER,
            Purpose::SellerEvidenceReference,
            bytes,
        )?;
        let seller_condition = if let Some((condition, statement)) = claim {
            statement.check_digest(
                self.case_id,
                SELLER,
                Purpose::SellerConditionStatement,
                statement_digest(bytes, condition),
            )?;
            Some(condition)
        } else {
            None
        };
        let prospective_deadline = if self.buyer_video.is_some() {
            Some(now.checked_add(DAY).ok_or(FlowError::MathOverflow)?)
        } else {
            None
        };
        self.seller_receipt = Some(fixture_hash(bytes));
        self.seller_condition = seller_condition;
        self.last_time = now;
        self.open_review_if_complete(now, prospective_deadline);
        Ok(())
    }

    fn receive_buyer_video(
        &mut self,
        now: u64,
        bytes: &[u8],
        claim: ClaimedCondition,
        attestation: FixtureAttestation,
    ) -> FlowResult<()> {
        self.check_evidence_window(now)?;
        if self.buyer_video.is_some() {
            return Err(FlowError::DuplicateEvidence);
        }
        // Hash + claimed assessment are bound; the bytes are a synthetic label,
        // not an actual video, and this cannot detect edits, cuts or deepfakes.
        attestation.check_digest(
            self.case_id,
            BUYER,
            Purpose::BuyerOpeningVideo,
            statement_digest(bytes, claim),
        )?;
        let prospective_deadline = if self.seller_receipt.is_some() {
            Some(now.checked_add(DAY).ok_or(FlowError::MathOverflow)?)
        } else {
            None
        };
        self.buyer_video = Some(fixture_hash(bytes));
        self.buyer_condition = Some(claim);
        self.last_time = now;
        self.open_review_if_complete(now, prospective_deadline);
        Ok(())
    }

    fn open_review_if_complete(&mut self, now: u64, deadline: Option<u64>) {
        if let Some(end) = deadline {
            // Fixed-order tuple binds exact fixture evidence bytes (via their
            // SHA256 commitments), claimed conditions, parties/terms, amount,
            // frozen roster, referral and every relevant logical time. Review
            // admits no evidence replacement; there is never a second digest
            // for the same in-process case. No raw content or digest exported.
            let dossier = json!([
                "satsisquorum-frozen-dossier-fixture-v1",
                self.case_id,
                BUYER,
                SELLER,
                CARRIER_FIXTURE,
                self.principal_sat,
                self.required_votes,
                self.seats,
                self.selected,
                self.pre_agreed_referral,
                self.delivery_deadline,
                self.receipt_at,
                self.evidence_deadline,
                self.seller_receipt.map(|h| h.to_string()),
                self.seller_condition.map(ClaimedCondition::label),
                self.buyer_video.map(|h| h.to_string()),
                self.buyer_condition.map(ClaimedCondition::label),
                now,
                end
            ]);
            self.frozen_dossier = Some(fixture_hash(dossier.to_string().as_bytes()));
            self.review_started_at = Some(now);
            self.review_deadline = Some(end);
            self.state = State::Review;
        }
    }

    fn ballot_commitment(&self, verdict: Verdict) -> FlowResult<sha256::Hash> {
        Ok(vote_digest(
            self.frozen_dossier.ok_or(FlowError::InvalidStage)?,
            verdict,
        ))
    }

    fn accept_product(&mut self, now: u64, acceptance: FixtureAttestation) -> FlowResult<()> {
        self.check_time(now)?;
        // Explicit acceptance distinct from receipt. No arbitrary change after
        // evidence/review voting or an existing resolution; not a payout.
        if self.state != State::CollectingEvidence {
            return Err(FlowError::InvalidStage);
        }
        self.check_evidence_window(now)?;
        acceptance.check(
            self.case_id,
            BUYER,
            Purpose::BuyerAcceptance,
            b"ACCEPT_PRODUCT",
        )?;
        self.state = State::BuyerAccepted;
        self.last_time = now;
        Ok(())
    }

    fn vote(
        &mut self,
        now: u64,
        juror: u16,
        verdict: Verdict,
        ballot: FixtureAttestation,
    ) -> FlowResult<()> {
        self.check_time(now)?;
        if self.state != State::Review {
            return Err(FlowError::InvalidStage);
        }
        // Half-open review interval: exactly at review_deadline is too late.
        if now >= self.review_deadline.ok_or(FlowError::InvalidStage)? {
            return Err(FlowError::DeadlineExpired);
        }
        if !self.selected.contains(&juror) {
            return Err(FlowError::UnselectedJuror);
        }
        if self.votes.contains_key(&juror) {
            return Err(FlowError::DuplicateVote);
        }
        ballot.check_digest(
            self.case_id,
            juror,
            Purpose::JurorVote,
            self.ballot_commitment(verdict)?,
        )?;
        self.votes.insert(juror, verdict);
        self.last_time = now;
        Ok(())
    }

    /// No final outcome before the 24-hour review closes; do not erase or
    /// redistribute absent seats. Fallback only records a need for separate
    /// pre-agreed referral review, not a financial or irreversible command.
    fn close(&mut self, now: u64) -> FlowResult<()> {
        self.check_time(now)?;
        match self.state {
            State::AwaitingReceipt => {
                if now < self.delivery_deadline {
                    return Err(FlowError::TooEarly);
                }
                self.state = State::FallbackPending(Fallback::ReceiptTimeout);
            }
            State::CollectingEvidence => {
                if now < self.evidence_deadline.ok_or(FlowError::InvalidStage)? {
                    return Err(FlowError::TooEarly);
                }
                self.state = State::FallbackPending(Fallback::EvidenceTimeout);
            }
            State::Review => {
                if self.frozen_dossier.is_none() {
                    return Err(FlowError::InvalidStage);
                }
                if now < self.review_deadline.ok_or(FlowError::InvalidStage)? {
                    return Err(FlowError::TooEarly);
                }
                let qualified = [Verdict::Seller, Verdict::Buyer, Verdict::Split]
                    .into_iter()
                    .find(|v| {
                        self.votes.values().filter(|x| *x == v).count() >= self.required_votes
                    });
                self.state = match qualified {
                    Some(v) => State::VerdictPending(v),
                    None => State::FallbackPending(Fallback::NoQuorum),
                };
            }
            _ => return Err(FlowError::InvalidStage),
        }
        self.last_time = now;
        Ok(())
    }

    fn claims_conflict(&self) -> bool {
        matches!((self.seller_condition, self.buyer_condition), (Some(a), Some(b)) if a != b)
    }

    fn outcome(&self, scenario: &'static str) -> Value {
        let verdict = match self.state {
            State::VerdictPending(v) => Some(v.label()),
            _ => None,
        };
        let next_action = match self.state {
            State::BuyerAccepted => "BUYER_ACCEPTANCE_RECORDED_ONLY",
            State::VerdictPending(_) => "SEPARATE_SETTLEMENT_REVIEW_REQUIRED",
            State::FallbackPending(_) if self.pre_agreed_referral => {
                "PRE_AGREED_REFERRAL_REVIEW_REQUIRED"
            }
            State::FallbackPending(_) => "AWAIT_MUTUAL_AGREEMENT_NO_AUTOMATIC_TRANSFER",
            _ => "WAIT_FOR_VALID_EVIDENCE_OR_DEADLINE",
        };
        // An uncast vote is only counted as an absent seat at a closed review,
        // never as evidence of a human failing to attend or as a penalty basis.
        let absent_seats = match self.state {
            State::VerdictPending(_) | State::FallbackPending(Fallback::NoQuorum) => {
                Some(self.selected.len().saturating_sub(self.votes.len()))
            }
            _ => None,
        };
        json!({
            "scenario": scenario,
            "state": self.state.label(),
            "required_votes": self.required_votes,
            "panel_size": self.seats,
            "selected_jurors": self.selected.len(),
            "votes_cast": self.votes.len(),
            "absent_seats": absent_seats,
            "receipt_recorded": self.receipt_at.is_some(),
            "delivery_deadline_fixture_seconds": self.delivery_deadline,
            "seller_receipt_commitment_validated": self.seller_receipt.is_some(),
            "buyer_video_commitment_validated": self.buyer_video.is_some(),
            "claims_conflict": self.claims_conflict(),
            "frozen_dossier_commitment_present": self.frozen_dossier.is_some(),
            "review_started_at_fixture_seconds": self.review_started_at,
            "review_deadline_fixture_seconds": self.review_deadline,
            "verdict": verdict,
            "next_action": next_action,
            "funds_authorized": false,
            "physical_truth_verified": false,
        })
    }
}

// Fixed, non-sensitive byte labels. They are NOT files, carrier signatures,
// photographs or footage of real people. These fixtures never leave this crate.
const CARRIER_BYTES: &[u8] = b"FIXTURE-CARRIER: delivered to synthetic receiver";
const VIDEO_BYTES: &[u8] = b"FIXTURE-OPENING-RECORD: product-condition claim";

fn att(case_id: u64, author: u16, purpose: Purpose, bytes: &[u8]) -> FixtureAttestation {
    FixtureAttestation {
        case_id,
        author,
        purpose,
        digest: fixture_hash(bytes),
        attestation_valid_in_fixture: true,
    }
}
fn condition_att(
    case_id: u64,
    author: u16,
    purpose: Purpose,
    bytes: &[u8],
    condition: ClaimedCondition,
) -> FixtureAttestation {
    FixtureAttestation {
        case_id,
        author,
        purpose,
        digest: statement_digest(bytes, condition),
        attestation_valid_in_fixture: true,
    }
}
fn record_receipt(case: &mut Case, now: u64) -> FlowResult<()> {
    case.acknowledge_receipt(
        now,
        att(
            case.case_id,
            BUYER,
            Purpose::ReceiptAcknowledgement,
            b"RECEIVED_NOT_ACCEPTED",
        ),
    )
}
fn seller(case: &mut Case, now: u64, claim: Option<ClaimedCondition>) -> FlowResult<()> {
    let id = case.case_id;
    case.receive_seller_receipt(
        now,
        CARRIER_BYTES,
        att(id, CARRIER_FIXTURE, Purpose::CarrierReceipt, CARRIER_BYTES),
        att(id, SELLER, Purpose::SellerEvidenceReference, CARRIER_BYTES),
        claim.map(|v| {
            (
                v,
                condition_att(
                    id,
                    SELLER,
                    Purpose::SellerConditionStatement,
                    CARRIER_BYTES,
                    v,
                ),
            )
        }),
    )
}
fn buyer(case: &mut Case, now: u64, claim: ClaimedCondition) -> FlowResult<()> {
    case.receive_buyer_video(
        now,
        VIDEO_BYTES,
        claim,
        condition_att(
            case.case_id,
            BUYER,
            Purpose::BuyerOpeningVideo,
            VIDEO_BYTES,
            claim,
        ),
    )
}
fn modeled_ballot(case: &Case, juror: u16, verdict: Verdict) -> FlowResult<FixtureAttestation> {
    Ok(FixtureAttestation {
        case_id: case.case_id,
        author: juror,
        purpose: Purpose::JurorVote,
        digest: case.ballot_commitment(verdict)?,
        attestation_valid_in_fixture: true,
    })
}
fn ballot(case: &mut Case, now: u64, juror: u16, verdict: Verdict) -> FlowResult<()> {
    let attestation = modeled_ballot(case, juror, verdict)?;
    case.vote(now, juror, verdict, attestation)
}
fn reviewing_case(case_id: u64, amount: u64, conflict: bool, pre_agreed: bool) -> FlowResult<Case> {
    let mut c = Case::new(case_id, amount, pre_agreed, FIXTURE_DELIVERY_DEADLINE)?;
    record_receipt(&mut c, 100)?;
    seller(&mut c, 200, Some(ClaimedCondition::AsDescribed))?;
    buyer(
        &mut c,
        300,
        if conflict {
            ClaimedCondition::NotAsDescribed
        } else {
            ClaimedCondition::AsDescribed
        },
    )?;
    Ok(c)
}
fn cast_preset(c: &mut Case, count: usize, verdict: Verdict) -> FlowResult<()> {
    for (i, juror) in c
        .selected
        .iter()
        .take(count)
        .copied()
        .collect::<Vec<_>>()
        .into_iter()
        .enumerate()
    {
        let offset = u64::try_from(i).map_err(|_| FlowError::MathOverflow)?;
        ballot(c, 400 + offset, juror, verdict)?;
    }
    Ok(())
}

/// Aggregate report for offline test runner. Real NIP-01 fixtures and encrypted
/// NIP-59 messages are measured separately by the sibling module; the outcome
/// here is a pure logical model. No private actor IDs, keys, or documents emitted.
pub fn run() -> Result<Value, Box<dyn Error>> {
    let mut scenarios = Vec::new();
    let mut no_ack = Case::new(0, 100_000_000, true, FIXTURE_DELIVERY_DEADLINE)?;
    no_ack.close(FIXTURE_DELIVERY_DEADLINE)?;
    scenarios.push(no_ack.outcome("delivery_deadline_elapsed_without_buyer_ack"));
    let mut c = Case::new(1, 50_000_000, false, FIXTURE_DELIVERY_DEADLINE)?;
    record_receipt(&mut c, 100)?;
    scenarios.push(c.outcome("receipt_alone_not_acceptance"));
    c.accept_product(
        101,
        att(1, BUYER, Purpose::BuyerAcceptance, b"ACCEPT_PRODUCT"),
    )?;
    scenarios.push(c.outcome("explicit_buyer_acceptance"));

    let mut c = reviewing_case(2, 50_000_000, false, true)?;
    cast_preset(&mut c, 5, Verdict::Seller)?;
    c.close(300 + DAY)?;
    scenarios.push(c.outcome("50m_agreeing_claims_five_of_seven"));

    let mut c = reviewing_case(3, 100_000_000, true, true)?;
    // The human-like fixture votes determine this result, never the claim flag.
    cast_preset(&mut c, 7, Verdict::Buyer)?;
    c.close(300 + DAY)?;
    scenarios.push(c.outcome("1btc_disputed_condition_seven_of_ten"));

    let mut c = reviewing_case(4, 50_000_000, true, true)?;
    cast_preset(&mut c, 4, Verdict::Seller)?;
    c.close(300 + DAY)?;
    scenarios.push(c.outcome("50m_absent_seats_no_quorum"));

    let mut c = reviewing_case(5, 100_000_000, true, false)?;
    cast_preset(&mut c, 6, Verdict::Split)?;
    c.close(300 + DAY)?;
    scenarios.push(c.outcome("1btc_no_quorum_without_pre_agreement"));

    let mut c = Case::new(6, 50_000_000, true, FIXTURE_DELIVERY_DEADLINE)?;
    record_receipt(&mut c, 100)?;
    seller(&mut c, 200, None)?;
    c.close(100 + DAY)?;
    scenarios.push(c.outcome("missing_buyer_opening_commitment"));

    let mut c = Case::new(7, 100_000_000, true, FIXTURE_DELIVERY_DEADLINE)?;
    record_receipt(&mut c, 100)?;
    buyer(&mut c, 200, ClaimedCondition::NotAsDescribed)?;
    c.close(100 + DAY)?;
    scenarios.push(c.outcome("missing_seller_carrier_commitment"));

    let mut c = Case::new(8, 50_000_000, false, FIXTURE_DELIVERY_DEADLINE)?;
    record_receipt(&mut c, 100)?;
    let wrong = c.receive_seller_receipt(
        200,
        b"tampered fixture bytes",
        att(8, CARRIER_FIXTURE, Purpose::CarrierReceipt, CARRIER_BYTES),
        att(8, SELLER, Purpose::SellerEvidenceReference, CARRIER_BYTES),
        None,
    );
    if wrong != Err(FlowError::InvalidCommitment) {
        return Err("tampered fixture was not rejected".into());
    }
    c.close(100 + DAY)?;
    let mut record = c.outcome("tampered_commitment_rejected_before_review");
    record["rejection"] = json!("INVALID_COMMITMENT");
    scenarios.push(record);

    // Additional negative controls exercised directly in this report.
    let mut c = reviewing_case(9, 50_000_000, true, true)?;
    let j = c.selected[0];
    let unauthorized = ballot(&mut c, 400, COORDINATOR_FIXTURE, Verdict::Seller);
    let stale = reviewing_case(9, 50_000_000, false, true)?;
    let stale_ballot = modeled_ballot(&stale, j, Verdict::Seller)?;
    let wrong_dossier = c.vote(400, j, Verdict::Seller, stale_ballot);
    ballot(&mut c, 401, j, Verdict::Seller)?;
    let duplicate = ballot(&mut c, 402, j, Verdict::Buyer);
    let early = c.close(403);
    let late_juror = c.selected[1];
    let late = ballot(&mut c, 300 + DAY, late_juror, Verdict::Seller);
    if unauthorized != Err(FlowError::UnselectedJuror)
        || wrong_dossier != Err(FlowError::InvalidCommitment)
        || duplicate != Err(FlowError::DuplicateVote)
        || early != Err(FlowError::TooEarly)
        || late != Err(FlowError::DeadlineExpired)
    {
        return Err("negative control was not rejected".into());
    }
    c.close(300 + DAY)?;
    let mut record = c.outcome("coordinator_duplicate_early_and_late_guards");
    record["rejections"] = json!([
        "UNSELECTED_COORDINATOR",
        "WRONG_FROZEN_DOSSIER",
        "DUPLICATE_VOTE",
        "EARLY_CLOSE",
        "LATE_VOTE"
    ]);
    scenarios.push(record);

    Ok(json!({
        "schema": "satsisquorum-case-flow-fixture-v1",
        "scope": "OFFLINE_SYNTHETIC_STATE_MACHINE_ONLY",
        "participant_count": PARTICIPANTS,
        "potential_jurors": CANDIDATES,
        "carrier_and_coordinator_are_separate_fixtures": true,
        "review_window_seconds": DAY,
        "review_window_starts_only_after_complete_evidence": true,
        "evidence_submission_window_seconds": DAY,
        "evidence_submission_window_is_separate_test_assumption": true,
        "deadline_boundary": "[start,deadline); votes and submissions at deadline are late; close at or after deadline",
        "delivery_deadline_fixture_seconds_from_contract_creation": FIXTURE_DELIVERY_DEADLINE,
        "delivery_deadline_is_pre_agreed_test_assumption_not_real_shipping_standard": true,
        "receipt_absence_handling": "no receipt means no jury or review activation; at pre-agreed delivery deadline enter pending referral/appeal or mutual agreement, never automatic guilt or payout",
        "candidate_availability": "all 198 candidate roles eligible in the fixture; real check-in and human independence are not established",
        "absence_semantics": "closed-review uncast seats only; not evidence of human no-show or automatic penalty",
        "fixture_panel_selection": "deterministic_permutation_not_production_randomness_or_sybil_resistance",
        "attestation_authenticity": "logical_fixture_assertions_not_live_signatures",
        "ballot_commitment_bindings": "case, selected roster, principal, threshold, contract referral/deadlines, signed evidence commitments and claimed assessments, frozen review interval, vote choice",
        "ballot_signature_verification": "MODELED_NOT_LIVE_CRYPTO",
        "commitment_hash": "actual_sha256_of_synthetic_byte_labels_only",
        "physical_media_authenticity_verified": false,
        "video_continuity_verified": false,
        "operator_can_decide_or_authorize_funds": false,
        "payment_or_network_execution": false,
        "scenarios": scenarios
    }))
}

/// Local encrypted receipt-to-state smoke: verify the NIP-17/NIP-59 wrapper,
/// decrypt and bind the actual sender, case/action and recipient before the
/// fixed fixture state may acknowledge receipt. This PRIVATE helper takes
/// the expected buyer pubkey from a test contract, not from the message.
/// The test time is the fixture's observed receipt time, not the randomized
/// wrap timestamp. It is not a public Nostr-message routing API.
async fn apply_local_receipt_gift(
    case: &mut Case,
    now: u64,
    receiver: &nostr::Keys,
    expected_buyer: nostr::PublicKey,
    gift: &nostr::Event,
) -> FlowResult<()> {
    use nostr::Kind;
    use nostr::nips::nip59::UnwrappedGift;
    gift.verify().map_err(|_| FlowError::InvalidAttestation)?;
    if gift.kind != Kind::GiftWrap
        || gift.tags.public_keys().copied().collect::<Vec<_>>() != [receiver.public_key()]
    {
        return Err(FlowError::InvalidAttestation);
    }
    let decoded = UnwrappedGift::from_gift_wrap(receiver, gift)
        .await
        .map_err(|_| FlowError::InvalidAttestation)?;
    decoded
        .rumor
        .verify_id()
        .map_err(|_| FlowError::InvalidAttestation)?;
    if decoded.sender != expected_buyer || decoded.rumor.pubkey != expected_buyer {
        return Err(FlowError::InvalidAuthor);
    }
    if decoded.rumor.kind != Kind::PrivateDirectMessage
        || decoded
            .rumor
            .tags
            .public_keys()
            .copied()
            .collect::<Vec<_>>()
            != [receiver.public_key()]
    {
        return Err(FlowError::InvalidAttestation);
    }
    // Exact fixture schema and exact expected semantics, no unknown fields.
    let expected = local_receipt_message(case.case_id, "RECEIVED_NOT_ACCEPTED");
    if decoded.rumor.content != expected {
        return Err(FlowError::InvalidCommitment);
    }
    // Verification above converted the actual cryptographic event into a
    // private typed fixture attestation. Do not equate signed receipt with
    // physical delivery or product acceptance, nor authorize a payment.
    record_receipt(case, now)
}

fn local_receipt_message(case_id: u64, action: &str) -> String {
    json!({
        "mode": "OFFLINE_SYNTHETIC",
        "case_id": case_id,
        "action": action,
        "reply_to": Value::Null
    })
    .to_string()
}

/// Only the fixed synthetic receipt body accepted by the wire integration.
/// No configurable case, action, payload, relay destination or endpoint.
pub fn delivered_receipt_fixture_body() -> String {
    local_receipt_message(77, "RECEIVED_NOT_ACCEPTED")
}

/// Narrow offline bridge from a *returned local wire Event* into the fixed
/// synthetic case-77 state at logical observed time 100. The caller supplies
/// the expected buyer pubkey from the fixture contract and the coordinator's
/// own ephemeral keys. This verifies the actual ciphertext again rather than
/// trusting the caller's claim that delivery succeeded. No public networking
/// or arbitrary external input is accepted by the binary. This function is a
/// one-event projection onto a fresh test state, not a replay-safe inbox or
/// persistent state store. Secure persistent dedup is a separate milestone.
pub async fn verify_delivered_receipt(
    gift: &nostr::Event,
    receiver: &nostr::Keys,
    expected_buyer: nostr::PublicKey,
) -> Result<Value, Box<dyn Error + Send + Sync>> {
    let mut c = Case::new(77, 50_000_000, true, FIXTURE_DELIVERY_DEADLINE)?;
    apply_local_receipt_gift(&mut c, 100, receiver, expected_buyer, gift).await?;
    if c.state != State::CollectingEvidence
        || c.selected.len() != 7
        || c.review_started_at.is_some()
        || c.review_deadline.is_some()
    {
        return Err("authenticated receipt did not open only evidence collection".into());
    }
    Ok(json!({
        "status":"PASS_RETURNED_GIFT_TO_RECEIPT_STATE",
        "case_id_fixture":77,
        "observed_time_fixture_seconds":100,
        "authenticated_receipt_applied":true,
        "state":c.state.label(),
        "selected_jurors":c.selected.len(),
        "review_clock_started":false,
        "buyer_acceptance_inferred":false,
        "funds_authorized":false,
        "physical_delivery_verified":false,
        "persistent_inbox_replay_guard_tested":false,
        "scope":"Cryptographic returned-event verification and fixed local receipt projection only; transport assertion remains the wire caller's separately observed result."
    }))
}

async fn receipt_smoke_gift(
    sender: &nostr::Keys,
    receiver: &nostr::Keys,
    case_id: u64,
    action: &str,
) -> Result<nostr::Event, Box<dyn Error + Send + Sync>> {
    let body = local_receipt_message(case_id, action);
    let rumor = nostr::EventBuilder::private_msg_rumor(receiver.public_key(), body)
        .build(sender.public_key());
    Ok(nostr::EventBuilder::gift_wrap(sender, &receiver.public_key(), rumor, []).await?)
}

/// Opt-in local-only integration smoke. No network or public endpoint and no
/// real payment. The expected keys are ephemeral and remain in process memory;
/// the result contains counters only. A correctly authenticated receipt opens
/// evidence collection and selects a panel, but does NOT start the 24h review.
pub fn run_authenticated_receipt_smoke() -> Result<Value, Box<dyn Error + Send + Sync>> {
    futures_executor::block_on(async {
        let buyer = nostr::Keys::generate();
        let coordinator = nostr::Keys::generate();
        let outsider = nostr::Keys::generate();
        let mut c = Case::new(77, 50_000_000, true, FIXTURE_DELIVERY_DEADLINE)?;
        let good = receipt_smoke_gift(&buyer, &coordinator, 77, "RECEIVED_NOT_ACCEPTED").await?;
        let wrong_author =
            receipt_smoke_gift(&outsider, &coordinator, 77, "RECEIVED_NOT_ACCEPTED").await?;
        let wrong_case =
            receipt_smoke_gift(&buyer, &coordinator, 78, "RECEIVED_NOT_ACCEPTED").await?;
        let wrong_action = receipt_smoke_gift(&buyer, &coordinator, 77, "ACCEPT_PRODUCT").await?;
        let wrong_recipient =
            receipt_smoke_gift(&buyer, &outsider, 77, "RECEIVED_NOT_ACCEPTED").await?;
        let mut tampered = good.clone();
        tampered.content.push('X');
        let mut rejected = 0;
        for (gift, expected) in [
            (&wrong_author, FlowError::InvalidAuthor),
            (&wrong_case, FlowError::InvalidCommitment),
            (&wrong_action, FlowError::InvalidCommitment),
            (&wrong_recipient, FlowError::InvalidAttestation),
            (&tampered, FlowError::InvalidAttestation),
        ] {
            if apply_local_receipt_gift(&mut c, 100, &coordinator, buyer.public_key(), gift).await
                != Err(expected)
                || c.state != State::AwaitingReceipt
                || !c.selected.is_empty()
            {
                return Err("invalid encrypted receipt changed state".into());
            }
            rejected += 1;
        }
        let bridge = verify_delivered_receipt(&good, &coordinator, buyer.public_key()).await?;
        if bridge["state"] != "COLLECTING_EVIDENCE" || bridge["review_clock_started"] != false {
            return Err("narrow delivered receipt bridge rejected valid fixture".into());
        }
        apply_local_receipt_gift(&mut c, 100, &coordinator, buyer.public_key(), &good).await?;
        if c.state != State::CollectingEvidence
            || c.selected.len() != 7
            || c.review_started_at.is_some()
            || c.review_deadline.is_some()
        {
            return Err("verified encrypted receipt did not open only evidence collection".into());
        }
        if apply_local_receipt_gift(&mut c, 101, &coordinator, buyer.public_key(), &good).await
            != Err(FlowError::InvalidStage)
        {
            return Err("duplicate encrypted receipt accepted".into());
        }
        Ok(json!({
            "status":"PASS_LOCAL_ENCRYPTED_RECEIPT_TO_STATE_SMOKE",
            "valid_encrypted_receipts_applied": 1,
            "invalid_encrypted_receipts_rejected": rejected,
            "duplicate_receipts_rejected": 1,
            "state": c.state.label(),
            "selected_jurors": c.selected.len(),
            "review_clock_started": false,
            "buyer_acceptance_inferred": false,
            "funds_authorized": false,
            "relay_delivery_tested": false,
            "real_receipt_verified": false,
            "scope": "Fixed in-process NIP-17/NIP-59 authenticated receipt transition only. Seller/video/juror model transitions remain fixture attestations. No keys or raw payloads exported."
        }))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn panels_remain_unique_and_exclude_parties_for_all_fixture_seeds() -> Result<(), Box<dyn Error>>
    {
        for seed in 0..396 {
            for (p, size, q) in [(50_000_000, 7, 5), (99_999_999, 7, 5), (100_000_000, 10, 7)] {
                let mut c = Case::new(seed, p, false, FIXTURE_DELIVERY_DEADLINE)?;
                record_receipt(&mut c, 100)?;
                assert_eq!(
                    (c.selected.len(), c.seats, c.required_votes),
                    (size, size, q)
                );
                assert_eq!(c.selected.iter().collect::<BTreeSet<_>>().len(), size);
                assert!(
                    c.selected
                        .iter()
                        .all(|actor| *actor >= 2 && *actor < PARTICIPANTS)
                );
            }
        }
        Ok(())
    }

    #[test]
    fn no_signed_receipt_means_no_panel_or_arbitration_clock() -> Result<(), Box<dyn Error>> {
        let mut c = Case::new(1, 50_000_000, false, FIXTURE_DELIVERY_DEADLINE)?;
        assert_eq!(seller(&mut c, 200, None), Err(FlowError::InvalidStage));
        assert_eq!(
            buyer(&mut c, 300, ClaimedCondition::AsDescribed),
            Err(FlowError::InvalidStage)
        );
        assert_eq!(c.close(DAY), Err(FlowError::TooEarly));
        assert!(c.selected.is_empty());
        assert_eq!(c.review_started_at, None);
        assert_eq!(c.state, State::AwaitingReceipt);
        assert!(c.outcome("awaiting")["absent_seats"].is_null());
        assert!(c.outcome("awaiting")["verdict"].is_null());
        assert_eq!(
            record_receipt(&mut c, FIXTURE_DELIVERY_DEADLINE),
            Err(FlowError::DeadlineExpired)
        );
        c.close(FIXTURE_DELIVERY_DEADLINE)?;
        assert_eq!(c.state, State::FallbackPending(Fallback::ReceiptTimeout));
        assert_eq!(
            c.outcome("timeout")["next_action"],
            "AWAIT_MUTUAL_AGREEMENT_NO_AUTOMATIC_TRANSFER"
        );
        assert_eq!(
            record_receipt(&mut c, FIXTURE_DELIVERY_DEADLINE + 1),
            Err(FlowError::InvalidStage)
        );
        assert!(c.selected.is_empty());
        Ok(())
    }

    #[test]
    fn valid_receipt_before_delivery_deadline_preserves_both_24h_windows()
    -> Result<(), Box<dyn Error>> {
        let mut c = Case::new(12, 100_000_000, true, FIXTURE_DELIVERY_DEADLINE)?;
        let receipt_time = FIXTURE_DELIVERY_DEADLINE - 1;
        record_receipt(&mut c, receipt_time)?;
        assert_eq!(c.evidence_deadline, Some(receipt_time + DAY));
        let complete_time = receipt_time + DAY - 1;
        seller(&mut c, complete_time - 1, None)?;
        buyer(&mut c, complete_time, ClaimedCondition::AsDescribed)?;
        assert_eq!(c.review_started_at, Some(complete_time));
        assert_eq!(c.review_deadline, Some(complete_time + DAY));
        assert_eq!(c.close(complete_time + DAY - 1), Err(FlowError::TooEarly));
        c.close(complete_time + DAY)?;
        assert_eq!(c.state, State::FallbackPending(Fallback::NoQuorum));
        assert_eq!(
            c.outcome("timeout")["next_action"],
            "PRE_AGREED_REFERRAL_REVIEW_REQUIRED"
        );
        Ok(())
    }

    #[test]
    fn receipt_and_explicit_acceptance_are_distinct() -> Result<(), Box<dyn Error>> {
        let mut c = Case::new(1, 50_000_000, false, FIXTURE_DELIVERY_DEADLINE)?;
        assert_eq!(c.state, State::AwaitingReceipt);
        record_receipt(&mut c, 100)?;
        assert_eq!(c.state, State::CollectingEvidence);
        assert!(c.review_started_at.is_none());
        assert_eq!(
            c.accept_product(
                101,
                att(1, SELLER, Purpose::BuyerAcceptance, b"ACCEPT_PRODUCT")
            ),
            Err(FlowError::InvalidAuthor)
        );
        c.accept_product(
            101,
            att(1, BUYER, Purpose::BuyerAcceptance, b"ACCEPT_PRODUCT"),
        )?;
        assert_eq!(c.state, State::BuyerAccepted);
        assert_eq!(c.outcome("acceptance")["funds_authorized"], false);
        Ok(())
    }

    #[test]
    fn review_clock_starts_only_after_both_evidence_documents_in_either_order()
    -> Result<(), Box<dyn Error>> {
        for reversed in [false, true] {
            let mut c = Case::new(2, 100_000_000, true, FIXTURE_DELIVERY_DEADLINE)?;
            record_receipt(&mut c, 100)?;
            if reversed {
                buyer(&mut c, 200, ClaimedCondition::AsDescribed)?;
            } else {
                seller(&mut c, 200, None)?;
            }
            assert_eq!(c.state, State::CollectingEvidence);
            assert_eq!(c.review_started_at, None);
            if reversed {
                seller(&mut c, 300, None)?;
            } else {
                buyer(&mut c, 300, ClaimedCondition::AsDescribed)?;
            }
            assert_eq!(c.review_started_at, Some(300));
            assert_eq!(c.review_deadline, Some(300 + DAY));
            assert_eq!(c.state, State::Review);
            assert_eq!(c.close(300 + DAY - 1), Err(FlowError::TooEarly));
        }
        Ok(())
    }

    #[test]
    fn missing_evidence_never_starts_review_or_decides_guilt() -> Result<(), Box<dyn Error>> {
        let mut c = Case::new(3, 50_000_000, false, FIXTURE_DELIVERY_DEADLINE)?;
        record_receipt(&mut c, 100)?;
        seller(&mut c, 200, None)?;
        assert_eq!(
            buyer(&mut c, 100 + DAY, ClaimedCondition::NotAsDescribed),
            Err(FlowError::DeadlineExpired)
        );
        c.close(100 + DAY)?;
        assert_eq!(c.state, State::FallbackPending(Fallback::EvidenceTimeout));
        assert_eq!(c.review_deadline, None);
        assert!(c.outcome("missing")["verdict"].is_null());
        assert_eq!(
            c.outcome("missing")["next_action"],
            "AWAIT_MUTUAL_AGREEMENT_NO_AUTOMATIC_TRANSFER"
        );
        Ok(())
    }

    #[test]
    fn conflicting_claims_require_votes_and_are_never_an_automatic_verdict()
    -> Result<(), Box<dyn Error>> {
        let mut c = reviewing_case(4, 50_000_000, true, true)?;
        assert!(c.claims_conflict());
        assert_eq!(c.state, State::Review);
        assert_eq!(c.outcome("conflict")["verdict"], Value::Null);
        // The majority may vote for either claimant; the code does not infer a
        // verdict from the content/claim or truthfulness of evidence.
        cast_preset(&mut c, 5, Verdict::Seller)?;
        c.close(300 + DAY)?;
        assert_eq!(c.state, State::VerdictPending(Verdict::Seller));
        assert_eq!(c.outcome("conflict")["funds_authorized"], false);
        Ok(())
    }

    #[test]
    fn unverified_or_wrong_case_or_wrong_author_or_tampered_receipt_refused()
    -> Result<(), Box<dyn Error>> {
        let mut c = Case::new(5, 50_000_000, true, FIXTURE_DELIVERY_DEADLINE)?;
        let mut receipt = att(
            5,
            BUYER,
            Purpose::ReceiptAcknowledgement,
            b"RECEIVED_NOT_ACCEPTED",
        );
        receipt.attestation_valid_in_fixture = false;
        assert_eq!(
            c.acknowledge_receipt(100, receipt),
            Err(FlowError::InvalidAttestation)
        );
        record_receipt(&mut c, 100)?;
        let seller_reference = att(5, SELLER, Purpose::SellerEvidenceReference, CARRIER_BYTES);
        for (carrier, bytes, expected) in [
            (
                att(6, CARRIER_FIXTURE, Purpose::CarrierReceipt, CARRIER_BYTES),
                CARRIER_BYTES,
                FlowError::WrongCase,
            ),
            (
                att(5, SELLER, Purpose::CarrierReceipt, CARRIER_BYTES),
                CARRIER_BYTES,
                FlowError::InvalidAuthor,
            ),
            (
                att(5, CARRIER_FIXTURE, Purpose::CarrierReceipt, CARRIER_BYTES),
                b"new bytes" as &[u8],
                FlowError::InvalidCommitment,
            ),
        ] {
            assert_eq!(
                c.receive_seller_receipt(200, bytes, carrier, seller_reference, None),
                Err(expected)
            );
            assert!(c.seller_receipt.is_none());
        }
        Ok(())
    }

    #[test]
    fn buyer_claim_must_match_case_purpose_and_hashed_fixture() -> Result<(), Box<dyn Error>> {
        let mut c = Case::new(6, 50_000_000, false, FIXTURE_DELIVERY_DEADLINE)?;
        record_receipt(&mut c, 100)?;
        seller(&mut c, 200, None)?;
        let video = condition_att(
            6,
            BUYER,
            Purpose::BuyerOpeningVideo,
            VIDEO_BYTES,
            ClaimedCondition::AsDescribed,
        );
        assert_eq!(
            c.receive_buyer_video(300, VIDEO_BYTES, ClaimedCondition::NotAsDescribed, video),
            Err(FlowError::InvalidCommitment)
        );
        assert_eq!(
            c.receive_buyer_video(300, b"edited bytes", ClaimedCondition::AsDescribed, video),
            Err(FlowError::InvalidCommitment)
        );
        assert!(c.review_started_at.is_none());
        buyer(&mut c, 300, ClaimedCondition::AsDescribed)?;
        assert_eq!(c.state, State::Review);
        Ok(())
    }

    #[test]
    fn ballots_bind_exact_immutable_dossier_terms_and_review_interval() -> Result<(), Box<dyn Error>>
    {
        let baseline = reviewing_case(13, 50_000_000, false, true)?;
        let mut disputed = reviewing_case(13, 50_000_000, true, true)?;
        let more_sats = reviewing_case(13, 100_000_000, true, true)?;
        let different_referral = reviewing_case(13, 50_000_000, true, false)?;
        let mut later_review = Case::new(13, 50_000_000, true, FIXTURE_DELIVERY_DEADLINE)?;
        record_receipt(&mut later_review, 100)?;
        seller(&mut later_review, 200, Some(ClaimedCondition::AsDescribed))?;
        buyer(&mut later_review, 301, ClaimedCondition::NotAsDescribed)?;
        let j = disputed.selected[0];
        assert_eq!(baseline.selected, disputed.selected);
        assert_eq!(later_review.selected, disputed.selected);
        for stale in [&baseline, &more_sats, &different_referral, &later_review] {
            assert_ne!(stale.frozen_dossier, disputed.frozen_dossier);
            let old = modeled_ballot(stale, j, Verdict::Buyer)?;
            assert_eq!(
                disputed.vote(400, j, Verdict::Buyer, old),
                Err(FlowError::InvalidCommitment)
            );
            assert!(disputed.votes.is_empty());
        }
        let wrong_choice = modeled_ballot(&disputed, j, Verdict::Seller)?;
        assert_eq!(
            disputed.vote(400, j, Verdict::Buyer, wrong_choice),
            Err(FlowError::InvalidCommitment)
        );
        let frozen_before = disputed.frozen_dossier;
        assert_eq!(
            buyer(&mut disputed, 401, ClaimedCondition::AsDescribed),
            Err(FlowError::InvalidStage)
        );
        assert_eq!(disputed.frozen_dossier, frozen_before);
        ballot(&mut disputed, 400, j, Verdict::Buyer)?;
        assert_eq!(disputed.votes.len(), 1);
        assert_eq!(disputed.frozen_dossier, frozen_before);
        Ok(())
    }

    #[test]
    fn only_selected_jurors_can_vote_once_before_deadline() -> Result<(), Box<dyn Error>> {
        let mut c = reviewing_case(7, 100_000_000, false, true)?;
        for actor in [BUYER, SELLER, CARRIER_FIXTURE, COORDINATOR_FIXTURE] {
            assert_eq!(
                ballot(&mut c, 400, actor, Verdict::Buyer),
                Err(FlowError::UnselectedJuror)
            );
        }
        let j = c.selected[0];
        let other_j = c.selected[1];
        let wrong_author = att(
            7,
            other_j,
            Purpose::JurorVote,
            Verdict::Buyer.label().as_bytes(),
        );
        assert_eq!(
            c.vote(400, j, Verdict::Buyer, wrong_author),
            Err(FlowError::InvalidAuthor)
        );
        ballot(&mut c, 400, j, Verdict::Seller)?;
        assert_eq!(
            ballot(&mut c, 401, j, Verdict::Buyer),
            Err(FlowError::DuplicateVote)
        );
        assert_eq!(
            ballot(&mut c, 399, other_j, Verdict::Buyer),
            Err(FlowError::TimeWentBackwards)
        );
        assert_eq!(
            ballot(&mut c, 300 + DAY, other_j, Verdict::Buyer),
            Err(FlowError::DeadlineExpired)
        );
        assert_eq!(c.votes.len(), 1);
        c.close(300 + DAY)?;
        assert_eq!(c.state, State::FallbackPending(Fallback::NoQuorum));
        Ok(())
    }

    #[test]
    fn thresholds_hold_and_absent_seats_are_never_redistributed() -> Result<(), Box<dyn Error>> {
        for (amount, q, size) in [(50_000_000, 5, 7), (100_000_000, 7, 10)] {
            let mut c = reviewing_case(8, amount, true, true)?;
            cast_preset(&mut c, q - 1, Verdict::Buyer)?;
            c.close(300 + DAY)?;
            assert_eq!(c.state, State::FallbackPending(Fallback::NoQuorum));
            assert_eq!(c.outcome("absent")["absent_seats"], json!(size - q + 1));
            assert_eq!(
                c.outcome("absent")["next_action"],
                "PRE_AGREED_REFERRAL_REVIEW_REQUIRED"
            );
            assert!(c.outcome("absent")["verdict"].is_null());
        }
        Ok(())
    }

    #[test]
    fn tied_votes_with_full_attendance_do_not_create_a_verdict() -> Result<(), Box<dyn Error>> {
        let mut c = reviewing_case(9, 100_000_000, true, true)?;
        for (i, j) in c.selected.clone().into_iter().enumerate() {
            ballot(
                &mut c,
                400 + u64::try_from(i)?,
                j,
                if i < 5 {
                    Verdict::Buyer
                } else {
                    Verdict::Seller
                },
            )?;
        }
        c.close(300 + DAY)?;
        assert_eq!(c.state, State::FallbackPending(Fallback::NoQuorum));
        assert_eq!(c.votes.len(), 10);
        Ok(())
    }

    #[test]
    fn duplicate_receipt_and_evidence_cannot_change_deadline() -> Result<(), Box<dyn Error>> {
        let mut c = Case::new(10, 50_000_000, true, FIXTURE_DELIVERY_DEADLINE)?;
        record_receipt(&mut c, 100)?;
        assert_eq!(record_receipt(&mut c, 101), Err(FlowError::InvalidStage));
        seller(&mut c, 200, None)?;
        assert_eq!(seller(&mut c, 201, None), Err(FlowError::DuplicateEvidence));
        buyer(&mut c, 300, ClaimedCondition::AsDescribed)?;
        assert_eq!(
            buyer(&mut c, 301, ClaimedCondition::AsDescribed),
            Err(FlowError::InvalidStage)
        );
        assert_eq!(c.review_deadline, Some(300 + DAY));
        Ok(())
    }

    #[test]
    fn overflow_and_time_boundaries_fail_closed() -> Result<(), Box<dyn Error>> {
        let mut c = Case::new(11, 50_000_000, true, u64::MAX)?;
        assert_eq!(
            record_receipt(&mut c, u64::MAX - 1),
            Err(FlowError::MathOverflow)
        );
        assert_eq!(c.state, State::AwaitingReceipt);
        assert!(c.selected.is_empty());
        assert!(matches!(
            Case::new(0, 0, true, FIXTURE_DELIVERY_DEADLINE),
            Err(FlowError::InvalidAmount)
        ));
        Ok(())
    }

    #[test]
    fn authenticated_encrypted_receipt_changes_only_receipt_state()
    -> Result<(), Box<dyn Error + Send + Sync>> {
        let r = run_authenticated_receipt_smoke()?;
        assert_eq!(r["status"], "PASS_LOCAL_ENCRYPTED_RECEIPT_TO_STATE_SMOKE");
        assert_eq!(r["valid_encrypted_receipts_applied"], 1);
        assert_eq!(r["invalid_encrypted_receipts_rejected"], 5);
        assert_eq!(r["duplicate_receipts_rejected"], 1);
        assert_eq!(r["state"], "COLLECTING_EVIDENCE");
        assert_eq!(r["review_clock_started"], false);
        assert_eq!(r["funds_authorized"], false);
        Ok(())
    }

    #[test]
    fn aggregate_has_no_payment_or_physical_truth_claim() -> Result<(), Box<dyn Error>> {
        let report = run()?;
        let scenarios = report["scenarios"].as_array().ok_or("scenarios")?;
        assert_eq!(scenarios.len(), 11);
        assert!(
            scenarios
                .iter()
                .all(|c| c["funds_authorized"] == false && c["physical_truth_verified"] == false)
        );
        assert_eq!(report["participant_count"], 200);
        assert_eq!(report["review_window_seconds"], 86400);
        assert_eq!(report["payment_or_network_execution"], false);
        Ok(())
    }
}
