//! Offline, synthetic fairness sensitivity. No real CAPTCHA, identities, votes or funds.
use serde_json::{Value, json};
const N: usize = 500;
const CASES: usize = 250;
const SEEDS: [u64; 4] = [20261224, 20261225, 20261226, 20261227];
const AMOUNTS: [u64; 3] = [10_000_000, 50_000_000, 100_000_000];
const COOLDOWN: usize = 144;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Policy {
    ForfeitCooldown,
    RefundCooldown,
    RefundOnly,
}
impl Policy {
    fn name(self) -> &'static str {
        match self {
            Self::ForfeitCooldown => "FORFEIT_AND_PAUSE",
            Self::RefundCooldown => "REFUND_AND_PAUSE",
            Self::RefundOnly => "REFUND_NO_PAUSE_BASELINE",
        }
    }
}
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    fn below(&mut self, n: usize) -> usize {
        assert!(n > 0);
        let n = n as u64;
        let threshold = n.wrapping_neg() % n;
        loop {
            let v = self.next();
            if v >= threshold {
                return (v % n) as usize;
            }
        }
    }
    fn shuffle<T>(&mut self, a: &mut [T]) {
        for i in (1..a.len()).rev() {
            a.swap(i, self.below(i + 1));
        }
    }
}
#[derive(Clone, Copy)]
struct Draws {
    enrollment: u8,
    first: [u8; 3],
    retry: [u8; 3],
    retry_choice: u8,
    vote: u8,
}
struct CaseInput {
    height: usize,
    amount: u64,
    parties: [usize; 2],
    human_opt_in: u8,
    bot_opt_in: u8,
    shuffled_roster: Vec<usize>,
    draws: Vec<Draws>,
}
struct Inputs {
    labels: [bool; N],
    cases: Vec<CaseInput>,
}
fn generate(seed: u64) -> Inputs {
    let mut rng = Rng(seed);
    let mut labels = [false; N];
    for label in labels.iter_mut().take(150) {
        *label = true;
    }
    rng.shuffle(&mut labels);
    let mut height = 0;
    let mut cases = Vec::with_capacity(CASES);
    for _ in 0..CASES {
        height += 1 + rng.below(6);
        let first = rng.below(N);
        let second = rng.below(N - 1);
        let parties = [first, if second >= first { second + 1 } else { second }];
        let amount = AMOUNTS[rng.below(3)];
        let human_opt_in = (25 + rng.below(76)) as u8;
        let bot_opt_in = if rng.below(100) < 35 {
            rng.below(51) as u8
        } else {
            0
        };
        let mut shuffled_roster = (0..N).collect::<Vec<_>>();
        rng.shuffle(&mut shuffled_roster);
        let draws = (0..N)
            .map(|_| Draws {
                enrollment: rng.below(100) as u8,
                first: std::array::from_fn(|_| rng.below(100) as u8),
                retry: std::array::from_fn(|_| rng.below(100) as u8),
                retry_choice: rng.below(100) as u8,
                vote: rng.below(100) as u8,
            })
            .collect();
        cases.push(CaseInput {
            height,
            amount,
            parties,
            human_opt_in,
            bot_opt_in,
            shuffled_roster,
            draws,
        });
    }
    Inputs { labels, cases }
}
#[derive(Default, Debug, PartialEq, Eq)]
struct Cohort {
    applicants: u64,
    first_failures: u64,
    withdrawals: u64,
    second_failures: u64,
    cooldown_case_exclusions: u64,
    losses_sat: u64,
    modeled_valid_voters: u64,
}
impl Cohort {
    fn json(&self) -> Value {
        json!({"applicant_cases":self.applicants,"first_failures":self.first_failures,
            "withdrawals":self.withdrawals,"second_failures":self.second_failures,
            "cooldown_candidate_case_exclusions":self.cooldown_case_exclusions,
            "lost_stake_sat":self.losses_sat,"modeled_valid_voters":self.modeled_valid_voters})
    }
}
#[derive(Default, Debug, PartialEq, Eq)]
struct ResultStats {
    cohorts: [Cohort; 2],
    roster_referrals: u64,
    vote_quorums: u64,
    no_vote_quorums: u64,
    zero_voters: u64,
    valid_votes: u64,
    reserved_sat: u64,
    refunded_sat: u64,
    penalty_pool_sat: u64,
}
impl ResultStats {
    fn json(&self) -> Value {
        json!({
            "human_label":self.cohorts[0].json(),"bot_label":self.cohorts[1].json(),
            "roster_referrals":self.roster_referrals,"modeled_vote_quorums":self.vote_quorums,
            "modeled_no_vote_quorums":self.no_vote_quorums,"zero_voter_cases":self.zero_voters,
            "modeled_valid_votes":self.valid_votes,"reserved_sat":self.reserved_sat,
            "refunded_sat":self.refunded_sat,"forfeited_sat":self.penalty_pool_sat,
            "stake_conserved":self.reserved_sat==self.refunded_sat+self.penalty_pool_sat,
            "truth_or_actual_funds_authorized":false
        })
    }
}
#[derive(Default, Clone, Copy)]
struct Applicant {
    first_failed: bool,
    forfeited: bool,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Check {
    Pass,
    Withdraw,
    SecondFailure,
}

/// Common pre-generated hypothetical challenge results; no actual challenge or bypass.
fn checkpoint(a: &mut Applicant, d: Draws, stage: usize, rate: u8, retry_rate: u8) -> Check {
    if d.first[stage] < rate {
        return Check::Pass;
    }
    if a.first_failed {
        return Check::SecondFailure;
    }
    a.first_failed = true;
    if d.retry_choice >= retry_rate {
        return Check::Withdraw;
    }
    if d.retry[stage] < rate {
        Check::Pass
    } else {
        Check::SecondFailure
    }
}

struct CaseContext<'a> {
    input: &'a CaseInput,
    labels: &'a [bool; N],
    human_pass: u8,
    policy: Policy,
    stake: u64,
    cooldown: &'a mut [usize; N],
    stats: &'a mut ResultStats,
    applicants: [Applicant; N],
}
impl CaseContext<'_> {
    fn stage(&mut self, index: usize, stage: usize) -> bool {
        let role = usize::from(self.labels[index]);
        let rate = if role == 0 {
            self.human_pass
        } else {
            [25, 35, 20][stage]
        };
        let retry_rate = if role == 0 { 50 } else { 80 };
        let a = &mut self.applicants[index];
        let was_failed = a.first_failed;
        let result = checkpoint(a, self.input.draws[index], stage, rate, retry_rate);
        let cohort = &mut self.stats.cohorts[role];
        if !was_failed && a.first_failed {
            cohort.first_failures += 1;
        }
        match result {
            Check::Pass => true,
            Check::Withdraw => {
                cohort.withdrawals += 1;
                false
            }
            Check::SecondFailure => {
                cohort.second_failures += 1;
                if self.policy != Policy::RefundOnly {
                    self.cooldown[index] = self.input.height + COOLDOWN;
                }
                if self.policy == Policy::ForfeitCooldown {
                    a.forfeited = true;
                    cohort.losses_sat += self.stake;
                    self.stats.penalty_pool_sat += self.stake;
                }
                false
            }
        }
    }
    fn run(&mut self) {
        let (panel, standby, quorum) = if self.input.amount == AMOUNTS[2] {
            (10, 6, 7)
        } else {
            (7, 5, 5)
        };
        let mut eligible = vec![];
        let mut reserved = vec![];
        for index in 0..N {
            if self.input.parties.contains(&index) {
                continue;
            }
            let role = usize::from(self.labels[index]);
            if self.cooldown[index] > self.input.height {
                self.stats.cohorts[role].cooldown_case_exclusions += 1;
                continue;
            }
            let opt_in = if role == 0 {
                self.input.human_opt_in
            } else {
                self.input.bot_opt_in
            };
            if self.input.draws[index].enrollment >= opt_in {
                continue;
            }
            self.stats.cohorts[role].applicants += 1;
            self.stats.reserved_sat += self.stake;
            reserved.push(index);
            if self.stage(index, 0) && self.stage(index, 1) {
                eligible.push(index);
            }
        }
        let mut voters = vec![];
        if eligible.len() < panel + standby {
            self.stats.roster_referrals += 1;
        } else {
            // Same pre-generated order for all policies; freeze before panel selection.
            let mut in_roster = [false; N];
            for index in eligible {
                in_roster[index] = true;
            }
            let draw = self
                .input
                .shuffled_roster
                .iter()
                .copied()
                .filter(|&i| in_roster[i])
                .take(panel + standby)
                .collect::<Vec<_>>();
            let mut backups = draw[panel..].iter().copied();
            for nominee in draw[..panel].iter().copied() {
                let ready = if self.stage(nominee, 2) {
                    Some(nominee)
                } else {
                    backups.by_ref().find(|&j| self.stage(j, 2))
                };
                if let Some(index) = ready
                    && self.input.draws[index].vote < 95
                {
                    voters.push(index);
                    self.stats.cohorts[usize::from(self.labels[index])].modeled_valid_voters += 1;
                }
            }
        }
        self.stats.valid_votes += voters.len() as u64;
        if voters.len() >= quorum {
            self.stats.vote_quorums += 1;
        } else {
            self.stats.no_vote_quorums += 1;
        }
        if voters.is_empty() {
            self.stats.zero_voters += 1;
        }
        for index in reserved {
            if !self.applicants[index].forfeited {
                self.stats.refunded_sat += self.stake;
            }
        }
    }
}
fn compare(inputs: &Inputs, human_pass: u8, policy: Policy) -> ResultStats {
    let mut cooldown = [0; N];
    let mut stats = ResultStats::default();
    for input in &inputs.cases {
        let panel = if input.amount == AMOUNTS[2] { 10 } else { 7 };
        let stake = (input.amount / 1000 / panel / 10).max(1);
        let mut context = CaseContext {
            input,
            labels: &inputs.labels,
            human_pass,
            policy,
            stake,
            cooldown: &mut cooldown,
            stats: &mut stats,
            applicants: [Applicant::default(); N],
        };
        context.run();
    }
    assert_eq!(
        stats.reserved_sat,
        stats.refunded_sat + stats.penalty_pool_sat
    );
    stats
}
fn report() -> Value {
    let mut rows = vec![];
    for seed in SEEDS {
        let inputs = generate(seed);
        for pass in [99, 95, 90] {
            for policy in [
                Policy::ForfeitCooldown,
                Policy::RefundCooldown,
                Policy::RefundOnly,
            ] {
                rows.push(
                    json!({"seed":seed,"common_inputs_id":format!("seed-{seed}"),
                    "human_pass_per_attempt_percent":pass,"policy":policy.name(),
                    "results":compare(&inputs,pass,policy).json()}),
                );
            }
        }
    }
    json!({"mode":"OFFLINE_SYNTHETIC_COMMON_INPUT_FAIRNESS_SENSITIVITY",
        "seed_count":SEEDS.len(),"cases_per_policy_seed_parameter":CASES,
        "stable_fixture_population_labels":{"human":350,"bot":150},
        "assumptions":{
            "pass_rates_human_sensitivity_percent":[99,95,90],
            "pass_rates_bot_label_fixed_illustrative_percent":[25,35,20],
            "retry_choice_human_bot_illustrative_percent":[50,80],
            "modeled_valid_vote_event_percent":95,"cooldown_logical_blocks":144,
            "principal_sat":AMOUNTS,"buyer_seller_excluded":true,
            "jury_primary_standby_quorum":[[7,5,5],[10,6,7]],
            "common_inputs":"all candidate draws, roles, case order, amount, opt-in and priority permutations generated once per seed, reused without alteration across policies and rates",
            "stake":"max(1,floor(principal/1000/primary_jury_size/10))",
            "no_real_challenge_or_payment":true,
            "no_signed_vote_or_verdict":true,
            "penalty_pool_redistribution_not_modeled_in_this_comparison":true
        },
        "rows":rows,
        "limits":["Conditional hypothetical outcomes only; one seed is one sequential trajectory.",
            "Parameter grid is sensitivity, not calibration or an empirical population sample.",
            "Forfeiture/refund+pause identical eligibility by construction; differing losses are monetary policy effects under common inputs.",
            "Refund/no-pause baseline is not a security recommendation.",
            "No verdict, truth, network, actual identity or real challenge."]
    })
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("{}", serde_json::to_string_pretty(&report())?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn common_inputs_identical_access_under_two_pause_policies() {
        let input = generate(SEEDS[0]);
        let a = compare(&input, 95, Policy::ForfeitCooldown);
        let b = compare(&input, 95, Policy::RefundCooldown);
        assert!(a.cohorts[0].losses_sat > 0);
        assert_eq!(b.cohorts[0].losses_sat, 0);
        assert_eq!(a.reserved_sat, b.reserved_sat);
        assert_eq!(a.vote_quorums, b.vote_quorums);
        assert_eq!(a.no_vote_quorums, b.no_vote_quorums);
        assert_eq!(a.valid_votes, b.valid_votes);
        assert_eq!(a.cohorts[0].second_failures, b.cohorts[0].second_failures);
        assert_eq!(
            a.cohorts[0].cooldown_case_exclusions,
            b.cohorts[0].cooldown_case_exclusions
        );
        assert_eq!(b.penalty_pool_sat, 0);
        assert_eq!(b.refunded_sat, b.reserved_sat);
    }
    #[test]
    fn no_vote_and_no_quorum_are_not_verdicts() {
        let mut input = generate(SEEDS[1]);
        input.cases.truncate(1);
        for d in &mut input.cases[0].draws {
            d.vote = 100;
        }
        let result = compare(&input, 100, Policy::RefundCooldown);
        assert_eq!(result.zero_voters, 1);
        assert_eq!(result.no_vote_quorums, 1);
        assert_eq!(result.vote_quorums, 0);
        assert_eq!(result.penalty_pool_sat, 0);
        assert_eq!(result.refunded_sat, result.reserved_sat);
    }
    #[test]
    fn first_failure_can_withdraw_or_retry_second_failure_detected() {
        let mut a = Applicant::default();
        let mut d = Draws {
            enrollment: 0,
            first: [99; 3],
            retry: [99; 3],
            retry_choice: 99,
            vote: 0,
        };
        assert_eq!(checkpoint(&mut a, d, 0, 95, 50), Check::Withdraw);
        d.retry_choice = 0;
        let mut b = Applicant::default();
        assert_eq!(checkpoint(&mut b, d, 0, 95, 50), Check::SecondFailure);
        let mut c = Applicant::default();
        d.retry[0] = 0;
        assert_eq!(checkpoint(&mut c, d, 0, 95, 50), Check::Pass);
        assert_eq!(checkpoint(&mut c, d, 1, 95, 50), Check::SecondFailure);
    }
    #[test]
    fn reproducibility_and_zero_loss_baseline() {
        let a = generate(SEEDS[0]);
        let b = generate(SEEDS[0]);
        let ra = compare(&a, 90, Policy::RefundOnly);
        let rb = compare(&b, 90, Policy::RefundOnly);
        assert_eq!(ra, rb);
        assert_eq!(ra.cohorts[0].losses_sat, 0);
        assert_eq!(ra.cohorts[0].cooldown_case_exclusions, 0);
        assert_eq!(ra.cohorts[1].cooldown_case_exclusions, 0);
    }
}
