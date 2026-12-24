//! Reproducible, offline hypothesis model. No real CAPTCHA, account, identity, network,
//! actual bot or arbitration result. Each case is independent (no shared slot capacity).
use serde_json::{Value, json};
use std::collections::BTreeSet;

const SEED: u64 = 0x5361_7473_3235_3021;
const CASES: usize = 250;
const ACTORS: usize = 500;
const AMOUNTS: [u64; 3] = [10_000_000, 50_000_000, 100_000_000];

/// SplitMix64 non-cryptographic deterministic fixture generator. Full-width words;
/// rejection sampling avoids modulo bias for uniform words. Not production randomness.
struct FixtureRng(u64);
impl FixtureRng {
    fn next_word(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    fn below(&mut self, bound: usize) -> usize {
        assert!(bound > 0);
        let bound = bound as u64;
        let threshold = bound.wrapping_neg() % bound;
        loop {
            let word = self.next_word();
            if word >= threshold {
                return (word % bound) as usize;
            }
        }
    }
    fn percent(&mut self, probability: usize) -> bool {
        self.below(100) < probability
    }
    fn shuffle<T>(&mut self, values: &mut [T]) {
        for i in (1..values.len()).rev() {
            values.swap(i, self.below(i + 1));
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Actor {
    index: usize,
    /// Synthetic latent label, not a result of any checkpoint.
    bot: bool,
}
impl Actor {
    fn trace(self) -> Value {
        json!({"fixture_index":self.index,"model_role":if self.bot {"BOT_LABEL"} else {"HUMAN_LABEL"}})
    }
}
#[derive(Default, Debug)]
struct Stage {
    input_human: usize,
    input_bot: usize,
    pass_human: usize,
    pass_bot: usize,
}
impl Stage {
    fn record(&mut self, actor: Actor, pass: bool) {
        if actor.bot {
            self.input_bot += 1;
            self.pass_bot += usize::from(pass);
        } else {
            self.input_human += 1;
            self.pass_human += usize::from(pass);
        }
    }
    fn trace(&self) -> Value {
        json!({
            "human_label_input":self.input_human, "bot_label_input":self.input_bot,
            "human_label_pass":self.pass_human,"bot_label_pass":self.pass_bot,
            "human_label_reject":self.input_human-self.pass_human,
            "bot_label_reject":self.input_bot-self.pass_bot
        })
    }
}

const COOLDOWN_BLOCKS: usize = 144;
struct Population {
    labels: [bool; ACTORS],
    until: [usize; ACTORS],
    height: usize,
    started: Vec<Value>,
}
impl Population {
    fn new(rng: &mut FixtureRng) -> Self {
        let mut labels = [false; ACTORS];
        for label in labels.iter_mut().take(150) {
            *label = true;
        }
        rng.shuffle(&mut labels);
        Self {
            labels,
            until: [0; ACTORS],
            height: 0,
            started: Vec::new(),
        }
    }
    fn eligible(&self, index: usize) -> bool {
        self.until[index] <= self.height
    }
    fn advance(&mut self, blocks: usize) -> Vec<Value> {
        self.height += blocks;
        self.started.clear();
        let mut reentries = Vec::new();
        for index in 0..ACTORS {
            if self.until[index] != 0 && self.eligible(index) {
                reentries.push(json!({"index":index,"model_bot_label":self.labels[index],"expiry":self.until[index]}));
                self.until[index] = 0;
            }
        }
        reentries
    }
    fn fail(&mut self, actor: Actor, checkpoint: &str) {
        assert!(self.eligible(actor.index));
        self.until[actor.index] = self.height + COOLDOWN_BLOCKS;
        self.started.push(json!({"index":actor.index,"model_bot_label":actor.bot,
            "checkpoint":checkpoint,"from_block":self.height,"until_block_exclusive":self.until[actor.index]}));
    }
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum StakeState {
    None,
    Reserved,
    Refunded,
    Forfeited,
}
struct Ledger {
    stake: u64,
    states: [StakeState; ACTORS],
    first_failed: [bool; ACTORS],
    first_failures: [usize; 2],
    withdrawals: [usize; 2],
    second_failures: [usize; 2],
    reserved: u64,
    refunds: u64,
    forfeits: u64,
    events: Vec<Value>,
}
impl Ledger {
    fn new(stake: u64, volunteers: &[Actor]) -> Self {
        let mut states = [StakeState::None; ACTORS];
        for actor in volunteers {
            states[actor.index] = StakeState::Reserved;
        }
        Self {
            stake,
            states,
            first_failed: [false; ACTORS],
            first_failures: [0; 2],
            withdrawals: [0; 2],
            second_failures: [0; 2],
            reserved: stake * volunteers.len() as u64,
            refunds: 0,
            forfeits: 0,
            events: vec![],
        }
    }
    fn first_failure(&mut self, actor: Actor, checkpoint: &str) {
        assert!(
            self.states[actor.index] == StakeState::Reserved && !self.first_failed[actor.index]
        );
        self.first_failed[actor.index] = true;
        self.first_failures[usize::from(actor.bot)] += 1;
        self.events
            .push(json!({"index":actor.index,"action":"FIRST_FAILURE","checkpoint":checkpoint}));
    }
    fn withdraw(&mut self, actor: Actor, checkpoint: &str) {
        assert!(self.states[actor.index] == StakeState::Reserved && self.first_failed[actor.index]);
        self.states[actor.index] = StakeState::Refunded;
        self.refunds += self.stake;
        self.withdrawals[usize::from(actor.bot)] += 1;
        self.events.push(json!({"index":actor.index,"action":"WITHDRAW_REFUND","sats":self.stake,"checkpoint":checkpoint}));
    }
    fn forfeit(&mut self, actor: Actor, checkpoint: &str, pop: &mut Population) {
        assert!(self.states[actor.index] == StakeState::Reserved && self.first_failed[actor.index]);
        self.states[actor.index] = StakeState::Forfeited;
        self.forfeits += self.stake;
        self.second_failures[usize::from(actor.bot)] += 1;
        pop.fail(actor, checkpoint);
        self.events.push(json!({"index":actor.index,"action":"SECOND_FAILURE_FORFEIT_HYPOTHETICAL_POOL","sats":self.stake,"checkpoint":checkpoint}));
    }
    fn finish(&mut self) {
        for state in &mut self.states {
            if *state == StakeState::Reserved {
                *state = StakeState::Refunded;
                self.refunds += self.stake;
            }
        }
        assert_eq!(self.reserved, self.refunds + self.forfeits);
    }
    fn trace(&self) -> Value {
        json!({"stake_per_applicant_sat":self.stake,"modeled_total_reserved_sat":self.reserved,
            "modeled_total_released_sat":self.refunds,"modeled_total_forfeited_to_penalty_pool_sat":self.forfeits,
            "modeled_principal_conserved":self.reserved==self.refunds+self.forfeits,
            "first_failures_human":self.first_failures[0],"first_failures_bot":self.first_failures[1],
            "withdrawals_human":self.withdrawals[0],"withdrawals_bot":self.withdrawals[1],
            "second_failures_human":self.second_failures[0],"second_failures_bot":self.second_failures[1],
            "events":self.events,"actual_lightning_transfer":false})
    }
}
/// Illustrative Bernoulli draws only; no real CAPTCHA mechanism, classifier or bypass.
fn pass_stage(
    actor: Actor,
    rates: [usize; 2],
    rng: &mut FixtureRng,
    stage: &mut Stage,
    population: &mut Population,
    checkpoint: &str,
    ledger: &mut Ledger,
) -> bool {
    let pass = rng.percent(rates[usize::from(actor.bot)]);
    stage.record(actor, pass);
    if pass {
        return true;
    }
    if ledger.first_failed[actor.index] {
        ledger.forfeit(actor, checkpoint, population);
        return false;
    }
    ledger.first_failure(actor, checkpoint);
    if !rng.percent([50, 80][usize::from(actor.bot)]) {
        ledger.withdraw(actor, checkpoint);
        return false;
    }
    let retry_pass = rng.percent(rates[usize::from(actor.bot)]);
    stage.record(actor, retry_pass);
    if !retry_pass {
        ledger.forfeit(actor, checkpoint, population);
    }
    retry_pass
}

/// Exact integer distribution, independent of any verdict or majority.
fn split_penalty(pool: u64, voters: usize) -> (u64, u64, u64) {
    if voters == 0 {
        return (0, 0, pool);
    }
    let per = pool / voters as u64;
    let distributed = per * voters as u64;
    (per, distributed, pool - distributed)
}

struct CaseResult {
    trace: Value,
    full_panel: bool,
    quorum_available: bool,
    bots_on_panel: usize,
    bots_can_reach_quorum: bool,
    stage_counts: [Stage; 3],
}

fn case_model(rng: &mut FixtureRng, case: usize, population: &mut Population) -> CaseResult {
    let advanced = 1 + rng.below(6);
    let reentries = population.advance(advanced);
    let amount = AMOUNTS[rng.below(AMOUNTS.len())];
    let (panel_size, standby_size, quorum) = if amount == AMOUNTS[2] {
        (10, 6, 7)
    } else {
        (7, 5, 5)
    };
    let buyer = rng.below(ACTORS);
    let seller_slot = rng.below(ACTORS - 1);
    let seller = if seller_slot >= buyer {
        seller_slot + 1
    } else {
        seller_slot
    };
    let candidates: Vec<Actor> = (0..ACTORS)
        .filter(|&n| n != buyer && n != seller)
        .map(|index| Actor {
            index,
            bot: population.labels[index],
        })
        .collect();
    let active_exclusions: Vec<_> = candidates
        .iter()
        .filter(|a| !population.eligible(a.index))
        .map(
            |a| json!({"index":a.index,"model_bot_label":a.bot,"expiry":population.until[a.index]}),
        )
        .collect();
    let mut humans: Vec<_> = candidates
        .iter()
        .copied()
        .filter(|a| !a.bot && population.eligible(a.index))
        .collect();
    let mut bots: Vec<_> = candidates
        .iter()
        .copied()
        .filter(|a| a.bot && population.eligible(a.index))
        .collect();
    let bot_activity = rng.percent(35);
    let bot_percent = if bot_activity { rng.below(51) } else { 0 };
    let bot_count = bots.len() * bot_percent / 100;
    let volunteer_percent = 25 + rng.below(76);
    let human_count = humans.len() * volunteer_percent / 100;
    rng.shuffle(&mut humans);
    rng.shuffle(&mut bots);
    let mut volunteers = humans[..human_count].to_vec();
    volunteers.extend_from_slice(&bots[..bot_count]);
    rng.shuffle(&mut volunteers);
    let volunteer_count = volunteers.len();
    let stake = (amount / 1000 / panel_size as u64 / 10).max(1);
    let mut ledger = Ledger::new(stake, &volunteers);
    let mut stages: [Stage; 3] = std::array::from_fn(|_| Stage::default());
    let enrolled: Vec<_> = volunteers
        .iter()
        .copied()
        .filter(|a| {
            pass_stage(
                *a,
                [95, 25],
                rng,
                &mut stages[0],
                population,
                "ENROLLMENT",
                &mut ledger,
            )
        })
        .collect();
    let mut frozen: Vec<_> = enrolled
        .into_iter()
        .filter(|a| {
            pass_stage(
                *a,
                [93, 35],
                rng,
                &mut stages[1],
                population,
                "CHECK_IN",
                &mut ledger,
            )
        })
        .collect();
    frozen.sort_by_key(|a| a.index);
    let frozen_indices: Vec<_> = frozen.iter().map(|a| a.index).collect();
    let eligible_bot_count = frozen.iter().filter(|a| a.bot).count();
    let full_panel = frozen.len() >= panel_size + standby_size;
    let mut primary = vec![];
    let mut standby = vec![];
    let mut final_panel = vec![];
    let mut replacements = vec![];
    let mut failed_prevote = vec![];
    let mut missing = panel_size;
    if full_panel {
        let mut lottery_order = frozen.clone();
        rng.shuffle(&mut lottery_order);
        primary.extend_from_slice(&lottery_order[..panel_size]);
        standby.extend_from_slice(&lottery_order[panel_size..panel_size + standby_size]);
        let mut backup = standby.iter().copied();
        for nominee in primary.iter().copied() {
            if pass_stage(
                nominee,
                [97, 20],
                rng,
                &mut stages[2],
                population,
                "PRE_VOTE",
                &mut ledger,
            ) {
                final_panel.push(nominee);
            } else {
                failed_prevote.push(nominee.trace());
                for replacement in backup.by_ref() {
                    if pass_stage(
                        replacement,
                        [97, 20],
                        rng,
                        &mut stages[2],
                        population,
                        "PRE_VOTE",
                        &mut ledger,
                    ) {
                        replacements
                            .push(json!({"primary":nominee.index,"replacement":replacement.index}));
                        final_panel.push(replacement);
                        break;
                    }
                    failed_prevote.push(replacement.trace());
                }
            }
        }
        missing -= final_panel.len();
    }
    ledger.finish();
    // A separate synthetic participation event, not an actual verified vote/signature.
    // We model no verdict, so no majority/minority outcomes affect eligibility.
    let modeled_valid_votes: Vec<_> = final_panel
        .iter()
        .copied()
        .filter(|_| rng.percent(95))
        .collect();
    let (pool_per_voter, pool_distributed, pool_residue) =
        split_penalty(ledger.forfeits, modeled_valid_votes.len());
    let pool_recipients: Vec<_> = modeled_valid_votes
        .iter()
        .map(|a| {
            json!({
                "fixture_index":a.index,"equal_share_sat":pool_per_voter
            })
        })
        .collect();

    let quorum_available = full_panel && final_panel.len() >= quorum;
    let bots_on_panel = final_panel.iter().filter(|a| a.bot).count();
    let bots_can_reach_quorum = full_panel && bots_on_panel >= quorum;
    let all_unique: BTreeSet<_> = primary.iter().chain(&standby).map(|a| a.index).collect();
    let mut trace = json!({
           "synthetic_case":case,"principal_sat":amount,"buyer_index":buyer,"seller_index":seller,
           "excluded_party_count":2,"candidates":candidates.len(),
           "bot_activity_draw":bot_activity,"bot_opt_in_percent_draw":bot_percent,"bot_volunteer_count":bot_count,
    "logical_height":population.height,"advanced_blocks":advanced,"cooldown_active_exclusions":active_exclusions,
    "cooldown_reentries":reentries,"cooldown_starts":population.started,
    "human_volunteer_count":human_count,
           "volunteer_percent_draw":volunteer_percent,"volunteer_count":volunteer_count,
           "checkpoint_enrollment":stages[0].trace(),"checkpoint_checkin":stages[1].trace(),
           "frozen_eligible_indices":frozen_indices,"frozen_eligible_bot_label_count":eligible_bot_count,
           "primary_requested":panel_size,"standby_requested":standby_size,"quorum_required":quorum,
           "selection_available":full_panel,
           "selected_primary":primary.iter().copied().map(Actor::trace).collect::<Vec<_>>(),
           "selected_standby_order":standby.iter().copied().map(Actor::trace).collect::<Vec<_>>(),
           "selected_unique":all_unique.len()==primary.len()+standby.len(),
           "checkpoint_prevote":stages[2].trace(),
           "prevote_rejected":failed_prevote,"standby_replacement_trace":replacements,
           "ready_to_vote_fixture_panel":final_panel.iter().copied().map(Actor::trace).collect::<Vec<_>>(),
           "unfilled_primary_seats_after_prevote":missing,
           "quorum_attendance_possible":quorum_available,
           "bot_labels_initial_primary":primary.iter().filter(|a|a.bot).count(),
           "bot_labels_ready_to_vote":bots_on_panel,
           "bot_labels_numerically_sufficient_for_quorum":bots_can_reach_quorum,
           "status":if !full_panel {"REFERRAL_INSUFFICIENT_ELIGIBLE_ROSTER"} else if !quorum_available {"REFERRAL_NO_ATTENDANCE_QUORUM"} else {"MODELED_ATTENDANCE_QUORUM_ONLY"},
           "verdict":Value::Null,"funds_authorized":false,
       });
    trace["hypothetical_stake_ledger"] = ledger.trace();
    trace["modeled_valid_vote_count"] = json!(modeled_valid_votes.len());
    trace["modeled_valid_vote_quorum"] = json!(modeled_valid_votes.len() >= quorum);
    trace["modeled_abstention_count_after_ready"] =
        json!(final_panel.len() - modeled_valid_votes.len());
    trace["penalty_pool_distribution"] = json!({
        "input_forfeits_sat":ledger.forfeits,"per_voter_sat":pool_per_voter,
        "distributed_sat":pool_distributed,"retained_residue_sat":pool_residue,
        "recipient_count":modeled_valid_votes.len(),"recipients":pool_recipients,
        "operator_commission_sat":0,"independent_of_verdict_and_quorum":true,
        "conserved":ledger.forfeits==pool_distributed+pool_residue,"actual_payment":false
    });
    CaseResult {
        trace,
        full_panel,
        quorum_available,
        bots_on_panel,
        bots_can_reach_quorum,
        stage_counts: stages,
    }
}

pub fn run() -> Result<Value, Box<dyn std::error::Error>> {
    let mut rng = FixtureRng(SEED);
    let mut population = Population::new(&mut rng);
    let mut traces = Vec::with_capacity(CASES);
    let mut stages: [Stage; 3] = std::array::from_fn(|_| Stage::default());
    let mut panels = 0;
    let mut possible_quorum = 0;
    let mut any_bot = 0;
    let mut bot_quorum = 0;
    for case in 1..=CASES {
        let result = case_model(&mut rng, case, &mut population);
        panels += usize::from(result.full_panel);
        possible_quorum += usize::from(result.quorum_available);
        any_bot += usize::from(result.bots_on_panel > 0);
        bot_quorum += usize::from(result.bots_can_reach_quorum);
        for (total, s) in stages.iter_mut().zip(result.stage_counts) {
            total.input_human += s.input_human;
            total.input_bot += s.input_bot;
            total.pass_human += s.pass_human;
            total.pass_bot += s.pass_bot;
        }
        traces.push(result.trace);
    }
    let count_events = |name: &str| {
        traces
            .iter()
            .filter_map(|r| r[name].as_array())
            .map(Vec::len)
            .sum::<usize>()
    };
    let starts = count_events("cooldown_starts");
    let exclusions = count_events("cooldown_active_exclusions");
    let reentries = count_events("cooldown_reentries");
    let human_failures = stages
        .iter()
        .map(|s| s.input_human - s.pass_human)
        .sum::<usize>();
    let bot_failures = stages
        .iter()
        .map(|s| s.input_bot - s.pass_bot)
        .sum::<usize>();
    let sum_ledger = |key: &str| {
        traces
            .iter()
            .filter_map(|r| r["hypothetical_stake_ledger"][key].as_u64())
            .sum::<u64>()
    };
    let reserved = sum_ledger("modeled_total_reserved_sat");
    let released = sum_ledger("modeled_total_released_sat");
    let penalty = sum_ledger("modeled_total_forfeited_to_penalty_pool_sat");
    assert_eq!(reserved, released + penalty);
    let sum_pool = |key: &str| {
        traces
            .iter()
            .filter_map(|r| r["penalty_pool_distribution"][key].as_u64())
            .sum::<u64>()
    };
    let distributed = sum_pool("distributed_sat");
    let residue = sum_pool("retained_residue_sat");
    assert_eq!(penalty, distributed + residue);
    Ok(json!({
                 "mode":"OFFLINE_HYPOTHETICAL_MODEL_NOT_EMPIRICAL",
                 "seed_hex":format!("{SEED:016x}"),
                 "generator":"SplitMix64 with rejection-sampled range + Fisher-Yates without replacement",
                 "case_count":CASES,"fixture_actor_count":ACTORS,
                 "assumptions":{
                     "stable_fixture_bot_labels":150,"stable_fixture_human_labels":350,
          "shared_cooldown_state_across_cases":true,"cross_case_concurrent_slot_capacity_modeled":false,
          "cooldown_blocks_after_second_failed_attempt_same_application":144,
       "first_failure_withdraw_releases_stake":true,"retry_choice_probability_percent_human_then_bot":[50,80],
       "stake_per_applicant_formula":"max(1,floor(floor(principal_sat/1000)/primary_jury_size/10))",
       "no_real_ln_invoice_or_penalty":true,
    "modeled_vote_event_probability_percent_after_ready":95,
    "penalty_pool_rule":"same-case equal shares to all modeled valid voters, irrespective of outcome or quorum; exact unallocated residue retained; separate from 0.1% buyer reward",
    "incentive_limit":"selected jurors may benefit if others fail; cannot infer fairness or truthful voting from this model",
    "logical_blocks_per_case_uniform_inclusive":[1,6],
                     "amounts_uniform_sats":AMOUNTS,
                     "case_bot_activity_probability_percent":35,
                     "eligible_bot_opt_in_percent_when_active_uniform_inclusive":[0,50],
                     "eligible_human_volunteer_percent_uniform_inclusive":[25,100],
                     "synthetic_checkpoint_pass_rates_percent_human_then_bot":{
                         "enrollment":[95,25],"check_in":[93,35],"pre_vote":[97,20]
                     },
                     "checkpoint_draws_are_hypothetical_not_validation":true,
                     "selection":"freeze eligible roster; draw fixed primary and ordered backups without replacement; replace only before any modeled vote"
                 },
                 "summary":{
                     "hypothetical_stake_totals":{
       "reserved_sat":reserved,"released_sat":released,"penalty_pool_sat":penalty,"conserved":reserved==released+penalty,
    "penalty_pool_distributed_sat":distributed,"penalty_pool_retained_residue_sat":residue,"distribution_conserved":penalty==distributed+residue,
    "operator_commission_sat":0,

       "first_failures_human":sum_ledger("first_failures_human"),"first_failures_bot":sum_ledger("first_failures_bot"),
       "withdrawals_human":sum_ledger("withdrawals_human"),"withdrawals_bot":sum_ledger("withdrawals_bot"),
       "second_failures_human":sum_ledger("second_failures_human"),"second_failures_bot":sum_ledger("second_failures_bot")},
       "cooldown_starts":starts,"cooldown_exclusions_across_case_slots":exclusions,
          "cooldown_reentries":reentries,"human_false_reject_fixture_count":human_failures,"bot_label_checkpoint_failures":bot_failures,
          "complete_roster_lottery_cases":panels,
                     "insufficient_roster_referrals":CASES-panels,
                     "attendance_quorum_possible_cases":possible_quorum,
                     "selected_cases_without_attendance_quorum":panels-possible_quorum,
                     "any_bot_label_in_ready_panel_cases":any_bot,
                     "bot_labels_numerically_sufficient_for_quorum_cases":bot_quorum,

       "checkpoint_enrollment":stages[0].trace(),"checkpoint_checkin":stages[1].trace(),"checkpoint_prevote":stages[2].trace()
                 },
                 "cases":traces,
                 "limits":[
                     "Hypothetical pass rates are not measurements of humans, bots, CAPTCHAs or actual defenses.",
                     "Actor labels are generated solely for local modeling; real identity and Sybil resistance are unverified.",
                     "Readiness counts and synthetic participation events do not prove signed votes, honesty, arbitration or a predicted outcome.",
                     "No real CAPTCHA challenge, solving, bypass, automation, accounts or network.",
                     "No real financial action or verdict; capacity across concurrent cases is not modeled."
                 ],
                 "funds_authorized":false,"actual_captcha_or_identity_verification":false
             }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn seeded_sequence_and_uniform_range_are_deterministic() {
        let mut a = FixtureRng(SEED);
        let mut b = FixtureRng(SEED);
        for n in 1..500 {
            let v = a.below(n);
            assert!(v < n);
            assert_eq!(v, b.below(n));
        }
        let mut data: Vec<_> = (0..498).collect();
        a.shuffle(&mut data);
        assert_eq!(data.iter().collect::<BTreeSet<_>>().len(), 498);
    }

    #[test]
    fn all_case_trace_invariants() -> Result<(), Box<dyn std::error::Error>> {
        let report = run()?;
        let rows = report["cases"].as_array().ok_or("missing cases")?;
        assert_eq!(rows.len(), 250);
        assert_eq!(report, run()?);
        for row in rows {
            let party_a = row["buyer_index"].as_u64().ok_or("missing buyer")?;
            let party_b = row["seller_index"].as_u64().ok_or("missing seller")?;
            assert_ne!(party_a, party_b);
            let mut selected = BTreeSet::new();
            for side in ["selected_primary", "selected_standby_order"] {
                for actor in row[side].as_array().ok_or("missing selection")? {
                    let i = actor["fixture_index"]
                        .as_u64()
                        .ok_or("missing fixture index")?;
                    assert!(i != party_a && i != party_b);
                    assert!(selected.insert(i));
                    assert!(
                        row["frozen_eligible_indices"]
                            .as_array()
                            .ok_or("missing roster")?
                            .contains(&json!(i))
                    );
                }
            }
            let mut ready = BTreeSet::new();
            for actor in row["ready_to_vote_fixture_panel"]
                .as_array()
                .ok_or("missing ready")?
            {
                let i = actor["fixture_index"].as_u64().ok_or("missing index")?;
                assert!(selected.contains(&i));
                assert!(ready.insert(i));
            }
            assert_eq!(row["selected_unique"], true);
            assert_eq!(row["funds_authorized"], false);
            assert_eq!(row["verdict"], Value::Null);
            for name in [
                "checkpoint_enrollment",
                "checkpoint_checkin",
                "checkpoint_prevote",
            ] {
                for role in ["human", "bot"] {
                    let input = row[name][format!("{role}_label_input")]
                        .as_u64()
                        .ok_or("missing input")?;
                    let pass = row[name][format!("{role}_label_pass")]
                        .as_u64()
                        .ok_or("missing pass")?;
                    let reject = row[name][format!("{role}_label_reject")]
                        .as_u64()
                        .ok_or("missing reject")?;
                    assert_eq!(input, pass + reject);
                }
            }
        }
        Ok(())
    }

    #[test]
    fn zero_probability_and_full_probability_are_guarded() {
        let mut rng = FixtureRng(SEED);
        for _ in 0..100 {
            assert!(!rng.percent(0));
            assert!(rng.percent(100));
        }
    }
    #[test]
    fn cooldown_expiry_is_exact_and_stable_across_cases() {
        let mut rng = FixtureRng(SEED);
        let mut population = Population::new(&mut rng);
        let actor = Actor {
            index: 9,
            bot: population.labels[9],
        };
        population.advance(100);
        population.fail(actor, "TEST");
        assert!(!population.eligible(9));
        assert!(population.advance(143).is_empty());
        assert!(!population.eligible(9));
        assert_eq!(population.advance(1).len(), 1);
        assert!(population.eligible(9));
        assert!(population.advance(1).is_empty());
    }
    #[test]
    fn trace_replays_every_cooldown_without_early_reentry() -> Result<(), Box<dyn std::error::Error>>
    {
        let report = run()?;
        let mut until = [0u64; ACTORS];
        let mut height_previous = 0;
        for row in report["cases"].as_array().ok_or("missing cases")? {
            let height = row["logical_height"].as_u64().ok_or("missing height")?;
            assert!((1..=6).contains(&(height - height_previous)));
            height_previous = height;
            let buyer = row["buyer_index"].as_u64().ok_or("missing buyer")? as usize;
            let seller = row["seller_index"].as_u64().ok_or("missing seller")? as usize;
            let expected: BTreeSet<_> = (0..ACTORS)
                .filter(|&i| i != buyer && i != seller && until[i] > height)
                .collect();
            let active: BTreeSet<_> = row["cooldown_active_exclusions"]
                .as_array()
                .ok_or("missing exclusions")?
                .iter()
                .filter_map(|r| r["index"].as_u64().map(|n| n as usize))
                .collect();
            assert_eq!(expected, active);
            let expired: BTreeSet<_> = (0..ACTORS)
                .filter(|&i| until[i] != 0 && until[i] <= height)
                .collect();
            let entries: BTreeSet<_> = row["cooldown_reentries"]
                .as_array()
                .ok_or("missing reentries")?
                .iter()
                .filter_map(|r| r["index"].as_u64().map(|n| n as usize))
                .collect();
            assert_eq!(expired, entries);
            for i in expired {
                until[i] = 0;
            }
            for actor in row["frozen_eligible_indices"]
                .as_array()
                .ok_or("missing roster")?
            {
                let i = actor.as_u64().ok_or("missing candidate")? as usize;
                assert!(!active.contains(&i));
            }
            for start in row["cooldown_starts"].as_array().ok_or("missing starts")? {
                let i = start["index"].as_u64().ok_or("missing index")? as usize;
                assert!(until[i] <= height);
                assert_eq!(start["from_block"], height);
                until[i] = height + COOLDOWN_BLOCKS as u64;
                assert_eq!(start["until_block_exclusive"], until[i]);
            }
        }
        Ok(())
    }
    #[test]
    fn first_failure_withdraws_without_cooldown_and_second_forfeits_exactly() {
        let mut rng = FixtureRng(SEED);
        let mut pop = Population::new(&mut rng);
        pop.advance(100);
        let a = Actor {
            index: 0,
            bot: pop.labels[0],
        };
        let b = Actor {
            index: 1,
            bot: pop.labels[1],
        };
        let mut ledger = Ledger::new(142, &[a, b]);
        ledger.first_failure(a, "ENROLL");
        assert!(pop.eligible(a.index));
        assert_eq!(ledger.forfeits, 0);
        ledger.withdraw(a, "ENROLL");
        assert_eq!(ledger.refunds, 142);
        assert!(pop.eligible(a.index));
        ledger.first_failure(b, "ENROLL");
        assert!(pop.eligible(b.index));
        ledger.forfeit(b, "CHECK_IN", &mut pop);
        assert!(!pop.eligible(b.index));
        ledger.finish();
        assert_eq!(ledger.reserved, 284);
        assert_eq!(ledger.refunds, 142);
        assert_eq!(ledger.forfeits, 142);
        assert_eq!(pop.started.len(), 1);
    }
    #[test]
    fn penalty_pool_divides_equally_conserves_residue_and_handles_zero()
    -> Result<(), Box<dyn std::error::Error>> {
        assert_eq!(split_penalty(101, 3), (33, 99, 2));
        assert_eq!(split_penalty(101, 0), (0, 0, 101));
        assert_eq!(split_penalty(0, 7), (0, 0, 0));
        let report = run()?;
        for case in report["cases"].as_array().ok_or("missing cases")? {
            let p = &case["penalty_pool_distribution"];
            let n = p["recipient_count"].as_u64().ok_or("missing count")?;
            let each = p["per_voter_sat"].as_u64().ok_or("missing share")?;
            let total = p["input_forfeits_sat"].as_u64().ok_or("missing pool")?;
            let allocated = p["distributed_sat"].as_u64().ok_or("missing distributed")?;
            let residue = p["retained_residue_sat"]
                .as_u64()
                .ok_or("missing residue")?;
            assert_eq!(n * each, allocated);
            assert_eq!(total, allocated + residue);
            assert_eq!(p["operator_commission_sat"], 0);
            let mut ids = BTreeSet::new();
            for rec in p["recipients"].as_array().ok_or("missing recipients")? {
                let idx = rec["fixture_index"]
                    .as_u64()
                    .ok_or("missing recipient index")?;
                assert!(ids.insert(idx));
                assert_eq!(rec["equal_share_sat"], each);
                assert!(
                    case["ready_to_vote_fixture_panel"]
                        .as_array()
                        .ok_or("missing panel")?
                        .iter()
                        .any(|a| a["fixture_index"] == idx)
                );
            }
            assert_eq!(ids.len() as u64, n);
        }
        Ok(())
    }
}
