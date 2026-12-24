//! Offline arithmetic-only model of bidirectional Lightning channel balances.
//!
//! No RPC, wallets, networking, signatures, invoices or real funds. The state
//! machine is deliberately in-memory and atomic; actual Lightning settlement
//! across multiple payments is not atomic. Channel and participant identifiers
//! are synthetic indices, not keys or attestations.

use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::error::Error;

const PARTICIPANTS: usize = 200;
const BUYER: usize = 0;
const SELLER: usize = 1;
const CAPACITY_SAT: u64 = 300_000;
const PARTICIPANT_SAT: u64 = 200_000;
const ROUTER_SAT: u64 = 100_000;
const MSAT_PER_SAT: u64 = 1_000;
const CAPACITY_MSAT: u64 = CAPACITY_SAT * MSAT_PER_SAT;
const MAX_MONEY_MSAT: u64 = 21_000_000 * 100_000_000 * MSAT_PER_SAT;
const BASE_FEE_MSAT: u64 = 1_000;
const FEE_PPM: u64 = 1;
const PPM_DIVISOR: u64 = 1_000_000;
const BUDGET_BPS: u64 = 10;

type ModelResult<T> = Result<T, &'static str>;

fn ensure(ok: bool, reason: &'static str) -> ModelResult<()> {
    if ok { Ok(()) } else { Err(reason) }
}

