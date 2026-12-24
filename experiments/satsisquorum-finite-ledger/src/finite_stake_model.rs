//! Finite synthetic ledger replay. Fixed existing case outcomes, never actual identity,
//! payments, CAPTCHA, human study, or candidate reselection.
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
const N: usize = 500;
type R<T> = Result<T, Box<dyn Error>>;
#[derive(Clone, Debug, PartialEq, Eq)]
struct Ledger {
    available: Vec<u64>,
    reserved: BTreeMap<(u64, usize), u64>,
    settled: BTreeSet<(u64, usize)>,
    neutral_pool: u64,
    initial: u64,
}
impl Ledger {
    fn new(available: Vec<u64>) -> Self {
        let initial = available.iter().sum();
        Self {
            available,
            reserved: BTreeMap::new(),
            settled: BTreeSet::new(),
            neutral_pool: 0,
            initial,
        }
    }
    fn total(&self) -> u64 {
        self.available.iter().sum::<u64>() + self.reserved.values().sum::<u64>() + self.neutral_pool
    }
    fn reserve(&mut self, case: u64, i: usize, stake: u64) -> R<bool> {
        if i >= N
            || stake == 0
            || self.reserved.contains_key(&(case, i))
            || self.settled.contains(&(case, i))
        {
            return Err("invalid or duplicate reservation".into());
        }
        if self.available[i] < stake {
            return Ok(false);
        }
        self.available[i] -= stake;
        self.reserved.insert((case, i), stake);
        Ok(true)
    }
    fn finish(&mut self, case: u64, i: usize, rate: u64, failed: bool) -> R<u64> {
        if ![0, 25, 50, 100].contains(&rate) {
            return Err("invalid rate".into());
        }
        let amount = self
            .reserved
            .remove(&(case, i))
            .ok_or("missing or already settled reservation")?;
        let forfeited = if failed { amount * rate / 100 } else { 0 };
        self.available[i] += amount - forfeited;
        self.neutral_pool += forfeited;
        self.settled.insert((case, i));
        Ok(forfeited)
    }
    fn distribute(&mut self, plan: &[(usize, u64)]) -> R<u64> {
        if plan.iter().any(|(i, _)| *i >= N)
            || plan.iter().map(|(i, _)| *i).collect::<BTreeSet<_>>().len() != plan.len()
        {
            return Err("invalid distribution".into());
        }
        let total = plan
            .iter()
            .try_fold(0_u64, |a, (_, v)| a.checked_add(*v))
            .ok_or("distribution overflow")?;
        if total > self.neutral_pool {
            return Err("insufficient pool".into());
        }
        for &(i, v) in plan {
            self.available[i] += v;
        }
        self.neutral_pool -= total;
        Ok(total)
    }
}
#[derive(Clone, Debug)]
struct Fixture {
    case: u64,
    stake: u64,
    volunteers: BTreeSet<usize>,
    failed: BTreeSet<usize>,
    voters: BTreeSet<usize>,
    quorum: usize,
}
fn u(v: &Value) -> R<u64> {
    v.as_u64().ok_or_else(|| "missing unsigned value".into())
}
fn ix(v: &Value) -> R<usize> {
    let i = usize::try_from(u(v)?)?;
    if i >= N {
        return Err("invalid actor".into());
    }
    Ok(i)
}
fn arr(v: &Value) -> R<&Vec<Value>> {
    v.as_array().ok_or_else(|| "missing array".into())
}
fn label(labels: &mut BTreeMap<usize, bool>, i: usize, bot: bool) -> R<()> {
    if labels.get(&i).is_some_and(|p| *p != bot) {
        return Err("inconsistent fixture labels".into());
    }
    labels.insert(i, bot);
    Ok(())
}
fn fixtures(source: &Value) -> R<(Vec<Fixture>, BTreeMap<usize, bool>)> {
    let mut out = Vec::new();
    let mut labels = BTreeMap::new();
    for c in arr(&source["cases"])? {
        let l = &c["hypothetical_stake_ledger"];
        let mut volunteers = BTreeSet::new();
        let mut failed = BTreeSet::new();
        let mut voters = BTreeSet::new();
        for i in arr(&c["frozen_eligible_indices"])? {
            volunteers.insert(ix(i)?);
        }
        for e in arr(&l["events"])? {
            let i = ix(&e["index"])?;
            volunteers.insert(i);
            if e["action"] == "SECOND_FAILURE_FORFEIT_HYPOTHETICAL_POOL" {
                failed.insert(i);
            }
        }
        for e in arr(&c["cooldown_starts"])? {
            label(
                &mut labels,
                ix(&e["index"])?,
                e["model_bot_label"]
                    .as_bool()
                    .ok_or("missing failure label")?,
            )?;
        }
        for e in arr(&c["ready_to_vote_fixture_panel"])? {
            label(
                &mut labels,
                ix(&e["fixture_index"])?,
                e["model_role"] == "BOT_LABEL",
            )?;
        }
        for e in arr(&c["penalty_pool_distribution"]["recipients"])? {
            voters.insert(ix(&e["fixture_index"])?);
        }
        let stake = u(&l["stake_per_applicant_sat"])?;
        if volunteers.len() as u64 != u(&c["volunteer_count"])?
            || failed.len() as u64 * stake != u(&l["modeled_total_forfeited_to_penalty_pool_sat"])?
            || !failed.is_subset(&volunteers)
            || !voters.is_subset(&volunteers)
            || !failed.is_disjoint(&voters)
        {
            return Err("fixture mismatch".into());
        }
        out.push(Fixture {
            case: u(&c["synthetic_case"])?,
            stake,
            volunteers,
            failed,
            voters,
            quorum: usize::try_from(u(&c["quorum_required"])?)?,
        });
    }
    for c in &out {
        if c.failed
            .iter()
            .chain(&c.voters)
            .any(|i| !labels.contains_key(i))
        {
            return Err("unclassified penalty or voter".into());
        }
    }
    Ok((out, labels))
}
#[derive(Clone, Copy, Debug)]
enum Policy {
    Neutral,
    Voters,
    Refund,
}
impl Policy {
    fn name(self) -> &'static str {
        match self {
            Self::Neutral => "NEUTRAL_HOLD",
            Self::Voters => "VOTER_REDISTRIBUTION",
            Self::Refund => "REFUND_ORIGIN",
        }
    }
}
fn replay(
    cases: &[Fixture],
    labels: &BTreeMap<usize, bool>,
    profile: &str,
    initial: Vec<u64>,
    rate: u64,
    policy: Policy,
) -> R<Value> {
    let mut ledger = Ledger::new(initial.clone());
    let mut denied = 0;
    let mut denied_actors = BTreeSet::new();
    let mut locked = 0;
    let mut forfeits = [0_u64; 2];
    let mut paid = [0_u64; 2];
    let mut failed_count = [0_u64; 2];
    let mut quorum_before = 0;
    let mut quorum_after = 0;
    let mut max_slot = 0;
    let mut residue = 0;
    let mut applicant_attempts = 0;
    for c in cases {
        let mut admitted = BTreeSet::new();
        let mut confiscated = Vec::new();
        for &i in &c.volunteers {
            applicant_attempts += 1;
            if ledger.reserve(c.case, i, c.stake)? {
                admitted.insert(i);
                locked += c.stake;
            } else {
                denied += 1;
                denied_actors.insert(i);
            }
        }
        max_slot = max_slot.max(ledger.reserved.values().sum::<u64>());
        let voters = c
            .voters
            .intersection(&admitted)
            .copied()
            .collect::<Vec<_>>();
        quorum_before += usize::from(c.voters.len() >= c.quorum);
        quorum_after += usize::from(voters.len() >= c.quorum);
        for i in admitted {
            let failed = c.failed.contains(&i);
            let loss = ledger.finish(c.case, i, rate, failed)?;
            if failed {
                let role = usize::from(*labels.get(&i).ok_or("missing failed label")?);
                failed_count[role] += 1;
                forfeits[role] += loss;
                confiscated.push((i, loss));
            }
        }
        let collected = confiscated.iter().map(|(_, v)| v).sum::<u64>();
        let distributions = match policy {
            Policy::Neutral => vec![],
            Policy::Refund => confiscated,
            Policy::Voters => {
                let share = if voters.is_empty() {
                    0
                } else {
                    collected / voters.len() as u64
                };
                voters.iter().map(|&i| (i, share)).collect()
            }
        };
        for &(i, v) in &distributions {
            let role = usize::from(*labels.get(&i).ok_or("missing payout label")?);
            paid[role] += v;
        }
        residue += collected - ledger.distribute(&distributions)?;
        if ledger.total() != ledger.initial || !ledger.reserved.is_empty() {
            return Err("case invariant failed".into());
        }
    }
    let human_gross_loss = forfeits[0];
    let human_net_loss = i64::try_from(forfeits[0])? - i64::try_from(paid[0])?;
    let individual_human_net_losers = labels
        .iter()
        .filter(|(i, bot)| !**bot && ledger.available[**i] < initial[**i])
        .count();
    let worst_human_loss = labels
        .iter()
        .filter(|(_, bot)| !**bot)
        .map(|(i, _)| initial[*i].saturating_sub(ledger.available[*i]))
        .max()
        .unwrap_or(0);
    Ok(
        json!({"profile":profile,"penalty_pct":rate,"destination":policy.name(),"initial_sats":ledger.initial,"final_available_sats":ledger.available.iter().sum::<u64>(),"final_neutral_pool_sats":ledger.neutral_pool,
 "all_sats_conserved":ledger.total()==ledger.initial,"all_reservations_cleared":ledger.reserved.is_empty(),"applicant_attempts":applicant_attempts,"balance_denials":denied,"distinct_denied_actors":denied_actors.len(),"cumulative_reserved_sats":locked,"peak_case_reserved_sats":max_slot,
 "human_label_second_failure_admitted":failed_count[0],"bot_label_second_failure_admitted":failed_count[1],"human_label_gross_forfeits_sats":human_gross_loss,"bot_label_gross_forfeits_sats":forfeits[1],"human_label_penalty_receipts_sats":paid[0],"bot_label_penalty_receipts_sats":paid[1],"human_label_net_loss_sats":human_net_loss,"individual_human_label_net_losers":individual_human_net_losers,"worst_human_label_net_loss_sats":worst_human_loss,"neutral_residue_sats":residue,"fixture_quorum_before_balance_filter":quorum_before,"fixture_quorum_after_balance_filter":quorum_after}),
    )
}
pub fn run(source: &Value) -> R<Value> {
    let (cases, labels) = fixtures(source)?;
    let profiles = [
        ("uniform_low", vec![1000; N]),
        (
            "heterogeneous_stress",
            (0..N).map(|i| 100 + (i % 100) as u64 * 100).collect(),
        ),
        ("modeled_channel_side_5m", vec![5_000_000; N]),
    ];
    let mut comparisons = Vec::new();
    for (name, balances) in profiles {
        for rate in [0, 25, 50, 100] {
            for p in [Policy::Neutral, Policy::Voters, Policy::Refund] {
                comparisons.push(replay(&cases, &labels, name, balances.clone(), rate, p)?);
            }
        }
    }
    Ok(
        json!({"status":"PASS_FINITE_LEDGER_FIXED_TRACE_REPLAY_ONLY","cases":cases.len(),"actors":N,"known_labels_for_penalty_or_voter":labels.len(),"comparisons":comparisons,
 "limits":["This is deterministic replay of existing synthetic attendance labels and case traces, not new selection or behavior after balance denials.","Volunteer set reconstructed from frozen eligible indices plus explicit failure/withdrawal events; exact recorded counts and forfeiture totals checked per case.","Synthetic sat balances are dedicated stake budgets, not actual wallet or LN balances. 5m profile is modeled one channel side; actual liquidity untouched.","No base voter compensation, actual penalties, carrier evidence, human reliability, or empirical bot behavior. Net loss is penalty-only.","Neutral funds remain held in accounting, no operator commission or appropriation. Refund origin returns all nominal confiscation at case end; it is economically equivalent to zero penalty for sequential traces.","One case held at a time; overlapping reservation affordability and duplicate settlement tested separately, not 250-case concurrency.","No actual CAPTCHA, public relay, external traffic or financial action."]}),
    )
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_overcommit_and_no_double_refund() -> R<()> {
        let mut l = Ledger::new(vec![1000; N]);
        assert!(l.reserve(1, 0, 800)?);
        assert!(!l.reserve(2, 0, 300)?);
        assert!(l.reserve(2, 0, 200)?);
        assert!(l.reserve(2, 0, 200).is_err());
        assert_eq!(l.finish(1, 0, 25, true)?, 200);
        assert!(l.finish(1, 0, 25, true).is_err());
        assert_eq!(l.finish(2, 0, 100, false)?, 0);
        assert_eq!(l.available[0], 800);
        assert_eq!(l.total(), l.initial);
        Ok(())
    }
    #[test]
    fn refund_pool_and_duplicate_distribution() -> R<()> {
        let mut l = Ledger::new(vec![1000; N]);
        l.reserve(1, 0, 500)?;
        assert_eq!(l.finish(1, 0, 50, true)?, 250);
        let before = l.clone();
        assert!(l.distribute(&[(1, 100), (1, 100)]).is_err());
        assert_eq!(l, before);
        assert_eq!(l.distribute(&[(0, 250)])?, 250);
        assert_eq!(l.available[0], 1000);
        assert_eq!(l.total(), l.initial);
        Ok(())
    }
    #[test]
    fn no_pool_overdraw() -> R<()> {
        let mut l = Ledger::new(vec![1000; N]);
        let before = l.clone();
        assert!(l.distribute(&[(1, 1)]).is_err());
        assert_eq!(l, before);
        Ok(())
    }
    #[test]
    fn small_fixture_replay() -> R<()> {
        let cases = [
            Fixture {
                case: 1,
                stake: 800,
                volunteers: BTreeSet::from([0, 1]),
                failed: BTreeSet::from([0]),
                voters: BTreeSet::from([1]),
                quorum: 1,
            },
            Fixture {
                case: 2,
                stake: 800,
                volunteers: BTreeSet::from([0, 1]),
                failed: BTreeSet::from([0]),
                voters: BTreeSet::from([1]),
                quorum: 1,
            },
        ];
        let labels = BTreeMap::from([(0, false), (1, false)]);
        let r = replay(
            &cases,
            &labels,
            "small",
            vec![1000; N],
            100,
            Policy::Neutral,
        )?;
        assert_eq!(r["balance_denials"], 1);
        assert_eq!(r["human_label_net_loss_sats"], 800);
        assert_eq!(r["all_sats_conserved"], true);
        Ok(())
    }
}
