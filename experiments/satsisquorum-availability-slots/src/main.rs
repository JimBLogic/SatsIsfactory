use rand::{rngs::StdRng, seq::SliceRandom, Rng, SeedableRng};
use serde_json::json;
use std::{
    collections::BTreeSet,
    fs,
    io::{BufWriter, Write},
    path::PathBuf,
};
const PEOPLE: usize = 500;
const SHIFTS: usize = 6;
const SPAN: u32 = 120;
const MIN: u64 = 250;
const FULL: u64 = 6000;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct Window {
    start: u32,
    end: u32,
}
impl Window {
    fn valid(self) -> bool {
        self.start < self.end
    }
    fn overlaps(self, b: Self) -> bool {
        self.start < b.end && b.start < self.end
    }
    fn within(self, b: Self) -> bool {
        self.valid() && b.valid() && self.start >= b.start && self.end <= b.end
    }
}
#[derive(Clone, Debug)]
struct Book {
    held: Vec<Vec<Window>>,
}
impl Book {
    fn new(n: usize) -> Self {
        Self {
            held: vec![vec![]; n],
        }
    }
    fn free(&self, id: usize, w: Window) -> bool {
        w.valid()
            && self
                .held
                .get(id)
                .is_some_and(|v| v.iter().all(|h| !h.overlaps(w)))
    }
    // One in-memory logical transaction: validate the entire roster before mutation.
    // Not a distributed lock, signed lease, or proof of cross-process atomicity.
    fn reserve(&mut self, ids: &[usize], w: Window) -> bool {
        let set: BTreeSet<_> = ids.iter().copied().collect();
        if ids.is_empty() || set.len() != ids.len() || !ids.iter().all(|&id| self.free(id, w)) {
            return false;
        }
        for &id in ids {
            self.held[id].push(w);
        }
        true
    }
}
#[derive(Clone)]
struct Actor {
    declared: u32,
    confirm: u32,
    valid: bool,
}
#[derive(Clone)]
struct Case {
    rank: Vec<usize>,
    dispute: bool,
    evidence: bool,
}
#[derive(Clone)]
struct Shift {
    actors: Vec<Actor>,
    cases: Vec<Case>,
}
fn fixture(seed: u64) -> Vec<Shift> {
    let mut r = StdRng::seed_from_u64(seed);
    (0..SHIFTS)
        .map(|_| {
            let actors = (0..PEOPLE)
                .map(|_| Actor {
                    declared: r.gen_range(0..10000),
                    confirm: r.gen_range(0..100),
                    valid: r.gen_ratio(9, 10),
                })
                .collect();
            let cases = (0..12)
                .map(|_| {
                    let mut rank: Vec<_> = (0..PEOPLE).collect();
                    rank.shuffle(&mut r);
                    Case {
                        rank,
                        dispute: r.gen_ratio(1, 5),
                        evidence: r.gen_ratio(9, 10),
                    }
                })
                .collect();
            Shift { actors, cases }
        })
        .collect()
}
#[derive(Clone, Copy)]
struct Config {
    n: usize,
    s: usize,
    load: usize,
    opt: u32,
    confirm: u32,
    guard: bool,
    strict: bool,
}
#[derive(Debug)]
struct Outcome {
    status: &'static str,
    declared: usize,
    confirmed: usize,
    free: usize,
    roster: Vec<usize>,
    full: Vec<usize>,
    conflicts: usize,
    earned: u64,
    reserve: u64,
}
fn allocate(
    c: Config,
    sh: &Shift,
    case: &Case,
    book: &mut Book,
    w: Window,
    availability: Window,
) -> Outcome {
    let mut o = Outcome {
        status: "invalid_window",
        declared: 0,
        confirmed: 0,
        free: 0,
        roster: vec![],
        full: vec![],
        conflicts: 0,
        earned: 0,
        reserve: (c.n + c.s) as u64 * FULL,
    };
    if !w.within(availability) {
        return o;
    }
    let declared = |id: usize| sh.actors[id].declared < c.opt;
    let confirmed = |id: usize| declared(id) && sh.actors[id].confirm < c.confirm;
    o.declared = (0..sh.actors.len()).filter(|&id| declared(id)).count();
    o.confirmed = (0..sh.actors.len()).filter(|&id| confirmed(id)).count();
    o.free = (0..sh.actors.len())
        .filter(|&id| confirmed(id) && book.free(id, w))
        .count();
    let eligible: Vec<_> = case
        .rank
        .iter()
        .copied()
        .filter(|&id| confirmed(id) && (!c.guard || book.free(id, w)))
        .take(c.n + c.s)
        .collect();
    let need = if c.strict { c.n + c.s } else { c.n };
    if eligible.len() < need {
        o.status = "capacity_shortage";
        return o;
    }
    o.conflicts = eligible.iter().filter(|&&id| !book.free(id, w)).count();
    if !book.reserve(&eligible, w) {
        o.status = "late_conflict";
        return o;
    }
    o.roster = eligible;
    if case.dispute && case.evidence {
        o.full = o
            .roster
            .iter()
            .take(c.n)
            .copied()
            .filter(|&id| sh.actors[id].valid)
            .collect();
    }
    o.earned = o.roster.len() as u64 * MIN + o.full.len() as u64 * (FULL - MIN);
    o.status = if !case.dispute {
        "availability_only"
    } else if o.full.len() >= if c.n == 7 { 5 } else { 7 } {
        "completion_threshold"
    } else {
        "referral"
    };
    o
}
fn verify(c: Config, o: &Outcome, book: &Book, w: Window) {
    let set: BTreeSet<_> = o.roster.iter().copied().collect();
    let full: BTreeSet<_> = o.full.iter().copied().collect();
    assert_eq!(set.len(), o.roster.len());
    assert_eq!(full.len(), o.full.len());
    assert!(
        full.is_subset(&set)
            && o.full
                .iter()
                .all(|id| o.roster.iter().take(c.n).any(|x| x == id))
    );
    assert!(
        o.earned <= o.reserve
            && o.earned == o.roster.len() as u64 * MIN + o.full.len() as u64 * (FULL - MIN)
    );
    assert!(o.free <= o.confirmed && o.confirmed <= o.declared);
    assert!(o.roster.iter().all(|&id| book.held[id].contains(&w)));
    if c.guard {
        assert_eq!(o.conflicts, 0);
    }
    if o.roster.is_empty() {
        assert_eq!(o.earned, 0);
    }
    for share in [0u64, 3333, 5000, 10000] {
        let b = o.reserve * share / 10000;
        let e = o.earned * share / 10000;
        assert!(e <= b && o.earned - e <= o.reserve - b);
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = PathBuf::from(std::env::args().nth(1).ok_or("Pass new output directory")?);
    fs::create_dir(&dir)?;
    let mut logs = BufWriter::new(fs::File::create(dir.join("cases.jsonl"))?);
    let inputs: Vec<_> = (0..50).map(fixture).collect();
    let mut rows = vec![];
    let mut total = 0;
    for n in [7, 10] {
        for load in [1, 4, 12] {
            for opt in [200, 500, 1000] {
                for confirm in [60, 90] {
                    for guard in [false, true] {
                        for strict in [false, true] {
                            let c = Config {
                                n,
                                s: 2,
                                load,
                                opt,
                                confirm,
                                guard,
                                strict,
                            };
                            let (
                                mut admitted,
                                mut shortage,
                                mut conflict,
                                mut conflicting_seats,
                                mut disputed,
                                mut admitted_disputes,
                                mut completion,
                                mut referrals,
                                mut earned,
                                mut full_reviews,
                                mut paid_seats,
                                mut free_sum,
                                mut confirmed_sum,
                            ) = (0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0);
                            for (seed, shifts) in inputs.iter().enumerate() {
                                let mut book = Book::new(PEOPLE);
                                for (shift, sh) in shifts.iter().enumerate() {
                                    let w = Window {
                                        start: shift as u32 * SPAN,
                                        end: (shift as u32 + 1) * SPAN,
                                    };
                                    for (case_id, case) in sh.cases.iter().take(c.load).enumerate()
                                    {
                                        let o = allocate(c, sh, case, &mut book, w, w);
                                        verify(c, &o, &book, w);
                                        if case.dispute {
                                            disputed += 1;
                                        }
                                        if !o.roster.is_empty() {
                                            admitted += 1;
                                            if case.dispute {
                                                admitted_disputes += 1;
                                            }
                                        }
                                        match o.status {
                                            "capacity_shortage" => shortage += 1,
                                            "late_conflict" => {
                                                conflict += 1;
                                                conflicting_seats += o.conflicts;
                                            }
                                            "completion_threshold" => completion += 1,
                                            "referral" => referrals += 1,
                                            "availability_only" => {}
                                            _ => panic!("invalid fixture"),
                                        }
                                        earned += o.earned;
                                        full_reviews += o.full.len();
                                        paid_seats += o.roster.len();
                                        free_sum += o.free;
                                        confirmed_sum += o.confirmed;
                                        writeln!(
                                            logs,
                                            "{}",
                                            json!({"n":n,"load":load,"opt":opt,"confirm":confirm,"guard":guard,"strict":strict,"seed":seed,"shift":shift,"case":case_id,"window":[w.start,w.end],"dispute":case.dispute,"evidence":case.evidence,"status":o.status,"declared":o.declared,"confirmed":o.confirmed,"free":o.free,"roster":o.roster,"full":o.full,"conflicts":o.conflicts,"earned":o.earned,"reserve":o.reserve})
                                        )?;
                                        total += 1;
                                    }
                                }
                                for windows in &book.held {
                                    for (j, a) in windows.iter().enumerate() {
                                        assert!(windows[j + 1..].iter().all(|b| !a.overlaps(*b)));
                                    }
                                }
                            }
                            rows.push(json!({"n":n,"s":2,"load":load,"opt":opt,"confirm":confirm,"guard":guard,"strict":strict,"cases":50*SHIFTS*load,"admitted":admitted,"shortage":shortage,"late_conflicts":conflict,"conflicting_seats":conflicting_seats,"disputed":disputed,"admitted_disputes":admitted_disputes,"completion_threshold":completion,"referrals":referrals,"earned":earned,"full_reviews":full_reviews,"paid_seats":paid_seats,"free_sum":free_sum,"confirmed_sum":confirmed_sum}));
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
            &json!({"scope":"offline synthetic availability; in-memory logical reservations, not distributed locks or payments","cases":total,"rows":rows}),
        )?,
    )?;
    println!("{total} cases; 4 sponsor splits verified per case");
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    fn w(a: u32, b: u32) -> Window {
        Window { start: a, end: b }
    }
    fn cfg() -> Config {
        Config {
            n: 7,
            s: 2,
            load: 4,
            opt: 500,
            confirm: 90,
            guard: true,
            strict: true,
        }
    }
    fn sh(n: usize) -> Shift {
        Shift {
            actors: (0..n)
                .map(|_| Actor {
                    declared: 0,
                    confirm: 0,
                    valid: true,
                })
                .collect(),
            cases: vec![],
        }
    }
    fn case(n: usize, dispute: bool) -> Case {
        Case {
            rank: (0..n).collect(),
            dispute,
            evidence: true,
        }
    }
    #[test]
    fn overlap() {
        let mut b = Book::new(2);
        assert!(b.reserve(&[0], w(0, 120)));
        assert!(!b.reserve(&[0], w(119, 180)));
        assert!(b.reserve(&[0], w(120, 240)));
    }
    #[test]
    fn atomic_refusal() {
        let mut b = Book::new(3);
        assert!(b.reserve(&[1], w(0, 120)));
        assert!(!b.reserve(&[0, 1, 2], w(0, 120)));
        assert!(b.free(0, w(0, 120)) && b.free(2, w(0, 120)));
    }
    #[test]
    fn duplicate() {
        let mut b = Book::new(2);
        assert!(!b.reserve(&[0, 0], w(0, 120)));
        assert!(b.free(0, w(0, 120)));
    }
    #[test]
    fn invalid_bounds() {
        let mut b = Book::new(2);
        assert!(!b.reserve(&[0], w(120, 120)));
        assert!(!b.reserve(&[2], w(0, 120)));
        assert!(!b.reserve(&[], w(0, 120)));
    }
    #[test]
    fn availability_scope() {
        let s = sh(9);
        let mut b = Book::new(9);
        let o = allocate(cfg(), &s, &case(9, true), &mut b, w(0, 121), w(0, 120));
        assert_eq!((o.status, o.earned), ("invalid_window", 0));
    }
    #[test]
    fn full_panel() {
        let s = sh(9);
        let mut b = Book::new(9);
        let x = w(0, 120);
        let o = allocate(cfg(), &s, &case(9, true), &mut b, x, x);
        verify(cfg(), &o, &b, x);
        assert_eq!(
            (o.earned, o.full.len(), o.status),
            (42500, 7, "completion_threshold")
        );
    }
    #[test]
    fn two_distinct_panels() {
        let s = sh(18);
        let mut b = Book::new(18);
        let x = w(0, 120);
        let a = allocate(cfg(), &s, &case(18, true), &mut b, x, x);
        let z = allocate(cfg(), &s, &case(18, true), &mut b, x, x);
        assert_eq!(a.roster.len(), 9);
        assert_eq!(z.roster.len(), 9);
        assert!(a.roster.iter().all(|id| !z.roster.contains(id)));
    }
    #[test]
    fn shortage_no_credit() {
        let s = sh(9);
        let mut b = Book::new(9);
        let x = w(0, 120);
        allocate(cfg(), &s, &case(9, false), &mut b, x, x);
        let o = allocate(cfg(), &s, &case(9, true), &mut b, x, x);
        assert_eq!((o.status, o.earned), ("capacity_shortage", 0));
    }
    #[test]
    fn late_conflict_no_credit() {
        let s = sh(18);
        let mut b = Book::new(18);
        let x = w(0, 120);
        let mut c = cfg();
        c.guard = false;
        allocate(c, &s, &case(18, false), &mut b, x, x);
        let o = allocate(c, &s, &case(18, true), &mut b, x, x);
        assert_eq!((o.status, o.earned, o.conflicts), ("late_conflict", 0, 9));
        assert!(b.free(17, x));
    }
    #[test]
    fn flexible() {
        let s = sh(7);
        let mut c = cfg();
        c.strict = false;
        let mut b = Book::new(7);
        let x = w(0, 120);
        let o = allocate(c, &s, &case(7, false), &mut b, x, x);
        assert_eq!((o.roster.len(), o.earned), (7, 1750));
    }
    #[test]
    fn confirmation_required() {
        let mut s = sh(9);
        s.actors[0].confirm = 90;
        let mut b = Book::new(9);
        let x = w(0, 120);
        let o = allocate(cfg(), &s, &case(9, false), &mut b, x, x);
        assert_eq!(
            (o.status, o.confirmed, o.earned),
            ("capacity_shortage", 8, 0)
        );
    }
    #[test]
    fn declaration_required() {
        let mut s = sh(9);
        s.actors[0].declared = 500;
        let mut b = Book::new(9);
        let x = w(0, 120);
        let o = allocate(cfg(), &s, &case(9, false), &mut b, x, x);
        assert_eq!((o.status, o.declared), ("capacity_shortage", 8));
    }
    #[test]
    fn no_evidence() {
        let s = sh(9);
        let mut b = Book::new(9);
        let x = w(0, 120);
        let mut c = case(9, true);
        c.evidence = false;
        let o = allocate(cfg(), &s, &c, &mut b, x, x);
        assert_eq!((o.status, o.earned), ("referral", 2250));
    }
    #[test]
    fn incomplete_reviews() {
        let mut s = sh(9);
        for a in s.actors.iter_mut().take(3) {
            a.valid = false;
        }
        let mut b = Book::new(9);
        let x = w(0, 120);
        let o = allocate(cfg(), &s, &case(9, true), &mut b, x, x);
        assert_eq!((o.status, o.full.len(), o.earned), ("referral", 4, 25250));
    }
    #[test]
    fn no_dispute() {
        let s = sh(9);
        let mut b = Book::new(9);
        let x = w(0, 120);
        let o = allocate(cfg(), &s, &case(9, false), &mut b, x, x);
        assert_eq!((o.status, o.earned), ("availability_only", 2250));
    }
    #[test]
    fn next_shift_reuse() {
        let s = sh(9);
        let mut b = Book::new(9);
        for x in [w(0, 120), w(120, 240)] {
            let o = allocate(cfg(), &s, &case(9, false), &mut b, x, x);
            assert_eq!(o.earned, 2250);
        }
    }
}
