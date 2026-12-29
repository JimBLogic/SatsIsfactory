//! N01 offline pre-funding/closed-case public evidence candidate.
//! No external keys, wallets, endpoints, broadcasts, or payment authorization.
use nostr::hashes::{Hash, hash160, sha256};
use nostr::prelude::*;
use nostr::secp256k1::{PublicKey as ChainKey, Secp256k1};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::error::Error;
use std::io::Read;
use std::path::Path;

type Res<T> = Result<T, Box<dyn Error + Send + Sync>>;
const CASE_KIND: Kind = Kind::Custom(30111);
const LINK_KIND: Kind = Kind::Custom(30112);
const DOSSIER_KIND: Kind = Kind::Custom(30113);
const REVIEW_KIND: Kind = Kind::Custom(30114);
const VOTE_KIND: Kind = Kind::Custom(30115);
const CLOSE_KIND: Kind = Kind::Custom(30116);
const INTENT_KIND: Kind = Kind::Custom(30117);
const REWARD_KIND: Kind = Kind::Custom(30118);
mod native_session;
const TAG: &str = "n01-offline-synthetic-v1";
const PRINCIPAL: u64 = 50_000_000;
const BUDGET: u64 = 50_000;
const FEE: u64 = 2_000;
const SEATS: usize = 7;
const Q: usize = 5;
const REQS: [&str; 3] = [
    "receipt_reference_reviewed",
    "integrity_reference_reviewed",
    "opening_reference_reviewed",
];
const MAX_FILE: u64 = 256 * 1024;

