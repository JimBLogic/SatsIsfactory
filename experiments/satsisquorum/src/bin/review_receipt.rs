//! Bounded local fixture; no relay/transport, real evidence or financial action.
use nostr::prelude::*;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
type Res<T> = Result<T, Box<dyn Error + Send + Sync>>;
const REQUIREMENTS: [&str; 3] = [
    "receipt_reference_reviewed",
    "package_integrity_reviewed",
    "opening_video_reference_reviewed",
];
const LABEL: &str = "OFFLINE SYNTHETIC";
const DOSSIER: Kind = Kind::Custom(30078);
const COMPLETION: Kind = Kind::Custom(30079);
const BALLOT: Kind = Kind::Custom(30080);
fn check(ok: bool, why: &'static str) -> Res<()> {
    if ok { Ok(()) } else { Err(why.into()) }
}
fn sign(keys: &Keys, kind: Kind, body: &Value) -> Res<Event> {
    Ok(EventBuilder::new(kind, body.to_string())
        .tag(Tag::identifier("offline-fixture"))
        .sign_with_keys(keys)?)
}
struct Round {
    binding: Value,
    threshold: usize,
    authors: BTreeSet<PublicKey>,
    completed: BTreeMap<PublicKey, EventId>,
    votes: BTreeMap<PublicKey, String>,
}
impl Round {
    fn new(coordinator: &Keys, jurors: &[Keys], contract: &str, round: u64) -> Res<Self> {
        let threshold = match jurors.len() {
            7 => 5,
            10 => 7,
            _ => return Err("unsupported panel size".into()),
        };
        let unique: BTreeSet<_> = jurors.iter().map(Keys::public_key).collect();
        check(unique.len() == jurors.len(), "duplicate panel key")?;
        let dossier = sign(
            coordinator,
            DOSSIER,
            &json!({
                "synthetic":LABEL,"contract":contract,"round":round,"requirements":REQUIREMENTS,
                "evidence_references":["fixture-receipt-A","fixture-integrity-A","fixture-video-A"],
                "roster":jurors.iter().map(|k|k.public_key().to_hex()).collect::<Vec<_>>(),
                "threshold":threshold,"outcome_policy":"buyer,seller,split_recommendation,inconclusive; no payment authorization",
            }),
        )?;
        dossier.verify()?;
        check(
            dossier.pubkey == coordinator.public_key() && dossier.kind == DOSSIER,
            "dossier author",
        )?;
        // Event ID commits to the complete canonical signed event including
        // evidence references, roster and exact requirements; not evidence truth.
        Ok(Self {
            binding: json!({"synthetic":LABEL,"contract":contract,"round":round,
                "dossier_event_sha256":dossier.id.to_hex(),"requirements":REQUIREMENTS,"threshold":threshold}),
            threshold,
            authors: jurors.iter().map(Keys::public_key).collect(),
            completed: BTreeMap::new(),
            votes: BTreeMap::new(),
        })
    }
    fn completion_body(&self) -> Value {
        json!({"binding":self.binding,"review_assertion":"all_required_references_reviewed"})
    }
    fn register_completion(&mut self, event: &Event) -> Res<()> {
        event.verify()?;
        check(
            event.kind == COMPLETION && self.authors.contains(&event.pubkey),
            "completion author/kind",
        )?;
        let body: Value = serde_json::from_str(&event.content)?;
        check(
            body == self.completion_body(),
            "completion context or required review mismatch",
        )?;
        check(
            !self.completed.contains_key(&event.pubkey),
            "duplicate completion",
        )?;
        self.completed.insert(event.pubkey, event.id);
        Ok(())
    }
    fn ballot_body(&self, receipt: EventId, outcome: &str) -> Value {
        json!({"binding":self.binding,"completion_event_id":receipt.to_hex(),"outcome":outcome})
    }
    fn register_ballot(&mut self, event: &Event) -> Res<()> {
        event.verify()?;
        check(
            event.kind == BALLOT && self.authors.contains(&event.pubkey),
            "ballot author/kind",
        )?;
        let receipt = *self
            .completed
            .get(&event.pubkey)
            .ok_or("completion required")?;
        let body: Value = serde_json::from_str(&event.content)?;
        let outcome = body["outcome"].as_str().ok_or("outcome missing")?;
        check(
            matches!(outcome, "buyer" | "seller" | "split" | "inconclusive"),
            "unsupported outcome",
        )?;
        check(
            body == self.ballot_body(receipt, outcome),
            "ballot binding mismatch",
        )?;
        check(!self.votes.contains_key(&event.pubkey), "duplicate ballot")?;
        self.votes.insert(event.pubkey, outcome.to_string());
        Ok(())
    }
    fn tally(&self) -> Value {
        let buyer = self
            .votes
            .values()
            .filter(|v| v.as_str() == "buyer")
            .count();
        let seller = self
            .votes
            .values()
            .filter(|v| v.as_str() == "seller")
            .count();
        let split = self
            .votes
            .values()
            .filter(|v| v.as_str() == "split")
            .count();
        let inconclusive = self
            .votes
            .values()
            .filter(|v| v.as_str() == "inconclusive")
            .count();
        let quorum = if seller >= self.threshold {
            "seller"
        } else if buyer >= self.threshold {
            "buyer"
        } else if split >= self.threshold {
            "split_recommendation"
        } else if inconclusive >= self.threshold {
            "inconclusive_referral"
        } else {
            "none"
        };
        let disposition = if matches!(quorum, "seller" | "buyer") {
            "directional_recommendation_only"
        } else if quorum == "split_recommendation" {
            "explicit_split_recommendation_no_amount"
        } else {
            "referral_no_principal_outcome"
        };
        json!({"completed":self.completed.len(),"ballots":self.votes.len(),"seller":seller,"buyer":buyer,
            "split":split,"inconclusive":inconclusive,"panel_size":self.authors.len(),"threshold":self.threshold,
            "quorum":quorum,"disposition":disposition,"payment_authorized":false})
    }
}
fn run() -> Res<Value> {
    let coordinator = Keys::generate();
    let jurors: Vec<_> = (0..7).map(|_| Keys::generate()).collect();
    let outsider = Keys::generate();
    let mut a = Round::new(&coordinator, &jurors, "synthetic-contract-A", 1)?;
    let mut b = Round::new(&coordinator, &jurors, "synthetic-contract-B", 1)?;
    let mut c = Round::new(&coordinator, &jurors, "synthetic-contract-A", 2)?;
    let mut rejected = BTreeSet::new();
    let receipt_a = sign(&jurors[0], COMPLETION, &a.completion_body())?;
    check(
        b.register_completion(&receipt_a).is_err(),
        "cross-contract accepted",
    )?;
    rejected.insert("cross_contract_completion");
    check(
        c.register_completion(&receipt_a).is_err(),
        "cross-round accepted",
    )?;
    rejected.insert("cross_round_completion");
    let wrong = sign(&outsider, COMPLETION, &a.completion_body())?;
    check(a.register_completion(&wrong).is_err(), "outsider accepted")?;
    rejected.insert("non_roster_completion");
    let mut mismatch = a.completion_body();
    mismatch["binding"]["requirements"] = json!([REQUIREMENTS[0]]);
    let wrong = sign(&jurors[0], COMPLETION, &mismatch)?;
    check(
        a.register_completion(&wrong).is_err(),
        "incomplete requirements accepted",
    )?;
    rejected.insert("missing_review_requirement");
    let mut mismatch = a.completion_body();
    mismatch["binding"]["dossier_event_sha256"] = json!("wrong");
    let wrong = sign(&jurors[0], COMPLETION, &mismatch)?;
    check(
        a.register_completion(&wrong).is_err(),
        "wrong dossier accepted",
    )?;
    rejected.insert("wrong_dossier");
    let premature = sign(&jurors[0], BALLOT, &a.ballot_body(receipt_a.id, "seller"))?;
    check(
        a.register_ballot(&premature).is_err(),
        "premature ballot accepted",
    )?;
    rejected.insert("ballot_without_completion");
    a.register_completion(&receipt_a)?;
    check(
        a.register_completion(&receipt_a).is_err(),
        "duplicate completion accepted",
    )?;
    rejected.insert("duplicate_completion");
    let mut tampered = receipt_a.clone();
    tampered.content.push(' ');
    check(a.register_completion(&tampered).is_err(), "tamper accepted")?;
    rejected.insert("modified_signed_event");
    let mut first_ballot = None;
    for (i, key) in jurors.iter().enumerate() {
        if i != 0 {
            let receipt = sign(key, COMPLETION, &a.completion_body())?;
            a.register_completion(&receipt)?;
        }
        let receipt = *a
            .completed
            .get(&key.public_key())
            .ok_or("missing receipt")?;
        let ballot = sign(
            key,
            BALLOT,
            &a.ballot_body(receipt, if i < 5 { "seller" } else { "buyer" }),
        )?;
        a.register_ballot(&ballot)?;
        if i == 0 {
            first_ballot = Some(ballot);
        }
        let receipt = sign(key, COMPLETION, &b.completion_body())?;
        b.register_completion(&receipt)?;
        let ballot = sign(
            key,
            BALLOT,
            &b.ballot_body(receipt.id, if i < 4 { "seller" } else { "buyer" }),
        )?;
        b.register_ballot(&ballot)?;
        let receipt = sign(key, COMPLETION, &c.completion_body())?;
        c.register_completion(&receipt)?;
    }
    let ballot = first_ballot.ok_or("first ballot missing")?;
    check(
        a.register_ballot(&ballot).is_err(),
        "duplicate ballot accepted",
    )?;
    rejected.insert("duplicate_ballot");
    check(
        b.register_ballot(&ballot).is_err(),
        "cross-contract ballot accepted",
    )?;
    rejected.insert("cross_contract_ballot");
    check(
        c.register_ballot(&ballot).is_err(),
        "cross-round ballot accepted",
    )?;
    rejected.insert("cross_round_ballot");
    let other_receipt = *c
        .completed
        .get(&jurors[1].public_key())
        .ok_or("missing receipt")?;
    let wrong = sign(&jurors[0], BALLOT, &c.ballot_body(other_receipt, "buyer"))?;
    check(
        c.register_ballot(&wrong).is_err(),
        "foreign completion accepted",
    )?;
    rejected.insert("wrong_author_completion_reference");
    check(
        a.tally()["quorum"] == "seller" && b.tally()["quorum"] == "none",
        "wrong quorum",
    )?;
    check(
        a.tally()["completed"] == 7
            && b.tally()["completed"] == 7
            && c.tally()["completed"] == 7
            && c.tally()["ballots"] == 0,
        "completion depends on outcome",
    )?;
    // Five independent ten-seat signed fixtures. No threshold reduction for
    // abstentions, dissent, inconclusive or split votes.
    let ten: Vec<_> = (0..10).map(|_| Keys::generate()).collect();
    let cases = [
        (
            "D-7seller",
            [
                "seller",
                "seller",
                "seller",
                "seller",
                "seller",
                "seller",
                "seller",
                "buyer",
                "split",
                "inconclusive",
            ],
            "seller",
        ),
        (
            "E-6seller",
            [
                "seller",
                "seller",
                "seller",
                "seller",
                "seller",
                "seller",
                "buyer",
                "buyer",
                "split",
                "inconclusive",
            ],
            "none",
        ),
        (
            "F-inconclusive",
            [
                "inconclusive",
                "inconclusive",
                "inconclusive",
                "inconclusive",
                "inconclusive",
                "inconclusive",
                "inconclusive",
                "buyer",
                "seller",
                "split",
            ],
            "inconclusive_referral",
        ),
        (
            "G-split",
            [
                "split",
                "split",
                "split",
                "split",
                "split",
                "split",
                "split",
                "buyer",
                "seller",
                "inconclusive",
            ],
            "split_recommendation",
        ),
        (
            "H-6split",
            [
                "split",
                "split",
                "split",
                "split",
                "split",
                "split",
                "buyer",
                "seller",
                "inconclusive",
                "inconclusive",
            ],
            "none",
        ),
    ];
    let mut ten_results = BTreeMap::new();
    let mut saved_ballot = None;
    for (name, outcomes, expected) in cases {
        let mut panel = Round::new(&coordinator, &ten, name, 1)?;
        for (i, key) in ten.iter().enumerate() {
            let completion = sign(key, COMPLETION, &panel.completion_body())?;
            panel.register_completion(&completion)?;
            if i == 0
                && let Some(old) = saved_ballot.as_ref()
            {
                check(
                    panel.register_ballot(old).is_err(),
                    "old ten-seat ballot accepted",
                )?;
                rejected.insert("ten_seat_old_case_ballot");
            }
            let ballot = sign(key, BALLOT, &panel.ballot_body(completion.id, outcomes[i]))?;
            panel.register_ballot(&ballot)?;
            if i == 0 {
                check(
                    panel.register_ballot(&ballot).is_err(),
                    "duplicate ten-seat ballot accepted",
                )?;
                rejected.insert("ten_seat_duplicate_ballot");
                saved_ballot = Some(ballot);
            }
        }
        let tally = panel.tally();
        check(
            tally["quorum"] == expected
                && tally["completed"] == 10
                && tally["threshold"] == 7
                && tally["payment_authorized"] == false,
            "ten-seat policy mismatch",
        )?;
        if expected == "none" || expected == "inconclusive_referral" {
            check(
                tally["disposition"] == "referral_no_principal_outcome",
                "inconclusive converted to principal outcome",
            )?;
        }
        if expected == "split_recommendation" {
            check(
                tally["disposition"] == "explicit_split_recommendation_no_amount",
                "split converted to payment",
            )?;
        }
        ten_results.insert(name, tally);
    }
    let mut duplicated = Vec::new();
    for _ in 0..7 {
        duplicated.push(Keys::parse(&"01".repeat(32))?);
    }
    check(
        Round::new(&coordinator, &duplicated, "duplicate", 1).is_err(),
        "duplicate roster accepted",
    )?;
    rejected.insert("duplicate_roster_key");
    Ok(
        json!({"synthetic_only":true,"signed_dossiers_verified":8,"signed_completions_accepted":71,
        "signed_ballots_accepted":64,"negative_cases_rejected":rejected,
        "case_A_round_1":a.tally(),"case_B_round_1":b.tally(),"case_A_round_2_without_ballot":c.tally(),
        "dossier_hash":"Nostr event ID commits canonical signed fixture, threshold and roster",
        "ten_seat_cases":ten_results,"policy":"fixed 5/7 or 7/10; inconclusive and below-quorum refer without principal outcome; explicit split quorum is only a recommendation with no allocation",
        "human_review_proven":false,"evidence_truth_proven":false,"payment_performed":false,"public_network_used":false}),
    )
}
fn main() -> Res<()> {
    println!("{}", serde_json::to_string_pretty(&run()?)?);
    Ok(())
}
#[test]
fn verify_all() -> Res<()> {
    let report = run()?;
    assert_eq!(
        report["negative_cases_rejected"].as_array().map(Vec::len),
        Some(15)
    );
    Ok(())
}
