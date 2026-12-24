use std::collections::{BTreeMap, BTreeSet};

const PANEL: [u8; 7] = [1, 2, 3, 4, 5, 6, 7];
const BUDGET: u64 = 50_000;
const START: u64 = 10;
const END: u64 = 20;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Coord {
    X,
    Y,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Context {
    case: u64,
    round: u64,
    coord: Coord,
    epoch: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Vote {
    Buyer,
    Seller,
    Inconclusive,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Outcome {
    SellerRecommendation,
    BuyerRecommendation,
    NoQuorum,
    ReferEvidence,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Grant {
    case: u64,
    round: u64,
    dossier: u64,
    recipient: u8,
    from: u64,
    until: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Model {
    ctx: Context,
    revision: u64,
    online: bool,
    ack: bool,
    acceptance: bool,
    dossier: Option<u64>,
    available: bool,
    conflict: bool,
    consent: bool,
    grants: BTreeMap<u8, Grant>,
    revoked: BTreeSet<u8>,
    started: bool,
    outcome: Option<Outcome>,
    complete: BTreeSet<u8>,
    votes: BTreeMap<u8, Vote>,
    last_tick: u64,
}
impl Model {
    fn new(case: u64) -> Self {
        Self {
            ctx: Context {
                case,
                round: 1,
                coord: Coord::X,
                epoch: 0,
            },
            revision: 0,
            online: true,
            ack: false,
            acceptance: false,
            dossier: None,
            available: false,
            conflict: false,
            consent: true,
            grants: BTreeMap::new(),
            revoked: BTreeSet::new(),
            started: false,
            outcome: None,
            complete: BTreeSet::new(),
            votes: BTreeMap::new(),
            last_tick: 0,
        }
    }
    fn active(&self, c: Context) -> bool {
        self.ctx == c && self.online && self.outcome.is_none()
    }
    fn bump(&mut self) {
        self.revision += 1;
    }
    fn ack_receipt(&mut self, c: Context, buyer_asserts: bool) -> bool {
        if !self.active(c) || !buyer_asserts {
            return false;
        }
        if !self.ack {
            self.ack = true;
            self.bump();
        }
        true
    }
    fn dossier(&mut self, c: Context, id: u64, complete_fixture: bool) -> bool {
        if !self.active(c)
            || !self.ack
            || self.started
            || self.dossier.is_some()
            || !complete_fixture
            || id == 0
        {
            return false;
        }
        self.dossier = Some(id);
        self.available = true;
        self.bump();
        true
    }
    fn ready(&self) -> bool {
        self.ack && self.dossier.is_some() && self.available && !self.conflict && self.consent
    }
    fn start(&mut self, c: Context, tick: u64) -> bool {
        if !self.active(c)
            || self.started
            || !self.ready()
            || tick != START
            || tick < self.last_tick
        {
            return false;
        }
        self.started = true;
        self.last_tick = tick;
        self.bump();
        true
    }
    fn grant(&mut self, c: Context, owner_consents: bool, g: Grant) -> bool {
        if !self.active(c)
            || !self.ready()
            || !owner_consents
            || !PANEL.contains(&g.recipient)
            || self.revoked.contains(&g.recipient)
            || g.case != self.ctx.case
            || g.round != self.ctx.round
            || self.dossier != Some(g.dossier)
            || g.from < START
            || g.until > END
            || g.from >= g.until
            || g.until <= self.last_tick
        {
            return false;
        }
        if let Some(old) = self.grants.get(&g.recipient) {
            return *old == g;
        }
        // A newly issued grant cannot describe an earlier effective start
        // than the most recent accepted state-changing fixture tick.
        if g.from < self.last_tick {
            return false;
        }
        self.grants.insert(g.recipient, g);
        self.bump();
        true
    }
    // Local fixture decision, not a file service, key transfer or authenticated request.
    fn can_read(&self, c: Context, who: u8, dossier: u64, tick: u64) -> bool {
        self.active(c)
            && self.ready()
            && tick >= self.last_tick
            && !self.revoked.contains(&who)
            && PANEL.contains(&who)
            && self.grants.get(&who).is_some_and(|g| {
                g.recipient == who
                    && g.case == c.case
                    && g.round == c.round
                    && g.dossier == dossier
                    && self.dossier == Some(dossier)
                    && tick >= g.from
                    && tick < g.until
            })
    }
    fn revoke(&mut self, c: Context, owner: bool, who: u8) -> bool {
        if !self.active(c) || !owner || !PANEL.contains(&who) || !self.grants.contains_key(&who) {
            return false;
        }
        if self.revoked.insert(who) {
            self.bump();
        }
        true
    }
    fn withdraw(&mut self, c: Context, owner: bool) -> bool {
        if !self.active(c) || !owner {
            return false;
        }
        if self.consent {
            self.consent = false;
            self.bump();
        }
        true
    }
    fn evidence_status(&mut self, c: Context, available: bool, conflict: bool) -> bool {
        if !self.active(c) || self.dossier.is_none() {
            return false;
        }
        // Conflict is sticky in this round; only a separate appeal could resolve it.
        self.available = available;
        self.conflict |= conflict;
        self.bump();
        true
    }
    fn complete_review(&mut self, c: Context, who: u8, dossier: u64, tick: u64) -> bool {
        if !self.started || !self.can_read(c, who, dossier, tick) {
            return false;
        }
        if self.complete.insert(who) {
            self.last_tick = tick;
            self.bump();
        }
        true
    }
    fn vote(&mut self, c: Context, who: u8, dossier: u64, tick: u64, vote: Vote) -> bool {
        if !self.started || !self.complete.contains(&who) || !self.can_read(c, who, dossier, tick) {
            return false;
        }
        if let Some(old) = self.votes.get(&who) {
            return *old == vote;
        }
        self.votes.insert(who, vote);
        self.last_tick = tick;
        self.bump();
        true
    }
    fn outage(&mut self) {
        if self.online {
            self.online = false;
            self.bump();
        }
    }
    fn handoff(
        &mut self,
        c: Context,
        successor: Coord,
        expected_revision: u64,
        buyer_approves: bool,
        seller_approves: bool,
    ) -> bool {
        if self.ctx != c
            || self.outcome.is_some()
            || successor == c.coord
            || self.revision != expected_revision
            || !buyer_approves
            || !seller_approves
        {
            return false;
        }
        let Some(next) = self.ctx.epoch.checked_add(1) else {
            return false;
        };
        self.ctx.coord = successor;
        self.ctx.epoch = next;
        self.online = true;
        self.bump();
        true
    }
    fn close(&mut self, c: Context, tick: u64) -> Option<Outcome> {
        if !self.active(c) || tick < END || tick < self.last_tick {
            return None;
        }
        let result = if !self.started || !self.ready() {
            Outcome::ReferEvidence
        } else if self.votes.values().filter(|v| **v == Vote::Seller).count() >= 5 {
            Outcome::SellerRecommendation
        } else if self.votes.values().filter(|v| **v == Vote::Buyer).count() >= 5 {
            Outcome::BuyerRecommendation
        } else if self
            .votes
            .values()
            .filter(|v| **v == Vote::Inconclusive)
            .count()
            >= 5
        {
            Outcome::ReferEvidence
        } else {
            Outcome::NoQuorum
        };
        self.outcome = Some(result);
        self.last_tick = tick;
        self.bump();
        Some(result)
    }
    fn credit(&self) -> (u64, u64) {
        let credited = self.complete.len() as u64 * (BUDGET / PANEL.len() as u64);
        (credited, BUDGET - credited)
    }
}
fn grant_for(m: &Model, who: u8) -> Grant {
    Grant {
        case: m.ctx.case,
        round: m.ctx.round,
        dossier: 42,
        recipient: who,
        from: START,
        until: END,
    }
}
fn ready_model() -> Model {
    let mut m = Model::new(1);
    let c = m.ctx;
    assert!(m.ack_receipt(c, true));
    assert!(m.dossier(c, 42, true));
    for who in PANEL {
        assert!(m.grant(c, true, grant_for(&m, who)));
    }
    assert!(m.start(c, START));
    m
}
fn cast(m: &mut Model, who: u8, v: Vote) {
    let c = m.ctx;
    assert!(m.complete_review(c, who, 42, 12));
    assert!(m.vote(c, who, 42, 12, v));
}
fn cases() -> Vec<(&'static str, bool)> {
    let mut results = Vec::new();
    let mut add = |name, yes| results.push((name, yes));
    let mut m = Model::new(1);
    let c = m.ctx;
    let before = m.clone();
    add("no receipt no start", !m.start(c, START) && m == before);
    add(
        "ack is not acceptance",
        m.ack_receipt(c, true) && !m.acceptance && !m.ready(),
    );
    let before = m.clone();
    add(
        "incomplete dossier refused",
        !m.dossier(c, 42, false) && m == before,
    );
    add(
        "missing evidence referral",
        m.close(c, END) == Some(Outcome::ReferEvidence),
    );
    let mut m = ready_model();
    let c = m.ctx;
    let before = m.clone();
    add(
        "nonselected grant denied",
        !m.grant(c, true, grant_for(&m, 8)) && m == before,
    );
    let before = m.clone();
    add(
        "wrong-case grant denied",
        !m.grant(
            c,
            true,
            Grant {
                case: 2,
                ..grant_for(&m, 1)
            },
        ) && m == before,
    );
    add(
        "recipient and dossier bound",
        m.can_read(c, 1, 42, START) && !m.can_read(c, 8, 42, START) && !m.can_read(c, 1, 43, START),
    );
    add(
        "half-open review window",
        !m.can_read(c, 1, 42, START - 1)
            && m.can_read(c, 1, 42, END - 1)
            && !m.can_read(c, 1, 42, END),
    );
    let before = m.clone();
    add(
        "no review no ballot",
        !m.vote(c, 1, 42, 12, Vote::Seller) && m == before,
    );
    cast(&mut m, 1, Vote::Seller);
    let before = m.clone();
    add(
        "idempotent completion and vote",
        m.complete_review(c, 1, 42, 12) && m.vote(c, 1, 42, 12, Vote::Seller) && m == before,
    );
    add(
        "conflicting ballot refused",
        !m.vote(c, 1, 42, 12, Vote::Buyer) && m == before,
    );
    add(
        "backdated event refused",
        !m.complete_review(c, 2, 42, START) && m == before,
    );
    m.outage();
    let paused = m.clone();
    add(
        "coordinator outage stops mutation",
        !m.complete_review(c, 2, 42, 12) && m == paused,
    );
    let revision = m.revision;
    add(
        "unilateral handoff refused",
        !m.handoff(c, Coord::Y, revision, true, false) && m == paused,
    );
    add(
        "stale handoff refused",
        !m.handoff(c, Coord::Y, revision - 1, true, true) && m == paused,
    );
    add(
        "joint handoff preserves state",
        m.handoff(c, Coord::Y, revision, true, true)
            && m.ctx.epoch == 1
            && m.complete == paused.complete
            && m.votes == paused.votes
            && m.grants == paused.grants
            && m.dossier == paused.dossier
            && m.started == paused.started
            && m.last_tick == paused.last_tick,
    );
    let current = m.ctx;
    let before = m.clone();
    add(
        "old epoch refuses writes",
        !m.complete_review(c, 2, 42, 12)
            && !m.handoff(c, Coord::Y, revision, true, true)
            && m == before,
    );
    for who in 2..=7 {
        cast(
            &mut m,
            who,
            if who <= 5 { Vote::Seller } else { Vote::Buyer },
        );
    }
    let mut baseline = ready_model();
    for who in PANEL {
        cast(
            &mut baseline,
            who,
            if who <= 5 { Vote::Seller } else { Vote::Buyer },
        );
    }
    add(
        "handoff and uninterrupted tally equal",
        m.complete == baseline.complete && m.votes == baseline.votes && m.credit() == (49_994, 6),
    );
    add(
        "five-seven recommendation only",
        m.close(current, END) == Some(Outcome::SellerRecommendation)
            && baseline.close(baseline.ctx, END) == m.outcome,
    );
    let before = m.clone();
    add(
        "closed state frozen",
        !m.complete_review(current, 1, 42, 12) && m.close(current, END).is_none() && m == before,
    );
    let mut m = ready_model();
    let c = m.ctx;
    for who in PANEL {
        cast(
            &mut m,
            who,
            if who <= 4 { Vote::Seller } else { Vote::Buyer },
        );
    }
    add(
        "all reviewed no directional quorum",
        m.close(c, END) == Some(Outcome::NoQuorum) && m.credit() == (49_994, 6),
    );
    let mut m = ready_model();
    let c = m.ctx;
    for who in 1..=4 {
        cast(&mut m, who, Vote::Inconclusive);
    }
    add(
        "inconclusive no outcome",
        m.close(c, END) == Some(Outcome::NoQuorum) && m.credit() == (28_568, 21_432),
    );
    let mut m = ready_model();
    let c = m.ctx;
    add(
        "revoked grant invalid",
        m.revoke(c, true, 1) && !m.can_read(c, 1, 42, 12) && !m.complete_review(c, 1, 42, 12),
    );
    let old = c;
    m.outage();
    let revision = m.revision;
    assert!(m.handoff(old, Coord::Y, revision, true, true));
    add(
        "revocation survives handoff",
        !m.can_read(m.ctx, 1, 42, 12)
            && !m.grant(m.ctx, true, grant_for(&m, 1))
            && !m.can_read(m.ctx, 2, 42, END),
    );
    add(
        "withdrawal blocks new access",
        m.withdraw(m.ctx, true) && !m.can_read(m.ctx, 2, 42, 12),
    );
    let mut m = ready_model();
    let c = m.ctx;
    for who in 1..=5 {
        cast(&mut m, who, Vote::Seller);
    }
    add(
        "unavailable dossier holds even with votes",
        m.evidence_status(c, false, false)
            && m.close(c, END) == Some(Outcome::ReferEvidence)
            && m.credit() == (35_710, 14_290),
    );
    let mut m = ready_model();
    let c = m.ctx;
    add(
        "conflict is sticky and refers",
        m.evidence_status(c, true, true)
            && m.evidence_status(c, true, false)
            && m.close(c, END) == Some(Outcome::ReferEvidence),
    );
    let mut m = ready_model();
    let c = m.ctx;
    for who in 1..=5 {
        cast(&mut m, who, Vote::Inconclusive);
    }
    add(
        "inconclusive quorum refers",
        m.close(c, END) == Some(Outcome::ReferEvidence) && m.credit() == (35_710, 14_290),
    );
    // Planned joint transfer is allowed before outage, not unilateral takeover.
    let mut m = ready_model();
    let c = m.ctx;
    let revision = m.revision;
    add(
        "joint planned handoff",
        m.handoff(c, Coord::Y, revision, true, true) && m.ctx.epoch == 1,
    );
    // New grant must not backdate the most recent state-changing logical tick.
    let mut m = Model::new(1);
    let c = m.ctx;
    assert!(m.ack_receipt(c, true));
    assert!(m.dossier(c, 42, true));
    assert!(m.grant(c, true, grant_for(&m, 1)));
    assert!(m.start(c, START));
    cast(&mut m, 1, Vote::Seller);
    let before = m.clone();
    let g = grant_for(&m, 2);
    add(
        "new grant cannot backdate accepted logical tick",
        !m.grant(c, true, g) && m == before,
    );
    add(
        "new grant at current tick permitted",
        m.grant(c, true, Grant { from: 12, ..g })
            && !m.can_read(c, 2, 42, 11)
            && m.can_read(c, 2, 42, 12),
    );
    let before = m.clone();
    add(
        "case context isolation",
        !m.ack_receipt(Context { case: 2, ..c }, true)
            && !m.can_read(Context { case: 2, ..c }, 1, 42, 12)
            && m == before,
    );
    results
}
// Fixed synthetic journal records only approved fixture transitions. It
// tests on-disk readback, not authentication or a distributed event store.
fn apply_record(m: &mut Model, line: &str) -> Result<(), &'static str> {
    let parts: Vec<&str> = line.split('|').collect();
    if parts.len() < 7 || parts[0] != "N02C1" {
        return Err("format");
    }
    let integer = |i: usize| {
        parts
            .get(i)
            .and_then(|v| v.parse::<u64>().ok())
            .ok_or("integer")
    };
    let coord = match parts[3] {
        "X" => Coord::X,
        "Y" => Coord::Y,
        _ => return Err("coordinator"),
    };
    let c = Context {
        case: integer(1)?,
        round: integer(2)?,
        coord,
        epoch: integer(4)?,
    };
    let revision = integer(5)?;
    if c != m.ctx || revision != m.revision {
        return Err("context_or_revision");
    }
    let before = m.clone();
    let seat = |i: usize| u8::try_from(integer(i)?).map_err(|_| "seat");
    let ok = match (parts[6], parts.len()) {
        ("ack", 7) => m.ack_receipt(c, true),
        ("dossier", 8) => m.dossier(c, integer(7)?, true),
        ("grant", 9) => m.grant(
            c,
            true,
            Grant {
                case: c.case,
                round: c.round,
                dossier: 42,
                recipient: seat(7)?,
                from: integer(8)?,
                until: END,
            },
        ),
        ("start", 8) => m.start(c, integer(7)?),
        ("review", 9) => m.complete_review(c, seat(7)?, 42, integer(8)?),
        ("vote", 10) => {
            let v = match parts[9] {
                "buyer" => Vote::Buyer,
                "seller" => Vote::Seller,
                "inconclusive" => Vote::Inconclusive,
                _ => return Err("vote"),
            };
            m.vote(c, seat(7)?, 42, integer(8)?, v)
        }
        ("revoke", 8) => m.revoke(c, true, seat(7)?),
        ("outage", 7) => {
            m.outage();
            true
        }
        ("joint_handoff", 8) => m.handoff(
            c,
            match parts[7] {
                "X" => Coord::X,
                "Y" => Coord::Y,
                _ => return Err("successor"),
            },
            revision,
            true,
            true,
        ),
        ("evidence_unavailable", 7) => m.evidence_status(c, false, false),
        ("close", 8) => m.close(c, integer(7)?).is_some(),
        _ => return Err("unsupported_fixture_event"),
    };
    if !ok || m.revision != revision + 1 {
        *m = before;
        return Err("refused_or_noncanonical");
    }
    Ok(())
}
fn append_record(m: &mut Model, log: &mut Vec<String>, op: &str) {
    let line = format!(
        "N02C1|{}|{}|{:?}|{}|{}|{}",
        m.ctx.case, m.ctx.round, m.ctx.coord, m.ctx.epoch, m.revision, op
    );
    apply_record(m, &line).expect("known synthetic event");
    log.push(line);
}
fn make_journal() -> (Model, Vec<String>) {
    let mut m = Model::new(1);
    let mut log = Vec::new();
    for op in ["ack", "dossier|42"] {
        append_record(&mut m, &mut log, op);
    }
    for seat in PANEL {
        append_record(&mut m, &mut log, &format!("grant|{seat}|10"));
    }
    for op in [
        "start|10",
        "review|1|12",
        "vote|1|12|seller",
        "review|2|12",
        "vote|2|12|buyer",
        "revoke|7",
        "outage",
        "joint_handoff|Y",
        "review|3|13",
        "vote|3|13|seller",
        "review|4|13",
        "vote|4|13|buyer",
        "evidence_unavailable",
        "close|20",
    ] {
        append_record(&mut m, &mut log, op);
    }
    (m, log)
}
fn replay(text: &str) -> Result<Model, &'static str> {
    if !text.ends_with('\n') {
        return Err("incomplete_last_record");
    }
    let mut m = Model::new(1);
    for line in text.lines() {
        apply_record(&mut m, line)?;
    }
    if m.outcome.is_none() {
        return Err("incomplete_case");
    }
    Ok(m)
}
fn journal_checks() -> Vec<(&'static str, bool)> {
    let (expected, mut log) = make_journal();
    let encode = |rows: &[String]| rows.join("\n") + "\n";
    let clean = encode(&log);
    let mut rows = vec![
        (
            "replay reconstructs exact in-memory state",
            replay(&clean).is_ok_and(|m| m == expected),
        ),
        (
            "referral retains four earned credits",
            expected.outcome == Some(Outcome::ReferEvidence)
                && expected.credit() == (28_568, 21_432),
        ),
        (
            "prior revoked grant retained after replacement",
            expected.revoked.contains(&7) && expected.ctx.coord == Coord::Y,
        ),
    ];
    let last = log.pop().expect("known final record");
    rows.push((
        "missing terminal record refused",
        replay(&encode(&log)).is_err(),
    ));
    log.push(last);
    let removed = log.remove(11);
    rows.push((
        "missing middle record refused",
        replay(&encode(&log)).is_err(),
    ));
    log.insert(11, removed);
    log.swap(12, 13);
    rows.push((
        "out-of-order record refused",
        replay(&encode(&log)).is_err(),
    ));
    log.swap(12, 13);
    log.insert(12, log[12].clone());
    rows.push((
        "duplicate journal row refused",
        replay(&encode(&log)).is_err(),
    ));
    log.remove(12);
    let old = log[17].clone();
    log[17] = log[17].replacen("|Y|1|", "|X|0|", 1);
    rows.push((
        "stale coordinator context refused",
        replay(&encode(&log)).is_err(),
    ));
    log[17] = old;
    rows.push(("truncated tail refused", replay(clean.trim_end()).is_err()));
    rows
}
fn journal_status(m: &Model, count: usize) -> String {
    let (credit, unused) = m.credit();
    format!("{{\"status\":\"PASS_SYNTHETIC_JOURNAL_READBACK\",\"records\":{count},\"epoch\":{},\"outcome\":\"{:?}\",\"modeled_review_entitlement_sats\":{credit},\"unused_review_budget_sats\":{unused},\"payment_authority\":false,\"cryptographic_integrity\":false,\"actual_coordinator_failover\":false}}",m.ctx.epoch,m.outcome.expect("closed fixture"))
}
fn journal_cli(mode: &str, path: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    use std::{fs, io::Write};
    let journal = path.join("synthetic-journal.txt");
    if mode == "--journal-demo" {
        fs::create_dir(path)?;
        let (expected, records) = make_journal();
        let data = records.join("\n") + "\n";
        let mut f = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&journal)?;
        f.write_all(data.as_bytes())?;
        f.sync_all()?;
        drop(f);
        let got = replay(&fs::read_to_string(&journal)?).map_err(std::io::Error::other)?;
        if got != expected {
            return Err("readback state mismatch".into());
        }
    } else if mode != "--readback" {
        return Err("unknown mode".into());
    }
    let text = fs::read_to_string(journal)?;
    let reconstructed = replay(&text).map_err(std::io::Error::other)?;
    // This demonstration only claims the known fixture outcome, not the
    // authenticity of any arbitrary, self-consistent replacement history.
    if reconstructed.outcome != Some(Outcome::ReferEvidence)
        || reconstructed.credit() != (28_568, 21_432)
        || reconstructed.ctx.coord != Coord::Y
    {
        return Err("not expected closed fixture".into());
    }
    println!("{}", journal_status(&reconstructed, text.lines().count()));
    Ok(())
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.len() == 2 {
        return journal_cli(&args[0], std::path::Path::new(&args[1]));
    }
    if !args.is_empty() {
        return Err("Use no args or --journal-demo/--readback DIRECTORY".into());
    }
    let mut rows = cases();
    rows.extend(journal_checks());
    for (name, ok) in &rows {
        assert!(*ok, "failed: {name}");
    }
    println!("{{\"status\":\"PASS_SYNTHETIC_OFFLINE_HANDOFF_POLICY\",\"cases\":{},\"actual_access_service\":false,\"actual_network\":false,\"cryptographic_identity_verified\":false,\"distributed_consensus_proven\":false,\"payment_authority\":false}}",rows.len());
    for (name, _) in rows {
        println!("PASS {name}");
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn local_journal_matrix() {
        for (name, ok) in journal_checks() {
            assert!(ok, "failed: {name}");
        }
    }
    #[test]
    fn policy_fixture_matrix() {
        for (name, ok) in cases() {
            assert!(ok, "failed: {name}");
        }
    }
}
