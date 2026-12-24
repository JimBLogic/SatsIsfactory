use rand::{rngs::StdRng, seq::SliceRandom, Rng, SeedableRng};
use serde_json::json;
use std::{
    fs,
    io::{BufWriter, Write},
    path::PathBuf,
};
const MIN: u64 = 250;
const FULL: u64 = 6000;
#[derive(Clone, Copy, Debug)]
struct Actor {
    id: usize,
    opt: u32,
    enroll: u32,
    response: u32,
    review_wait: u32,
    review: u32,
    valid: bool,
    decline: bool,
}
#[derive(Clone, Debug)]
struct Input {
    actors: Vec<Actor>,
    disputed: bool,
    evidence: bool,
}
fn fixture(seed: u64) -> Input {
    let mut r = StdRng::seed_from_u64(seed);
    let mut actors: Vec<_> = (0..500)
        .map(|id| Actor {
            id,
            opt: r.gen_range(0..10000),
            enroll: r.gen_range(0..240),
            response: r.gen_range(0..900),
            review_wait: r.gen_range(0..900),
            review: r.gen_range(3..31),
            valid: r.gen_ratio(9, 10),
            decline: r.gen_ratio(1, 10),
        })
        .collect();
    // Independent fixture lottery order. Not cryptographic or a deployed lottery.
    actors.shuffle(&mut r);
    Input {
        actors,
        disputed: r.gen_ratio(1, 5),
        evidence: r.gen_ratio(9, 10),
    }
}
#[derive(Clone, Copy, Debug)]
struct Config {
    n: usize,
    s: usize,
    enroll: u32,
    check: u32,
    review: u32,
    opt: u32,
    fast: bool,
    strict: bool,
}
#[derive(Debug)]
struct Outcome {
    status: &'static str,
    invited: Vec<usize>,
    checkins: Vec<(usize, u32)>,
    roster: Vec<usize>,
    full: Vec<usize>,
    freeze: Option<u32>,
    earned: u64,
    reserve: u64,
    available_pool: usize,
    substitutions: usize,
    max_completion: Option<u32>,
}
fn simulate(c: Config, i: &Input) -> Outcome {
    assert!(c.check < c.review && c.n > 0);
    let eligible: Vec<_> = i
        .actors
        .iter()
        .filter(|a| a.opt < c.opt && a.enroll < c.enroll)
        .collect();
    let mut o = Outcome {
        status: "unfilled",
        invited: vec![],
        checkins: vec![],
        roster: vec![],
        full: vec![],
        freeze: None,
        earned: 0,
        reserve: (c.n + c.s) as u64 * FULL,
        available_pool: eligible.len(),
        substitutions: 0,
        max_completion: None,
    };
    let need = if c.strict { c.n + c.s } else { c.n };
    if eligible.len() < need {
        return o;
    }
    let chosen: Vec<_> = eligible.into_iter().take(c.n + c.s).collect();
    o.invited = chosen.iter().map(|a| a.id).collect();
    // Events have times relative to invitations (after enrollment closes).
    // Fast uses the same underlying delay scaled to [0,240), slow [0,900).
    let mut events: Vec<_> = chosen
        .iter()
        .enumerate()
        .map(|(slot, a)| {
            (
                if c.fast {
                    a.response * 240 / 900
                } else {
                    a.response
                },
                slot,
                a.decline,
            )
        })
        .collect();
    events.sort_unstable();
    let mut readiness = vec![None; chosen.len()];
    let mut declines = vec![false; chosen.len()];
    let mut cursor = 0;
    // Only process events when their scheduled arrival is reached.
    // At equal timestamps, process the entire batch before making a decision.
    // A deadline is half-open: check-in at minute C is late.
    for t in 0..=c.check {
        if t < c.check {
            while cursor < events.len() && events[cursor].0 == t {
                let (_, slot, decline) = events[cursor];
                cursor += 1;
                if decline {
                    declines[slot] = true;
                } else {
                    readiness[slot] = Some(t);
                    o.checkins.push((chosen[slot].id, t));
                }
            }
        }
        if i.disputed && i.evidence && o.freeze.is_none() {
            let all_answered = (0..c.n).all(|s| readiness[s].is_some() || declines[s]);
            // Missing primaries can be replaced only after explicit decline or timeout.
            if all_answered || t == c.check {
                let mut roster: Vec<_> = (0..c.n).filter(|&s| readiness[s].is_some()).collect();
                roster.extend(
                    (c.n..chosen.len())
                        .filter(|&s| readiness[s].is_some())
                        .take(c.n - roster.len()),
                );
                if roster.len() == c.n {
                    o.substitutions = roster.iter().filter(|&&s| s >= c.n).count();
                    o.roster = roster.iter().map(|&s| chosen[s].id).collect();
                    o.freeze = Some(t);
                    // No roster mutation after freeze. Review starts only at this event.
                    for slot in roster {
                        let a = chosen[slot];
                        let wait = if c.fast {
                            a.review_wait * 240 / 900
                        } else {
                            a.review_wait
                        };
                        let complete = t + wait + a.review;
                        if complete < c.review && a.valid {
                            o.full.push(a.id);
                            o.max_completion =
                                Some(o.max_completion.map_or(complete, |x| x.max(complete)));
                        }
                    }
                }
            }
        }
    }
    o.earned = o.checkins.len() as u64 * MIN + o.full.len() as u64 * (FULL - MIN);
    o.status = if !i.disputed {
        "availability_only"
    } else if o.freeze.is_none() {
        "referral_no_panel_or_evidence"
    } else if o.full.len() >= if c.n == 7 { 5 } else { 7 } {
        "completion_threshold"
    } else {
        "referral_incomplete_reviews"
    };
    assert!(o.earned <= o.reserve);
    o
}
fn payer_split(a: u64, bps: u64) -> (u64, u64) {
    let b = a * bps / 10000;
    (b, a - b)
}
fn verify(o: &Outcome, c: Config) {
    use std::collections::BTreeSet;
    let invited: BTreeSet<_> = o.invited.iter().copied().collect();
    let checked: BTreeSet<_> = o.checkins.iter().map(|x| x.0).collect();
    let roster: BTreeSet<_> = o.roster.iter().copied().collect();
    let full: BTreeSet<_> = o.full.iter().copied().collect();
    assert_eq!(invited.len(), o.invited.len());
    assert_eq!(checked.len(), o.checkins.len());
    assert_eq!(roster.len(), o.roster.len());
    assert_eq!(full.len(), o.full.len());
    assert!(checked.is_subset(&invited) && roster.is_subset(&checked) && full.is_subset(&roster));
    assert!(o.checkins.iter().all(|(_, t)| *t < c.check));
    assert!(o.freeze.is_none() || roster.len() == c.n);
    if let Some(t) = o.freeze {
        assert!(o
            .checkins
            .iter()
            .filter(|(id, _)| roster.contains(id))
            .all(|(_, x)| *x <= t));
    }
    assert_eq!(
        o.earned,
        checked.len() as u64 * MIN + full.len() as u64 * (FULL - MIN)
    );
    for bps in [0, 3333, 5000, 10000] {
        let (b, s) = payer_split(o.reserve, bps);
        let (be, se) = payer_split(o.earned, bps);
        assert!(be <= b && se <= s && be + se + (b - be) + (s - se) == o.reserve);
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = PathBuf::from(
        std::env::args()
            .nth(1)
            .ok_or("Pass a new output directory")?,
    );
    fs::create_dir(&dir)?;
    let mut logs = BufWriter::new(fs::File::create(dir.join("cases.jsonl"))?);
    let inputs: Vec<_> = (0..250).map(fixture).collect();
    let mut rows = vec![];
    let mut total = 0;
    for n in [7, 10] {
        for s in [1, 2] {
            for enroll in [120, 240] {
                for check in [60, 180] {
                    for review in [360, 720] {
                        for opt in [200, 500] {
                            for fast in [false, true] {
                                for strict in [false, true] {
                                    let c = Config {
                                        n,
                                        s,
                                        enroll,
                                        check,
                                        review,
                                        opt,
                                        fast,
                                        strict,
                                    };
                                    let (
                                        mut unfilled,
                                        mut avail,
                                        mut referral,
                                        mut threshold,
                                        mut frozen,
                                        mut substitutes,
                                        mut earned,
                                        mut dispute,
                                        mut admitted_dispute,
                                        mut freezes,
                                        mut complete_reviews,
                                        mut total_checkins,
                                    ) = (0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0);
                                    for (seed, i) in inputs.iter().enumerate() {
                                        let o = simulate(c, i);
                                        verify(&o, c);
                                        match o.status {
                                            "unfilled" => unfilled += 1,
                                            "availability_only" => avail += 1,
                                            "completion_threshold" => threshold += 1,
                                            _ => referral += 1,
                                        }
                                        if i.disputed {
                                            dispute += 1;
                                            if o.status != "unfilled" {
                                                admitted_dispute += 1;
                                            }
                                        }
                                        if let Some(t) = o.freeze {
                                            frozen += 1;
                                            freezes += u64::from(t);
                                        }
                                        substitutes += o.substitutions;
                                        earned += o.earned;
                                        complete_reviews += o.full.len();
                                        total_checkins += o.checkins.len();
                                        writeln!(
                                            logs,
                                            "{}",
                                            json!({"n":n,"s":s,"enroll":enroll,"check":check,"review":review,"opt":opt,"fast":fast,"strict":strict,"seed":seed,"disputed":i.disputed,"evidence":i.evidence,"status":o.status,"pool":o.available_pool,"invited":o.invited,"checkins":o.checkins,"roster":o.roster,"full":o.full,"freeze":o.freeze,"substitutions":o.substitutions,"earned":o.earned,"reserve":o.reserve,"max_completion":o.max_completion})
                                        )?;
                                        total += 1;
                                    }
                                    rows.push(json!({"n":n,"s":s,"enroll":enroll,"check":check,"review":review,"opt":opt,"fast":fast,"strict":strict,"count":250,"disputes":dispute,"admitted_disputes":admitted_dispute,"unfilled":unfilled,"availability_only":avail,"referral":referral,"completion_threshold":threshold,"frozen":frozen,"substitutions":substitutes,"freeze_sum_minutes":freezes,"earned":earned,"complete_reviews":complete_reviews,"checkins":total_checkins,"reserve":(n+s)as u64*FULL}));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    logs.flush()?;
    fs::write(
        dir.join("aggregate.json"),
        serde_json::to_string_pretty(
            &json!({"scope":"offline synthetic logical minutes; no network, funds, humans or verdicts","cases":total,"rows":rows}),
        )?,
    )?;
    println!("{total} cases; 4 sponsor splits verified per case");
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn a(id: usize, response: u32) -> Actor {
        Actor {
            id,
            opt: 0,
            enroll: 0,
            response,
            review_wait: 0,
            review: 5,
            valid: true,
            decline: false,
        }
    }
    fn input() -> Input {
        Input {
            actors: (0..9).map(|id| a(id, 1)).collect(),
            disputed: true,
            evidence: true,
        }
    }
    fn c() -> Config {
        Config {
            n: 7,
            s: 2,
            enroll: 120,
            check: 60,
            review: 360,
            opt: 200,
            fast: false,
            strict: true,
        }
    }
    #[test]
    fn all_ready() {
        let o = simulate(c(), &input());
        verify(&o, c());
        assert_eq!((o.freeze, o.earned, o.full.len()), (Some(1), 42500, 7));
    }
    #[test]
    fn no_dispute() {
        let mut i = input();
        i.disputed = false;
        let o = simulate(c(), &i);
        assert_eq!((o.freeze, o.earned), (None, 2250));
    }
    #[test]
    fn no_evidence() {
        let mut i = input();
        i.evidence = false;
        let o = simulate(c(), &i);
        assert_eq!(
            (o.status, o.earned),
            ("referral_no_panel_or_evidence", 2250)
        );
    }
    #[test]
    fn timed_out_primary() {
        let mut i = input();
        i.actors[0].response = 60;
        let o = simulate(c(), &i);
        verify(&o, c());
        assert_eq!((o.freeze, o.substitutions, o.full.len()), (Some(60), 1, 7));
        assert!(!o.roster.contains(&0));
    }
    #[test]
    fn declined_primary() {
        let mut i = input();
        i.actors[0].decline = true;
        i.actors[7].response = 2;
        i.actors[8].response = 3;
        let o = simulate(c(), &i);
        assert_eq!((o.freeze, o.substitutions), (Some(2), 1));
    }
    #[test]
    fn no_future_peek() {
        let mut i = input();
        i.actors[0].response = 59;
        let o = simulate(c(), &i);
        assert_eq!(o.freeze, Some(59));
        assert!(o.roster.contains(&0));
    }
    #[test]
    fn no_after_freeze() {
        let mut i = input();
        i.actors[0].valid = false;
        i.actors[7].response = 30;
        let o = simulate(c(), &i);
        assert_eq!((o.freeze, o.substitutions, o.full.len()), (Some(1), 0, 6));
        assert!(!o.roster.contains(&7));
    }
    #[test]
    fn enrollment_boundary() {
        let mut i = input();
        i.actors[0].enroll = 120;
        assert_eq!(simulate(c(), &i).status, "unfilled");
    }
    #[test]
    fn flexible_admission() {
        let mut i = input();
        i.actors.truncate(7);
        let mut cfg = c();
        cfg.strict = false;
        let o = simulate(cfg, &i);
        assert_eq!(o.invited.len(), 7);
        assert_eq!(o.full.len(), 7);
    }
    #[test]
    fn no_quorum() {
        let mut i = input();
        for actor in i.actors.iter_mut().take(3) {
            actor.valid = false;
        }
        let o = simulate(c(), &i);
        assert_eq!(o.status, "referral_incomplete_reviews");
        assert_eq!(o.full.len(), 4);
    }
    #[test]
    fn cutoff_review() {
        let mut i = input();
        for a in &mut i.actors {
            a.review = 359;
        }
        let o = simulate(c(), &i);
        assert_eq!(o.full.len(), 0);
    }
    #[test]
    fn longer_review_window_only_changes_completion() {
        let mut i = input();
        for a in &mut i.actors {
            a.review_wait = 400;
        }
        let short = simulate(c(), &i);
        let mut long = c();
        long.review = 720;
        let long = simulate(long, &i);
        assert_eq!(short.roster, long.roster);
        assert_eq!(short.full.len(), 0);
        assert_eq!(long.full.len(), 7);
    }
    #[test]
    fn unavailable_standby() {
        let mut i = input();
        for id in [0, 7, 8] {
            i.actors[id].response = 60;
        }
        let o = simulate(c(), &i);
        assert!(o.freeze.is_none());
        assert_eq!(o.earned, 1500);
    }
    #[test]
    fn split_audit() {
        let o = simulate(c(), &input());
        verify(&o, c());
        assert_eq!(payer_split(2250, 3333), (749, 1501));
    }
    #[test]
    fn identical_seed() {
        let i = fixture(42);
        let j = fixture(42);
        assert_eq!(
            i.actors.iter().map(|a| a.id).collect::<Vec<_>>(),
            j.actors.iter().map(|a| a.id).collect::<Vec<_>>()
        );
    }
}