fn check(ok: bool, why: &'static str) -> Res<()> {
    if ok { Ok(()) } else { Err(why.into()) }
}
fn shape(v: &Value, fields: &[&str]) -> Res<()> {
    let o = v.as_object().ok_or("object required")?;
    check(
        o.len() == fields.len() && fields.iter().all(|k| o.contains_key(*k)),
        "unexpected fields",
    )
}
fn s(v: &Value) -> Res<&str> {
    v.as_str().ok_or_else(|| "string required".into())
}
fn a(v: &Value, n: usize) -> Res<&Vec<Value>> {
    let rows = v.as_array().ok_or("array required")?;
    check(rows.len() == n, "unexpected row count")?;
    Ok(rows)
}
fn digest(v: &Value) -> String {
    sha256::Hash::hash(v.to_string().as_bytes()).to_string()
}
fn hex32(v: &Value) -> Res<()> {
    let h = s(v)?;
    check(
        h.len() == 64
            && h.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
        "32-byte lowercase hex required",
    )
}
fn pub_hex(keys: &Keys) -> String {
    keys.public_key().to_hex()
}
fn cp(keys: &Keys) -> String {
    ChainKey::from_secret_key(&Secp256k1::new(), keys.secret_key()).to_string()
}
fn chain_pub(v: &Value) -> Res<ChainKey> {
    let h = s(v)?;
    check(
        h.len() == 66 && (h.starts_with("02") || h.starts_with("03")),
        "compressed chain key required",
    )?;
    let p: ChainKey = h.parse()?;
    check(p.to_string() == h, "canonical chain key required")?;
    Ok(p)
}
fn chain_x(v: &Value) -> Res<String> {
    Ok(chain_pub(v)?.x_only_public_key().0.to_string())
}
fn dest(keys: &Keys) -> String {
    let p = ChainKey::from_secret_key(&Secp256k1::new(), keys.secret_key());
    format!("0014{}", hash160::Hash::hash(&p.serialize()))
}
fn dest_check(v: &Value) -> Res<()> {
    let h = s(v)?;
    check(
        h.len() == 44
            && h.starts_with("0014")
            && h.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
        "native P2WPKH destination required",
    )
}
fn event(keys: &Keys, kind: Kind, body: &Value) -> Res<Value> {
    let e = EventBuilder::new(kind, body.to_string())
        .tag(Tag::identifier(TAG))
        .sign_with_keys(keys)?;
    Ok(serde_json::to_value(e)?)
}
fn verify(v: &Value, kind: Kind, key: &str, body: &Value) -> Res<String> {
    let ev: Event = serde_json::from_value(v.clone())?;
    ev.verify()?;
    let canonical_body = body.to_string();
    check(
        serde_json::to_value(&ev)? == *v
            && ev.kind == kind
            && ev.pubkey == PublicKey::from_hex(key)?
            && ev.content == canonical_body
            && v["tags"] == json!([["d", TAG]]),
        "mismatched signed assertion",
    )?;
    Ok(ev.id.to_hex())
}
fn core(action: &str, data: Value) -> Res<Value> {
    let request = json!({"network":"OFFLINE_SYNTHETIC","action":action,"data":data});
    satsisfactory_core::settlement::execute(&request.to_string()).map_err(Into::into)
}
fn link_body(terms_id: &str, row: &Value) -> Value {
    json!({"terms_id":terms_id,"seat":row["seat"],"review_key":row["review_key"],"chain_key":row["chain_key"],"lnd_key":row["lnd_key"],"domain":TAG})
}
fn terms_check(terms: &Value) -> Res<()> {
    shape(
        terms,
        &[
            "domain",
            "case_nonce",
            "principal_sats",
            "review_budget_sats",
            "fee_sats",
            "quorum",
            "buyer",
            "seller",
            "coordinator",
            "buyer_output",
            "seller_output",
            "cooperative_keys",
            "template_keys",
            "recovery_keys",
            "roster",
            "recovery_policy",
            "recovery_delay_blocks",
            "recovery_outputs",
            "transport_mode",
        ],
    )?;
    check(
        terms["domain"] == TAG
            && terms["principal_sats"] == PRINCIPAL
            && terms["review_budget_sats"] == BUDGET
            && terms["fee_sats"] == FEE
            && terms["quorum"] == Q
            && terms["recovery_delay_blocks"] == 6
            && matches!(
                terms["transport_mode"].as_str(),
                Some("offline" | "local_regtest_observation")
            )
            && terms["recovery_outputs"]
                == json!([
                    [PRINCIPAL / 2, terms["buyer_output"]],
                    [PRINCIPAL / 2, terms["seller_output"]]
                ])
            && terms["recovery_policy"] == "separate_explicit_joint_recovery_no_automatic_verdict",
        "fixed synthetic profile required",
    )?;
    hex32(&terms["case_nonce"])?;
    dest_check(&terms["buyer_output"])?;
    dest_check(&terms["seller_output"])?;
    check(
        terms["buyer_output"] != terms["seller_output"],
        "same destination",
    )?;
    let mut keys = BTreeSet::new();
    for role in ["buyer", "seller", "coordinator"] {
        let p = PublicKey::from_hex(s(&terms[role])?)?;
        check(keys.insert(p.to_hex()), "duplicate role key")?;
    }
    for role in ["cooperative_keys", "template_keys", "recovery_keys"] {
        for p in a(&terms[role], 2)? {
            check(keys.insert(chain_x(p)?), "duplicate purpose key")?;
        }
    }
    for (i, row) in a(&terms["roster"], SEATS)?.iter().enumerate() {
        shape(row, &["seat", "review_key", "chain_key", "lnd_key"])?;
        check(row["seat"] == i + 1, "seat order")?;
        check(
            keys.insert(PublicKey::from_hex(s(&row["review_key"])?)?.to_hex()),
            "duplicate review identity",
        )?;
        check(
            keys.insert(chain_x(&row["chain_key"])?),
            "duplicate chain key",
        )?;
        if terms["transport_mode"] == "offline" {
            check(
                row["lnd_key"].is_null(),
                "offline fixture must not imply a Lightning node",
            )?;
        } else {
            check(keys.insert(chain_x(&row["lnd_key"])?), "duplicate LND key")?;
        }
    }
    Ok(())
}
fn prefunding_check(prefunding: &Value) -> Res<Value> {
    shape(
        prefunding,
        &[
            "terms",
            "agreements",
            "key_links",
            "terms_id",
            "commitment",
            "core_script",
        ],
    )?;
    let t = &prefunding["terms"];
    terms_check(t)?;
    let terms_id = digest(t);
    check(prefunding["terms_id"] == terms_id, "terms digest changed")?;
    let agreements = a(&prefunding["agreements"], 2)?;
    verify(&agreements[0], CASE_KIND, s(&t["buyer"])?, t)?;
    verify(&agreements[1], CASE_KIND, s(&t["seller"])?, t)?;
    for (row, link) in a(&t["roster"], SEATS)?
        .iter()
        .zip(a(&prefunding["key_links"], SEATS)?)
    {
        shape(link, &["review", "chain"])?;
        let body = link_body(&terms_id, row);
        verify(&link["review"], LINK_KIND, s(&row["review_key"])?, &body)?;
        verify(
            &link["chain"],
            LINK_KIND,
            &chain_x(&row["chain_key"])?,
            &body,
        )?;
    }
    let commitment = digest(
        &json!({"terms_id":terms_id,"agreements":agreements,"key_links":prefunding["key_links"]}),
    );
    check(
        prefunding["commitment"] == commitment,
        "prefunding commitment mismatch",
    )?;
    let jury: Vec<_> = a(&t["roster"], SEATS)?
        .iter()
        .map(|r| r["chain_key"].clone())
        .collect();
    let script = core(
        "script",
        json!({"commitment":commitment,"cooperative_keys":t["cooperative_keys"],
        "template_keys":t["template_keys"],"recovery_keys":t["recovery_keys"],"jury_keys":jury,"quorum":Q,"delay":6}),
    )?;
    check(
        prefunding["core_script"] == script,
        "script does not commit to agreed template",
    )?;
    Ok(script)
}
fn fixture_funding(p: &Value) -> Value {
    json!({"synthetic_not_broadcast":true,"txid":digest(&json!({"label":"N01_FIXTURE_NOT_TRANSACTION","commitment":p["commitment"],"script":p["core_script"]})),"vout":0,
        "amount_sats":PRINCIPAL+FEE,"script_pub_key":p["core_script"]["script_pub_key"]})
}
fn verify_funding_reference(p: &Value, f: &Value) -> Res<()> {
    if p["terms"]["transport_mode"] == "offline" {
        return check(
            *f == fixture_funding(p),
            "only exact unbroadcast fixture outpoint permitted",
        );
    }
    shape(
        f,
        &[
            "synthetic_not_broadcast",
            "network",
            "txid",
            "vout",
            "amount_sats",
            "script_pub_key",
            "confirmations",
        ],
    )?;
    hex32(&f["txid"])?;
    check(
        f["synthetic_not_broadcast"] == false
            && f["network"] == "regtest"
            && f["vout"].as_u64().is_some_and(|v| v <= u64::from(u32::MAX))
            && f["amount_sats"] == PRINCIPAL + FEE
            && f["script_pub_key"] == p["core_script"]["script_pub_key"]
            && f["confirmations"].as_u64().is_some_and(|n| n >= 1),
        "local funding observation assertion mismatch",
    )
}
fn dossier_body(p: &Value, f: &Value) -> Value {
    json!({"domain":TAG,"commitment":p["commitment"],"funding_reference":f,"review_requirements":REQS,
        "evidence_references":["synthetic_receipt","synthetic_integrity","synthetic_opening"]})
}
fn review_body(p: &Value, f: &Value, dossier: &str, seat: usize) -> Value {
    json!({"domain":TAG,"commitment":p["commitment"],"funding_reference":f,"dossier_event":dossier,"seat":seat,"requirements":REQS})
}
fn vote_body(p: &Value, f: &Value, dossier: &str, review: &str, seat: usize, vote: &str) -> Value {
    json!({"domain":TAG,"commitment":p["commitment"],"funding_reference":f,"dossier_event":dossier,"review_event":review,"seat":seat,"vote":vote})
}
fn derive_close(
    p: &Value,
    f: &Value,
    dossier_event: &Value,
    reviews: &Value,
    votes: &Value,
) -> Res<Value> {
    let t = &p["terms"];
    let dossier = verify(
        dossier_event,
        DOSSIER_KIND,
        s(&t["coordinator"])?,
        &dossier_body(p, f),
    )?;
    let roster = a(&t["roster"], SEATS)?;
    let reviews = a(reviews, SEATS)?;
    let votes = a(votes, SEATS)?;
    let mut receipts = BTreeSet::new();
    let mut ballots = BTreeSet::new();
    let mut review_ids = Vec::new();
    let mut ballot_ids = Vec::new();
    let mut credits = Vec::new();
    let mut seller = 0;
    let mut buyer = 0;
    for (i, row) in roster.iter().enumerate() {
        let key = s(&row["review_key"])?;
        let review_id = verify(
            &reviews[i],
            REVIEW_KIND,
            key,
            &review_body(p, f, &dossier, i + 1),
        )?;
        let body: Value = serde_json::from_str(s(&votes[i]["content"])?)?;
        let vote = s(&body["vote"])?;
        match vote {
            "seller" => seller += 1,
            "buyer" => buyer += 1,
            "inconclusive" | "split" => {}
            _ => return Err("invalid vote".into()),
        }
        let vote_id = verify(
            &votes[i],
            VOTE_KIND,
            key,
            &vote_body(p, f, &dossier, &review_id, i + 1, vote),
        )?;
        check(
            receipts.insert(review_id.clone()) && ballots.insert(vote_id.clone()),
            "duplicate event",
        )?;
        review_ids.push(review_id.clone());
        ballot_ids.push(vote_id);
        credits.push(json!({"seat":i+1,"review_key":key,"review_event":review_id,"credit_sats":BUDGET/SEATS as u64}));
    }
    let outcome = if seller >= Q {
        "seller"
    } else if buyer >= Q {
        "buyer"
    } else {
        "referral"
    };
    let paid = BUDGET / SEATS as u64 * SEATS as u64;
    Ok(
        json!({"domain":TAG,"commitment":p["commitment"],"funding_reference":f,"dossier_event":dossier,
        "review_event_ids":review_ids,"ballot_event_ids":ballot_ids,"seller_votes":seller,"buyer_votes":buyer,
        "closure_type":"synthetic_all_seats_closed_not_external_deadline_or_appeal_proof","outcome":outcome,"credits":credits,
        "review_credit_sats":paid,"unused_budget_sats":BUDGET-paid}),
    )
}
fn derive_intent(p: &Value, f: &Value, closed: &Value, close_id: &str) -> Res<Value> {
    let t = &p["terms"];
    let destination = match s(&closed["outcome"])? {
        "seller" => &t["seller_output"],
        "buyer" => &t["buyer_output"],
        _ => return Ok(Value::Null),
    };
    let tx = core(
        "tx",
        json!({"txid":f["txid"],"vout":f["vout"],"sequence":4294967294u32,"outputs":[[PRINCIPAL,destination]]}),
    )?;
    Ok(
        json!({"domain":TAG,"commitment":p["commitment"],"closure_event":close_id,"funding_reference":f,
        "outcome":closed["outcome"],"proposed_principal_sats":PRINCIPAL,"proposed_output_script":destination,
        "unsigned_proposal_txid":tx["txid"],"review_credits":closed["credits"],
        "review_credit_sats":closed["review_credit_sats"],"unused_budget_sats":closed["unused_budget_sats"],
        "payment_authorized":false}),
    )
}
fn verify_bundle(bundle: &Value) -> Res<Value> {
    shape(
        bundle,
        &[
            "schema",
            "prefunding",
            "funding",
            "dossier",
            "reviews",
            "votes",
            "closure",
            "intent",
        ],
    )?;
    check(bundle["schema"] == TAG, "offline synthetic schema required")?;
    let p = &bundle["prefunding"];
    let f = &bundle["funding"];
    let t = &p["terms"];
    prefunding_check(p)?;
    verify_funding_reference(p, f)?;
    let closed = derive_close(
        p,
        f,
        &bundle["dossier"],
        &bundle["reviews"],
        &bundle["votes"],
    )?;
    let close_id = verify(
        &bundle["closure"],
        CLOSE_KIND,
        s(&t["coordinator"])?,
        &closed,
    )?;
    let intent = derive_intent(p, f, &closed, &close_id)?;
    if intent.is_null() {
        check(
            bundle["intent"].is_null(),
            "referral cannot propose directional principal",
        )?;
    } else {
        verify(
            &bundle["intent"],
            INTENT_KIND,
            s(&t["coordinator"])?,
            &intent,
        )?;
    }
    Ok(
        json!({"status":if t["transport_mode"] == "offline" {"PASS_OFFLINE_CASE_BOUND_TO_TEMPLATE"} else {"PASS_SIGNED_LOCAL_OBSERVATION_ASSERTIONS_ONLY"},"case_commitment":p["commitment"],
        "verified_party_agreements":2,"verified_dual_key_associations":SEATS,"verified_reviews":SEATS,"verified_ballots":SEATS,
        "signed_closure_reconstructed":true,"outcome":closed["outcome"],"directional_principal_proposed":!intent.is_null(),
        "review_credit_sats":closed["review_credit_sats"],"unused_budget_sats":closed["unused_budget_sats"],
        "core_script_reconstructed":true,"funding_observed":false,"funding_reference_class":t["transport_mode"],"actual_payment":false,"actual_bitcoin_signatures":false,
        "human_review_proven":false,"evidence_truth_proven":false,"payment_authorized":false}),
    )
}
struct Draft {
    coordinator: Keys,
    jurors: Vec<Keys>,
    onchain: Vec<Keys>,
    templates: Vec<Keys>,
    recovery: Vec<Keys>,
    prefunding: Value,
}
fn draft(lnd_keys: Option<&[Value]>) -> Res<Draft> {
    if let Some(keys) = lnd_keys {
        check(keys.len() == SEATS, "fixed Lightning roster required")?;
    }
    let buyer = Keys::generate();
    let seller = Keys::generate();
    let coordinator = Keys::generate();
    let jurors: Vec<_> = (0..SEATS).map(|_| Keys::generate()).collect();
    let onchain: Vec<_> = (0..SEATS).map(|_| Keys::generate()).collect();
    let coop: Vec<_> = (0..2).map(|_| Keys::generate()).collect();
    let templates: Vec<_> = (0..2).map(|_| Keys::generate()).collect();
    let recovery: Vec<_> = (0..2).map(|_| Keys::generate()).collect();
    let buyer_output = dest(&Keys::generate());
    let seller_output = dest(&Keys::generate());
    let roster: Vec<_> = jurors
        .iter()
        .zip(&onchain)
        .enumerate()
        .map(|(i, (j, c))| {
            json!({
        "seat":i+1,"review_key":pub_hex(j),"chain_key":cp(c),
        "lnd_key":lnd_keys.and_then(|rows|rows.get(i)).cloned().unwrap_or(Value::Null)})
        })
        .collect();
    let terms = json!({"domain":TAG,"case_nonce":pub_hex(&Keys::generate()),"principal_sats":PRINCIPAL,"review_budget_sats":BUDGET,
        "fee_sats":FEE,"quorum":Q,"buyer":pub_hex(&buyer),"seller":pub_hex(&seller),"coordinator":pub_hex(&coordinator),
        "buyer_output":buyer_output,"seller_output":seller_output,"cooperative_keys":coop.iter().map(cp).collect::<Vec<_>>(),
        "template_keys":templates.iter().map(cp).collect::<Vec<_>>(),"recovery_keys":recovery.iter().map(cp).collect::<Vec<_>>(),
        "roster":roster,"recovery_policy":"separate_explicit_joint_recovery_no_automatic_verdict",
        "recovery_delay_blocks":6,"recovery_outputs":[[PRINCIPAL/2,buyer_output],[PRINCIPAL/2,seller_output]],
        "transport_mode":if lnd_keys.is_some(){"local_regtest_observation"}else{"offline"}});
    let terms_id = digest(&terms);
    let agreements = vec![
        event(&buyer, CASE_KIND, &terms)?,
        event(&seller, CASE_KIND, &terms)?,
    ];
    let mut links = Vec::new();
    for (i, row) in roster.iter().enumerate() {
        let body = link_body(&terms_id, row);
        links.push(json!({"review":event(&jurors[i],LINK_KIND,&body)?,"chain":event(&onchain[i],LINK_KIND,&body)?}));
    }
    let commitment =
        digest(&json!({"terms_id":terms_id,"agreements":agreements,"key_links":links}));
    let jury: Vec<_> = roster.iter().map(|r| r["chain_key"].clone()).collect();
    let script = core(
        "script",
        json!({"commitment":commitment,"cooperative_keys":terms["cooperative_keys"],
        "template_keys":terms["template_keys"],"recovery_keys":terms["recovery_keys"],"jury_keys":jury,"quorum":Q,"delay":6}),
    )?;
    let p = json!({"terms":terms,"agreements":agreements,"key_links":links,"terms_id":terms_id,"commitment":commitment,"core_script":script});
    prefunding_check(&p)?;
    Ok(Draft {
        coordinator,
        jurors,
        onchain,
        templates,
        recovery,
        prefunding: p,
    })
}
fn finish(d: &Draft, f: &Value, seller_votes: usize) -> Res<Value> {
    check(seller_votes <= SEATS, "invalid fixture vote count")?;
    let p = &d.prefunding;
    verify_funding_reference(p, f)?;
    let dossier = event(&d.coordinator, DOSSIER_KIND, &dossier_body(p, f))?;
    let mut reviews = Vec::new();
    let mut votes = Vec::new();
    for (i, j) in d.jurors.iter().enumerate() {
        let receipt = event(
            j,
            REVIEW_KIND,
            &review_body(p, f, s(&dossier["id"])?, i + 1),
        )?;
        votes.push(event(
            j,
            VOTE_KIND,
            &vote_body(
                p,
                f,
                s(&dossier["id"])?,
                s(&receipt["id"])?,
                i + 1,
                if i < seller_votes { "seller" } else { "buyer" },
            ),
        )?);
        reviews.push(receipt);
    }
    let reviews = json!(reviews);
    let votes = json!(votes);
    let closed = derive_close(p, f, &dossier, &reviews, &votes)?;
    let closure = event(&d.coordinator, CLOSE_KIND, &closed)?;
    let body = derive_intent(p, f, &closed, s(&closure["id"])?)?;
    let intent = if body.is_null() {
        Value::Null
    } else {
        event(&d.coordinator, INTENT_KIND, &body)?
    };
    let bundle = json!({"schema":TAG,"prefunding":p,"funding":f,"dossier":dossier,"reviews":reviews,"votes":votes,"closure":closure,"intent":intent});
    verify_bundle(&bundle)?;
    Ok(bundle)
}
fn fixture(seller_votes: usize) -> Res<Value> {
    let d = draft(None)?;
    finish(&d, &fixture_funding(&d.prefunding), seller_votes)
}
fn read_bundle(path: &Path) -> Res<Value> {
    let m = std::fs::symlink_metadata(path)?;
    check(
        m.is_file() && m.len() <= MAX_FILE,
        "bounded regular fixture file required",
    )?;
    let mut input = String::new();
    std::fs::File::open(path)?
        .take(MAX_FILE + 1)
        .read_to_string(&mut input)?;
    check(input.len() as u64 <= MAX_FILE, "fixture too large")?;
    let value: Value = serde_json::from_str(&input)?;
    let canonical = value.to_string();
    check(
        canonical == input.trim_end_matches(['\n', '\r']),
        "canonical JSON fixture required",
    )?;
    Ok(value)
}
fn main() -> Res<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args.as_slice() == ["--local-regtest-session"] {
        return native_session::run();
    }
    let result=match args.as_slice() {
        [cmd] if cmd=="--fixture" => fixture(5)?,
        [cmd] if cmd=="--referral-fixture" => fixture(4)?,
        [cmd,path] if cmd=="--verify" => verify_bundle(&read_bundle(Path::new(path))?)?,
        [cmd,path] if cmd=="--verify-prefunding" => prefunding_check(&read_bundle(Path::new(path))?)?,
        [cmd,path] if cmd=="--verify-reward-evidence" => native_session::verify_reward_file(&read_bundle(Path::new(path))?)?,
        _ => return Err("Usage: --fixture | --referral-fixture | --verify SYNTHETIC_CANONICAL_JSON. Offline only; no payments.".into()),
    };
    println!("{}", result);
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    // Build complete, properly signed *local synthetic* snapshots only. No
    // changes to native runtime, transaction signing, or reward transport.
    fn complete_vote_fixture(d: &Draft, choices: &[&str; SEATS]) -> Res<Value> {
        let p = &d.prefunding;
        let f = fixture_funding(p);
        let dossier = event(&d.coordinator, DOSSIER_KIND, &dossier_body(p, &f))?;
        let dossier_id = s(&dossier["id"])?;
        let mut reviews = Vec::new();
        let mut votes = Vec::new();
        for (i, (juror, choice)) in d.jurors.iter().zip(choices).enumerate() {
            let seat = i + 1;
            let review = event(juror, REVIEW_KIND, &review_body(p, &f, dossier_id, seat))?;
            votes.push(event(
                juror,
                VOTE_KIND,
                &vote_body(p, &f, dossier_id, s(&review["id"])?, seat, choice),
            )?);
            reviews.push(review);
        }
        let reviews = json!(reviews);
        let votes = json!(votes);
        let closed = derive_close(p, &f, &dossier, &reviews, &votes)?;
        let closure = event(&d.coordinator, CLOSE_KIND, &closed)?;
        let intent = derive_intent(p, &f, &closed, s(&closure["id"])?)?;
        let intent = if intent.is_null() {
            Value::Null
        } else {
            event(&d.coordinator, INTENT_KIND, &intent)?
        };
        Ok(
            json!({"schema":TAG,"prefunding":p,"funding":f,"dossier":dossier,"reviews":reviews,"votes":votes,"closure":closure,"intent":intent}),
        )
    }

    #[test]
    fn complete_panel_vote_counts_keep_credits_independent_of_verdict() -> Res<()> {
        // Every multiset of seven votes across four permitted categories.
        // Reverse the canonical ordering as a second seat layout for each.
        // This is not exhaustive over all 4^7 possible ordered ballots.
        let d = draft(None)?;
        let mut cases = [0; 3];
        for seller_count in 0..=SEATS {
            for buyer_count in 0..=SEATS - seller_count {
                for inconclusive_count in 0..=SEATS - seller_count - buyer_count {
                    let mut choices = ["split"; SEATS];
                    choices[..seller_count].fill("seller");
                    choices[seller_count..seller_count + buyer_count].fill("buyer");
                    choices[seller_count + buyer_count
                        ..seller_count + buyer_count + inconclusive_count]
                        .fill("inconclusive");
                    let (expected, index) = if seller_count >= 5 {
                        ("seller", 0)
                    } else if buyer_count >= 5 {
                        ("buyer", 1)
                    } else {
                        ("referral", 2)
                    };
                    for layout in 0..2 {
                        if layout == 1 {
                            choices.reverse();
                        }
                        let bundle = complete_vote_fixture(&d, &choices)?;
                        let result = verify_bundle(&bundle)?;
                        assert_eq!(result["outcome"], expected);
                        assert_eq!(result["verified_reviews"], 7);
                        assert_eq!(result["verified_ballots"], 7);
                        assert_eq!(result["review_credit_sats"], 49_994);
                        assert_eq!(result["unused_budget_sats"], 6);
                        assert_eq!(
                            result["directional_principal_proposed"],
                            expected != "referral"
                        );
                        assert_eq!(bundle["intent"].is_null(), expected == "referral");
                        let closed: Value =
                            serde_json::from_str(s(&bundle["closure"]["content"])?)?;
                        assert_eq!(closed["seller_votes"], seller_count);
                        assert_eq!(closed["buyer_votes"], buyer_count);
                        for (i, credit) in a(&closed["credits"], SEATS)?.iter().enumerate() {
                            assert_eq!(credit["seat"], i + 1);
                            assert_eq!(credit["review_event"], bundle["reviews"][i]["id"]);
                            assert_eq!(credit["credit_sats"], 7_142);
                        }
                        if expected != "referral" {
                            let proposal: Value =
                                serde_json::from_str(s(&bundle["intent"]["content"])?)?;
                            let output_role = if expected == "seller" {
                                "seller_output"
                            } else {
                                "buyer_output"
                            };
                            assert_eq!(proposal["proposed_principal_sats"], 50_000_000);
                            assert_eq!(
                                proposal["proposed_output_script"],
                                bundle["prefunding"]["terms"][output_role]
                            );
                            assert_eq!(proposal["payment_authorized"], false);
                        }
                        for flag in [
                            "funding_observed",
                            "actual_payment",
                            "actual_bitcoin_signatures",
                            "human_review_proven",
                            "evidence_truth_proven",
                            "payment_authorized",
                        ] {
                            assert_eq!(result[flag], false, "unexpected flag {flag}");
                        }
                        cases[index] += 1;
                    }
                }
            }
        }
        assert_eq!(cases, [20, 20, 200]);
        Ok(())
    }

    #[test]
    fn interrupted_snapshots_do_not_become_terminal_referrals() -> Res<()> {
        let d = draft(None)?;
        let bundle = complete_vote_fixture(&d, &["inconclusive"; SEATS])?;
        assert_eq!(verify_bundle(&bundle)?["outcome"], "referral");
        // The current fixed schema requires all seven signed reviews and
        // ballots. Missing observations cannot be reclassified as votes.
        for completed in 0..SEATS {
            let mut partial = bundle.clone();
            for field in ["reviews", "votes"] {
                partial[field]
                    .as_array_mut()
                    .ok_or("expected array")?
                    .truncate(completed);
            }
            assert!(verify_bundle(&partial).is_err());
        }
        for field in ["dossier", "closure"] {
            let mut partial = bundle.clone();
            partial[field] = Value::Null;
            assert!(verify_bundle(&partial).is_err());
        }
        // Readback can repeat; it cannot grant an operator any authority.
        let first = verify_bundle(&bundle)?;
        assert_eq!(first, verify_bundle(&bundle)?);
        assert_eq!(first["payment_authorized"], false);
        Ok(())
    }

    #[test]
    fn nominal() -> Res<()> {
        let b = fixture(5)?;
        let r = verify_bundle(&b)?;
        assert_eq!(r["outcome"], "seller");
        assert_eq!(r["review_credit_sats"], 49_994);
        assert_eq!(r["unused_budget_sats"], 6);
        assert_eq!(r["funding_observed"], false);
        assert_eq!(r["payment_authorized"], false);
        Ok(())
    }
    #[test]
    fn referral_all_paid_no_principal() -> Res<()> {
        let b = fixture(4)?;
        let r = verify_bundle(&b)?;
        assert_eq!(r["outcome"], "referral");
        assert_eq!(r["review_credit_sats"], 49_994);
        assert!(b["intent"].is_null());
        assert_eq!(r["directional_principal_proposed"], false);
        Ok(())
    }
    #[test]
    fn distinct_parts_cannot_be_substituted() -> Res<()> {
        let b = fixture(5)?;
        let other = fixture(5)?;
        for field in [
            "prefunding",
            "funding",
            "dossier",
            "reviews",
            "votes",
            "closure",
            "intent",
        ] {
            let mut clone = b.clone();
            clone[field] = other[field].clone();
            assert!(
                verify_bundle(&clone).is_err(),
                "unexpected acceptance {field}"
            );
        }
        Ok(())
    }
    #[test]
    fn public_snapshot_mutations_refused() -> Res<()> {
        let b = fixture(5)?;
        let mut bad = b.clone();
        bad["prefunding"]["terms"]["principal_sats"] = json!(PRINCIPAL + 1);
        assert!(verify_bundle(&bad).is_err());
        let mut bad = b.clone();
        bad["prefunding"]["terms"]["seller_output"] =
            b["prefunding"]["terms"]["buyer_output"].clone();
        assert!(verify_bundle(&bad).is_err());
        let mut bad = b.clone();
        bad["prefunding"]["core_script"]["script_pub_key"] =
            json!("00200000000000000000000000000000000000000000000000000000000000000000");
        assert!(verify_bundle(&bad).is_err());
        let mut bad = b.clone();
        bad["reviews"][1] = bad["reviews"][0].clone();
        assert!(verify_bundle(&bad).is_err());
        let mut bad = b.clone();
        bad["votes"][1] = bad["votes"][0].clone();
        assert!(verify_bundle(&bad).is_err());
        let mut bad = b.clone();
        bad["reviews"].as_array_mut().ok_or("review array")?.pop();
        assert!(verify_bundle(&bad).is_err());
        let mut bad = b.clone();
        bad["funding"]["vout"] = json!(1);
        assert!(verify_bundle(&bad).is_err());
        let mut bad = b.clone();
        bad["intent"] = Value::Null;
        assert!(verify_bundle(&bad).is_err());
        Ok(())
    }
}
