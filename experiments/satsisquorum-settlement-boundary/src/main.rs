//! Offline integration boundary: explicit fixture lifecycle statuses and a finite
//! ledger. No actual signatures, adjudication, CAPTCHA, network, payment or custody.
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

type Sat = u64;
const CASE: u64 = 77;
const BUYER: u64 = 0;
const SELLER: u64 = 1;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Error {
    WrongCase,
    InvalidRoster,
    InsufficientFunds,
    Duplicate,
    NotCommitted,
    InvalidVerdict,
    NoQuorum,
    InvalidFee,
    Overflow,
    ReviewsNotClosed,
    ReviewsClosed,
    UnresolvedCommitments,
    MissingTerminalRecord,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Lifecycle {
    FreeWithdrawalBeforeCommit,
    CompletedObjectiveWorkFixture,
    IncompleteUnproven,
    TechnicalOrAccessibilityIssue,
    UnresolvedAppealConservativeClosure,
    ProvenMissAfterGraceAppealFixture,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Verdict {
    Absent,
    InvalidFixture,
    ValidFixture {
        case: u64,
        recipient: u64,
        directional_quorum_fixture: bool,
    },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FeeFixture {
    vbytes: u64,
    sat_per_vbyte: u64,
    lightning_route_sat: u64,
}
impl FeeFixture {
    fn exact(self) -> Result<Sat, Error> {
        if self.vbytes == 0 || self.sat_per_vbyte == 0 {
            return Err(Error::InvalidFee);
        }
        self.vbytes
            .checked_mul(self.sat_per_vbyte)
            .and_then(|n| n.checked_add(self.lightning_route_sat))
            .ok_or(Error::Overflow)
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct ReviewRecord {
    case: u64,
    actor: u64,
    fixture_lifecycle: Lifecycle,
    stake_refund: Sat,
    stake_forfeit: Sat,
    review_credit: Sat,
}
impl ReviewRecord {
    fn trace(&self) -> Value {
        json!({"fixture_case":self.case,"fixture_actor":self.actor,"lifecycle":format!("{:?}",self.fixture_lifecycle),
            "modeled_stake_refund_sat":self.stake_refund,"modeled_stake_forfeit_sat":self.stake_forfeit,
            "modeled_review_credit_sat":self.review_credit,"actual_payment_authorized":false})
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct ClosedSnapshot {
    case: u64,
    terminal_record_count: usize,
    completed_count: usize,
    review_credit_liability_sat: Sat,
    remaining_review_budget_sat: Sat,
}
impl ClosedSnapshot {
    fn trace(&self) -> Value {
        json!({"fixture_case":self.case,"terminal_record_count":self.terminal_record_count,
            "completed_count":self.completed_count,"review_credit_liability_sat":self.review_credit_liability_sat,
            "remaining_review_budget_sat":self.remaining_review_budget_sat,"signed_snapshot_verified":false})
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Book {
    case: u64,
    primary: BTreeSet<u64>,
    quorum: usize,
    opening_total: u128,
    balances: BTreeMap<u64, Sat>,
    principal_reserve: Sat,
    review_budget: Sat,
    fee_reserve: Sat,
    neutral_forfeiture_pool: Sat,
    modeled_fees_spent: Sat,
    reward_per_completed: Sat,
    bounded_stake: Sat,
    committed: BTreeMap<u64, Sat>,
    records: BTreeMap<u64, ReviewRecord>,
    principal_proposed_once: bool,
    closed_reviews: Option<ClosedSnapshot>,
}
impl Book {
    fn fund(
        case: u64,
        principal: Sat,
        fee_reserve: Sat,
        primary: BTreeSet<u64>,
        quorum: usize,
        mut balances: BTreeMap<u64, Sat>,
    ) -> Result<Self, Error> {
        if !matches!((primary.len(), quorum), (7, 5) | (10, 7))
            || primary.iter().any(|id| *id < 2)
            || principal == 0
            || !balances.contains_key(&SELLER)
            || primary.iter().any(|id| !balances.contains_key(id))
        {
            return Err(Error::InvalidRoster);
        }
        let opening_total = balances.values().map(|&v| u128::from(v)).sum();
        let review_budget = principal / 1000;
        let reward_per_completed = review_budget / primary.len() as u64;
        let bounded_stake = reward_per_completed / 10;
        let needed = principal
            .checked_add(review_budget)
            .and_then(|v| v.checked_add(fee_reserve))
            .ok_or(Error::Overflow)?;
        let buyer = balances.get_mut(&BUYER).ok_or(Error::InsufficientFunds)?;
        *buyer = buyer.checked_sub(needed).ok_or(Error::InsufficientFunds)?;
        Ok(Self {
            case,
            primary,
            quorum,
            opening_total,
            balances,
            principal_reserve: principal,
            review_budget,
            fee_reserve,
            neutral_forfeiture_pool: 0,
            modeled_fees_spent: 0,
            reward_per_completed,
            bounded_stake,
            committed: BTreeMap::new(),
            records: BTreeMap::new(),
            principal_proposed_once: false,
            closed_reviews: None,
        })
    }
    fn check(&self) -> bool {
        let total = self.balances.values().map(|&v| u128::from(v)).sum::<u128>()
            + self
                .committed
                .values()
                .map(|&v| u128::from(v))
                .sum::<u128>()
            + u128::from(self.principal_reserve)
            + u128::from(self.review_budget)
            + u128::from(self.fee_reserve)
            + u128::from(self.neutral_forfeiture_pool)
            + u128::from(self.modeled_fees_spent);
        total == self.opening_total
    }
    fn verify_actor(&self, case: u64, actor: u64) -> Result<(), Error> {
        if case != self.case {
            return Err(Error::WrongCase);
        }
        if !self.primary.contains(&actor) {
            return Err(Error::InvalidRoster);
        }
        Ok(())
    }
    fn commit(&mut self, case: u64, actor: u64) -> Result<(), Error> {
        self.verify_actor(case, actor)?;
        if self.closed_reviews.is_some() {
            return Err(Error::ReviewsClosed);
        }
        if self.records.contains_key(&actor) || self.committed.contains_key(&actor) {
            return Err(Error::Duplicate);
        }
        let balance = self.balances.get_mut(&actor).ok_or(Error::InvalidRoster)?;
        *balance = balance
            .checked_sub(self.bounded_stake)
            .ok_or(Error::InsufficientFunds)?;
        self.committed.insert(actor, self.bounded_stake);
        Ok(())
    }
    fn record_review(
        &mut self,
        case: u64,
        actor: u64,
        state: Lifecycle,
    ) -> Result<ReviewRecord, Error> {
        self.verify_actor(case, actor)?;
        if self.closed_reviews.is_some() {
            return Err(Error::ReviewsClosed);
        }
        if self.records.contains_key(&actor) {
            return Err(Error::Duplicate);
        }
        let (stake, refund, forfeit, credit) = if state == Lifecycle::FreeWithdrawalBeforeCommit {
            if self.committed.contains_key(&actor) {
                return Err(Error::NotCommitted);
            }
            (0, 0, 0, 0)
        } else {
            let stake = *self.committed.get(&actor).ok_or(Error::NotCommitted)?;
            match state {
                Lifecycle::CompletedObjectiveWorkFixture => {
                    (stake, stake, 0, self.reward_per_completed)
                }
                Lifecycle::ProvenMissAfterGraceAppealFixture => (stake, 0, stake, 0),
                Lifecycle::IncompleteUnproven
                | Lifecycle::TechnicalOrAccessibilityIssue
                | Lifecycle::UnresolvedAppealConservativeClosure => (stake, stake, 0, 0),
                Lifecycle::FreeWithdrawalBeforeCommit => return Err(Error::NotCommitted),
            }
        };
        // Validate every exact arithmetic step before modifying any ledger balance.
        if refund.checked_add(forfeit).ok_or(Error::Overflow)? != stake {
            return Err(Error::Overflow);
        }
        let new_budget = self
            .review_budget
            .checked_sub(credit)
            .ok_or(Error::InsufficientFunds)?;
        let old_balance = *self.balances.get(&actor).ok_or(Error::InvalidRoster)?;
        let new_balance = old_balance
            .checked_add(refund)
            .and_then(|v| v.checked_add(credit))
            .ok_or(Error::Overflow)?;
        let new_pool = self
            .neutral_forfeiture_pool
            .checked_add(forfeit)
            .ok_or(Error::Overflow)?;
        self.review_budget = new_budget;
        self.neutral_forfeiture_pool = new_pool;
        self.balances.insert(actor, new_balance);
        self.committed.remove(&actor);
        let rec = ReviewRecord {
            case,
            actor,
            fixture_lifecycle: state,
            stake_refund: refund,
            stake_forfeit: forfeit,
            review_credit: credit,
        };
        self.records.insert(actor, rec.clone());
        Ok(rec)
    }
    fn completed_count(&self) -> usize {
        self.records
            .values()
            .filter(|r| r.fixture_lifecycle == Lifecycle::CompletedObjectiveWorkFixture)
            .count()
    }
    fn close_reviews(&mut self, case: u64) -> Result<(), Error> {
        if case != self.case {
            return Err(Error::WrongCase);
        }
        if self.closed_reviews.is_some() {
            return Err(Error::ReviewsClosed);
        }
        if !self.committed.is_empty() {
            return Err(Error::UnresolvedCommitments);
        }
        if self.records.len() != self.primary.len() {
            return Err(Error::MissingTerminalRecord);
        }
        let snapshot = ClosedSnapshot {
            case,
            terminal_record_count: self.records.len(),
            completed_count: self.completed_count(),
            review_credit_liability_sat: self.records.values().map(|r| r.review_credit).sum(),
            remaining_review_budget_sat: self.review_budget,
        };
        self.closed_reviews = Some(snapshot);
        Ok(())
    }
    fn propose_principal(&mut self, verdict: Verdict, fee: FeeFixture) -> Result<Value, Error> {
        if self.principal_proposed_once {
            return Err(Error::Duplicate);
        }
        let closed = self
            .closed_reviews
            .as_ref()
            .ok_or(Error::ReviewsNotClosed)?;
        if !self.committed.is_empty() {
            return Err(Error::UnresolvedCommitments);
        }
        let recipient = match verdict {
            Verdict::Absent | Verdict::InvalidFixture => return Err(Error::InvalidVerdict),
            Verdict::ValidFixture {
                case,
                recipient,
                directional_quorum_fixture,
            } => {
                if !directional_quorum_fixture {
                    return Err(Error::InvalidVerdict);
                }
                if case != self.case {
                    return Err(Error::WrongCase);
                }
                if recipient != BUYER && recipient != SELLER {
                    return Err(Error::InvalidVerdict);
                }
                recipient
            }
        };
        if closed.completed_count < self.quorum {
            return Err(Error::NoQuorum);
        }
        let fees = fee.exact()?;
        let rem_fee = self
            .fee_reserve
            .checked_sub(fees)
            .ok_or(Error::InsufficientFunds)?;
        let modeled_fees = self
            .modeled_fees_spent
            .checked_add(fees)
            .ok_or(Error::Overflow)?;
        let old_balance = *self.balances.get(&recipient).ok_or(Error::InvalidRoster)?;
        let new_balance = old_balance
            .checked_add(self.principal_reserve)
            .ok_or(Error::Overflow)?;
        let amount = self.principal_reserve;
        self.principal_reserve = 0;
        self.principal_proposed_once = true;
        self.fee_reserve = rem_fee;
        self.modeled_fees_spent = modeled_fees;
        self.balances.insert(recipient, new_balance);
        Ok(
            json!({"case":self.case,"abstract_valid_verdict_fixture_input":true,"directional_quorum_fixture_input":true,"modeled_quorum_requirement_met":true,"closed_snapshot":closed.trace(),
            "synthetic_recipient":recipient,"modeled_principal_disposition_sat":amount,
            "onchain_fee_fixture_sat":fee.vbytes*fee.sat_per_vbyte,"lightning_route_fee_fixture_sat":fee.lightning_route_sat,
            "total_modeled_fee_sat":fees,"remaining_fee_reserve_sat":self.fee_reserve,
            "actual_signature_verified":false,"actual_principal_authorized":false,"actual_payment":false}),
        )
    }
    fn trace(&self) -> Value {
        json!({"case":self.case,"opening_finite_total_sat_exact":self.opening_total.to_string(),
            "modeled_role_balance_liabilities_and_reserves_sat":self.balances,
            "review_credit_is_modeled_liability_not_actual_disbursement":true,
            "closed_review_snapshot":self.closed_reviews.as_ref().map(ClosedSnapshot::trace),"principal_reserve_sat":self.principal_reserve,
            "remaining_review_budget_sat":self.review_budget,"remaining_fee_reserve_sat":self.fee_reserve,
            "modeled_fee_sink_sat":self.modeled_fees_spent,"neutral_undistributed_forfeiture_pool_sat":self.neutral_forfeiture_pool,
            "modeled_review_credit_total_sat":self.records.values().map(|r|r.review_credit).sum::<u64>(),
            "review_credit_per_completion_sat":self.reward_per_completed,"bounded_deposit_sat":self.bounded_stake,
            "committed_deposit_reserve_sat":self.committed.values().copied().sum::<u64>(),
            "completed_review_count":self.completed_count(),"quorum_required":self.quorum,
            "review_records":self.records.values().map(ReviewRecord::trace).collect::<Vec<_>>(),
            "all_finite_balances_conserved":self.check(),
            "actual_payment_or_principal_authorized":false})
    }
}
fn fixture_book() -> Result<Book, Error> {
    let balances = (0..9)
        .map(|id| (id, if id == BUYER { 50_100_000 } else { 1000 }))
        .collect();
    Book::fund(CASE, 50_000_000, 1_000, (2..9).collect(), 5, balances)
}
fn ten_seat_book() -> Result<Book, Error> {
    let balances = (0..12)
        .map(|id| (id, if id == BUYER { 100_200_000 } else { 2000 }))
        .collect();
    Book::fund(CASE, 100_000_000, 1000, (2..12).collect(), 7, balances)
}
const FEES: FeeFixture = FeeFixture {
    vbytes: 250,
    sat_per_vbyte: 2,
    lightning_route_sat: 15,
};
fn report() -> Result<Value, Error> {
    let mut no_quorum = fixture_book()?;
    for actor in 2..8 {
        no_quorum.commit(CASE, actor)?;
    }
    for actor in 2..6 {
        no_quorum.record_review(CASE, actor, Lifecycle::CompletedObjectiveWorkFixture)?;
    }
    no_quorum.record_review(CASE, 6, Lifecycle::TechnicalOrAccessibilityIssue)?;
    no_quorum.record_review(CASE, 7, Lifecycle::UnresolvedAppealConservativeClosure)?;
    no_quorum.record_review(CASE, 8, Lifecycle::FreeWithdrawalBeforeCommit)?;
    no_quorum.close_reviews(CASE)?;
    let blocked_no_quorum = no_quorum.propose_principal(
        Verdict::ValidFixture {
            case: CASE,
            recipient: SELLER,
            directional_quorum_fixture: true,
        },
        FEES,
    ) == Err(Error::NoQuorum);
    let mut valid = fixture_book()?;
    for actor in 2..9 {
        valid.commit(CASE, actor)?;
    }
    for actor in 2..7 {
        valid.record_review(CASE, actor, Lifecycle::CompletedObjectiveWorkFixture)?;
    }
    valid.record_review(CASE, 7, Lifecycle::IncompleteUnproven)?;
    valid.record_review(CASE, 8, Lifecycle::ProvenMissAfterGraceAppealFixture)?;
    valid.close_reviews(CASE)?;
    let before = valid.clone();
    let absent_rejected =
        valid.propose_principal(Verdict::Absent, FEES) == Err(Error::InvalidVerdict);
    let invalid_rejected =
        valid.propose_principal(Verdict::InvalidFixture, FEES) == Err(Error::InvalidVerdict);
    let unchanged = valid == before;
    let principal = valid.propose_principal(
        Verdict::ValidFixture {
            case: CASE,
            recipient: SELLER,
            directional_quorum_fixture: true,
        },
        FEES,
    )?;
    let replay_rejected = valid.propose_principal(
        Verdict::ValidFixture {
            case: CASE,
            recipient: SELLER,
            directional_quorum_fixture: true,
        },
        FEES,
    ) == Err(Error::Duplicate);
    let mut seven_all = fixture_book()?;
    for actor in 2..9 {
        seven_all.commit(CASE, actor)?;
        seven_all.record_review(CASE, actor, Lifecycle::CompletedObjectiveWorkFixture)?;
    }
    seven_all.close_reviews(CASE)?;
    let seven_before = seven_all.trace();
    let seven_principal = seven_all.propose_principal(
        Verdict::ValidFixture {
            case: CASE,
            recipient: SELLER,
            directional_quorum_fixture: true,
        },
        FEES,
    )?;
    let mut ten = ten_seat_book()?;
    for actor in 2..12 {
        ten.commit(CASE, actor)?;
        ten.record_review(CASE, actor, Lifecycle::CompletedObjectiveWorkFixture)?;
    }
    ten.close_reviews(CASE)?;
    let ten_before = ten.clone();
    let no_directional_quorum_rejected = ten.propose_principal(
        Verdict::ValidFixture {
            case: CASE,
            recipient: SELLER,
            directional_quorum_fixture: false,
        },
        FEES,
    ) == Err(Error::InvalidVerdict);
    let no_directional_quorum_unchanged = ten == ten_before;
    let ten_principal = ten.propose_principal(
        Verdict::ValidFixture {
            case: CASE,
            recipient: SELLER,
            directional_quorum_fixture: true,
        },
        FEES,
    )?;
    let mut guard = fixture_book()?;
    for actor in 2..7 {
        guard.commit(CASE, actor)?;
        guard.record_review(CASE, actor, Lifecycle::CompletedObjectiveWorkFixture)?;
    }
    guard.commit(CASE, 7)?;
    guard.record_review(CASE, 8, Lifecycle::FreeWithdrawalBeforeCommit)?;
    let guard_before = guard.clone();
    let guard_verdict = Verdict::ValidFixture {
        case: CASE,
        recipient: SELLER,
        directional_quorum_fixture: true,
    };
    let unresolved_proposal_rejected =
        guard.propose_principal(guard_verdict, FEES) == Err(Error::ReviewsNotClosed);
    let unresolved_closure_rejected =
        guard.close_reviews(CASE) == Err(Error::UnresolvedCommitments);
    let guard_unchanged = guard == guard_before;
    guard.record_review(CASE, 7, Lifecycle::UnresolvedAppealConservativeClosure)?;
    let terminal_before_close = guard.clone();
    let all_terminal_without_close_rejected =
        guard.propose_principal(guard_verdict, FEES) == Err(Error::ReviewsNotClosed);
    let terminal_unchanged = guard == terminal_before_close;
    guard.close_reviews(CASE)?;
    let closed_before = guard.clone();
    let closed_write_rejected =
        guard.record_review(CASE, 7, Lifecycle::CompletedObjectiveWorkFixture)
            == Err(Error::ReviewsClosed);
    let closure_unchanged = guard == closed_before;
    let guard_proposal = guard.propose_principal(guard_verdict, FEES)?;
    Ok(
        json!({"mode":"OFFLINE_SYNTHETIC_SETTLEMENT_ACCOUNTING_BOUNDARY",
        "assumptions":{"principal_sat":50_000_000,"review_budget_sat":50_000,
        "review_reward_per_completed_sat":7142,"bounded_deposit_sat":714,"fee_reserve_sat":1000,
        "fee_fixture_vbytes":250,"fee_fixture_sat_per_vbyte":2,"fee_fixture_route_sat":15,
        "unresolved_appeal_closure":"refund proposal, no penalty, no work reward; distinct from interim pending lifecycle hold",
        "neutral_forfeiture_pool":"segregated modeled balance, never distributed in this model"},
        "no_quorum":{"principal_proposal_blocked":blocked_no_quorum,"review_credits_independent_of_quorum":true,"ledger":no_quorum.trace()},
        "closure_guard_regression":{"unresolved_proposal_rejected":unresolved_proposal_rejected,"unresolved_closure_rejected":unresolved_closure_rejected,"unchanged_on_unresolved":guard_unchanged,"all_terminal_without_explicit_closure_rejected":all_terminal_without_close_rejected,"unchanged_without_closure":terminal_unchanged,"closed_new_record_rejected":closed_write_rejected,"closed_unchanged":closure_unchanged,"proposal_after_explicit_closure":guard_proposal,"ledger":guard.trace()},
        "seven_seats_50m_all_completed":{"before_verdict":seven_before,"principal_proposal":seven_principal,"ledger":seven_all.trace(),"principal_remains_reserved_without_verdict":true},
        "ten_seats_100m_all_completed":{"no_directional_quorum_rejected":no_directional_quorum_rejected,"unchanged_on_invalid":no_directional_quorum_unchanged,"principal_proposal":ten_principal,"ledger":ten.trace()},
        "valid_abstract_verdict_fixture":{
            "absent_rejected":absent_rejected,"invalid_rejected":invalid_rejected,"ledger_unchanged_on_invalid":unchanged,
            "principal_proposal":principal,"replay_rejected":replay_rejected,"ledger":valid.trace()},
        "limits":["All lifecycle statuses and verdict validity are explicit trusted fixture inputs, not verified evidence or signatures.",
        "Separate reservations are synthetic ledger accounting, not an actual escrow or transaction.",
        "Unresolved appeal closure refunds by conservative proposal; no finding of guilt or liability.",
        "Fee numbers are conditional reserve fixtures for the principal proposal, not measured network costs or pricing forecasts; actual review reward-disbursement fees are not modeled independently.",
        "Review credit records are modeled balance liabilities, not actual disbursements. Closed snapshot is unsigned and abstract.",
        "Completed credit is modeled independently of quorum and subjective outcome; no proof of substantive human review."
        ]}),
    )
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let r = report().map_err(|e| format!("fixture error: {e:?}"))?;
    println!("{}", serde_json::to_string_pretty(&r)?);
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_finite_initial_funding_and_reward_budget() -> Result<(), Error> {
        let b = fixture_book()?;
        assert_eq!(b.review_budget, 50_000);
        assert_eq!(b.reward_per_completed, 7142);
        assert_eq!(b.bounded_stake, 714);
        assert_eq!(b.fee_reserve, 1000);
        assert!(b.check());
        let insufficient = BTreeMap::from([
            (0, 50_000_000),
            (1, 0),
            (2, 0),
            (3, 0),
            (4, 0),
            (5, 0),
            (6, 0),
            (7, 0),
            (8, 0),
        ]);
        assert_eq!(
            Book::fund(CASE, 50_000_000, 1000, (2..9).collect(), 5, insufficient),
            Err(Error::InsufficientFunds)
        );
        Ok(())
    }
    #[test]
    fn commit_respects_finite_balance_and_duplicate_credit_is_atomic() -> Result<(), Error> {
        let mut b = fixture_book()?;
        b.commit(CASE, 2)?;
        assert_eq!(b.commit(CASE, 2), Err(Error::Duplicate));
        let r = b.record_review(CASE, 2, Lifecycle::CompletedObjectiveWorkFixture)?;
        assert_eq!(r.review_credit, 7142);
        assert_eq!(r.stake_refund, 714);
        let before = b.clone();
        assert_eq!(
            b.record_review(CASE, 2, Lifecycle::CompletedObjectiveWorkFixture),
            Err(Error::Duplicate)
        );
        assert_eq!(b, before);
        assert!(b.check());
        // Fund a separate deliberately low-balance reviewer fixture, rather than minting.
        let balances = (0..9)
            .map(|id| {
                (
                    id,
                    if id == 0 {
                        50_100_000
                    } else if id == 2 {
                        713
                    } else {
                        1000
                    },
                )
            })
            .collect();
        let mut poor = Book::fund(CASE, 50_000_000, 1000, (2..9).collect(), 5, balances)?;
        let poor_before = poor.clone();
        assert_eq!(poor.commit(CASE, 2), Err(Error::InsufficientFunds));
        assert_eq!(poor, poor_before);
        Ok(())
    }
    #[test]
    fn refund_unresolved_appeal_technical_and_unproven_never_rewards() -> Result<(), Error> {
        let mut b = fixture_book()?;
        for (actor, state) in [
            (2, Lifecycle::UnresolvedAppealConservativeClosure),
            (3, Lifecycle::TechnicalOrAccessibilityIssue),
            (4, Lifecycle::IncompleteUnproven),
        ] {
            b.commit(CASE, actor)?;
            let r = b.record_review(CASE, actor, state)?;
            assert_eq!(r.stake_refund, 714);
            assert_eq!(r.stake_forfeit, 0);
            assert_eq!(r.review_credit, 0);
        }
        let r = b.record_review(CASE, 5, Lifecycle::FreeWithdrawalBeforeCommit)?;
        assert_eq!(r.review_credit, 0);
        assert_eq!(r.stake_refund, 0);
        assert_eq!(b.review_budget, 50_000);
        assert!(b.check());
        Ok(())
    }
    #[test]
    fn forfeiture_bounded_and_separate_no_operator_reward() -> Result<(), Error> {
        let mut b = fixture_book()?;
        b.commit(CASE, 2)?;
        let r = b.record_review(CASE, 2, Lifecycle::ProvenMissAfterGraceAppealFixture)?;
        assert_eq!(r.stake_forfeit, 714);
        assert_eq!(r.stake_refund, 0);
        assert_eq!(r.review_credit, 0);
        assert_eq!(b.neutral_forfeiture_pool, 714);
        assert_eq!(b.review_budget, 50_000);
        assert!(b.check());
        Ok(())
    }
    #[test]
    fn no_quorum_earns_completed_credit_but_never_principal() -> Result<(), Error> {
        let mut b = fixture_book()?;
        for i in 2..6 {
            b.commit(CASE, i)?;
            b.record_review(CASE, i, Lifecycle::CompletedObjectiveWorkFixture)?;
        }
        assert_eq!(b.review_budget, 50_000 - 4 * 7142);
        assert_eq!(b.principal_reserve, 50_000_000);
        for i in 6..9 {
            b.record_review(CASE, i, Lifecycle::FreeWithdrawalBeforeCommit)?;
        }
        b.close_reviews(CASE)?;
        let before = b.clone();
        assert_eq!(
            b.propose_principal(
                Verdict::ValidFixture {
                    case: CASE,
                    recipient: SELLER,
                    directional_quorum_fixture: true,
                },
                FEES
            ),
            Err(Error::NoQuorum)
        );
        assert_eq!(b, before);
        assert!(b.check());
        Ok(())
    }
    #[test]
    fn valid_fixture_requires_case_bound_verdict_and_exact_fees_once() -> Result<(), Error> {
        let mut b = fixture_book()?;
        for i in 2..7 {
            b.commit(CASE, i)?;
            b.record_review(CASE, i, Lifecycle::CompletedObjectiveWorkFixture)?;
        }
        for i in 7..9 {
            b.record_review(CASE, i, Lifecycle::FreeWithdrawalBeforeCommit)?;
        }
        b.close_reviews(CASE)?;
        let before = b.clone();
        assert_eq!(
            b.propose_principal(Verdict::Absent, FEES),
            Err(Error::InvalidVerdict)
        );
        assert_eq!(
            b.propose_principal(Verdict::InvalidFixture, FEES),
            Err(Error::InvalidVerdict)
        );
        assert_eq!(
            b.propose_principal(
                Verdict::ValidFixture {
                    case: CASE + 1,
                    recipient: SELLER,
                    directional_quorum_fixture: true,
                },
                FEES
            ),
            Err(Error::WrongCase)
        );
        assert_eq!(
            b.propose_principal(
                Verdict::ValidFixture {
                    case: CASE,
                    recipient: 2,
                    directional_quorum_fixture: true,
                },
                FEES
            ),
            Err(Error::InvalidVerdict)
        );
        assert_eq!(
            b.propose_principal(
                Verdict::ValidFixture {
                    case: CASE,
                    recipient: SELLER,
                    directional_quorum_fixture: true,
                },
                FeeFixture {
                    vbytes: 1000,
                    sat_per_vbyte: 2,
                    lightning_route_sat: 15
                }
            ),
            Err(Error::InsufficientFunds)
        );
        assert_eq!(b, before);
        let result = b.propose_principal(
            Verdict::ValidFixture {
                case: CASE,
                recipient: SELLER,
                directional_quorum_fixture: true,
            },
            FEES,
        )?;
        assert_eq!(result["actual_principal_authorized"], false);
        assert_eq!(result["total_modeled_fee_sat"], 515);
        assert_eq!(b.fee_reserve, 485);
        assert_eq!(b.review_budget, 14_290);
        let after = b.clone();
        assert_eq!(
            b.propose_principal(
                Verdict::ValidFixture {
                    case: CASE,
                    recipient: SELLER,
                    directional_quorum_fixture: true,
                },
                FEES
            ),
            Err(Error::Duplicate)
        );
        assert_eq!(b, after);
        assert!(b.check());
        Ok(())
    }
    #[test]
    fn zero_commitment_and_wrong_bindings_fail_closed() -> Result<(), Error> {
        let mut b = fixture_book()?;
        let before = b.clone();
        assert_eq!(
            b.record_review(CASE, 2, Lifecycle::CompletedObjectiveWorkFixture),
            Err(Error::NotCommitted)
        );
        assert_eq!(
            b.record_review(CASE + 1, 2, Lifecycle::FreeWithdrawalBeforeCommit),
            Err(Error::WrongCase)
        );
        assert_eq!(b.commit(CASE, 99), Err(Error::InvalidRoster));
        assert_eq!(b, before);
        Ok(())
    }
    #[test]
    fn fee_overflow_and_zero_size_rejected() {
        assert_eq!(
            FeeFixture {
                vbytes: u64::MAX,
                sat_per_vbyte: 2,
                lightning_route_sat: 0
            }
            .exact(),
            Err(Error::Overflow)
        );
        assert_eq!(
            FeeFixture {
                vbytes: 0,
                sat_per_vbyte: 2,
                lightning_route_sat: 0
            }
            .exact(),
            Err(Error::InvalidFee)
        );
    }
    #[test]
    fn ten_seat_budget_and_directional_quorum_required() -> Result<(), Error> {
        let mut b = ten_seat_book()?;
        assert_eq!(b.review_budget, 100_000);
        assert_eq!(b.reward_per_completed, 10_000);
        assert_eq!(b.bounded_stake, 1000);
        for actor in 2..12 {
            b.commit(CASE, actor)?;
            b.record_review(CASE, actor, Lifecycle::CompletedObjectiveWorkFixture)?;
        }
        assert_eq!(b.review_budget, 0);
        assert_eq!(b.completed_count(), 10);
        assert!(b.check());
        b.close_reviews(CASE)?;
        let before = b.clone();
        assert_eq!(
            b.propose_principal(
                Verdict::ValidFixture {
                    case: CASE,
                    recipient: SELLER,
                    directional_quorum_fixture: false
                },
                FEES
            ),
            Err(Error::InvalidVerdict)
        );
        assert_eq!(b, before);
        let result = b.propose_principal(
            Verdict::ValidFixture {
                case: CASE,
                recipient: SELLER,
                directional_quorum_fixture: true,
            },
            FEES,
        )?;
        assert_eq!(result["modeled_principal_disposition_sat"], 100_000_000);
        assert_eq!(result["actual_principal_authorized"], false);
        assert_eq!(b.fee_reserve, 485);
        assert!(b.check());
        Ok(())
    }
    #[test]
    fn seven_full_credits_leave_six_sat_and_no_unrequested_principal_move() -> Result<(), Error> {
        let mut b = fixture_book()?;
        for actor in 2..9 {
            b.commit(CASE, actor)?;
            b.record_review(CASE, actor, Lifecycle::CompletedObjectiveWorkFixture)?;
        }
        assert_eq!(b.review_budget, 6);
        assert_eq!(b.principal_reserve, 50_000_000);
        assert_eq!(b.fee_reserve, 1000);
        assert!(b.check());
        b.close_reviews(CASE)?;
        let result = b.propose_principal(
            Verdict::ValidFixture {
                case: CASE,
                recipient: SELLER,
                directional_quorum_fixture: true,
            },
            FEES,
        )?;
        assert_eq!(result["modeled_principal_disposition_sat"], 50_000_000);
        assert_eq!(result["actual_principal_authorized"], false);
        assert_eq!(b.review_budget, 6);
        assert!(b.check());
        Ok(())
    }
    #[test]
    fn principal_proposal_requires_closed_snapshot_and_no_unresolved_reserves() -> Result<(), Error>
    {
        let mut b = fixture_book()?;
        for i in 2..7 {
            b.commit(CASE, i)?;
            b.record_review(CASE, i, Lifecycle::CompletedObjectiveWorkFixture)?;
        }
        b.commit(CASE, 7)?;
        b.record_review(CASE, 8, Lifecycle::FreeWithdrawalBeforeCommit)?;
        let before = b.clone();
        let verdict = Verdict::ValidFixture {
            case: CASE,
            recipient: SELLER,
            directional_quorum_fixture: true,
        };
        assert_eq!(
            b.propose_principal(verdict, FEES),
            Err(Error::ReviewsNotClosed)
        );
        assert_eq!(b.close_reviews(CASE), Err(Error::UnresolvedCommitments));
        assert_eq!(b, before);
        b.record_review(CASE, 7, Lifecycle::UnresolvedAppealConservativeClosure)?;
        // Even when every terminal record exists, closure must be explicit.
        let terminal = b.clone();
        assert_eq!(
            b.propose_principal(verdict, FEES),
            Err(Error::ReviewsNotClosed)
        );
        assert_eq!(b, terminal);
        b.close_reviews(CASE)?;
        let closed = b.clone();
        assert_eq!(b.commit(CASE, 7), Err(Error::ReviewsClosed));
        assert_eq!(
            b.record_review(CASE, 7, Lifecycle::CompletedObjectiveWorkFixture),
            Err(Error::ReviewsClosed)
        );
        assert_eq!(b.close_reviews(CASE), Err(Error::ReviewsClosed));
        assert_eq!(b, closed);
        assert!(b.propose_principal(verdict, FEES).is_ok());
        assert!(b.check());
        Ok(())
    }
    #[test]
    fn closure_needs_explicit_terminal_disposition_for_every_selected_seat() -> Result<(), Error> {
        let mut b = fixture_book()?;
        let before = b.clone();
        assert_eq!(b.close_reviews(CASE), Err(Error::MissingTerminalRecord));
        assert_eq!(b, before);
        for i in 2..9 {
            b.record_review(CASE, i, Lifecycle::FreeWithdrawalBeforeCommit)?;
        }
        b.close_reviews(CASE)?;
        assert_eq!(
            b.closed_reviews.as_ref().map(|s| s.terminal_record_count),
            Some(7)
        );
        assert_eq!(
            b.propose_principal(
                Verdict::ValidFixture {
                    case: CASE,
                    recipient: SELLER,
                    directional_quorum_fixture: true
                },
                FEES
            ),
            Err(Error::NoQuorum)
        );
        assert_eq!(b.principal_reserve, 50_000_000);
        assert!(b.check());
        Ok(())
    }
}
