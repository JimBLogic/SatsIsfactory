//! Synthetic conditional availability comparison. No external actions or empirical claims.
use serde_json::{Value, json};
use std::collections::BTreeSet;
const ACTORS: usize = 500;
const CASES: u64 = 250;
#[derive(Clone, Copy, Debug)]
enum Condition {
    Confirmed,
    MissingEvidence,
    TechnicalUncertain,
}
#[derive(Clone, Copy, Debug)]
enum Event {
    Available,
    Withdrawn,
    ProvenMiss,
    TechnicalUncertain,
}
struct Rng(u64);
impl Rng {
    fn pick(&mut self, n: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 32) % n as u64) as usize
    }
    fn pct(&mut self, p: usize) -> bool {
        self.pick(100) < p
    }
}
#[derive(Clone, Debug)]
struct Fixture {
    condition: Condition,
    actors: Vec<(usize, Event)>,
    stake: u64,
}
fn trace(seed: u64, size: usize, correlated: bool) -> Vec<Fixture> {
    let mut rng = Rng(seed);
    let mut out = Vec::new();
    for id in 1..=CASES {
        let condition = if rng.pct(8) {
            Condition::MissingEvidence
        } else if rng.pct(4) {
            Condition::TechnicalUncertain
        } else {
            Condition::Confirmed
        };
        // Correlation shock is explicitly a synthetic technical uncertainty, not guilt.
        let shock_draw = rng.pct(12);
        let shock = correlated && shock_draw;
        let common_group = rng.pick(5);
        let mut ids = BTreeSet::new();
        let mut actors = Vec::new();
        while actors.len() < size {
            let i = rng.pick(ACTORS);
            if !ids.insert(i) {
                continue;
            }
            let withdrawal_draw = rng.pct(10);
            let technical_draw = rng.pct(5);
            let proven_miss_draw = rng.pct(5);
            let event = if shock && i % 5 == common_group {
                Event::TechnicalUncertain
            } else if withdrawal_draw {
                Event::Withdrawn
            } else if technical_draw {
                Event::TechnicalUncertain
            } else if proven_miss_draw {
                Event::ProvenMiss
            } else {
                Event::Available
            };
            actors.push((i, event));
        }
        let principal = if id % 2 == 0 { 100_000_000 } else { 50_000_000 };
        let stake = principal / 1000 / size as u64 / 10;
        out.push(Fixture {
            condition,
            actors,
            stake,
        });
    }
    out
}
#[derive(Default, Debug)]
struct Metrics {
    paused_evidence: u64,
    paused_technical: u64,
    no_quorum: u64,
    quorum: u64,
    withdrawn: u64,
    denied: u64,
    proven_miss: u64,
    technical_actor: u64,
    penalty: u64,
    reserved: u64,
    peak_reserved: u64,
    eligible_rewards: u64,
    fee_budget: u64,
    earned_review_events: u64,
    earned_review_liability: u64,
}
fn replay(
    fixtures: &[Fixture],
    quorum: usize,
    rate: u64,
    initial: u64,
) -> Result<Value, Box<dyn std::error::Error>> {
    let mut m = Metrics::default();
    let mut balances = vec![initial; ACTORS];
    let mut neutral = 0_u64;
    for f in fixtures {
        let mut reservations = Vec::new();
        match f.condition {
            Condition::MissingEvidence => {
                m.paused_evidence += 1;
                continue;
            }
            Condition::TechnicalUncertain => {
                m.paused_technical += 1;
                continue;
            }
            Condition::Confirmed => {}
        }
        for &(i, event) in &f.actors {
            if balances[i] < f.stake {
                m.denied += 1;
                continue;
            }
            balances[i] -= f.stake;
            reservations.push((i, event));
        }
        let locked = reservations.len() as u64 * f.stake;
        m.reserved += locked;
        m.peak_reserved = m.peak_reserved.max(locked);
        let eligible = reservations
            .iter()
            .filter(|(_, e)| matches!(e, Event::Available))
            .count();
        m.earned_review_events += eligible as u64;
        m.earned_review_liability += eligible as u64 * f.stake * 10;
        let uncertain = reservations
            .iter()
            .any(|(_, e)| matches!(e, Event::TechnicalUncertain));
        // No penalty or principal settlement if uncertainty could affect quorum.
        // Preserve completed review credit. Proven miss alone can
        // justify bounded penalties under the explicitly assumed evidence oracle, not inferred.
        let pause = eligible < quorum && uncertain;
        if pause {
            m.paused_technical += 1;
        } else if eligible < quorum {
            m.no_quorum += 1;
        } else {
            m.quorum += 1;
            m.eligible_rewards += eligible as u64;
            // Conditional reward liability; externally budgeted, never minted into ledger.
            m.fee_budget += eligible as u64 * f.stake * 10;
        }
        for (i, e) in reservations {
            let charge = match e {
                Event::Available => 0,
                Event::Withdrawn => {
                    m.withdrawn += 1;
                    0
                }
                Event::TechnicalUncertain => {
                    m.technical_actor += 1;
                    0
                }
                Event::ProvenMiss => {
                    m.proven_miss += 1;
                    if pause { 0 } else { f.stake * rate / 100 }
                }
            };
            m.penalty += charge;
            neutral += charge;
            balances[i] += f.stake - charge;
        }
        if balances.iter().sum::<u64>() + neutral != initial * ACTORS as u64 {
            return Err("conservation failed".into());
        }
    }
    let human_losses = balances.iter().filter(|b| **b < initial).count();
    let worst = balances.iter().map(|b| initial - *b).max().unwrap_or(0);
    if m.paused_evidence + m.paused_technical + m.no_quorum + m.quorum != fixtures.len() as u64 {
        return Err("case classification failed".into());
    }
    Ok(
        json!({"cases":fixtures.len(),"quorum":quorum,"seats":fixtures.first().map_or(0,|x|x.actors.len()),"bounded_proven_miss_penalty_pct":rate,"initial_stake_budget_per_actor_sats":initial,
 "conditional_quorum_cases":m.quorum,"paused_missing_evidence_cases":m.paused_evidence,"paused_technical_uncertainty_cases":m.paused_technical,"other_no_quorum_cases":m.no_quorum,
 "voluntary_withdrawals_refunded":m.withdrawn,"balance_denials":m.denied,"proven_miss_fixture_events":m.proven_miss,"technical_uncertainty_events_refunded":m.technical_actor,
 "penalty_sats":m.penalty,"neutral_pool_sats":neutral,"cumulative_reserved_sats":m.reserved,"max_case_reserved_sats":m.peak_reserved,"conditional_reward_liability_sats_external_budget_not_ledger":m.fee_budget,"eligible_reward_events":m.eligible_rewards,"earned_review_events_regardless_of_quorum":m.earned_review_events,"earned_review_liability_sats_external_budget_not_ledger":m.earned_review_liability,"extra_review_liability_vs_quorum_only_sats":m.earned_review_liability-m.fee_budget,
 "actors_with_net_losses":human_losses,"worst_net_loss_sats":worst,"final_available_sats":balances.iter().sum::<u64>(),"sats_conserved":balances.iter().sum::<u64>()+neutral==initial*ACTORS as u64}),
    )
}
pub fn run() -> Result<Value, Box<dyn std::error::Error>> {
    let mut comparisons = Vec::new();
    for seed in [11, 23, 37, 43, 59, 61, 73, 89] {
        for (seats, quorum) in [(7, 5), (10, 7)] {
            for correlation in [false, true] {
                let fixtures = trace(seed, seats, correlation);
                for stake_budget in [1000, 10_000] {
                    for rate in [0, 25, 50] {
                        let mut v = replay(&fixtures, quorum, rate, stake_budget)?;
                        v["seed_fixture"] = json!(seed);
                        v["common_shock"] = json!(correlation);
                        comparisons.push(v);
                    }
                }
            }
        }
    }
    Ok(
        json!({"status":"PASS_OFFLINE_CONDITIONAL_AVAILABILITY_ONLY","assumptions":["500 synthetic human-labelled actors; labels establish no real person or truth.","250 cases per trace, 8 deterministic seeds; buyer/seller selection and actual arbitration omitted.","Missing objective delivery evidence drawn at 8%, then technical uncertainty 4% of remaining cases; both cause whole-case pause with no stake debit.","Common-shock variant: 12% fixture probability affects one of five static actor groups; affected events are technical uncertainty, not proven absence. Independent nonshock event draws: 10% withdrawal, then 5% technical, then 5% assumed objective miss; conditional draws, not empirical frequencies.","Only explicitly classified proven miss may lose 25% or 50% stake; all voluntary withdrawals and uncertain technical failures refund. If uncertainty could affect absent quorum, whole case pauses and every stake refunded. No penalties distributed to voters.","Fixed panels; no reselection after unaffordable actor. No real LN fees or payments. Compare 10× per-seat stake for synthetic objectively completed eligible review events (availability label assumes completion), regardless of quorum, versus quorum-only baseline. Whole-case pause before reviews begins earns no credit; later uncertainty preserves completed-review credit. All liabilities externally budgeted, never minted or paid by model.","Independent sequential cases; reservation balances carry losses forward. No actual concurrency, social relationship, evidence oracle, or actual human truth established."],"comparisons":comparisons}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_evidence_no_penalty() -> Result<(), Box<dyn std::error::Error>> {
        let f = Fixture {
            condition: Condition::MissingEvidence,
            actors: vec![(0, Event::ProvenMiss)],
            stake: 1000,
        };
        let r = replay(&[f], 1, 50, 1000)?;
        assert_eq!(r["penalty_sats"], 0);
        assert_eq!(r["paused_missing_evidence_cases"], 1);
        Ok(())
    }
    #[test]
    fn uncertainty_pauses_and_refunds() -> Result<(), Box<dyn std::error::Error>> {
        let f = Fixture {
            condition: Condition::Confirmed,
            actors: vec![(0, Event::ProvenMiss), (1, Event::TechnicalUncertain)],
            stake: 500,
        };
        let r = replay(&[f], 2, 50, 1000)?;
        assert_eq!(r["penalty_sats"], 0);
        assert_eq!(r["paused_technical_uncertainty_cases"], 1);
        Ok(())
    }
    #[test]
    fn bounded_miss_but_withdraw_refund() -> Result<(), Box<dyn std::error::Error>> {
        let f = Fixture {
            condition: Condition::Confirmed,
            actors: vec![
                (0, Event::ProvenMiss),
                (1, Event::Withdrawn),
                (2, Event::Available),
            ],
            stake: 500,
        };
        let r = replay(&[f], 1, 25, 1000)?;
        assert_eq!(r["penalty_sats"], 125);
        assert_eq!(r["actors_with_net_losses"], 1);
        assert_eq!(r["voluntary_withdrawals_refunded"], 1);
        Ok(())
    }
    #[test]
    fn affordability_repeats() -> Result<(), Box<dyn std::error::Error>> {
        let f = Fixture {
            condition: Condition::Confirmed,
            actors: vec![(0, Event::ProvenMiss)],
            stake: 1000,
        };
        let r = replay(&[f.clone(), f], 1, 50, 1000)?;
        assert_eq!(r["balance_denials"], 1);
        assert_eq!(r["penalty_sats"], 500);
        Ok(())
    }
    #[test]
    fn completed_credit_survives_no_quorum() -> Result<(), Box<dyn std::error::Error>> {
        let f = Fixture {
            condition: Condition::Confirmed,
            actors: vec![(0, Event::Available), (1, Event::TechnicalUncertain)],
            stake: 500,
        };
        let r = replay(&[f], 2, 50, 1000)?;
        assert_eq!(r["paused_technical_uncertainty_cases"], 1);
        assert_eq!(
            r["conditional_reward_liability_sats_external_budget_not_ledger"],
            0
        );
        assert_eq!(
            r["earned_review_liability_sats_external_budget_not_ledger"],
            5000
        );
        assert_eq!(r["penalty_sats"], 0);
        Ok(())
    }
    #[test]
    fn full_comparisons_conserve() -> Result<(), Box<dyn std::error::Error>> {
        let r = run()?;
        let a = r["comparisons"].as_array().ok_or("missing comparisons")?;
        assert_eq!(a.len(), 192);
        assert!(a.iter().all(|c| c["sats_conserved"] == true));
        Ok(())
    }
}
