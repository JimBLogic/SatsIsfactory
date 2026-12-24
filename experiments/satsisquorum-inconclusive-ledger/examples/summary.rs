//! Deterministic synthetic accounting summary, not actual transfer records.
use satsisquorum_inconclusive_ledger::{Ledger, Verdict, Vote};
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
fn conserved(l: &Ledger) {
    assert_eq!(l.initial_total(), l.accounted_total());
    assert_eq!(l.principal(), 50_000_000);
    assert_eq!(l.locked_bonds(), [100_000; 2]);
}
fn main() {
    let mut l = fixture();
    for i in 0..4 {
        l.record_review(i, if i < 2 { Vote::Buyer } else { Vote::Seller })
            .unwrap();
    }
    let due = l.reward_owed();
    assert_eq!(l.close_with_evidence(false), Verdict::ReferEvidence);
    for i in 0..2 {
        l.confirm_reward(i, 10).unwrap();
    }
    l.coordinator_loss();
    let paid_mid = l.reward_paid();
    let owed_mid = l.reward_owed();
    let reserve_mid = l.reserve();
    conserved(&l);
    assert!(l.refund_unused().is_err());
    assert_eq!(l.confirm_reward(1, 10), Ok(false));
    for i in 2..4 {
        l.confirm_reward(i, 10).unwrap();
    }
    l.finalize_network(2_000).unwrap();
    let refund = l.refund_unused().unwrap();
    conserved(&l);
    assert_eq!(due, 28_568);
    assert_eq!(paid_mid, 14_284);
    assert_eq!(owed_mid, 14_284);
    assert_eq!(reserve_mid, 37_766);
    assert_eq!(refund, [10_731; 2]);
    let first = (due, paid_mid, owed_mid, reserve_mid, refund);
    let mut l = fixture();
    for i in 0..7 {
        l.record_review(i, if i < 4 { Vote::Buyer } else { Vote::Seller })
            .unwrap();
    }
    assert_eq!(l.close_reviews(), Verdict::NoQuorum);
    let all_due = l.reward_owed();
    for i in 0..7 {
        l.confirm_reward(i, 10).unwrap();
    }
    l.finalize_network(2_000).unwrap();
    let all_refund = l.refund_unused().unwrap();
    conserved(&l);
    assert_eq!(all_due, 49_994);
    assert_eq!(all_refund, [3; 2]);
    println!("{{\"status\":\"PASS_MODELED_LIABILITIES_RECONCILIATION\",\"principal_test_sats\":50000000,\"review_budget_sats\":50000,\"synthetic_fee_allowance_sats\":2070,\"synthetic_bonds_locked_sats\":200000,\"four_work_evidence_referral\":{{\"modeled_earned_sats\":{},\"modeled_paid_before_loss_sats\":{},\"modeled_owed_before_reconciliation_sats\":{},\"reserve_before_reconciliation_sats\":{},\"modeled_refund_each_sats\":{},\"review_budget_unused_sats\":21432,\"network_allowance_unused_sats\":30}},\"all_seven_no_quorum\":{{\"modeled_earned_sats\":{},\"modeled_refund_each_sats\":{},\"review_budget_unused_sats\":6}},\"actual_payment_authority\":false,\"actual_network\":false,\"actual_custody\":false}}",first.0,first.1,first.2,first.3,first.4[0],all_due,all_refund[0]);
}