fn bounded_sum(a: u64, b: u64) -> ModelResult<u64> {
    let n = a.checked_add(b).ok_or("amount overflow")?;
    ensure(n <= MAX_MONEY_MSAT, "amount exceeds money supply bound")?;
    Ok(n)
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Channel {
    participant_msat: u64,
    router_msat: u64,
    active: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Ledger {
    // One channel per participant, all connected to the single router.
    channels: Vec<Channel>,
    settled_cases: BTreeSet<&'static str>,
}

impl Ledger {
    fn new() -> ModelResult<Self> {
        let ledger = Self {
            channels: (0..PARTICIPANTS)
                .map(|_| Channel {
                    participant_msat: PARTICIPANT_SAT * MSAT_PER_SAT,
                    router_msat: ROUTER_SAT * MSAT_PER_SAT,
                    active: true,
                })
                .collect(),
            settled_cases: BTreeSet::new(),
        };
        ledger.verify_conservation()?;
        Ok(ledger)
    }

    fn balances(&self) -> ModelResult<(u64, u64)> {
        self.channels
            .iter()
            .try_fold((0, 0), |(participants, router), c| {
                Ok((
                    bounded_sum(participants, c.participant_msat)?,
                    bounded_sum(router, c.router_msat)?,
                ))
            })
    }

    fn verify_conservation(&self) -> ModelResult<()> {
        ensure(
            self.channels.len() == PARTICIPANTS,
            "unexpected participant count",
        )?;
        for c in &self.channels {
            ensure(
                bounded_sum(c.participant_msat, c.router_msat)? == CAPACITY_MSAT,
                "channel conservation failed",
            )?;
        }
        let (p, r) = self.balances()?;
        ensure(
            bounded_sum(p, r)? == PARTICIPANTS as u64 * CAPACITY_MSAT,
            "network conservation failed",
        )
    }

    fn pay_case(&mut self, case: &Case) -> ModelResult<Value> {
        self.verify_conservation()?;
        ensure(
            !self.settled_cases.contains(case.id),
            "duplicate settlement case",
        )?;
        let terms = case.terms()?;
        let amount_msat = terms
            .per_seat_sat
            .checked_mul(MSAT_PER_SAT)
            .ok_or("amount overflow")?;
        let fee_msat = routing_fee(amount_msat)?;
        let per_payment_msat = bounded_sum(amount_msat, fee_msat)?;
        let total_debit = per_payment_msat
            .checked_mul(terms.eligible.len() as u64)
            .ok_or("amount overflow")?;
        ensure(total_debit <= MAX_MONEY_MSAT, "debit exceeds supply bound")?;
        let before = self.clone();
        let mut after = self.clone();
        ensure(after.channels[BUYER].active, "payer channel inactive")?;
        ensure(
            after.channels[BUYER].participant_msat >= total_debit,
            "insufficient payer liquidity",
        )?;
        // Preflight every recipient against the unchanged snapshot before
        // committing any update. No reservation leaves the local model.
        for &idx in &terms.eligible {
            let c = &after.channels[idx];
            ensure(c.active, "eligible recipient channel inactive")?;
            ensure(
                c.router_msat >= amount_msat,
                "insufficient recipient inbound liquidity",
            )?;
        }
        after.channels[BUYER].participant_msat -= total_debit;
        after.channels[BUYER].router_msat =
            bounded_sum(after.channels[BUYER].router_msat, total_debit)?;
        for &idx in &terms.eligible {
            let c = &mut after.channels[idx];
            c.router_msat -= amount_msat;
            c.participant_msat = bounded_sum(c.participant_msat, amount_msat)?;
        }
        ensure(
            after.settled_cases.insert(case.id),
            "duplicate settlement case",
        )?;
        let paid_msat = amount_msat
            .checked_mul(terms.eligible.len() as u64)
            .ok_or("amount overflow")?;
        let fees_msat = fee_msat
            .checked_mul(terms.eligible.len() as u64)
            .ok_or("amount overflow")?;
        ensure(
            paid_msat <= terms.budget_sat * MSAT_PER_SAT,
            "reward budget exceeded",
        )?;
        let (participants_before, router_before) = before.balances()?;
        let (participants_after, router_after) = after.balances()?;
        ensure(
            participants_before.checked_sub(participants_after) == Some(fees_msat),
            "wrong participant total delta",
        )?;
        ensure(
            router_after.checked_sub(router_before) == Some(fees_msat),
            "wrong router fee delta",
        )?;
        // No other participant gets paid. Absent jurors and all non-jurors
        // have unchanged channels, regardless of the computed outcome.
        for idx in 0..PARTICIPANTS {
            if idx != BUYER && !terms.eligible.contains(&idx) {
                ensure(
                    before.channels[idx] == after.channels[idx],
                    "unselected or absent participant changed",
                )?;
            }
        }
        after.verify_conservation()?;
        *self = after;
        Ok(json!({
            "scenario": case.id,
            "principal_sat_reference_only": case.principal_sat,
            "jury_size": case.panel.len(),
            "quorum_reference_only": terms.quorum,
            "eligible_jurors": terms.eligible.len(),
            "absent_unpaid": case.panel.len() - terms.eligible.len(),
            "reward_budget_sat": terms.budget_sat,
            "reward_per_seat_sat": terms.per_seat_sat,
            "reward_paid_sat": paid_msat / MSAT_PER_SAT,
            "unspent_budget_sat": terms.budget_sat - paid_msat / MSAT_PER_SAT,
            "routing_fee_msat_modeled": fees_msat,
            "payer_debit_msat_modeled": total_debit,
            "router_net_fee_msat_modeled": fees_msat,
            "seller_channel_unchanged": true,
            "absent_and_unselected_channels_unchanged": true,
            "ledger_conservation_passed": true,
            "actual_lnd_payment": false
        }))
    }
}

#[derive(Clone)]
struct Case {
    id: &'static str,
    principal_sat: u64,
    panel: Vec<usize>,
    eligible: Vec<usize>,
}

struct Terms {
    quorum: usize,
    budget_sat: u64,
    per_seat_sat: u64,
    eligible: BTreeSet<usize>,
}

impl Case {
    fn terms(&self) -> ModelResult<Terms> {
        // Fixed research profiles only; do not infer a production quorum rule.
        let (size, quorum) = match self.principal_sat {
            50_000_000 => (7, 5),
            100_000_000 => (10, 7),
            _ => return Err("unsupported fixed principal reference"),
        };
        ensure(self.panel.len() == size, "incorrect panel size")?;
        let panel: BTreeSet<_> = self.panel.iter().copied().collect();
        ensure(panel.len() == self.panel.len(), "duplicate selected juror")?;
        ensure(
            panel
                .iter()
                .all(|i| *i < PARTICIPANTS && *i != BUYER && *i != SELLER),
            "invalid juror role",
        )?;
        let eligible: BTreeSet<_> = self.eligible.iter().copied().collect();
        ensure(!eligible.is_empty(), "no eligible juror")?;
        ensure(
            eligible.len() == self.eligible.len(),
            "duplicate eligible juror",
        )?;
        ensure(eligible.is_subset(&panel), "eligible juror not selected")?;
        let budget = self
            .principal_sat
            .checked_mul(BUDGET_BPS)
            .ok_or("budget overflow")?
            / 10_000;
        let per_seat = budget / size as u64;
        ensure(per_seat > 0, "zero seat reward")?;
        Ok(Terms {
            quorum,
            budget_sat: budget,
            per_seat_sat: per_seat,
            eligible,
        })
    }
}

fn routing_fee(amount_msat: u64) -> ModelResult<u64> {
    ensure(
        amount_msat > 0 && amount_msat <= MAX_MONEY_MSAT,
        "invalid fee amount",
    )?;
    let proportional = amount_msat.checked_mul(FEE_PPM).ok_or("fee overflow")? / PPM_DIVISOR;
    bounded_sum(BASE_FEE_MSAT, proportional)
}

fn cases() -> Vec<Case> {
    // These are independent fixture participant labels, not the output of the
    // separate identity/selection experiments. The seller does not receive
    // juror rewards; principal settlement is outside this channel model.
    let panel_7: Vec<_> = (2..9).collect();
    let panel_10: Vec<_> = (2..12).collect();
    vec![
        Case {
            id: "50m-seller-win",
            principal_sat: 50_000_000,
            panel: panel_7.clone(),
            eligible: panel_7.clone(),
        },
        Case {
            id: "1btc-seller-win",
            principal_sat: 100_000_000,
            panel: panel_10.clone(),
            eligible: panel_10.clone(),
        },
        Case {
            id: "50m-no-quorum",
            principal_sat: 50_000_000,
            panel: panel_7,
            eligible: (2..6).collect(),
        },
        Case {
            id: "1btc-no-quorum",
            principal_sat: 100_000_000,
            panel: panel_10,
            eligible: (2..8).collect(),
        },
    ]
}

/// Produce a sanitized, deterministic local arithmetic report. No public keys,
/// file paths, wallets, network endpoints, or data about real people appear.
pub fn run() -> Result<Value, Box<dyn Error>> {
    let scenarios = cases();
    let results: Vec<_> = scenarios
        .iter()
        .map(|case| Ledger::new()?.pay_case(case))
        .collect::<ModelResult<_>>()?;
    let mut shared_ledger = Ledger::new()?;
    for case in &scenarios[..3] {
        shared_ledger.pay_case(case)?;
    }
    let snapshot = shared_ledger.clone();
    let fourth = shared_ledger.pay_case(&scenarios[3]);
    ensure(
        fourth == Err("insufficient payer liquidity") && snapshot == shared_ledger,
        "shared liquidity boundary not reproduced",
    )?;
    shared_ledger.verify_conservation()?;
    let mut duplicate_ledger = Ledger::new()?;
    duplicate_ledger.pay_case(&scenarios[0])?;
    let snapshot = duplicate_ledger.clone();
    ensure(
        duplicate_ledger.pay_case(&scenarios[0]) == Err("duplicate settlement case")
            && duplicate_ledger == snapshot,
        "duplicate boundary not reproduced",
    )?;
    Ok(json!({
        "schema": "satsisquorum-channels-v1",
        "status": "PASS_OFFLINE_CHANNEL_ACCOUNTING_ONLY",
        "real_funds": false,
        "native_lnd_executed": false,
        "bitcoin_core_executed": false,
        "external_network_used": false,
        "synthetic_participants": PARTICIPANTS,
        "modeled_router_nodes": 1,
        "modeled_lightning_nodes_total": PARTICIPANTS + 1,
        "modeled_bidirectional_channels": PARTICIPANTS,
        "participant_only_full_mesh_channels_comparison": PARTICIPANTS * (PARTICIPANTS - 1) / 2,
        "channel_capacity_sat_each": CAPACITY_SAT,
        "initial_participant_side_sat_each": PARTICIPANT_SAT,
        "initial_router_side_sat_each": ROUTER_SAT,
        "modeled_total_capacity_sat": PARTICIPANTS as u64 * CAPACITY_SAT,
        "initial_participant_side_total_sat": PARTICIPANTS as u64 * PARTICIPANT_SAT,
        "initial_router_side_total_sat": PARTICIPANTS as u64 * ROUTER_SAT,
        "fee_formula": {"base_msat": BASE_FEE_MSAT, "ppm": FEE_PPM, "rounding": "floor"},
        "scenarios_fresh_independent_model_ledgers": results,
        "shared_ledger_boundary": {
            "completed_cases": 3,
            "fourth_case_refused": "insufficient payer liquidity",
            "payer_remaining_msat_before_fourth": shared_ledger.channels[BUYER].participant_msat,
            "no_state_change_on_refusal": true,
            "duplicate_case_rejected_without_state_change": true
        },
        "limits": [
            "Illustrative pre-balanced channels; no opening, funding, closing, HTLC, reserve, fee-estimation or invoice protocol executed.",
            "Payer, seller, router and eligible juror labels in this module are independent test fixtures, not the Nostr selection output.",
            "A model payment uses two hops and one fixed router fee; matching historical regtest fee arithmetic does not establish real-world routing policy.",
            "Multi-payment atomicity exists only in this in-memory model; actual LND transfers are separate operations.",
            "Escrow principal, bonds, identity independence, economic viability, and evidence truth are outside this module."
        ],
        "staged_native_regtest_plan": [
            {"participants": 20, "router": 1, "lnd_processes": 21, "core_processes": 1, "funded_channels_target": 20, "status": "NOT_TESTED"},
            {"participants": 50, "router": 1, "lnd_processes": 51, "core_processes": 1, "funded_channels_target": 50, "status": "NOT_TESTED"},
            {"participants": 200, "router": 1, "lnd_processes": 201, "core_processes": 1, "funded_channels_target": 200, "status": "NOT_TESTED"}
        ]
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_independent_profiles_and_fees() -> ModelResult<()> {
        let expected = [
            (49_994, 6, 7_049, 49_994_000 + 7_049),
            (100_000, 0, 10_100, 100_000_000 + 10_100),
            (28_568, 21_432, 4_028, 28_568_000 + 4_028),
            (60_000, 40_000, 6_060, 60_000_000 + 6_060),
        ];
        for (case, (reward, unspent, fee, debit)) in cases().iter().zip(expected) {
            let mut l = Ledger::new()?;
            let before = l.balances()?;
            let result = l.pay_case(case)?;
            assert_eq!(result["reward_paid_sat"], reward);
            assert_eq!(result["unspent_budget_sat"], unspent);
            assert_eq!(result["routing_fee_msat_modeled"], fee);
            assert_eq!(result["payer_debit_msat_modeled"], debit);
            let after = l.balances()?;
            assert_eq!(before.0 + before.1, after.0 + after.1);
            assert_eq!(before.0 - after.0, fee);
            assert_eq!(after.1 - before.1, fee);
        }
        Ok(())
    }

    #[test]
    fn duplicate_case_is_refused_without_mutation() -> ModelResult<()> {
        let mut l = Ledger::new()?;
        let c = &cases()[0];
        l.pay_case(c)?;
        let before = l.clone();
        assert_eq!(l.pay_case(c), Err("duplicate settlement case"));
        assert_eq!(l, before);
        Ok(())
    }

    #[test]
    fn absent_nodes_can_be_inactive_but_eligible_nodes_must_be_active() -> ModelResult<()> {
        let c = &cases()[2];
        let absent = c.panel[6];
        let mut l = Ledger::new()?;
        l.channels[absent].active = false;
        let before = l.channels[absent].clone();
        l.pay_case(c)?;
        assert_eq!(l.channels[absent], before);
        let mut l = Ledger::new()?;
        l.channels[c.eligible[0]].active = false;
        let before = l.clone();
        assert_eq!(l.pay_case(c), Err("eligible recipient channel inactive"));
        assert_eq!(l, before);
        Ok(())
    }

    #[test]
    fn insufficient_first_or_second_hop_is_refused_without_mutation() -> ModelResult<()> {
        let c = &cases()[1];
        let mut l = Ledger::new()?;
        l.channels[BUYER].participant_msat = 1;
        l.channels[BUYER].router_msat = CAPACITY_MSAT - 1;
        let before = l.clone();
        assert_eq!(l.pay_case(c), Err("insufficient payer liquidity"));
        assert_eq!(l, before);
        let mut l = Ledger::new()?;
        let last = c.eligible[c.eligible.len() - 1];
        l.channels[last].router_msat = 1;
        l.channels[last].participant_msat = CAPACITY_MSAT - 1;
        let before = l.clone();
        assert_eq!(
            l.pay_case(c),
            Err("insufficient recipient inbound liquidity")
        );
        assert_eq!(l, before);
        Ok(())
    }

    #[test]
    fn invalid_panel_cases_are_refused_without_mutation() -> ModelResult<()> {
        let mut l = Ledger::new()?;
        let before = l.clone();
        let mut c = cases()[0].clone();
        c.panel[0] = BUYER;
        assert_eq!(l.pay_case(&c), Err("invalid juror role"));
        c = cases()[0].clone();
        c.panel[0] = SELLER;
        assert_eq!(l.pay_case(&c), Err("invalid juror role"));
        c = cases()[0].clone();
        c.panel[1] = c.panel[0];
        assert_eq!(l.pay_case(&c), Err("duplicate selected juror"));
        c = cases()[0].clone();
        c.eligible.push(c.eligible[0]);
        assert_eq!(l.pay_case(&c), Err("duplicate eligible juror"));
        c = cases()[0].clone();
        c.eligible[0] = 199;
        assert_eq!(l.pay_case(&c), Err("eligible juror not selected"));
        assert_eq!(l, before);
        Ok(())
    }

    #[test]
    fn corrupted_channel_balance_is_refused_and_nonpaying_nodes_unchanged() -> ModelResult<()> {
        let c = &cases()[2];
        let mut l = Ledger::new()?;
        let before = l.clone();
        l.pay_case(c)?;
        for idx in 0..PARTICIPANTS {
            if idx != BUYER && !c.eligible.contains(&idx) {
                assert_eq!(l.channels[idx], before.channels[idx]);
            }
        }
        let mut l = Ledger::new()?;
        l.channels[4].participant_msat += 1;
        let before = l.clone();
        assert_eq!(l.pay_case(c), Err("channel conservation failed"));
        assert_eq!(l, before);
        Ok(())
    }

    #[test]
    fn complete_report_has_200_channels_and_shared_liquidity_boundary() -> Result<(), Box<dyn Error>>
    {
        let report = run()?;
        assert_eq!(report["synthetic_participants"], 200);
        assert_eq!(report["modeled_lightning_nodes_total"], 201);
        assert_eq!(report["modeled_bidirectional_channels"], 200);
        assert_eq!(report["modeled_total_capacity_sat"], 60_000_000);
        assert_eq!(
            report["participant_only_full_mesh_channels_comparison"],
            19_900
        );
        assert_eq!(report["shared_ledger_boundary"]["completed_cases"], 3);
        assert_eq!(
            report["shared_ledger_boundary"]["fourth_case_refused"],
            "insufficient payer liquidity"
        );
        assert_eq!(report["native_lnd_executed"], false);
        Ok(())
    }
}
