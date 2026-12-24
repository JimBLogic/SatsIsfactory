//! Offline monetary accounting fixture, not mining, Lightning, identity, or payment evidence.
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::error::Error;

const ACTORS: usize = 500;
const SAT: u64 = 100_000_000;
fn wallet_buffer(mined: u64) -> u64 {
    mined / 5
}
const CAP: u64 = 10_000_000;
const MAX_LEGACY_CAP: u64 = 16_777_215;
const ACTOR_SIDE: u64 = CAP / 2;

fn subsidy(height: u64) -> u64 {
    (50 * SAT) >> (height / 150)
}
fn alias(i: usize) -> String {
    crate::mined_identities::fixture_alias(i + 1)
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Actor {
    name: String,
    mined: u64,
    wallet: u64,
    treasury: u64,
    local: u64,
    router: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Model {
    actors: Vec<Actor>,
    reserve: u64,
    fee_pool: u64,
    settled: BTreeSet<u64>,
}
impl Model {
    fn new() -> Self {
        let actors = (0..ACTORS)
            .map(|i| {
                let mined = subsidy(i as u64 + 1);
                Actor {
                    name: alias(i),
                    mined,
                    wallet: wallet_buffer(mined),
                    treasury: mined - wallet_buffer(mined) - CAP,
                    local: ACTOR_SIDE,
                    router: CAP - ACTOR_SIDE,
                }
            })
            .collect();
        Self {
            actors,
            reserve: (501..=600).map(subsidy).sum(),
            fee_pool: 0,
            settled: BTreeSet::new(),
        }
    }
    fn total(&self) -> u64 {
        self.reserve
            + self
                .actors
                .iter()
                .map(|a| a.wallet + a.treasury + a.local + a.router)
                .sum::<u64>()
    }
    fn router_total(&self) -> u64 {
        self.actors.iter().map(|a| a.router).sum()
    }
    fn verify(&self) -> bool {
        self.total() == (1..=600).map(subsidy).sum::<u64>()
            && self.actors.len() == ACTORS
            && self.actors.iter().all(|a| a.local + a.router == CAP)
            && self.router_total() == ACTORS as u64 * (CAP - ACTOR_SIDE) + self.fee_pool
            && self
                .actors
                .iter()
                .map(|a| a.name.as_str())
                .collect::<BTreeSet<_>>()
                .len()
                == ACTORS
    }
    fn transfer(&mut self, case: &Case) -> Result<Value, &'static str> {
        if self.settled.contains(&case.id) {
            return Err("duplicate case");
        }
        if case.buyer >= ACTORS
            || case.seller >= ACTORS
            || case.buyer == case.seller
            || ![50_000_000, 100_000_000].contains(&case.principal)
        {
            return Err("invalid trade");
        }
        let expected = if case.principal == 50_000_000 { 7 } else { 10 };
        let unique = case.jurors.iter().copied().collect::<BTreeSet<_>>();
        if case.jurors.len() != expected
            || unique.len() != expected
            || unique.contains(&case.buyer)
            || unique.contains(&case.seller)
            || unique.iter().any(|i| *i >= ACTORS)
        {
            return Err("invalid jury fixture");
        }
        if self.actors[case.buyer].wallet < case.principal {
            return Err("insufficient on-chain wallet");
        }
        let budget = case.principal / 1000;
        let reward = budget / expected as u64;
        // Pure integer sat fee simplification, not a quoted actual LN policy.
        let fee_per = 1 + reward / 1_000_000;
        let debit = (reward + fee_per) * expected as u64;
        if self.actors[case.buyer].local < debit
            || unique.iter().any(|i| self.actors[*i].router < reward)
        {
            return Err("insufficient modeled directional liquidity");
        }
        if !self.verify() {
            return Err("accounting invariant before");
        }
        let mut next = self.clone();
        let buyer = &mut next.actors[case.buyer];
        buyer.wallet -= case.principal;
        buyer.local -= debit;
        buyer.router += debit;
        next.actors[case.seller].wallet = next.actors[case.seller]
            .wallet
            .checked_add(case.principal)
            .ok_or("wallet overflow")?;
        for i in unique {
            next.actors[i].router -= reward;
            next.actors[i].local += reward;
        }
        next.fee_pool += fee_per * expected as u64;
        next.settled.insert(case.id);
        if !next.verify() {
            return Err("accounting invariant after");
        }
        let report = json!({"case_id":case.id,"buyer":next.actors[case.buyer].name,"seller":next.actors[case.seller].name,
            "principal_sats":case.principal,"jury_size_fixture":expected,
            "jurors":case.jurors.iter().map(|i|next.actors[*i].name.as_str()).collect::<Vec<_>>(),
            "compensation_budget_sats":budget,"per_juror_sats":reward,"compensation_paid_sats":reward*expected as u64,
            "unspent_budget_sats":budget-reward*expected as u64,"illustrative_routing_fee_sats":fee_per*expected as u64,
            "buyer_wallet_after_sats":next.actors[case.buyer].wallet,"buyer_channel_after_sats":next.actors[case.buyer].local});
        *self = next;
        Ok(report)
    }
}
#[derive(Clone)]
struct Case {
    id: u64,
    buyer: usize,
    seller: usize,
    principal: u64,
    jurors: Vec<usize>,
}
// Fixed fixture generator, not production randomness or actual jury selection.
fn pick(state: &mut u64) -> usize {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    ((*state >> 32) % ACTORS as u64) as usize
}
fn case(id: u64, state: &mut u64) -> Case {
    let principal = if id.is_multiple_of(2) {
        100_000_000
    } else {
        50_000_000
    };
    let buyer = pick(state);
    let mut used = BTreeSet::from([buyer]);
    let seller = loop {
        let n = pick(state);
        if used.insert(n) {
            break n;
        }
    };
    let mut jurors = Vec::new();
    let count = if principal == 50_000_000 { 7 } else { 10 };
    while jurors.len() < count {
        let n = pick(state);
        if used.insert(n) {
            jurors.push(n);
        }
    }
    Case {
        id,
        buyer,
        seller,
        principal,
        jurors,
    }
}
pub fn run() -> Result<Value, Box<dyn Error>> {
    let mut state = 0x5a75_15fa_c70b_2026;
    let mut ledger = Model::new();
    let total = ledger.total();
    let treasury: u64 = ledger.actors.iter().map(|a| a.treasury).sum();
    let mined: u64 = ledger.actors.iter().map(|a| a.mined).sum();
    let capacity = ACTORS as u64 * CAP;
    let wallet_total: u64 = ledger.actors.iter().map(|a| a.wallet).sum();
    let min_channels_full: u64 = ledger
        .actors
        .iter()
        .map(|a| (a.mined - wallet_buffer(a.mined)).div_ceil(MAX_LEGACY_CAP))
        .sum();
    let buckets=ledger.actors.iter().enumerate().map(|(i,a)|json!({"height":i+1,"alias":a.name,"subsidy_sats":a.mined,"wallet_buffer_sats":a.wallet,"assigned_liquidity_treasury_sats":a.treasury,"modeled_actor_side_sats":a.local,"modeled_router_side_funded_from_actor_bucket_sats":a.router})).collect::<Vec<_>>();
    let mut cases = Vec::new();
    for id in 1..=32 {
        cases.push(ledger.transfer(&case(id, &mut state))?);
    }
    if !ledger.verify() || ledger.total() != total {
        return Err("conservation failed".into());
    }
    Ok(
        json!({"status":"PASS_OFFLINE_MONETARY_MODEL_ONLY","limitations":["Subsidy schedule arithmetic only; no Bitcoin node, wallet, mining, confirmations, transactions, payments, production identity, or actual jury selection.","500 participant nodes plus one modeled router; synthetic channel balances are initial assumptions, not actual funded channels.","Each actor funds both sides of their modeled channel from their own mined reward bucket; router-side attribution is not actor spendable balance.","The unallocated participant treasury is a modeled assigned budget, not open channel capacity. Reserve is separate; routing fee pool is a subset of router balances, not additional supply.","Reserve block rewards are included in issuance and separately assigned; later reserve blocks remain immature at height 600.","Trade settlement is modeled principal transfer without on-chain fees. Compensation is modeled integer-sat routing, not actual LND fees, and no claim of batch atomicity.","Fixture PRNG is public deterministic non-cryptographic, not production selection."],
        "actors":ACTORS,"aliases_unique":true,"participant_reward_buckets":buckets,
        "participant_mined_sats":mined,"reserve_mined_sats":ledger.reserve,"total_modeled_issuance_sats":total,
        "wallet_buffer_fraction":"20% floor per bucket","initial_wallet_total_sats":wallet_total,
        "initial_liquidity_budget_sats":mined-wallet_total,
        "modeled_nodes_including_router":ACTORS+1,"modeled_channels":ACTORS,
        "modeled_channel_capacity_each_sats":CAP,"modeled_channel_capacity_total_sats":capacity,
        "initial_unallocated_liquidity_treasury_sats":treasury,
        "full_allocation_theoretical_min_channels_per_actor_rounded_total_at_legacy_cap":min_channels_full,
        "legacy_channel_cap_sats":MAX_LEGACY_CAP,"full_allocation_theoretical_capacity_sats":mined-wallet_total,
        "fixture_cases":cases,"routing_fee_pool_sats_already_in_router_balance":ledger.fee_pool,
        "final_wallet_total_sats":ledger.actors.iter().map(|a|a.wallet).sum::<u64>(),
        "final_actor_channel_sides_sats":ledger.actors.iter().map(|a|a.local).sum::<u64>(),
        "final_router_channel_sides_sats":ledger.router_total(),"final_total_sats":ledger.total()}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_schedule_and_unique() {
        let m = Model::new();
        assert_eq!(subsidy(149), 50 * SAT);
        assert_eq!(subsidy(150), 25 * SAT);
        assert_eq!(subsidy(300), 1_250_000_000);
        assert_eq!(subsidy(450), 625_000_000);
        assert_eq!(subsidy(600), 312_500_000);
        assert!(m.verify());
        const { assert!(CAP < MAX_LEGACY_CAP) };
        assert!(m.actors.iter().all(|a| a.wallet == wallet_buffer(a.mined)));
    }
    #[test]
    fn duplicate_unchanged() -> Result<(), Box<dyn Error>> {
        let mut m = Model::new();
        let c = case(1, &mut 42);
        m.transfer(&c)?;
        let before = m.clone();
        assert_eq!(m.transfer(&c), Err("duplicate case"));
        assert_eq!(m, before);
        Ok(())
    }
    #[test]
    fn insufficient_wallet_unchanged() {
        let mut m = Model::new();
        let c = case(1, &mut 42);
        m.actors[c.buyer].treasury += m.actors[c.buyer].wallet;
        m.actors[c.buyer].wallet = 0;
        let before = m.clone();
        assert!(m.verify());
        assert_eq!(m.transfer(&c), Err("insufficient on-chain wallet"));
        assert_eq!(m, before);
    }
    #[test]
    fn insufficient_channel_unchanged() {
        let mut m = Model::new();
        let c = case(1, &mut 42);
        // Reallocate modeled balances across two channels; neither total supply nor fee pool changes.
        let other = (0..ACTORS).find(|i| *i != c.buyer).unwrap_or_default();
        m.actors[c.buyer].local = 0;
        m.actors[c.buyer].router = CAP;
        m.actors[other].local = CAP;
        m.actors[other].router = 0;
        assert!(m.verify());
        let before = m.clone();
        assert_eq!(
            m.transfer(&c),
            Err("insufficient modeled directional liquidity")
        );
        assert_eq!(m, before);
    }
    #[test]
    fn hidden_mint_rejected() {
        let mut m = Model::new();
        m.actors[0].treasury += 1;
        assert!(!m.verify());
        let before = m.clone();
        let c = case(1, &mut 42);
        assert_eq!(m.transfer(&c), Err("accounting invariant before"));
        assert_eq!(m, before);
    }
    #[test]
    fn report_conservation_and_variety() -> Result<(), Box<dyn Error>> {
        let r = run()?;
        assert_eq!(r["total_modeled_issuance_sats"], r["final_total_sats"]);
        let cases = r["fixture_cases"].as_array().ok_or("cases")?;
        assert_eq!(cases.len(), 32);
        assert!(cases.iter().all(|c| c["buyer"] != c["seller"]));
        assert!(cases.iter().any(|c| c["principal_sats"] == 50_000_000));
        assert!(cases.iter().any(|c| c["principal_sats"] == 100_000_000));
        Ok(())
    }
}
