//! B1: synthetic accounting and seeded selection only.
//! No Nostr identities, wallets, payment, real availability or spending authority.
use rand::{rngs::StdRng, seq::SliceRandom, Rng, SeedableRng};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fs,
    io::{BufRead, BufReader, Write},
    path::Path,
};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
const POOL: u16 = 500;
const MIN: u64 = 250;
const MAX: u64 = 6000;
const PARTIAL: u64 = 1500; // illustrative pre-agreed valid partial-work amount, inclusive.
const DEADLINE: u16 = 360; // exclusive fixture minute boundary, not a real timer.
const CASES: u64 = 250;
const SPLITS: [u64; 4] = [0, 3333, 5000, 10000]; // buyer share basis points.
fn need(ok: bool, msg: &str) -> Result<()> {
    if !ok {
        return Err(msg.into());
    }
    Ok(())
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Vote {
    Buyer,
    Seller,
    Inconclusive,
    Partial,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Standby,
    Review,
    Closed,
}
#[derive(Clone, Debug)]
struct Book {
    principal: u64,
    n: usize,
    selected: Vec<u16>,
    ready: BTreeSet<u16>,
    roster: Vec<u16>,
    credits: BTreeMap<u16, u64>,
    votes: BTreeMap<usize, (Vote, u16)>,
    phase: Phase,
    outcome: &'static str,
    substitutions: usize,
}
fn select(eligible: &[u16], n: usize, seed: u64) -> Result<Vec<u16>> {
    need(matches!(n, 7 | 10), "unsupported panel")?;
    let unique: BTreeSet<_> = eligible.iter().copied().collect();
    need(
        unique.len() == eligible.len() && eligible.iter().all(|i| (2..POOL).contains(i)),
        "duplicate/ineligible identity",
    )?;
    need(eligible.len() >= n + 2, "underfilled offer")?;
    let mut list = eligible.to_vec();
    list.sort_unstable(); // canonical input order before seeded draw.
    list.shuffle(&mut StdRng::seed_from_u64(seed));
    list.truncate(n + 2);
    Ok(list)
}
impl Book {
    fn new(principal: u64, n: usize, selected: Vec<u16>) -> Result<Self> {
        need(principal > 0 && matches!(n, 7 | 10), "invalid contract")?;
        need(
            selected.len() == n + 2
                && selected.iter().all(|i| (2..POOL).contains(i))
                && selected.iter().collect::<BTreeSet<_>>().len() == selected.len(),
            "invalid selection",
        )?;
        Ok(Self {
            principal,
            n,
            selected,
            ready: BTreeSet::new(),
            roster: vec![],
            credits: BTreeMap::new(),
            votes: BTreeMap::new(),
            phase: Phase::Standby,
            outcome: "PENDING",
            substitutions: 0,
        })
    }
    fn reserve(&self) -> u64 {
        (self.n as u64 + 2) * MAX
    }
    fn tight(&self) -> u64 {
        self.n as u64 * MAX + 2 * MIN
    }
    fn credit(&self) -> u64 {
        self.credits.values().sum()
    }
    fn check_in(&mut self, id: u16) -> Result<()> {
        need(
            self.phase == Phase::Standby && self.selected.contains(&id),
            "check-in not eligible",
        )?;
        self.ready.insert(id);
        self.credits.insert(id, MIN);
        Ok(())
    }
    fn close_ok(&mut self) -> Result<()> {
        need(self.phase == Phase::Standby, "invalid cooperative close")?;
        self.phase = Phase::Closed;
        self.outcome = "BUYER_ACCEPTED_AVAILABILITY_ONLY";
        Ok(())
    }
    fn activate(&mut self, evidence_complete: bool, responses: &BTreeSet<u16>) -> Result<()> {
        need(
            self.phase == Phase::Standby,
            "roster already fixed or closed",
        )?;
        need(
            responses.iter().all(|i| self.selected.contains(i)),
            "unknown response",
        )?;
        if !evidence_complete {
            self.phase = Phase::Closed;
            self.outcome = "REFER_INCOMPLETE_EVIDENCE";
            return Ok(());
        }
        let eligible = |id: &u16| self.ready.contains(id) && responses.contains(id);
        let mut alternates = self.selected[self.n..].iter().copied().filter(eligible);
        let mut roster = Vec::new();
        let mut substitutions = 0;
        for primary in &self.selected[..self.n] {
            if eligible(primary) {
                roster.push(*primary);
            } else if let Some(alt) = alternates.next() {
                roster.push(alt);
                substitutions += 1;
            } else {
                self.phase = Phase::Closed;
                self.outcome = "REFER_INSUFFICIENT_RESPONSES";
                return Ok(());
            }
        }
        self.roster = roster;
        self.substitutions = substitutions;
        self.phase = Phase::Review;
        Ok(())
    }
    fn record(&mut self, seat: usize, id: u16, vote: Vote, tick: u16) -> Result<()> {
        need(
            self.phase == Phase::Review && tick < DEADLINE && self.roster.get(seat) == Some(&id),
            "not a valid timely assigned review",
        )?;
        if let Some(previous) = self.votes.get(&seat) {
            need(*previous == (vote, tick), "conflicting repeat")?;
            return Ok(());
        }
        let next = if vote == Vote::Partial { PARTIAL } else { MAX };
        let old = self.credits.get(&id).copied().unwrap_or(0);
        need(
            self.credit()
                .checked_sub(old)
                .and_then(|v| v.checked_add(next))
                .is_some_and(|v| v <= self.reserve()),
            "reserve exceeded",
        )?;
        self.votes.insert(seat, (vote, tick));
        self.credits.insert(id, next);
        Ok(())
    }
    fn finish(&mut self) -> Result<()> {
        need(self.phase == Phase::Review, "not reviewing")?;
        let q = if self.n == 7 { 5 } else { 7 };
        let buyer = self.votes.values().filter(|v| v.0 == Vote::Buyer).count();
        let seller = self.votes.values().filter(|v| v.0 == Vote::Seller).count();
        self.outcome = if buyer >= q {
            "RECOMMEND_BUYER_ONLY"
        } else if seller >= q {
            "RECOMMEND_SELLER_ONLY"
        } else {
            "REFER_NO_DIRECTIONAL_QUORUM"
        };
        self.phase = Phase::Closed;
        Ok(())
    }
    fn report(&self) -> Result<Value> {
        need(
            self.phase == Phase::Closed && self.credit() <= self.reserve(),
            "not a closed conserved case",
        )?;
        need(
            self.credits.keys().all(|i| self.selected.contains(i)),
            "unselected credit",
        )?;
        let full = self.credits.values().filter(|v| **v == MAX).count();
        let partial = self.credits.values().filter(|v| **v == PARTIAL).count();
        let min = self.credits.values().filter(|v| **v == MIN).count();
        need(
            full + partial <= self.n
                && self.credit() == full as u64 * MAX + partial as u64 * PARTIAL + min as u64 * MIN,
            "credit shape",
        )?;
        let credits: Vec<_> = self
            .selected
            .iter()
            .map(|id| json!({"id":id,"sats":self.credits.get(id).copied().unwrap_or(0)}))
            .collect();
        let reviews: Vec<_> = self
            .votes
            .iter()
            .map(|(seat, (vote, tick))| {
                json!({
            "seat":seat,"id":self.roster[*seat],"vote":format!("{vote:?}"),"tick":tick})
            })
            .collect();
        let splits: SResult = make_splits(self.reserve(), self.credit())?;
        Ok(
            json!({"outcome":self.outcome,"principal_before":self.principal,"principal_after":self.principal,
          "n":self.n,"selected":self.selected,"roster":self.roster,"substitutions":self.substitutions,
          "availability_only":min,"partial_reviews":partial,"full_reviews":full,"credits":credits,"reviews":reviews,
          "reserve":self.reserve(),"tight_comparison":self.tight(),"earned":self.credit(),"unused":self.reserve()-self.credit(),
          "reserve_warning":warning(self.reserve(),self.principal),"payer_splits":splits,"funds_moved":false,"payment_authority":false}),
        )
    }
}
type SResult = Vec<Value>;
fn buyer_amount(amount: u64, bp: u64) -> Result<u64> {
    need(bp <= 10000, "invalid share")?;
    Ok((u128::from(amount) * u128::from(bp) / 10000) as u64)
}
fn split(reserve: u64, earned: u64, bp: u64) -> Result<Value> {
    need(earned <= reserve, "overspent")?;
    let br = buyer_amount(reserve, bp)?;
    let sr = reserve - br;
    let be = buyer_amount(earned, bp)?;
    let se = earned - be;
    need(be <= br && se <= sr, "allocation invalid")?;
    Ok(
        json!({"buyer_bp":bp,"buyer_reserved":br,"seller_reserved":sr,"buyer_earned":be,"seller_earned":se,
      "buyer_unused":br-be,"seller_unused":sr-se}),
    )
}
fn make_splits(reserve: u64, earned: u64) -> Result<SResult> {
    SPLITS
        .iter()
        .map(|bp| split(reserve, earned, *bp))
        .collect()
}
fn warning(cost: u64, principal: u64) -> &'static str {
    if u128::from(cost) * 200 <= u128::from(principal) {
        "GREEN_REWARD_RESERVE_ONLY"
    } else if u128::from(cost) * 100 <= u128::from(principal) {
        "AMBER_REWARD_RESERVE_ONLY"
    } else {
        "RED_REWARD_RESERVE_ONLY"
    }
}
fn unfilled(principal: u64, n: usize) -> Result<Value> {
    Ok(
        json!({"outcome":"UNFILLED_OFFER","principal_before":principal,"principal_after":principal,"n":n,
      "selected":[],"roster":[],"substitutions":0,"availability_only":0,"partial_reviews":0,"full_reviews":0,
      "credits":[],"reviews":[],"reserve":0,"tight_comparison":0,"earned":0,"unused":0,
      "reserve_warning":"NO_RESERVATION","payer_splits":make_splits(0,0)?,"funds_moved":false,"payment_authority":false}),
    )
}
fn fixture(
    n: usize,
    principal: u64,
    seed: u64,
    dispute_bp: u64,
    correlated: bool,
    opt_in: u64,
) -> Result<Value> {
    let mut rng = StdRng::seed_from_u64(seed);
    // Paired inputs independent of panel/sponsor: same offered pool, same case
    // events and per-person readiness flags under identical seed.
    let eligible: Vec<_> = (2..POOL)
        .filter(|_| rng.gen_range(0..100) < opt_in)
        .collect();
    let disputed = rng.gen_range(0..10000) < dispute_bp;
    let evidence = rng.gen_range(0..100) < 90;
    let common_outage = rng.gen_range(0..100) < 10;
    let truth: Vec<_> = (0..POOL)
        .map(|_| {
            (
                rng.gen_range(0..100) < 95,
                rng.gen_range(0..100) < 90,
                rng.gen_range(0..100),
                rng.gen_range(0..100),
            )
        })
        .collect();
    let mut result = if eligible.len() < n + 2 {
        unfilled(principal, n)?
    } else {
        let selected = select(&eligible, n, seed ^ 0xB101)?;
        let mut b = Book::new(principal, n, selected.clone())?;
        let responses: BTreeSet<_> = selected
            .iter()
            .copied()
            .filter(|i| truth[*i as usize].1 && !(correlated && common_outage))
            .collect();
        // A qualifying check-in earns the agreed minimum. Later silence/outage
        // does not retrospectively erase a credit or prove breach.
        for id in &selected {
            if truth[*id as usize].0 {
                b.check_in(*id)?;
            }
        }
        if !disputed {
            b.close_ok()?;
        } else {
            b.activate(evidence, &responses)?;
            if b.phase == Phase::Review {
                for (seat, id) in b.roster.clone().into_iter().enumerate() {
                    let (_, _, finish, choice) = truth[id as usize];
                    if finish < 90 {
                        b.record(
                            seat,
                            id,
                            if choice < 45 {
                                Vote::Buyer
                            } else if choice < 90 {
                                Vote::Seller
                            } else {
                                Vote::Inconclusive
                            },
                            30,
                        )?;
                    } else if finish < 95 {
                        b.record(seat, id, Vote::Partial, 30)?;
                    }
                }
                b.finish()?;
            }
        }
        b.report()?
    };
    result["seed"] = json!(seed);
    result["eligible_count"] = json!(eligible.len());
    result["opt_in_assumption_percent"] = json!(opt_in);
    result["eligible_ids"] = json!(eligible);
    result["dispute_assumption_bp"] = json!(dispute_bp);
    result["correlated_outage_regime"] = json!(correlated);
    result["disputed"] = json!(disputed);
    result["evidence_complete_flag"] = json!(evidence);
    result["common_outage_applied"] = json!(correlated && common_outage);
    Ok(result)
}
fn number(v: &Value, k: &str) -> Result<u64> {
    v[k].as_u64()
        .ok_or_else(|| format!("missing integer {k}").into())
}
fn verify_case(v: &Value) -> Result<()> {
    let p = number(v, "principal_before")?;
    let r = number(v, "reserve")?;
    let e = number(v, "earned")?;
    let u = number(v, "unused")?;
    let n = number(v, "n")?;
    need(matches!(n, 7 | 10) && p > 0, "invalid policy")?;
    need(
        p == number(v, "principal_after")?
            && e.checked_add(u) == Some(r)
            && v["funds_moved"] == false
            && v["payment_authority"] == false,
        "conservation/authority",
    )?;
    let selected = v["selected"].as_array().ok_or("selection")?;
    let mut ids = BTreeSet::new();
    for id in selected {
        need(
            id.as_u64()
                .is_some_and(|x| (2..u64::from(POOL)).contains(&x))
                && ids.insert(id.as_u64().unwrap()),
            "selected identity",
        )?;
    }
    need(
        (selected.is_empty() && r == 0) || (selected.len() == n as usize + 2 && r == (n + 2) * MAX),
        "reserve mismatch",
    )?;
    let roster = v["roster"].as_array().ok_or("roster")?;
    let mut active = BTreeSet::new();
    need(
        roster.is_empty() || roster.len() == n as usize,
        "partial roster",
    )?;
    for id in roster {
        let id = id.as_u64().ok_or("roster id")?;
        need(ids.contains(&id) && active.insert(id), "roster identity")?;
    }
    let mut credited = BTreeSet::new();
    let mut sum = 0u64;
    let mut c = [0u64; 3];
    for row in v["credits"].as_array().ok_or("credits")? {
        let id = number(row, "id")?;
        let s = number(row, "sats")?;
        need(
            ids.contains(&id) && credited.insert(id),
            "unexpected credit identity",
        )?;
        match s {
            0 => {}
            MIN => c[0] += 1,
            PARTIAL => {
                need(active.contains(&id), "partial outside roster")?;
                c[1] += 1
            }
            MAX => {
                need(active.contains(&id), "full outside roster")?;
                c[2] += 1
            }
            _ => return Err("unexpected entitlement".into()),
        }
        sum = sum.checked_add(s).ok_or("overflow")?;
    }
    need(
        credited == ids
            && sum == e
            && c == [
                number(v, "availability_only")?,
                number(v, "partial_reviews")?,
                number(v, "full_reviews")?,
            ]
            && c[1] + c[2] <= n,
        "credit mismatch",
    )?;
    let credit_by_id: BTreeMap<u64, u64> = v["credits"]
        .as_array()
        .ok_or("credits")?
        .iter()
        .map(|x| Ok((number(x, "id")?, number(x, "sats")?)))
        .collect::<Result<_>>()?;
    let mut seats = BTreeSet::new();
    let mut b_votes = 0;
    let mut s_votes = 0;
    let mut reviews = 0;
    let mut parts = 0;
    for row in v["reviews"].as_array().ok_or("reviews")? {
        let seat = number(row, "seat")? as usize;
        let id = number(row, "id")?;
        need(
            roster.get(seat).and_then(Value::as_u64) == Some(id)
                && seats.insert(seat)
                && number(row, "tick")? < u64::from(DEADLINE),
            "invalid review record",
        )?;
        match row["vote"].as_str() {
            Some("Buyer") => {
                b_votes += 1;
                reviews += 1;
                need(credit_by_id.get(&id) == Some(&MAX), "buyer review credit")?;
            }
            Some("Seller") => {
                s_votes += 1;
                reviews += 1;
                need(credit_by_id.get(&id) == Some(&MAX), "seller review credit")?;
            }
            Some("Inconclusive") => {
                reviews += 1;
                need(credit_by_id.get(&id) == Some(&MAX), "inconclusive credit")?;
            }
            Some("Partial") => {
                parts += 1;
                need(credit_by_id.get(&id) == Some(&PARTIAL), "partial credit")?;
            }
            _ => return Err("unknown review vote".into()),
        }
    }
    need(reviews == c[2] && parts == c[1], "review count mismatch")?;
    if !roster.is_empty() {
        let q = if n == 7 { 5 } else { 7 };
        let expected = if b_votes >= q {
            "RECOMMEND_BUYER_ONLY"
        } else if s_votes >= q {
            "RECOMMEND_SELLER_ONLY"
        } else {
            "REFER_NO_DIRECTIONAL_QUORUM"
        };
        need(v["outcome"] == expected, "quorum outcome mismatch")?;
    }
    need(
        v["payer_splits"] == json!(make_splits(r, e)?),
        "payer allocation mismatch",
    )?;
    if v["outcome"] == "BUYER_ACCEPTED_AVAILABILITY_ONLY"
        || v["outcome"] == "REFER_INCOMPLETE_EVIDENCE"
        || v["outcome"] == "REFER_INSUFFICIENT_RESPONSES"
    {
        need(
            c[1] + c[2] == 0 && roster.is_empty(),
            "review credited without activation",
        )?;
    }
    Ok(())
}
#[derive(Default)]
struct Aggregate {
    cases: u64,
    reserve: u64,
    earned: u64,
    unused: u64,
    disputed: u64,
    substitutions: u64,
    full: u64,
    partial: u64,
    min: u64,
    outcomes: BTreeMap<String, u64>,
    payer_totals: BTreeMap<u64, [u64; 6]>,
}
impl Aggregate {
    fn add(&mut self, v: &Value) -> Result<()> {
        verify_case(v)?;
        self.cases += 1;
        self.reserve += number(v, "reserve")?;
        self.earned += number(v, "earned")?;
        self.unused += number(v, "unused")?;
        self.disputed += u64::from(v["disputed"] == true);
        self.substitutions += number(v, "substitutions")?;
        self.full += number(v, "full_reviews")?;
        self.partial += number(v, "partial_reviews")?;
        self.min += number(v, "availability_only")?;
        *self
            .outcomes
            .entry(v["outcome"].as_str().ok_or("outcome")?.to_owned())
            .or_default() += 1;
        for s in v["payer_splits"].as_array().ok_or("splits")? {
            let totals = self.payer_totals.entry(number(s, "buyer_bp")?).or_default();
            for (i, key) in [
                "buyer_reserved",
                "seller_reserved",
                "buyer_earned",
                "seller_earned",
                "buyer_unused",
                "seller_unused",
            ]
            .iter()
            .enumerate()
            {
                totals[i] += number(s, key)?;
            }
        }
        Ok(())
    }
    fn value(&self) -> Value {
        let split:Vec<_>=self.payer_totals.iter().map(|(bp,v)|json!({"buyer_bp":bp,"buyer_reserved":v[0],"seller_reserved":v[1],"buyer_earned":v[2],"seller_earned":v[3],"buyer_unused":v[4],"seller_unused":v[5]})).collect();
        json!({"cases":self.cases,"disputed":self.disputed,"outcomes":self.outcomes,"reserve":self.reserve,"earned":self.earned,"unused":self.unused,
        "substitutions":self.substitutions,"full_reviews":self.full,"partial_reviews":self.partial,"availability_only":self.min,"payer_totals":split})
    }
}
fn key(v: &Value) -> Result<String> {
    Ok(format!(
        "{}-{}-{}-{}",
        number(v, "n")?,
        number(v, "dispute_assumption_bp")?,
        number(v, "opt_in_assumption_percent")?,
        if v["correlated_outage_regime"] == true {
            "correlated"
        } else {
            "independent"
        }
    ))
}
fn slider_quotes() -> Vec<Value> {
    // Research presets, not empirical demand or a dynamically changed contract.
    [(750u64, 5000u64), (500, 5500), (250, 6000), (100, 6500)]
        .into_iter()
        .flat_map(|(min, max)| {
            [7u64, 10].into_iter().map(move |n| {
                let base = (n + 2) * min;
                let full = n * max + 2 * min;
                let conservative = (n + 2) * max;
                let expected_5_numerator = base * 95 + full * 5;
                json!({"minimum":min,"maximum_inclusive":max,"n":n,"no_dispute":base,
                "all_primary_review":full,"conservative_reserve":conservative,
                "expected_at_5pct_numerator":expected_5_numerator,"expected_denominator":100,
                "min_principal_for_half_percent_reserve":conservative*200,
                "quote_only_not_ledger_replay":true})
            })
        })
        .collect()
}
fn summary(groups: BTreeMap<String, Aggregate>) -> Value {
    let values: BTreeMap<_, _> = groups.into_iter().map(|(k, a)| (k, a.value())).collect();
    json!({"scope":"synthetic seeded offline trajectory model, not empirical or payment authority",
      "pool_id_count":POOL,"excluded_party_ids":[0,1],"cases_per_regime":CASES,"minimum_sats":MIN,"maximum_inclusive_sats":MAX,
      "partial_inclusive_sats":PARTIAL,"standbys":2,"availability_check_in_percent":95,"response_percent":90,
      "evidence_complete_percent":90,"common_outage_percent_if_enabled":10,"candidate_opt_in_percent":[2,5], "sampled_direction_percent":{"buyer":45,"seller":45,"inconclusive":10},
      "completion_percent":90,"partial_percent":5,"dispute_bp":[0,500,2000,10000],"slider_quotes":slider_quotes(),"groups":values,"funds_moved":false})
}
fn write_new(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut f = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    Ok(())
}
fn run(dir: &Path) -> Result<()> {
    fs::create_dir(dir)?;
    let mut log = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(dir.join("cases.jsonl"))?;
    let mut groups = BTreeMap::<String, Aggregate>::new();
    for n in [7, 10] {
        for dispute_bp in [0, 500, 2000, 10000] {
            for correlated in [false, true] {
                for opt_in in [2, 5] {
                    for i in 0..CASES {
                        let principal = [1_000_000, 5_000_000, 10_000_000, 50_000_000, 100_000_000]
                            [i as usize % 5];
                        let v = fixture(n, principal, 10_000 + i, dispute_bp, correlated, opt_in)?;
                        groups.entry(key(&v)?).or_default().add(&v)?;
                        log.write_all(serde_json::to_string(&v)?.as_bytes())?;
                        log.write_all(b"\n")?;
                    }
                }
            }
        }
    }
    log.sync_all()?;
    let report = summary(groups);
    write_new(
        &dir.join("report.json"),
        &serde_json::to_vec_pretty(&report)?,
    )?;
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}
fn verify(dir: &Path) -> Result<()> {
    need(
        fs::metadata(dir.join("cases.jsonl"))?.len() <= 64 * 1024 * 1024,
        "oversized synthetic log",
    )?;
    let mut groups = BTreeMap::<String, Aggregate>::new();
    let mut seen = BTreeSet::new();
    for line in BufReader::new(fs::File::open(dir.join("cases.jsonl"))?).lines() {
        let line = line?;
        need(line.len() < 65536, "case record too large")?;
        let v: Value = serde_json::from_str(&line)?;
        let k = key(&v)?;
        let seed = number(&v, "seed")?;
        need((10_000..10_000 + CASES).contains(&seed), "unexpected seed")?;
        let n = number(&v, "n")?;
        let dispute = number(&v, "dispute_assumption_bp")?;
        let opt_in = number(&v, "opt_in_assumption_percent")?;
        let correlated = v["correlated_outage_regime"]
            .as_bool()
            .ok_or("regime boolean")?;
        let principal = [1_000_000, 5_000_000, 10_000_000, 50_000_000, 100_000_000]
            [(seed - 10_000) as usize % 5];
        need(
            matches!(n, 7 | 10)
                && matches!(dispute, 0 | 500 | 2000 | 10000)
                && matches!(opt_in, 2 | 5)
                && number(&v, "principal_before")? == principal,
            "unexpected regime or principal",
        )?;
        let expected = fixture(n as usize, principal, seed, dispute, correlated, opt_in)?;
        need(v == expected, "seeded trajectory mismatch")?;
        need(seen.insert((k.clone(), seed)), "duplicate case")?;
        groups.entry(k).or_default().add(&v)?;
    }
    need(
        groups.len() == 32 && groups.values().all(|a| a.cases == CASES),
        "missing regime or case count",
    )?;
    let report = summary(groups);
    let stored: Value = serde_json::from_reader(fs::File::open(dir.join("report.json"))?)?;
    need(stored == report, "aggregate mismatch")?;
    println!(
        "VERIFIED_SYNTHETIC_STANDBY_LEDGER: {} cases; no actual funds",
        seen.len()
    );
    Ok(())
}
fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let result = match args.as_slice() {
        [op, dir] if op == "run" => run(Path::new(dir)),
        [op, dir] if op == "verify" => verify(Path::new(dir)),
        _ => Err("usage: run NEW_DIRECTORY | verify DIRECTORY".into()),
    };
    if let Err(e) = result {
        eprintln!("STOP: {e}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn book(n: usize) -> Book {
        let selected = (2..2 + (n + 2) as u16).collect();
        Book::new(50_000_000, n, selected).unwrap()
    }
    fn ready(b: &mut Book) {
        for id in b.selected.clone() {
            b.check_in(id).unwrap();
        }
    }
    fn all(b: &Book) -> BTreeSet<u16> {
        b.selected.iter().copied().collect()
    }
    #[test]
    fn seeded_unique_and_order_independent() {
        let mut pool: Vec<_> = (2..POOL).collect();
        let a = select(&pool, 7, 42).unwrap();
        pool.reverse();
        assert_eq!(a, select(&pool, 7, 42).unwrap());
        assert_eq!(a.iter().collect::<BTreeSet<_>>().len(), 9);
        assert_ne!(a, select(&pool, 7, 43).unwrap());
        assert!(select(&[2; 9], 7, 42).is_err());
        assert!(select(&[2, 3], 7, 42).is_err());
    }
    #[test]
    fn no_dispute_only_minimum() {
        for n in [7, 10] {
            let mut b = book(n);
            ready(&mut b);
            b.check_in(2).unwrap();
            b.close_ok().unwrap();
            assert_eq!(b.credit(), (n as u64 + 2) * MIN);
            assert!(b.activate(true, &all(&b)).is_err());
            verify_case(&b.report().unwrap()).unwrap();
        }
    }
    #[test]
    fn unselected_and_no_check_in() {
        let mut b = book(7);
        assert!(b.check_in(499).is_err());
        b.close_ok().unwrap();
        assert_eq!(b.credit(), 0);
    }
    #[test]
    fn full_inclusive() {
        for n in [7, 10] {
            let mut b = book(n);
            ready(&mut b);
            b.activate(true, &all(&b)).unwrap();
            for (s, id) in b.roster.clone().into_iter().enumerate() {
                b.record(s, id, Vote::Buyer, 20).unwrap();
            }
            b.finish().unwrap();
            assert_eq!(b.credit(), n as u64 * MAX + 2 * MIN);
            assert_eq!(b.outcome, "RECOMMEND_BUYER_ONLY");
            assert!(b.record(0, 2, Vote::Buyer, 20).is_err());
            verify_case(&b.report().unwrap()).unwrap();
        }
    }
    #[test]
    fn evidence_missing_no_activation() {
        let mut b = book(7);
        ready(&mut b);
        b.activate(false, &all(&b)).unwrap();
        assert_eq!(b.credit(), 2250);
        assert_eq!(b.outcome, "REFER_INCOMPLETE_EVIDENCE");
    }
    #[test]
    fn two_substitutes_then_freeze() {
        let mut b = book(7);
        ready(&mut b);
        let mut response = all(&b);
        response.remove(&2);
        response.remove(&3);
        b.activate(true, &response).unwrap();
        assert_eq!(b.substitutions, 2);
        assert_eq!(b.roster[0], 9);
        assert_eq!(b.roster[1], 10);
        assert!(b.activate(true, &response).is_err());
        assert!(b.record(0, 2, Vote::Buyer, 20).is_err());
        b.record(0, 9, Vote::Buyer, 20).unwrap();
        assert_eq!(b.credit(), 2250 + 5750);
    }
    #[test]
    fn three_absent_referral() {
        let mut b = book(7);
        ready(&mut b);
        let mut response = all(&b);
        for i in [2, 3, 4] {
            response.remove(&i);
        }
        b.activate(true, &response).unwrap();
        assert_eq!(b.outcome, "REFER_INSUFFICIENT_RESPONSES");
        assert!(b.roster.is_empty());
        assert_eq!(b.credit(), 2250);
    }
    #[test]
    fn late_replay_conflict_atomic() {
        let mut b = book(7);
        ready(&mut b);
        b.activate(true, &all(&b)).unwrap();
        assert!(b.record(0, 2, Vote::Buyer, DEADLINE).is_err());
        assert_eq!(b.credit(), 2250);
        b.record(0, 2, Vote::Inconclusive, DEADLINE - 1).unwrap();
        let c = b.credit();
        b.record(0, 2, Vote::Inconclusive, DEADLINE - 1).unwrap();
        assert_eq!(b.credit(), c);
        assert!(b.record(0, 2, Vote::Seller, DEADLINE - 1).is_err());
        assert!(b.record(0, 2, Vote::Inconclusive, 10).is_err());
        assert_eq!(b.credit(), c);
    }
    #[test]
    fn partial_and_no_quorum() {
        let mut b = book(7);
        ready(&mut b);
        b.activate(true, &all(&b)).unwrap();
        for (s, id) in b.roster.clone().into_iter().enumerate() {
            b.record(
                s,
                id,
                if s < 4 {
                    Vote::Buyer
                } else if s < 6 {
                    Vote::Inconclusive
                } else {
                    Vote::Partial
                },
                30,
            )
            .unwrap();
        }
        b.finish().unwrap();
        assert_eq!(b.outcome, "REFER_NO_DIRECTIONAL_QUORUM");
        assert_eq!(b.credit(), 6 * MAX + PARTIAL + 2 * MIN);
        verify_case(&b.report().unwrap()).unwrap();
    }
    #[test]
    fn quorum_10_boundary() {
        for matches in [6, 7] {
            let mut b = book(10);
            ready(&mut b);
            b.activate(true, &all(&b)).unwrap();
            for (s, id) in b.roster.clone().into_iter().enumerate() {
                b.record(
                    s,
                    id,
                    if s < matches {
                        Vote::Seller
                    } else {
                        Vote::Buyer
                    },
                    30,
                )
                .unwrap();
            }
            b.finish().unwrap();
            assert_eq!(b.credit(), 60500);
            assert_eq!(
                b.outcome,
                if matches == 7 {
                    "RECOMMEND_SELLER_ONLY"
                } else {
                    "REFER_NO_DIRECTIONAL_QUORUM"
                }
            );
        }
    }
    #[test]
    fn shares_conserve_odd_amounts() {
        for bp in 0..=10000 {
            let v = split(54001, 42501, bp).unwrap();
            let n = |k| v[k].as_u64().unwrap();
            assert_eq!(n("buyer_reserved") + n("seller_reserved"), 54001);
            assert_eq!(n("buyer_earned") + n("seller_earned"), 42501);
            assert_eq!(n("buyer_unused") + n("seller_unused"), 11500);
            assert_eq!(n("buyer_reserved"), n("buyer_earned") + n("buyer_unused"));
            assert_eq!(
                n("seller_reserved"),
                n("seller_earned") + n("seller_unused")
            );
        }
    }
    #[test]
    fn payer_change_not_selection() {
        let b = fixture(7, 50_000_000, 10001, 500, false, 5).unwrap();
        assert_eq!(b["payer_splits"].as_array().unwrap().len(), 4);
        verify_case(&b).unwrap();
        assert_eq!(b, fixture(7, 50_000_000, 10001, 500, false, 5).unwrap());
    }
    #[test]
    fn warnings_boundaries() {
        assert_eq!(warning(54000, 10_800_000), "GREEN_REWARD_RESERVE_ONLY");
        assert_eq!(warning(54000, 10_799_999), "AMBER_REWARD_RESERVE_ONLY");
        assert_eq!(warning(54000, 5_399_999), "RED_REWARD_RESERVE_ONLY");
    }
    #[test]
    fn readback_rejects_tamper() {
        let mut b = book(7);
        ready(&mut b);
        b.close_ok().unwrap();
        let mut v = b.report().unwrap();
        v["earned"] = json!(2251);
        assert!(verify_case(&v).is_err());
    }
    #[test]
    fn bounded_slider_exact_quotes() {
        let q = slider_quotes();
        assert_eq!(q.len(), 8);
        for n in [7, 10] {
            let rows: Vec<_> = q.iter().filter(|v| v["n"] == n).collect();
            for pair in rows.windows(2) {
                assert!(number(pair[0], "minimum").unwrap() > number(pair[1], "minimum").unwrap());
                assert!(
                    number(pair[0], "maximum_inclusive").unwrap()
                        < number(pair[1], "maximum_inclusive").unwrap()
                );
            }
            for row in rows {
                let m = number(row, "minimum").unwrap();
                let x = number(row, "maximum_inclusive").unwrap();
                assert!(m <= x && m >= 100 && x <= 6500);
                assert_eq!(
                    number(row, "conservative_reserve").unwrap(),
                    (u64::from(n as u32) + 2) * x
                );
                for bp in SPLITS {
                    split(
                        number(row, "conservative_reserve").unwrap(),
                        number(row, "all_primary_review").unwrap(),
                        bp,
                    )
                    .unwrap();
                }
            }
        }
    }
}
