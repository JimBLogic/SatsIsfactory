//! Strictly offline synthetic intent: Nostr signatures are not Bitcoin spend
//! authority. No wallet, network, external input or payment implementation.
use nostr::prelude::*;
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
type Res<T> = Result<T, Box<dyn Error + Send + Sync>>;
const CONTRACT: Kind = Kind::Custom(30101);
const DOSSIER: Kind = Kind::Custom(30102);
const REVIEW: Kind = Kind::Custom(30103);
const BALLOT: Kind = Kind::Custom(30104);
const INTENT: Kind = Kind::Custom(30105);
const REQS: [&str; 3] = [
    "receipt_reference_reviewed",
    "integrity_reference_reviewed",
    "opening_reference_reviewed",
];
fn check(ok: bool, msg: &'static str) -> Res<()> {
    if ok { Ok(()) } else { Err(msg.into()) }
}
fn sign(keys: &Keys, kind: Kind, value: &Value) -> Res<Event> {
    Ok(EventBuilder::new(kind, value.to_string())
        .tag(Tag::identifier("offline-fixture"))
        .sign_with_keys(keys)?)
}
fn verify(event: &Event, kind: Kind, author: PublicKey, body: &Value) -> Res<()> {
    event.verify()?;
    check(
        event.kind == kind
            && event.pubkey == author
            && serde_json::from_str::<Value>(&event.content)? == *body,
        "signed assertion mismatch",
    )
}
struct Case {
    amount: u64,
    budget: u64,
    quorum: usize,
    roster: Vec<PublicKey>,
    buyer: PublicKey,
    seller: PublicKey,
    coordinator: PublicKey,
    binding: Value,
    completions: BTreeMap<PublicKey, EventId>,
    ballots: BTreeMap<PublicKey, (String, EventId)>,
    closed: bool,
    accepted_intent: bool,
}
impl Case {
    fn new(
        name: &str,
        amount: u64,
        round: u64,
        buyer: &Keys,
        seller: &Keys,
        coordinator: &Keys,
        jurors: &[Keys],
    ) -> Res<Self> {
        let quorum = match jurors.len() {
            7 => 5,
            10 => 7,
            _ => return Err("unsupported fixed panel".into()),
        };
        let roster: Vec<_> = jurors.iter().map(Keys::public_key).collect();
        let unique: BTreeSet<_> = roster
            .iter()
            .copied()
            .chain([
                buyer.public_key(),
                seller.public_key(),
                coordinator.public_key(),
            ])
            .collect();
        check(
            unique.len() == roster.len() + 3,
            "participant/roster keys not distinct",
        )?;
        check(
            amount > 0 && amount.is_multiple_of(1000),
            "fixture exact basis-point amount required",
        )?;
        let budget = amount / 1000; // 0.1%, entirely separate from principal, no actual funds
        let terms = json!({"synthetic":true,"case":name,"round":round,"principal_sats":amount,
            "review_budget_sats":budget,"review_budget_rate_bps":10,"currency":"synthetic_regtest_sats",
            "buyer":buyer.public_key().to_hex(),"seller":seller.public_key().to_hex(),"coordinator":coordinator.public_key().to_hex(),
            "roster":roster.iter().map(PublicKey::to_hex).collect::<Vec<_>>(),"threshold":quorum,
            "review_credit":"floor per assigned seat; valid completion once independent of ballot/outcome; remainder and unused budget remain unallocated",
            "principal_intent":"directional quorum only; no quorum or inconclusive cannot create principal intent; split not authorized"});
        let buyer_event = sign(buyer, CONTRACT, &terms)?;
        let seller_event = sign(seller, CONTRACT, &terms)?;
        verify(&buyer_event, CONTRACT, buyer.public_key(), &terms)?;
        verify(&seller_event, CONTRACT, seller.public_key(), &terms)?;
        let dossier_body = json!({"terms":terms,"buyer_contract_event":buyer_event.id.to_hex(),"seller_contract_event":seller_event.id.to_hex(),
            "required_reviews":REQS,"evidence_references":["fixture-receipt","fixture-integrity","fixture-opening"]});
        let dossier = sign(coordinator, DOSSIER, &dossier_body)?;
        verify(&dossier, DOSSIER, coordinator.public_key(), &dossier_body)?;
        let binding = json!({"synthetic":true,"case":name,"round":round,"principal_sats":amount,"review_budget_sats":budget,
            "dossier_event":dossier.id.to_hex(),"buyer_contract_event":buyer_event.id.to_hex(),"seller_contract_event":seller_event.id.to_hex(),
            "threshold":quorum});
        Ok(Self {
            amount,
            budget,
            quorum,
            roster,
            buyer: buyer.public_key(),
            seller: seller.public_key(),
            coordinator: coordinator.public_key(),
            binding,
            completions: BTreeMap::new(),
            ballots: BTreeMap::new(),
            closed: false,
            accepted_intent: false,
        })
    }
    fn review_body(&self) -> Value {
        json!({"binding":self.binding,"required_reviews":REQS,"completion":"asserted"})
    }
    fn review(&mut self, event: &Event) -> Res<()> {
        check(!self.closed, "fixture snapshot closed")?;
        verify(event, REVIEW, event.pubkey, &self.review_body())?;
        check(
            self.roster.contains(&event.pubkey) && !self.completions.contains_key(&event.pubkey),
            "invalid or duplicate review",
        )?;
        self.completions.insert(event.pubkey, event.id);
        Ok(())
    }
    fn ballot_body(&self, receipt: EventId, outcome: &str) -> Value {
        json!({"binding":self.binding,"review_event":receipt.to_hex(),"outcome":outcome})
    }
    fn ballot(&mut self, event: &Event) -> Res<()> {
        check(!self.closed, "fixture snapshot closed")?;
        check(
            self.roster.contains(&event.pubkey) && !self.ballots.contains_key(&event.pubkey),
            "invalid or duplicate ballot",
        )?;
        let receipt = *self
            .completions
            .get(&event.pubkey)
            .ok_or("review required")?;
        let body: Value = serde_json::from_str(&event.content)?;
        let outcome = body["outcome"].as_str().ok_or("outcome required")?;
        check(
            matches!(outcome, "buyer" | "seller" | "inconclusive" | "split"),
            "invalid outcome",
        )?;
        verify(
            event,
            BALLOT,
            event.pubkey,
            &self.ballot_body(receipt, outcome),
        )?;
        self.ballots
            .insert(event.pubkey, (outcome.to_string(), event.id));
        Ok(())
    }
    fn count(&self, outcome: &str) -> usize {
        self.ballots
            .values()
            .filter(|v| v.0.as_str() == outcome)
            .count()
    }
    fn credit(&self) -> Res<(u64, u64, Vec<Value>)> {
        let n = self.roster.len() as u64;
        let base = self.budget / n;
        let mut granted = 0u64;
        let mut credits = Vec::new();
        for (i, key) in self.roster.iter().enumerate() {
            let share = base;
            if let Some(receipt) = self.completions.get(key) {
                granted = granted.checked_add(share).ok_or("credit overflow")?;
                credits.push(json!({"seat":i+1,"review_event":receipt.to_hex(),"sats":share}));
            }
        }
        let unallocated = self.budget.checked_sub(granted).ok_or("excess credit")?;
        check(
            granted + unallocated == self.budget,
            "review budget not conserved",
        )?;
        Ok((granted, unallocated, credits))
    }
    fn intent(&self) -> Res<Option<Value>> {
        check(self.closed, "fixture snapshot must be explicitly closed")?;
        let winner = if self.count("seller") >= self.quorum {
            Some(self.seller)
        } else if self.count("buyer") >= self.quorum {
            Some(self.buyer)
        } else {
            None
        };
        let Some(winner) = winner else {
            return Ok(None);
        };
        let (granted, unallocated, credits) = self.credit()?;
        Ok(Some(
            json!({"binding":self.binding,"principal_sats":self.amount,"recipient_identity":winner.to_hex(),
            "review_credit_sats":granted,"unallocated_budget_sats":unallocated,"review_credits":credits,
            "ballot_event_ids":self.ballots.values().map(|(_,id)|id.to_hex()).collect::<Vec<_>>(),
            "status":"SYNTHETIC_INTENT_NOT_PAYMENT_AUTHORIZATION"}),
        ))
    }
    fn accept_intent(&mut self, event: &Event) -> Res<()> {
        check(!self.accepted_intent, "duplicate intent")?;
        let expected = self.intent()?.ok_or("no directional quorum")?;
        verify(event, INTENT, self.coordinator, &expected)?;
        self.accepted_intent = true;
        Ok(())
    }
    fn report(&self) -> Res<Value> {
        let (credit, unused, _) = self.credit()?;
        Ok(
            json!({"principal_sats":self.amount,"review_budget_sats":self.budget,"review_credit_sats":credit,
            "unused_review_budget_sats":unused,"completion_count":self.completions.len(),"ballot_count":self.ballots.len(),
            "threshold":self.quorum,"panel_size":self.roster.len(),"seller_ballots":self.count("seller"),"buyer_ballots":self.count("buyer"),
            "inconclusive_ballots":self.count("inconclusive"),"split_ballots":self.count("split"),"principal_intent_accepted":self.accepted_intent,
            "fixture_snapshot_closed":self.closed,"bitcoin_spend_authorized":false}),
        )
    }
}
fn run() -> Res<Value> {
    let buyer = Keys::generate();
    let seller = Keys::generate();
    let coordinator = Keys::generate();
    let outsider = Keys::generate();
    let jurors: Vec<_> = (0..10).map(|_| Keys::generate()).collect();
    let fixtures = [
        (
            "7-seat-seller",
            50_000_000,
            7,
            5,
            "seller",
            "buyer",
            7,
            true,
        ),
        (
            "10-seat-seller",
            100_000_000,
            10,
            7,
            "seller",
            "buyer",
            10,
            true,
        ),
        (
            "10-seat-no-quorum",
            100_000_000,
            10,
            6,
            "seller",
            "buyer",
            10,
            false,
        ),
        (
            "10-seat-inconclusive",
            100_000_000,
            10,
            7,
            "inconclusive",
            "buyer",
            10,
            false,
        ),
        (
            "10-seat-split",
            100_000_000,
            10,
            7,
            "split",
            "buyer",
            10,
            false,
        ),
        (
            "7-seat-partial-review",
            50_000_000,
            7,
            4,
            "seller",
            "buyer",
            4,
            false,
        ),
    ];
    let mut previous_review = None;
    let mut previous_ballot = None;
    let mut previous_intent = None;
    let mut reports = BTreeMap::new();
    let mut rejected = BTreeSet::new();
    for (name, amount, panel, yes, outcome, other, completed, expected_intent) in fixtures {
        let mut case = Case::new(
            name,
            amount,
            1,
            &buyer,
            &seller,
            &coordinator,
            &jurors[..panel],
        )?;
        if let Some(old) = previous_review.as_ref() {
            check(case.review(old).is_err(), "stale review accepted")?;
            rejected.insert("cross_case_review");
        }
        check(case.intent().is_err(), "open round prepared intent")?;
        rejected.insert("intent_before_fixture_closure");
        let mut stale_round = case.review_body();
        stale_round["binding"]["round"] = json!(0);
        let invalid = sign(&jurors[0], REVIEW, &stale_round)?;
        check(case.review(&invalid).is_err(), "old round review accepted")?;
        rejected.insert("old_round_review");
        let mut wrong = case.review_body();
        wrong["binding"]["principal_sats"] = json!(amount + 1);
        let invalid = sign(&jurors[0], REVIEW, &wrong)?;
        check(case.review(&invalid).is_err(), "wrong amount accepted")?;
        rejected.insert("review_amount_mismatch");
        let unauthorized = sign(&outsider, REVIEW, &case.review_body())?;
        check(case.review(&unauthorized).is_err(), "unauthorized review")?;
        rejected.insert("unauthorized_review_key");
        for (i, juror) in jurors[..completed].iter().enumerate() {
            let receipt = sign(juror, REVIEW, &case.review_body())?;
            case.review(&receipt)?;
            if i == 0 {
                check(case.review(&receipt).is_err(), "duplicate review")?;
                rejected.insert("duplicate_review");
                previous_review = Some(receipt.clone());
                if let Some(old) = previous_ballot.as_ref() {
                    check(case.ballot(old).is_err(), "stale ballot accepted")?;
                    rejected.insert("cross_case_ballot");
                }
            }
            let ballot = sign(
                juror,
                BALLOT,
                &case.ballot_body(receipt.id, if i < yes { outcome } else { other }),
            )?;
            case.ballot(&ballot)?;
            if i == 0 {
                check(case.ballot(&ballot).is_err(), "duplicate ballot")?;
                rejected.insert("duplicate_ballot");
                previous_ballot = Some(ballot);
            }
        }
        case.closed = true; // Explicit fixture gate; no real deadline asserted.
        let late = sign(&jurors[panel - 1], REVIEW, &case.review_body())?;
        check(case.review(&late).is_err(), "post-close review accepted")?;
        rejected.insert("review_after_fixture_closure");
        if let Some(old) = previous_intent.as_ref() {
            check(case.accept_intent(old).is_err(), "stale intent accepted")?;
            rejected.insert("cross_case_intent");
        }
        let intent = case.intent()?;
        check(
            intent.is_some() == expected_intent,
            "principal intent policy mismatch",
        )?;
        if let Some(body) = intent {
            let mut wrong = body.clone();
            wrong["principal_sats"] = json!(amount + 1);
            let invalid = sign(&coordinator, INTENT, &wrong)?;
            check(case.accept_intent(&invalid).is_err(), "wrong intent amount")?;
            rejected.insert("intent_amount_mismatch");
            let invalid = sign(&outsider, INTENT, &body)?;
            check(case.accept_intent(&invalid).is_err(), "wrong intent key")?;
            rejected.insert("unauthorized_intent_key");
            let mut wrong = body.clone();
            wrong["recipient_identity"] = json!(outsider.public_key().to_hex());
            let invalid = sign(&coordinator, INTENT, &wrong)?;
            check(
                case.accept_intent(&invalid).is_err(),
                "wrong recipient accepted",
            )?;
            rejected.insert("intent_recipient_mismatch");
            let signed = sign(&coordinator, INTENT, &body)?;
            case.accept_intent(&signed)?;
            check(case.accept_intent(&signed).is_err(), "duplicate intent")?;
            rejected.insert("duplicate_intent");
            previous_intent = Some(signed);
        }
        reports.insert(name, case.report()?);
    }
    check(
        reports["10-seat-seller"]["review_credit_sats"]
            == reports["10-seat-no-quorum"]["review_credit_sats"]
            && reports["10-seat-seller"]["review_credit_sats"]
                == reports["10-seat-inconclusive"]["review_credit_sats"],
        "review credit depends on verdict",
    )?;
    Ok(
        json!({"synthetic_only":true,"cases":reports,"negative_cases_rejected":rejected,
        "signed_contracts_verified":12,"signed_dossiers_verified":6,"signed_completions_accepted":51,"signed_ballots_accepted":51,
        "signed_principal_intents_accepted":2,"closure":"explicit synthetic snapshot only; not deadline or appeal proof","actual_bitcoin_signatures":false,"actual_payment":false,"evidence_truth_proven":false,
        "real_human_participation_proven":false,"intent_is_not_authorization":true}),
    )
}
fn main() -> Res<()> {
    println!("{}", serde_json::to_string_pretty(&run()?)?);
    Ok(())
}
#[test]
fn intent_fixture() -> Res<()> {
    let report = run()?;
    assert_eq!(
        report["negative_cases_rejected"].as_array().map(Vec::len),
        Some(14)
    );
    assert_eq!(
        report["cases"]["7-seat-partial-review"]["review_credit_sats"],
        28_568
    );
    assert_eq!(
        report["cases"]["7-seat-seller"]["review_credit_sats"],
        49_994
    );
    assert_eq!(
        report["cases"]["7-seat-seller"]["unused_review_budget_sats"],
        6
    );
    assert_eq!(
        report["cases"]["7-seat-partial-review"]["unused_review_budget_sats"],
        21_432
    );
    Ok(())
}
