use rand::{rngs::StdRng, Rng, SeedableRng};
use serde_json::json;
use std::{
    fs,
    io::{BufWriter, Write},
    path::PathBuf,
};

const PROFILES: [(u64, u64); 6] = [
    (750, 5000),
    (500, 5500),
    (250, 6000),
    (100, 6500),
    (1000, 6000),
    (3000, 6000),
];
const SPLITS: [u64; 4] = [0, 3333, 5000, 10000];
#[derive(Clone, Copy, Debug)]
struct Actor {
    opt: u32,
    delay: u32,
    duration: u32,
    work: u32,
}
#[derive(Debug)]
struct Input {
    actors: Vec<Actor>,
    dispute: bool,
    outage: bool,
    evidence: bool,
}
fn input(seed: u64) -> Input {
    let mut r = StdRng::seed_from_u64(seed);
    Input {
        actors: (0..500)
            .map(|_| Actor {
                opt: r.gen_range(0..10000),
                delay: r.gen_range(0..900),
                duration: r.gen_range(3..31),
                work: r.gen_range(0..100),
            })
            .collect(),
        dispute: r.gen_ratio(1, 5),
        outage: r.gen_ratio(1, 10),
        evidence: r.gen_ratio(9, 10),
    }
}
#[derive(Clone, Copy)]
struct Config {
    min: u64,
    max: u64,
    n: usize,
    s: usize,
    deadline: u32,
    opt: u32,
    correlated: bool,
}
#[derive(Debug)]
struct Outcome {
    status: &'static str,
    available: usize,
    complete: usize,
    partial: usize,
    earned: u64,
    reserve: u64,
    substitutes: usize,
}
fn split(amount: u64, bps: u64) -> (u64, u64) {
    let buyer = (u128::from(amount) * u128::from(bps) / 10000) as u64;
    (buyer, amount - buyer)
}
fn accounting(reserve: u64, earned: u64, bps: u64) -> (u64, u64, u64, u64) {
    assert!(earned <= reserve && bps <= 10000);
    let (b, s) = split(reserve, bps);
    let (be, se) = split(earned, bps);
    assert!(be <= b && se <= s);
    (be, se, b - be, s - se)
}
fn run(c: Config, i: &Input) -> Outcome {
    assert!(c.min <= c.max && c.n > 0);
    let slots = c.n + c.s;
    let reserve = slots as u64 * c.max;
    // Each input's random actor order is a locally seeded fixture, NOT a secure lottery.
    let selected: Vec<_> = i
        .actors
        .iter()
        .filter(|a| a.opt < c.opt)
        .take(slots)
        .collect();
    if selected.len() < slots {
        return Outcome {
            status: "unfilled",
            available: 0,
            complete: 0,
            partial: 0,
            earned: 0,
            reserve,
            substitutes: 0,
        };
    }
    let blocked = c.correlated && i.outage;
    let ready: Vec<_> = selected
        .iter()
        .enumerate()
        .filter(|(_, a)| !blocked && a.delay < c.deadline)
        .collect();
    let available = ready.len();
    let base = available as u64 * c.min;
    if !i.dispute {
        return Outcome {
            status: "availability_only",
            available,
            complete: 0,
            partial: 0,
            earned: base,
            reserve,
            substitutes: 0,
        };
    }
    // Freeze once a full primary panel can check in. No replacement after freeze.
    // Prefer original primaries that checked in within the window; then ordered backups.
    let roster: Vec<_> = ready.into_iter().take(c.n).collect();
    let substitutes = roster.iter().filter(|(index, _)| *index >= c.n).count();
    if roster.len() < c.n || !i.evidence {
        return Outcome {
            status: "referral",
            available,
            complete: 0,
            partial: 0,
            earned: base,
            reserve,
            substitutes,
        };
    }
    let freeze = roster.iter().map(|(_, a)| a.delay).max().unwrap_or(0);
    let mut complete = 0;
    let mut partial = 0;
    for (_, a) in roster {
        if freeze + a.duration < c.deadline {
            if a.work < 90 {
                complete += 1;
            } else if a.work < 95 {
                partial += 1;
            }
        }
    }
    let partial_credit = c.min.max(1500).min(c.max);
    let earned =
        base + complete as u64 * (c.max - c.min) + partial as u64 * (partial_credit - c.min);
    assert!(earned <= reserve);
    // A completion threshold is necessary, never sufficient for a verdict or spend.
    let threshold = if c.n == 7 { 5 } else { 7 };
    Outcome {
        status: if complete >= threshold {
            "completion_threshold"
        } else {
            "referral"
        },
        available,
        complete,
        partial,
        earned,
        reserve,
        substitutes,
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Quote {
    revision: u32,
    min: u64,
    max: u64,
    slots: u64,
    cap: u64,
    fees: u64,
    deadline: u32,
}
fn reoffer(
    old: Quote,
    new: Quote,
    now: u32,
    consent: Option<(Quote, Quote)>,
    fresh_optins: bool,
    frozen: bool,
    prior_earned: u64,
) -> Option<Quote> {
    let reserve = new
        .slots
        .checked_mul(new.max)?
        .checked_add(new.fees)?
        .checked_add(prior_earned)?;
    if frozen
        || !fresh_optins
        || now >= old.deadline
        || old.revision >= 2
        || new.revision != old.revision + 1
        || new.slots != old.slots
        || new.cap != old.cap
        || new.fees != old.fees
        || new.deadline != old.deadline
        || new.min != old.min
        || new.max <= old.max
        || new.min > new.max
        || reserve > old.cap
        || consent != Some((new, new))
    {
        None
    } else {
        Some(new)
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
    let inputs: Vec<_> = (0..250).map(input).collect();
    let mut rows = Vec::new();
    let mut total = 0;
    for (profile, (min, max)) in PROFILES.into_iter().enumerate() {
        for n in [7, 10] {
            for s in 0..=3 {
                for deadline in [360, 720] {
                    for opt in [200, 500] {
                        for correlated in [false, true] {
                            let c = Config {
                                min,
                                max,
                                n,
                                s,
                                deadline,
                                opt,
                                correlated,
                            };
                            let mut counts = [0u64; 4];
                            let (mut earned, mut sub, mut completions, mut partials) = (0, 0, 0, 0);
                            let (mut dispute, mut filled_dispute) = (0, 0);
                            for (seed, i) in inputs.iter().enumerate() {
                                let o = run(c, i);
                                let ix = match o.status {
                                    "unfilled" => 0,
                                    "availability_only" => 1,
                                    "completion_threshold" => 2,
                                    _ => 3,
                                };
                                counts[ix] += 1;
                                earned += o.earned;
                                sub += o.substitutes;
                                completions += o.complete;
                                partials += o.partial;
                                if i.dispute {
                                    dispute += 1;
                                    if ix != 0 {
                                        filled_dispute += 1;
                                    }
                                }
                                let splits: Vec<_> = SPLITS
                                    .iter()
                                    .map(|&bps| accounting(o.reserve, o.earned, bps))
                                    .collect();
                                assert!(splits.iter().all(|&(be, se, br, sr)| be + se == o.earned
                                    && be + se + br + sr == o.reserve));
                                writeln!(
                                    logs,
                                    "{}",
                                    json!({"profile":profile,"n":n,"s":s,"deadline_min":deadline,"opt_bps":opt,"correlated":correlated,"seed":seed,"status":o.status,"dispute":i.dispute,"available":o.available,"complete":o.complete,"partial":o.partial,"substitutes":o.substitutes,"earned_sats":o.earned,"reserve_sats":o.reserve,"payer_splits":splits})
                                )?;
                                total += 1;
                            }
                            rows.push(json!({"profile":profile,"min":min,"max":max,"n":n,"s":s,"deadline_min":deadline,"opt_bps":opt,"correlated":correlated,"cases":250,"disputes":dispute,"filled_disputes":filled_dispute,"unfilled":counts[0],"availability_only":counts[1],"completion_threshold":counts[2],"referral":counts[3],"earned_total":earned,"substitutions":sub,"complete_reviews":completions,"partial_reviews":partials,"reserve":(n+s) as u64*max}));
                        }
                    }
                }
            }
        }
    }
    logs.flush()?;
    let mut offers = Vec::new();
    for n in [7u64, 10] {
        for cap in [50_000, 90_000, 100_000] {
            for s in 0..=3 {
                let q = Quote {
                    revision: 0,
                    min: 250,
                    max: 5000,
                    slots: n + s,
                    cap,
                    fees: 2070,
                    deadline: 720,
                };
                let mut current = q;
                let mut states = Vec::new();
                let initial_fits = q.slots * q.max + q.fees <= q.cap;
                for max in [6000, 7500] {
                    let new = Quote {
                        revision: current.revision + 1,
                        max,
                        ..current
                    };
                    let result = if initial_fits {
                        reoffer(current, new, 60, Some((new, new)), true, false, 0)
                    } else {
                        None
                    };
                    states.push(json!({"max":max,"accepted":result.is_some(),"reserve_with_fee":new.slots*new.max+new.fees}));
                    if let Some(next) = result {
                        current = next;
                    } else {
                        break;
                    }
                }
                offers.push(
                    json!({"n":n,"s":s,"cap":cap,"initial_fits":initial_fits,"attempts":states}),
                );
            }
        }
    }
    fs::write(
        dir.join("aggregate.json"),
        serde_json::to_string_pretty(
            &json!({"scope":"offline synthetic; no funds, network, human behavior or verdict validation","cases":total,"split_checks":total*4,"rows":rows,"reoffers":offers}),
        )?,
    )?;
    println!(
        "{} synthetic cases; {} sponsor conservation checks; {} reoffer scenarios",
        total,
        total * 4,
        offers.len()
    );
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn actor(delay: u32, work: u32) -> Actor {
        Actor {
            opt: 0,
            delay,
            duration: 5,
            work,
        }
    }
    fn fixture(dispute: bool, actors: Vec<Actor>) -> Input {
        Input {
            actors,
            dispute,
            outage: false,
            evidence: true,
        }
    }
    fn c() -> Config {
        Config {
            min: 250,
            max: 6000,
            n: 7,
            s: 2,
            deadline: 360,
            opt: 200,
            correlated: false,
        }
    }
    #[test]
    fn no_dispute() {
        let o = run(c(), &fixture(false, vec![actor(1, 0); 9]));
        assert_eq!((o.earned, o.reserve), (2250, 54000));
    }
    #[test]
    fn full() {
        let o = run(c(), &fixture(true, vec![actor(1, 0); 9]));
        assert_eq!(
            (o.earned, o.complete, o.status),
            (42500, 7, "completion_threshold")
        );
    }
    #[test]
    fn shortage() {
        let o = run(c(), &fixture(true, vec![actor(1, 0); 8]));
        assert_eq!((o.earned, o.status), (0, "unfilled"));
    }
    #[test]
    fn substitute() {
        let mut a = vec![actor(1, 0); 9];
        a[0].delay = 360;
        a[1].delay = 360;
        let o = run(c(), &fixture(true, a));
        assert_eq!((o.substitutes, o.complete), (2, 7));
    }
    #[test]
    fn cutoff() {
        let o = run(c(), &fixture(true, vec![actor(355, 0); 9]));
        assert_eq!((o.complete, o.status, o.earned), (0, "referral", 2250));
    }
    #[test]
    fn partial() {
        let o = run(c(), &fixture(true, vec![actor(1, 92); 9]));
        assert_eq!((o.partial, o.earned, o.status), (7, 11000, "referral"));
    }
    #[test]
    fn inconclusive() {
        let mut f = fixture(true, vec![actor(1, 0); 9]);
        f.evidence = false;
        let o = run(c(), &f);
        assert_eq!((o.complete, o.earned, o.status), (0, 2250, "referral"));
    }
    #[test]
    fn outage() {
        let mut f = fixture(true, vec![actor(1, 0); 9]);
        f.outage = true;
        let mut x = c();
        x.correlated = true;
        assert_eq!(run(x, &f).earned, 0);
    }
    #[test]
    fn split_exact() {
        assert_eq!(accounting(54000, 2250, 3333), (749, 1501, 17249, 34501));
    }
    #[test]
    fn sensitivity_all() {
        for (min, max) in PROFILES {
            let mut x = c();
            x.min = min;
            x.max = max;
            let o = run(x, &fixture(true, vec![actor(1, 0); 9]));
            assert_eq!(o.earned, 7 * max + 2 * min);
            assert!(o.earned <= o.reserve);
        }
    }
    fn q() -> Quote {
        Quote {
            revision: 0,
            min: 250,
            max: 5000,
            slots: 9,
            cap: 90000,
            fees: 2070,
            deadline: 720,
        }
    }
    #[test]
    fn reoffer_success() {
        let a = q();
        let b = Quote {
            revision: 1,
            max: 6000,
            ..a
        };
        assert_eq!(reoffer(a, b, 1, Some((b, b)), true, false, 0), Some(b));
    }
    #[test]
    fn reoffer_invalid() {
        let a = q();
        let b = Quote {
            revision: 1,
            max: 6000,
            ..a
        };
        for (now, consent, fresh, frozen, prior) in [
            (720, Some((b, b)), true, false, 0),
            (1, None, true, false, 0),
            (1, Some((a, b)), true, false, 0),
            (1, Some((b, b)), false, false, 0),
            (1, Some((b, b)), true, true, 0),
            (1, Some((b, b)), true, false, 40000),
        ] {
            assert_eq!(reoffer(a, b, now, consent, fresh, frozen, prior), None);
        }
    }
    #[test]
    fn cap_exact() {
        let a = Quote { cap: 56070, ..q() };
        let b = Quote {
            revision: 1,
            max: 6000,
            ..a
        };
        assert_eq!(reoffer(a, b, 1, Some((b, b)), true, false, 0), Some(b));
        let a = Quote { cap: 56069, ..a };
        let b = Quote { cap: a.cap, ..b };
        assert_eq!(reoffer(a, b, 1, Some((b, b)), true, false, 0), None);
    }
    #[test]
    fn reoffer_revision_limit() {
        let a = Quote { revision: 2, ..q() };
        let b = Quote {
            revision: 3,
            max: 6000,
            ..a
        };
        assert_eq!(reoffer(a, b, 1, Some((b, b)), true, false, 0), None);
    }
    #[test]
    fn one_identity_one_slot() {
        let f = fixture(true, vec![actor(1, 0); 9]);
        let o = run(c(), &f);
        assert!(o.complete + o.partial <= 7 && o.available <= 9);
    }
}
