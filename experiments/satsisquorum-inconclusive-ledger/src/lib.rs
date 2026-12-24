//! Synthetic accounting model only. No keys, network, external payments or escrow.
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Vote {
    Buyer,
    Seller,
    Partial,
    Inconclusive,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Verdict {
    Open,
    Buyer,
    Seller,
    Partial,
    NoQuorum,
    ReferEvidence,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Error {
    Invalid,
    ShortBudget,
    Conflict,
    Closed,
    NoEntitlement,
    Pending,
    ExcessFee,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Ledger {
    principal: u64,
    buyer_bond: u64,
    seller_bond: u64,
    contributions: [u64; 2],
    reserve: u64,
    refund: [u64; 2],
    network_spent: u64,
    route_spent: u64,
    incremental_network: u64,
    routing_limit: u64,
    wage: u64,
    size: u8,
    quorum: u8,
    reviews: BTreeMap<u8, Vote>,
    confirmations: BTreeMap<u8, u64>,
    verdict: Verdict,
    coordinator_available: bool,
    network_finalized: bool,
    refunded: bool,
}

impl Ledger {
    /// Reserves are fully prefunded in this model; this does not implement custody.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        principal: u64,
        buyer_bond: u64,
        seller_bond: u64,
        contributions: [u64; 2],
        size: u8,
        quorum: u8,
        wage: u64,
        routing_limit: u64,
        incremental_network: u64,
    ) -> Result<Self, Error> {
        if principal == 0 || wage == 0 || !matches!((size, quorum), (7, 5) | (10, 7)) {
            return Err(Error::Invalid);
        }
        let reserve = contributions[0]
            .checked_add(contributions[1])
            .ok_or(Error::Invalid)?;
        let required = wage
            .checked_mul(u64::from(size))
            .and_then(|v| v.checked_add(routing_limit))
            .and_then(|v| v.checked_add(incremental_network))
            .ok_or(Error::Invalid)?;
        if reserve < required {
            return Err(Error::ShortBudget);
        }
        principal
            .checked_add(buyer_bond)
            .and_then(|v| v.checked_add(seller_bond))
            .and_then(|v| v.checked_add(reserve))
            .ok_or(Error::Invalid)?;
        Ok(Self {
            principal,
            buyer_bond,
            seller_bond,
            contributions,
            reserve,
            refund: [0, 0],
            network_spent: 0,
            route_spent: 0,
            incremental_network,
            routing_limit,
            wage,
            size,
            quorum,
            reviews: BTreeMap::new(),
            confirmations: BTreeMap::new(),
            verdict: Verdict::Open,
            coordinator_available: true,
            network_finalized: false,
            refunded: false,
        })
    }
    pub fn principal(&self) -> u64 {
        self.principal
    }
    pub fn locked_bonds(&self) -> [u64; 2] {
        [self.buyer_bond, self.seller_bond]
    }
    pub fn reserve(&self) -> u64 {
        self.reserve
    }
    pub fn verdict(&self) -> Verdict {
        self.verdict
    }
    pub fn reward_paid(&self) -> u64 {
        self.wage * self.confirmations.len() as u64
    }
    pub fn reward_owed(&self) -> u64 {
        self.wage * (self.reviews.len() - self.confirmations.len()) as u64
    }
    pub fn refund_paid(&self) -> [u64; 2] {
        self.refund
    }
    pub fn coordinator_loss(&mut self) {
        self.coordinator_available = false;
    }
    pub fn initial_total(&self) -> u64 {
        self.principal
            + self.buyer_bond
            + self.seller_bond
            + self.contributions[0]
            + self.contributions[1]
    }
    pub fn accounted_total(&self) -> u64 {
        self.principal
            + self.buyer_bond
            + self.seller_bond
            + self.reserve
            + self.reward_paid()
            + self.route_spent
            + self.network_spent
            + self.refund[0]
            + self.refund[1]
    }
    /// Model of an objectively completed review, not a proof of an authentic reviewer.
    pub fn record_review(&mut self, id: u8, vote: Vote) -> Result<bool, Error> {
        if let Some(old) = self.reviews.get(&id) {
            return if *old == vote {
                Ok(false)
            } else {
                Err(Error::Conflict)
            };
        }
        if self.verdict != Verdict::Open {
            return Err(Error::Closed);
        }
        if !self.coordinator_available {
            return Err(Error::Pending);
        }
        if id >= self.size {
            return Err(Error::Invalid);
        }
        self.reviews.insert(id, vote);
        Ok(true)
    }
    /// Close review period. Verdict is classification only; this crate NEVER spends principal.
    pub fn close_reviews(&mut self) -> Verdict {
        self.close_with_evidence(true)
    }
    // 'sufficient' is a trusted synthetic predicate, not a proof of evidence
    // authenticity, due process, deadline or resolved appeals.
    pub fn close_with_evidence(&mut self, sufficient: bool) -> Verdict {
        if self.verdict != Verdict::Open || !self.coordinator_available {
            return self.verdict;
        }
        let q = usize::from(self.quorum);
        self.verdict = if !sufficient {
            Verdict::ReferEvidence
        } else if self.reviews.values().filter(|v| **v == Vote::Buyer).count() >= q {
            Verdict::Buyer
        } else if self
            .reviews
            .values()
            .filter(|v| **v == Vote::Seller)
            .count()
            >= q
        {
            Verdict::Seller
        } else if self
            .reviews
            .values()
            .filter(|v| **v == Vote::Partial)
            .count()
            >= q
        {
            Verdict::Partial
        } else if self
            .reviews
            .values()
            .filter(|v| **v == Vote::Inconclusive)
            .count()
            >= q
        {
            Verdict::ReferEvidence
        } else {
            Verdict::NoQuorum
        };
        self.verdict
    }
    /// A synthetic confirmation from a hypothetical payment system; no network action.
    /// Duplicate id + same routing amount is no-op; conflicting duplicate is rejected.
    pub fn confirm_reward(&mut self, id: u8, actual_route: u64) -> Result<bool, Error> {
        if let Some(old) = self.confirmations.get(&id) {
            return if *old == actual_route {
                Ok(false)
            } else {
                Err(Error::Conflict)
            };
        }
        if !self.reviews.contains_key(&id) {
            return Err(Error::NoEntitlement);
        }
        if self.verdict == Verdict::Open || self.refunded {
            return Err(Error::Pending);
        }
        let routes = self
            .route_spent
            .checked_add(actual_route)
            .ok_or(Error::ExcessFee)?;
        if routes > self.routing_limit {
            return Err(Error::ExcessFee);
        }
        let debit = self
            .wage
            .checked_add(actual_route)
            .ok_or(Error::ExcessFee)?;
        let residual = self.reserve.checked_sub(debit).ok_or(Error::ShortBudget)?;
        let need = self.reward_owed() - self.wage;
        let need = need
            .checked_add(self.routing_limit - routes)
            .and_then(|v| {
                v.checked_add(if self.network_finalized {
                    0
                } else {
                    self.incremental_network
                })
            })
            .ok_or(Error::ShortBudget)?;
        if residual < need {
            return Err(Error::ShortBudget);
        }
        self.reserve = residual;
        self.route_spent = routes;
        self.confirmations.insert(id, actual_route);
        Ok(true)
    }
    /// Synthetic confirmed incremental network cost; callers cannot exceed budget.
    pub fn finalize_network(&mut self, actual: u64) -> Result<bool, Error> {
        if self.network_finalized {
            return if actual == self.network_spent {
                Ok(false)
            } else {
                Err(Error::Conflict)
            };
        }
        if self.verdict == Verdict::Open || self.refunded {
            return Err(Error::Pending);
        }
        if actual > self.incremental_network {
            return Err(Error::ExcessFee);
        }
        let residual = self.reserve.checked_sub(actual).ok_or(Error::ShortBudget)?;
        let need = self
            .reward_owed()
            .checked_add(self.routing_limit - self.route_spent)
            .ok_or(Error::ShortBudget)?;
        if residual < need {
            return Err(Error::ShortBudget);
        }
        self.reserve = residual;
        self.network_spent = actual;
        self.network_finalized = true;
        Ok(true)
    }
    /// Pro-rata floor to first contributor, remainder to second by fixture convention.
    /// No reservation refunds until all earned wages and network cost are reconciled.
    pub fn refund_unused(&mut self) -> Result<[u64; 2], Error> {
        if self.refunded {
            return Ok(self.refund);
        }
        if self.verdict == Verdict::Open || !self.network_finalized || self.reward_owed() != 0 {
            return Err(Error::Pending);
        }
        let total = self.contributions[0] + self.contributions[1];
        let first = (u128::from(self.reserve) * u128::from(self.contributions[0])
            / u128::from(total)) as u64;
        self.refund = [first, self.reserve - first];
        self.reserve = 0;
        self.refunded = true;
        Ok(self.refund)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Ledger {
        Ledger::new(
            50_000_000,
            100_000,
            100_000,
            [26_035, 26_035],
            7,
            5,
            7_142,
            70,
            2_000,
        )
        .unwrap()
    }
    fn conserving(l: &Ledger) {
        assert_eq!(l.initial_total(), l.accounted_total());
        assert_eq!(l.principal(), 50_000_000);
        assert_eq!(l.locked_bonds(), [100_000; 2]);
    }
    #[test]
    fn exact_conservation_partial_reviews_no_quorum() {
        let mut l = fixture();
        for i in 0..4 {
            l.record_review(i, Vote::Buyer).unwrap();
            conserving(&l);
        }
        assert_eq!(l.close_reviews(), Verdict::NoQuorum);
        assert_eq!(l.reward_owed(), 28_568);
        assert_eq!(l.refund_unused(), Err(Error::Pending));
        for i in 0..4 {
            assert_eq!(l.confirm_reward(i, 10), Ok(true));
            conserving(&l);
        }
        l.finalize_network(2_000).unwrap();
        assert_eq!(l.refund_unused(), Ok([10_731; 2]));
        conserving(&l);
        assert_eq!(l.reserve(), 0);
    }
    #[test]
    fn split_votes_all_completed_paid_without_verdict() {
        let mut l = fixture();
        for i in 0..7 {
            l.record_review(i, if i < 4 { Vote::Buyer } else { Vote::Seller })
                .unwrap();
        }
        assert_eq!(l.close_reviews(), Verdict::NoQuorum);
        for i in 0..7 {
            l.confirm_reward(i, 10).unwrap();
            conserving(&l);
        }
        l.finalize_network(2_000).unwrap();
        assert_eq!(l.reward_paid(), 49_994);
        assert_eq!(l.refund_unused(), Ok([3; 2]));
        conserving(&l);
    }
    #[test]
    fn coordinator_loss_outstanding_liabilities_reconciled_without_double_pay() {
        let mut l = fixture();
        for i in 0..7 {
            l.record_review(i, Vote::Seller).unwrap();
        }
        l.close_reviews();
        for i in 0..3 {
            l.confirm_reward(i, 10).unwrap();
        }
        l.coordinator_loss();
        let snapshot = l.clone();
        assert_eq!(l.reward_owed(), 28_568);
        assert_eq!(l.confirm_reward(1, 10), Ok(false));
        assert_eq!(l, snapshot);
        assert_eq!(l.refund_unused(), Err(Error::Pending));
        for i in 3..7 {
            l.confirm_reward(i, 10).unwrap();
        }
        l.finalize_network(2_000).unwrap();
        l.refund_unused().unwrap();
        conserving(&l);
    }
    #[test]
    fn duplicate_entitlements_conflicting_confirmations_atomic() {
        let mut l = fixture();
        assert_eq!(l.record_review(0, Vote::Buyer), Ok(true));
        let snapshot = l.clone();
        assert_eq!(l.record_review(0, Vote::Buyer), Ok(false));
        assert_eq!(l.record_review(0, Vote::Seller), Err(Error::Conflict));
        assert_eq!(l, snapshot);
        l.close_reviews();
        l.confirm_reward(0, 10).unwrap();
        let snapshot = l.clone();
        assert_eq!(l.confirm_reward(0, 9), Err(Error::Conflict));
        assert_eq!(l.confirm_reward(1, 10), Err(Error::NoEntitlement));
        assert_eq!(l, snapshot);
        conserving(&l);
    }
    #[test]
    fn one_sat_short_rejected_before_case() {
        assert_eq!(
            Ledger::new(50_000_000, 0, 0, [26_031, 26_032], 7, 5, 7_142, 70, 2_000),
            Err(Error::ShortBudget)
        );
    }
    #[test]
    fn excessive_cost_is_atomic_and_liability_remains() {
        let mut l = fixture();
        l.record_review(0, Vote::Buyer).unwrap();
        l.close_reviews();
        let snapshot = l.clone();
        assert_eq!(l.confirm_reward(0, 71), Err(Error::ExcessFee));
        assert_eq!(l.finalize_network(2_001), Err(Error::ExcessFee));
        assert_eq!(l, snapshot);
        assert_eq!(l.reward_owed(), 7_142);
        conserving(&l);
    }
    #[test]
    fn ten_member_panel_no_quorum_and_odd_refund() {
        let mut l = Ledger::new(
            50_000_000,
            100_000,
            100_000,
            [24_000, 28_101],
            10,
            7,
            5_000,
            100,
            2_000,
        )
        .unwrap();
        for i in 0..10 {
            l.record_review(i, if i < 6 { Vote::Buyer } else { Vote::Seller })
                .unwrap();
        }
        assert_eq!(l.close_reviews(), Verdict::NoQuorum);
        for i in 0..10 {
            l.confirm_reward(i, 10).unwrap();
        }
        l.finalize_network(2_000).unwrap();
        assert_eq!(l.refund_unused(), Ok([0, 1]));
        conserving(&l);
    }
    #[test]
    fn no_review_no_wage_and_refund_once() {
        let mut l = fixture();
        l.close_reviews();
        l.finalize_network(0).unwrap();
        assert_eq!(l.reward_paid(), 0);
        assert_eq!(l.refund_unused(), Ok([26_035; 2]));
        let snapshot = l.clone();
        assert_eq!(l.refund_unused(), Ok([26_035; 2]));
        assert_eq!(l, snapshot);
        assert_eq!(l.record_review(0, Vote::Buyer), Err(Error::Closed));
        conserving(&l);
    }
    #[test]
    fn inconclusive_quorum_refers_but_completed_work_stays_owed() {
        let mut l = fixture();
        for i in 0..5 {
            l.record_review(i, Vote::Inconclusive).unwrap();
        }
        assert_eq!(l.close_reviews(), Verdict::ReferEvidence);
        assert_eq!(l.reward_owed(), 35_710);
        assert_eq!(l.refund_unused(), Err(Error::Pending));
        for i in 0..5 {
            l.confirm_reward(i, 10).unwrap();
        }
        l.finalize_network(2_000).unwrap();
        assert_eq!(l.refund_unused(), Ok([7_155, 7_155]));
        conserving(&l);
    }
    #[test]
    fn missing_evidence_blocks_directional_classification_despite_votes() {
        let mut l = fixture();
        for i in 0..5 {
            l.record_review(i, Vote::Seller).unwrap();
        }
        assert_eq!(l.close_with_evidence(false), Verdict::ReferEvidence);
        let before = l.clone();
        assert_eq!(l.close_reviews(), Verdict::ReferEvidence);
        assert_eq!(l, before);
        assert_eq!(l.reward_owed(), 35_710);
        conserving(&l);
    }
    #[test]
    fn offline_coordinator_cannot_create_new_liabilities_or_close_open_case() {
        let mut l = fixture();
        l.record_review(0, Vote::Buyer).unwrap();
        l.coordinator_loss();
        let before = l.clone();
        assert_eq!(l.record_review(1, Vote::Buyer), Err(Error::Pending));
        assert_eq!(l.close_reviews(), Verdict::Open);
        assert_eq!(l.confirm_reward(0, 10), Err(Error::Pending));
        assert_eq!(l.refund_unused(), Err(Error::Pending));
        assert_eq!(l, before);
        conserving(&l);
    }
}
