//! Offline economics of explicit commitment and observable work.
//! No judgment of subjective verdict accuracy, actual signature, CAPTCHA or fund action.
use serde_json::{Value, json};
const BPS: u64 = 10_000;
const DENOM: i128 = 100_000_000;
const AMOUNTS: [u64; 3] = [10_000_000, 50_000_000, 100_000_000];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stake {
    None,
    Partial,
    Total,
}
impl Stake {
    fn bps(self) -> u64 {
        match self {
            Self::None => 0,
            Self::Partial => 1000,
            Self::Total => 10_000,
        }
    }
    fn name(self) -> &'static str {
        match self {
            Self::None => "NO_STAKE",
            Self::Partial => "TEN_PERCENT_OF_REWARD",
            Self::Total => "FULL_REWARD_EQUIVALENT",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Terms {
    reward: u64,
    stake: u64,
}
impl Terms {
    fn new(principal: u64, panel: u64, policy: Stake) -> Option<Self> {
        if principal == 0 || panel == 0 {
            return None;
        }
        let reward = principal.checked_div(1000)?.checked_div(panel)?;
        let stake = reward.checked_mul(policy.bps())?.checked_div(BPS)?;
        Some(Self { reward, stake })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Evidence {
    BeforeCommitment,
    WithdrawBeforeCommitment,
    SecondOpportunityBeforeCommitment,
    WorkCompleted,
    MissingUnproven,
    MissGracePending,
    MissAppealPending,
    MissAppealAccepted,
    ProvenMissAfterGraceAndAppeal,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Accounting {
    reward_paid: u64,
    stake_returned: u64,
    stake_forfeited: u64,
    stake_locked: u64,
}
fn settle(t: Terms, explicit_commitment: bool, e: Evidence) -> Option<Accounting> {
    if t.stake > t.reward {
        return None;
    }
    let pre = matches!(
        e,
        Evidence::BeforeCommitment
            | Evidence::WithdrawBeforeCommitment
            | Evidence::SecondOpportunityBeforeCommitment
    );
    if explicit_commitment == pre {
        return None;
    }
    if pre {
        // No stake exists before explicit commitment; withdrawal/second opportunity are free.
        return Some(Accounting {
            reward_paid: 0,
            stake_returned: 0,
            stake_forfeited: 0,
            stake_locked: 0,
        });
    }
    let (reward, returned, forfeited, locked) = match e {
        Evidence::WorkCompleted => (t.reward, t.stake, 0, 0),
        Evidence::MissingUnproven | Evidence::MissAppealAccepted => (0, t.stake, 0, 0),
        Evidence::MissGracePending | Evidence::MissAppealPending => (0, 0, 0, t.stake),
        Evidence::ProvenMissAfterGraceAndAppeal => (0, 0, t.stake, 0),
        _ => return None,
    };
    Some(Accounting {
        reward_paid: reward,
        stake_returned: returned,
        stake_forfeited: forfeited,
        stake_locked: locked,
    })
}

/// Probability weights are basis points; expected values use exact integer numerator over 1e8.
/// Objective missed commitment probability is conditional on incomplete work, not incorrect opinion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Expected {
    reward_num: i128,
    penalty_num: i128,
    cost_num: i128,
    net_num: i128,
    min_completion_bps: Option<u64>,
}
fn expected(t: Terms, completion: u64, proven_miss: u64, time_cost: u64) -> Option<Expected> {
    if completion > BPS || proven_miss > BPS || t.stake > t.reward {
        return None;
    }
    let r = i128::from(t.reward);
    let s = i128::from(t.stake);
    let c = i128::from(completion);
    let q = i128::from(proven_miss);
    let b = i128::from(BPS);
    let reward_num = c * r * b;
    let penalty_num = (b - c) * q * s;
    let cost_num = i128::from(time_cost) * DENOM;
    let net_num = reward_num - penalty_num - cost_num;
    // Need completion * (r*b+q*s) >= cost*DENOM + b*q*s.
    let slope = r * b + q * s;
    let target = cost_num + b * q * s;
    let min_completion_bps = if target == 0 {
        Some(0)
    } else if slope == 0 {
        None
    } else {
        let ceil = (target + slope - 1) / slope;
        if ceil > b { None } else { Some(ceil as u64) }
    };
    Some(Expected {
        reward_num,
        penalty_num,
        cost_num,
        net_num,
        min_completion_bps,
    })
}
fn sat_text(n: i128) -> String {
    let sign = if n < 0 { "-" } else { "" };
    let abs = n.abs();
    let whole = abs / DENOM;
    let fractional = abs % DENOM;
    format!("{sign}{whole}.{fractional:08}")
}
fn result_json(t: Terms, p: u64, q: u64, cost: u64, policy: Stake) -> Option<Value> {
    let x = expected(t, p, q, cost)?;
    Some(json!({
        "stake_policy":policy.name(),"individual_reward_sat":t.reward,"stake_sat":t.stake,
        "completion_probability_bps_hypothetical":p,"conditional_objective_miss_probability_bps_hypothetical":q,
        "time_cost_sat_per_attempt_assumed":cost,
        "exact_expected":{"denominator":DENOM as u64,"reward_numerator":x.reward_num.to_string(),
            "penalty_numerator":x.penalty_num.to_string(),"cost_numerator":x.cost_num.to_string(),
            "net_numerator":x.net_num.to_string(),"net_sat_decimal_exact":sat_text(x.net_num)},
        "minimum_completion_bps_for_nonnegative_expected_net":x.min_completion_bps,
        "modeled_nonnegative_net":x.net_num>=0,
        "actual_payment_or_subjective_truth":false
    }))
}
fn report() -> Result<Value, Box<dyn std::error::Error>> {
    let mut rows = vec![];
    for amount in AMOUNTS {
        let panel = if amount == AMOUNTS[2] { 10 } else { 7 };
        for policy in [Stake::None, Stake::Partial, Stake::Total] {
            let terms = Terms::new(amount, panel, policy).ok_or("invalid terms")?;
            for p in [0, 2500, 5000, 7500, 9000, 9500, 9900, 10_000] {
                for q in [0, 2500, 5000, 10_000] {
                    for cost in [100, 500, 2000, 10_000] {
                        let mut row =
                            result_json(terms, p, q, cost, policy).ok_or("invalid parameter")?;
                        row["principal_sat"] = json!(amount);
                        row["primary_jury_size"] = json!(panel);
                        rows.push(row);
                    }
                }
            }
        }
    }
    let t = Terms::new(50_000_000, 7, Stake::Partial).ok_or("invalid fixture")?;
    let mut settlements = vec![];
    for (name, committed, e) in [
        ("BEFORE_COMMITMENT", false, Evidence::BeforeCommitment),
        ("FREE_WITHDRAWAL", false, Evidence::WithdrawBeforeCommitment),
        (
            "SECOND_OPPORTUNITY_WITHOUT_STAKE",
            false,
            Evidence::SecondOpportunityBeforeCommitment,
        ),
        ("WORK_COMPLETED", true, Evidence::WorkCompleted),
        ("MISSING_UNPROVEN", true, Evidence::MissingUnproven),
        ("GRACE_PENDING", true, Evidence::MissGracePending),
        ("APPEAL_PENDING", true, Evidence::MissAppealPending),
        ("APPEAL_ACCEPTED", true, Evidence::MissAppealAccepted),
        (
            "PROVEN_MISS_AFTER_GRACE_AND_APPEAL",
            true,
            Evidence::ProvenMissAfterGraceAndAppeal,
        ),
    ] {
        let a = settle(t, committed, e).ok_or("fixture rejected")?;
        settlements.push(json!({"status":name,"explicit_commitment":committed,"stake_model_reserved_sat":if committed{t.stake}else{0},
            "reward_paid_sat":a.reward_paid,"stake_returned_sat":a.stake_returned,
            "stake_forfeited_sat":a.stake_forfeited,"stake_locked_sat":a.stake_locked,
            "actual_payment":false}));
    }
    Ok(json!({
        "mode":"OFFLINE_HYPOTHETICAL_COMMITMENT_ECONOMICS",
        "row_count":rows.len(),
        "reward":"floor(floor(principal_sats/1000)/primary_jury_size), separate from other fees",
        "stake_policies_bps_of_individual_reward":[0,1000,10_000],
        "maximum_hypothetical_forfeit":"reserved stake only; limited to proven missed commitment after grace and appeal",
        "precommitment_policy":"no stake, free withdrawal and second opportunity, no penalty",
        "workflow_definition":"pre-agreed, observable receipt of assigned case/dossier; completion of documented review steps and an authenticated/vetted submission in review window. These are requirements, not implemented cryptographic verification.",
        "subjective_verdict_not_scored":true,
        "assumptions":["Reward and penalty occurrence hypothetical; incomplete unproven work earns no reward but loses no stake.",
            "Time cost is expected opportunity cost per committed attempt; excludes unmeasured onboarding, liquidity and transaction fees.",
            "All expected values are exact numerators over 100,000,000; no binary floating point.",
            "Probability grid is sensitivity only, not a measured distribution or safety guarantee.",
            "No penalty distribution, no real escrow, no CAPTCHA or signature verification."],
        "settlement_fixtures_50m_sats":{"individual_reward_sat":t.reward,"stake_sat":t.stake,"scenarios":settlements},
        "rows":rows
    }))
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("{}", serde_json::to_string_pretty(&report()?)?);
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    const T: Terms = Terms {
        reward: 1000,
        stake: 100,
    };
    #[test]
    fn precommitment_free_and_never_escrows() {
        for e in [
            Evidence::BeforeCommitment,
            Evidence::WithdrawBeforeCommitment,
            Evidence::SecondOpportunityBeforeCommitment,
        ] {
            assert_eq!(
                settle(T, false, e),
                Some(Accounting {
                    reward_paid: 0,
                    stake_returned: 0,
                    stake_forfeited: 0,
                    stake_locked: 0
                })
            );
            assert_eq!(settle(T, true, e), None);
        }
        assert_eq!(
            settle(T, false, Evidence::ProvenMissAfterGraceAndAppeal),
            None
        );
    }
    #[test]
    fn reward_only_valid_work_and_grace_appeal_guard() {
        assert_eq!(
            settle(T, true, Evidence::WorkCompleted),
            Some(Accounting {
                reward_paid: 1000,
                stake_returned: 100,
                stake_forfeited: 0,
                stake_locked: 0
            })
        );
        for e in [Evidence::MissingUnproven, Evidence::MissAppealAccepted] {
            assert_eq!(
                settle(T, true, e),
                Some(Accounting {
                    reward_paid: 0,
                    stake_returned: 100,
                    stake_forfeited: 0,
                    stake_locked: 0
                })
            );
        }
        for e in [Evidence::MissGracePending, Evidence::MissAppealPending] {
            assert_eq!(
                settle(T, true, e),
                Some(Accounting {
                    reward_paid: 0,
                    stake_returned: 0,
                    stake_forfeited: 0,
                    stake_locked: 100
                })
            );
        }
        assert_eq!(
            settle(T, true, Evidence::ProvenMissAfterGraceAndAppeal),
            Some(Accounting {
                reward_paid: 0,
                stake_returned: 0,
                stake_forfeited: 100,
                stake_locked: 0
            })
        );
    }
    #[test]
    fn exact_expected_values_and_breakeven() -> Result<(), Box<dyn std::error::Error>> {
        let e = expected(T, 9000, 5000, 500).ok_or("expected")?;
        assert_eq!(sat_text(e.reward_num), "900.00000000");
        assert_eq!(sat_text(e.penalty_num), "5.00000000");
        assert_eq!(sat_text(e.net_num), "395.00000000");
        assert_eq!(e.min_completion_bps, Some(5239));
        let min = e.min_completion_bps.ok_or("threshold")?;
        assert!(expected(T, min, 5000, 500).ok_or("min")?.net_num >= 0);
        assert!(expected(T, min - 1, 5000, 500).ok_or("previous")?.net_num < 0);
        Ok(())
    }
    #[test]
    fn invalid_bounds_and_no_breakeven() -> Result<(), Box<dyn std::error::Error>> {
        assert_eq!(expected(T, BPS + 1, 0, 0), None);
        assert_eq!(expected(T, 0, BPS + 1, 0), None);
        assert_eq!(
            expected(
                Terms {
                    reward: 100,
                    stake: 101
                },
                0,
                0,
                0
            ),
            None
        );
        assert_eq!(Terms::new(1, 0, Stake::Partial), None);
        assert_eq!(
            expected(T, BPS, BPS, 1001)
                .ok_or("valid")?
                .min_completion_bps,
            None
        );
        assert_eq!(
            expected(T, BPS, BPS, 1000)
                .ok_or("valid")?
                .min_completion_bps,
            Some(BPS)
        );
        assert_eq!(
            expected(T, 0, 0, 0).ok_or("valid")?.min_completion_bps,
            Some(0)
        );
        Ok(())
    }
    #[test]
    fn accounting_conserves_stake_in_all_post_commitment_states()
    -> Result<(), Box<dyn std::error::Error>> {
        for amount in AMOUNTS {
            for policy in [Stake::None, Stake::Partial, Stake::Total] {
                let t = Terms::new(amount, 7, policy).ok_or("terms")?;
                for e in [
                    Evidence::WorkCompleted,
                    Evidence::MissingUnproven,
                    Evidence::MissGracePending,
                    Evidence::MissAppealPending,
                    Evidence::MissAppealAccepted,
                    Evidence::ProvenMissAfterGraceAndAppeal,
                ] {
                    let a = settle(t, true, e).ok_or("settlement")?;
                    assert_eq!(
                        a.stake_returned + a.stake_forfeited + a.stake_locked,
                        t.stake
                    );
                    assert!(a.reward_paid <= t.reward);
                }
            }
        }
        Ok(())
    }
}
