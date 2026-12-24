//! Offline synthetic reward authorization binding. No invoices are decoded or
//! paid and no wallet/relay is contacted. The caller must independently obtain
//! and trust the expected context and persist its replay ledger.
use crate::MAX_TIMESTAMP;
use bitcoin::hashes::{Hash, sha256};
use bitcoin::secp256k1::{Message, PublicKey, Secp256k1, XOnlyPublicKey, schnorr::Signature};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_BINDING_BYTES: usize = 512 * 1024;
const MAX_USED: usize = 1000;
const MAX_REWARD_SAT: u64 = 100_000; // Bound of the existing synthetic reward fixture.
const MAX_RECIPIENTS: usize = 10;
const SCHEMA: &str = "satsisfactory-reward-binding-v1";
const NETWORK: &str = "OFFLINE_SYNTHETIC";
const KIND: u64 = 20090; // Local synthetic domain, not a standardized NIP.
const ACTION: &str = "AUTHORIZE_REWARD";
type Result<T> = std::result::Result<T, &'static str>;

fn ensure(ok: bool, why: &'static str) -> Result<()> {
    if ok { Ok(()) } else { Err(why) }
}
fn canonical(v: &Value) -> Result<String> {
    serde_json::to_string(v).map_err(|_| "serialization")
}
fn parse(input: &str) -> Result<Value> {
    ensure(input.len() <= MAX_BINDING_BYTES, "input limit")?;
    let value: Value = serde_json::from_str(input).map_err(|_| "invalid JSON")?;
    // Canonical roundtrip rejects duplicated JSON keys, trailing characters,
    // extra whitespace and equivalent-but-ambiguous string encodings.
    ensure(canonical(&value)? == input, "noncanonical JSON")?;
    Ok(value)
}
fn shape(v: &Value, fields: &[&str]) -> Result<()> {
    let object = v.as_object().ok_or("object")?;
    ensure(
        object.len() == fields.len() && fields.iter().all(|f| object.contains_key(*f)),
        "object shape",
    )
}
fn array(v: &Value, max: usize) -> Result<&[Value]> {
    let a = v.as_array().ok_or("array")?;
    ensure(a.len() <= max, "array limit")?;
    Ok(a)
}
fn string(v: &Value) -> Result<&str> {
    v.as_str().ok_or("string")
}
fn number(v: &Value) -> Result<u64> {
    let n = v.as_u64().ok_or("integer")?;
    ensure(n <= MAX_TIMESTAMP, "integer range")?;
    Ok(n)
}
fn hex(v: &Value, len: usize) -> Result<&str> {
    let s = string(v)?;
    ensure(
        s.len() == len
            && s.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
        "hex encoding",
    )?;
    Ok(s)
}
fn id(v: &Value) -> Result<&str> {
    let s = hex(v, 64)?;
    ensure(s.bytes().any(|b| b != b'0'), "zero identifier")?;
    Ok(s)
}
fn nostr_key(v: &Value) -> Result<XOnlyPublicKey> {
    hex(v, 64)?.parse().map_err(|_| "Nostr key")
}
fn lnd_key(v: &Value) -> Result<PublicKey> {
    let s = hex(v, 66)?;
    ensure(
        s.starts_with("02") || s.starts_with("03"),
        "compressed LND key",
    )?;
    s.parse().map_err(|_| "LND key")
}
fn history(value: &Value) -> Result<BTreeSet<&str>> {
    let mut result = BTreeSet::new();
    for v in array(value, MAX_USED)? {
        ensure(result.insert(id(v)?), "duplicate history")?;
    }
    Ok(result)
}
fn outpoint_history(value: &Value) -> Result<BTreeSet<String>> {
    let mut result = BTreeSet::new();
    for v in array(value, MAX_USED)? {
        let outpoint = string(v)?;
        let (txid, raw_vout) = outpoint.split_once(':').ok_or("outpoint encoding")?;
        id(&json!(txid))?;
        let vout = raw_vout.parse::<u32>().map_err(|_| "outpoint encoding")?;
        ensure(vout.to_string() == raw_vout, "outpoint encoding")?;
        ensure(result.insert(outpoint.to_owned()), "duplicate history")?;
    }
    Ok(result)
}
fn digest(v: &Value) -> Result<sha256::Hash> {
    Ok(sha256::Hash::hash(canonical(v)?.as_bytes()))
}

struct Context<'a> {
    session: &'a str,
    funding_txid: &'a str,
    funding_vout: u32,
    payout_txid: &'a str,
    valid_from: u64,
    valid_until: u64,
    observed_at: u64,
}
struct Recipient<'a> {
    lnd: &'a str,
    hash: &'a str,
    sat: u64,
}

fn payload(ctx: &Context<'_>, recipient: &Recipient<'_>) -> Value {
    json!({
        "schema":SCHEMA, "network":NETWORK, "session_id":ctx.session,
        "funding_txid":ctx.funding_txid, "funding_vout":ctx.funding_vout, "payout_txid":ctx.payout_txid,
        "lnd_pubkey":recipient.lnd, "payment_hash":recipient.hash,
        "amount_sat":recipient.sat,
        "valid_from":ctx.valid_from, "valid_until":ctx.valid_until
    })
}
fn tags(ctx: &Context<'_>) -> Value {
    json!([
        ["t", SCHEMA],
        ["session", ctx.session],
        ["action", ACTION],
        ["payout", ctx.payout_txid]
    ])
}

/// Verify a COMPLETE batch of synthetic signed authorizations against a
/// separately supplied, trusted local context. Never import that context from
/// the untrusted signed-envelope source. The expected invoice hashes and LND
/// identities must be obtained independently of the signed events.
///
/// Cross-run replay detection requires the caller to durably preserve and pass
/// previous session IDs, event IDs, invoice hashes, payout IDs and funding
/// outpoints. This pure function
/// verifies the supplied history but cannot guarantee its completeness,
/// atomicity, or persistence. It is not a payment authorization engine.
pub fn verify_reward_bindings(context_input: &str, events_input: &str) -> Result<Value> {
    let context = parse(context_input)?;
    let events = parse(events_input)?;
    shape(
        &context,
        &[
            "schema",
            "network",
            "session_id",
            "funding_txid",
            "funding_vout",
            "payout_txid",
            "valid_from",
            "valid_until",
            "observed_at",
            "recipients",
            "used_session_ids",
            "used_event_ids",
            "used_payment_hashes",
            "used_payout_txids",
            "used_funding_outpoints",
        ],
    )?;
    ensure(
        context["schema"] == SCHEMA && context["network"] == NETWORK,
        "context domain",
    )?;
    let ctx = Context {
        session: id(&context["session_id"])?,
        funding_txid: id(&context["funding_txid"])?,
        funding_vout: u32::try_from(number(&context["funding_vout"])?)
            .map_err(|_| "funding vout")?,
        payout_txid: id(&context["payout_txid"])?,
        valid_from: number(&context["valid_from"])?,
        valid_until: number(&context["valid_until"])?,
        observed_at: number(&context["observed_at"])?,
    };
    ensure(ctx.funding_txid != ctx.payout_txid, "transaction binding")?;
    ensure(
        ctx.valid_from > 0
            && ctx.valid_from < ctx.valid_until
            && (ctx.valid_from..=ctx.valid_until).contains(&ctx.observed_at),
        "time window",
    )?;
    let used_sessions = history(&context["used_session_ids"])?;
    let used_events = history(&context["used_event_ids"])?;
    let used_hashes = history(&context["used_payment_hashes"])?;
    let used_payouts = history(&context["used_payout_txids"])?;
    let used_outpoints = outpoint_history(&context["used_funding_outpoints"])?;
    ensure(!used_sessions.contains(ctx.session), "session replay")?;
    ensure(!used_payouts.contains(ctx.payout_txid), "payout replay")?;
    ensure(
        !used_outpoints.contains(&format!("{}:{}", ctx.funding_txid, ctx.funding_vout)),
        "funding outpoint replay",
    )?;

    let mut expected = BTreeMap::new();
    let mut all_keys = BTreeSet::new();
    let mut hashes = BTreeSet::new();
    let mut total = 0_u64;
    let recipients = array(&context["recipients"], MAX_RECIPIENTS)?;
    ensure(!recipients.is_empty(), "empty recipient plan")?;
    for r in recipients {
        shape(
            r,
            &["juror_pubkey", "lnd_pubkey", "payment_hash", "amount_sat"],
        )?;
        let juror = nostr_key(&r["juror_pubkey"])?;
        let lnd = lnd_key(&r["lnd_pubkey"])?;
        // Distinct key material across both purposes is required in this
        // synthetic independent-recipient experiment. x-only comparison also
        // rejects two opposite-parity encodings of the same x coordinate.
        ensure(
            all_keys.insert(juror) && all_keys.insert(lnd.x_only_public_key().0),
            "reused identity key",
        )?;
        let hash = id(&r["payment_hash"])?;
        ensure(
            hashes.insert(hash) && !used_hashes.contains(hash),
            "invoice replay or duplicate",
        )?;
        let sat = number(&r["amount_sat"])?;
        ensure((1..=MAX_REWARD_SAT).contains(&sat), "amount range")?;
        total = total.checked_add(sat).ok_or("amount overflow")?;
        ensure(total <= MAX_REWARD_SAT, "batch budget")?;
        expected.insert(
            juror,
            Recipient {
                lnd: string(&r["lnd_pubkey"])?,
                hash,
                sat,
            },
        );
    }

    let events = array(&events, MAX_RECIPIENTS)?;
    ensure(events.len() == expected.len(), "incomplete event batch")?;
    let mut seen_jurors = BTreeSet::new();
    let mut seen_events = BTreeSet::new();
    // Deterministic output order, irrespective of arrival order.
    let mut authorizations = BTreeMap::new();
    let secp = Secp256k1::verification_only();
    for event in events {
        shape(
            event,
            &[
                "pubkey",
                "created_at",
                "kind",
                "tags",
                "content",
                "id",
                "sig",
            ],
        )?;
        let juror = nostr_key(&event["pubkey"])?;
        let recipient = expected.get(&juror).ok_or("unexpected signer")?;
        ensure(seen_jurors.insert(juror), "duplicate signer")?;
        ensure(
            number(&event["kind"])? == KIND && event["tags"] == tags(&ctx),
            "event domain",
        )?;
        let time = number(&event["created_at"])?;
        ensure(
            (ctx.valid_from..=ctx.observed_at).contains(&time),
            "event time",
        )?;
        ensure(
            string(&event["content"])? == canonical(&payload(&ctx, recipient))?,
            "signed payload",
        )?;
        let event_id = id(&event["id"])?;
        let calculated = digest(&json!([
            0,
            event["pubkey"],
            time,
            KIND,
            event["tags"],
            event["content"]
        ]))?;
        ensure(event_id == calculated.to_string(), "event id")?;
        ensure(
            seen_events.insert(event_id) && !used_events.contains(event_id),
            "event replay",
        )?;
        let signature = hex(&event["sig"], 128)?
            .parse::<Signature>()
            .map_err(|_| "signature encoding")?;
        secp.verify_schnorr(
            &signature,
            &Message::from_digest(calculated.to_byte_array()),
            &juror,
        )
        .map_err(|_| "invalid signature")?;
        authorizations.insert(
            juror,
            json!({
                "event_id":event_id, "juror_pubkey":event["pubkey"],
                "lnd_pubkey":recipient.lnd, "payment_hash":recipient.hash,
                "amount_sat":recipient.sat
            }),
        );
    }

    Ok(json!({
        "schema":SCHEMA,
        "status":"PASS_SYNTHETIC_REWARD_BINDINGS",
        "network":NETWORK,
        "session_id":ctx.session,
        "funding_txid":ctx.funding_txid,
        "funding_vout":ctx.funding_vout,
        "payout_txid":ctx.payout_txid,
        "recipient_count":authorizations.len(),
        "total_reward_sat":total,
        "authorizations":authorizations.into_values().collect::<Vec<_>>(),
        "funds_moved":false,
        "proves_lnd_key_possession":false,
        "proves_independent_humans":false,
        "proves_confirmed_settlement":false,
        "payment_authority":false,
        "limits":"Synthetic signatures and supplied replay history only; upstream context, invoice decoding, LND possession, chain settlement, durable atomic replay handling and actual payments are outside this verifier."
    }))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::expect_used)]
    use super::*;
    use bitcoin::secp256k1::{Keypair, SecretKey};

    fn test_key(n: u8) -> Keypair {
        Keypair::from_secret_key(&Secp256k1::new(), &SecretKey::from_slice(&[n; 32]).unwrap())
    }
    fn sign(event: &mut Value, secret: u8) {
        let secp = Secp256k1::new();
        let kp = test_key(secret);
        event["pubkey"] = json!(kp.x_only_public_key().0.to_string());
        let hash = digest(&json!([
            0,
            event["pubkey"],
            event["created_at"],
            event["kind"],
            event["tags"],
            event["content"]
        ]))
        .unwrap();
        event["id"] = json!(hash.to_string());
        event["sig"] = json!(
            secp.sign_schnorr_no_aux_rand(&Message::from_digest(hash.to_byte_array()), &kp)
                .to_string()
        );
    }
    fn fixture() -> (Value, Value) {
        let recipients: Vec<Value> = (1..=2)
            .map(|i| {
                json!({
                    "juror_pubkey":test_key(i).x_only_public_key().0.to_string(),
                    "lnd_pubkey":PublicKey::from_keypair(&test_key(i + 10)).to_string(),
                    "payment_hash":format!("{i:064x}"),
                    "amount_sat":10_000
                })
            })
            .collect();
        let ctx = json!({
            "schema":SCHEMA, "network":NETWORK, "session_id":"a".repeat(64),
            "funding_txid":"b".repeat(64), "funding_vout":0, "payout_txid":"c".repeat(64),
            "valid_from":100, "valid_until":200, "observed_at":160,
            "recipients":recipients, "used_session_ids":[], "used_event_ids":[], "used_payment_hashes":[],
            "used_payout_txids":[], "used_funding_outpoints":[]
        });
        let events = events_for(&ctx);
        (ctx, events)
    }
    fn events_for(ctx: &Value) -> Value {
        let mut events = Vec::new();
        for (i, r) in ctx["recipients"].as_array().unwrap().iter().enumerate() {
            let content = json!({
                "schema":SCHEMA, "network":NETWORK, "session_id":ctx["session_id"],
                "funding_txid":ctx["funding_txid"], "funding_vout":ctx["funding_vout"], "payout_txid":ctx["payout_txid"],
                "lnd_pubkey":r["lnd_pubkey"], "payment_hash":r["payment_hash"],
                "amount_sat":r["amount_sat"], "valid_from":ctx["valid_from"],
                "valid_until":ctx["valid_until"]
            });
            let mut e = json!({
                "pubkey":"", "created_at":150, "kind":KIND,
                "tags":[["t",SCHEMA],["session",ctx["session_id"]],["action",ACTION],["payout",ctx["payout_txid"]]],
                "content":canonical(&content).unwrap(), "id":"", "sig":""
            });
            sign(&mut e, (i + 1) as u8);
            events.push(e);
        }
        json!(events)
    }
    fn verify(ctx: &Value, events: &Value) -> Result<Value> {
        verify_reward_bindings(&canonical(ctx).unwrap(), &canonical(events).unwrap())
    }

    #[test]
    fn new_session_and_invoices_cannot_reauthorize_a_consumed_settlement() {
        let (mut ctx, _) = fixture();
        ctx["session_id"] = json!("d".repeat(64));
        ctx["recipients"][0]["payment_hash"] = json!("e".repeat(64));
        ctx["recipients"][1]["payment_hash"] = json!("f".repeat(64));
        let events = events_for(&ctx);
        // All signatures are fresh and match the new session and invoices.
        assert!(verify(&ctx, &events).is_ok());
        ctx["used_payout_txids"] = json!([ctx["payout_txid"]]);
        assert_eq!(verify(&ctx, &events), Err("payout replay"));
        ctx["used_payout_txids"] = json!([]);
        ctx["used_funding_outpoints"] =
            json!([format!("{}:0", ctx["funding_txid"].as_str().unwrap())]);
        assert_eq!(verify(&ctx, &events), Err("funding outpoint replay"));
        // A newly signed different payout cannot reset the original funding outpoint.
        ctx["payout_txid"] = json!("1".repeat(64));
        assert_eq!(
            verify(&ctx, &events_for(&ctx)),
            Err("funding outpoint replay")
        );
    }

    #[test]
    fn funding_vout_and_outpoint_history_encoding_are_strict() {
        let (ctx, original) = fixture();
        for v in [json!(-1), json!(1.5), json!(4_294_967_296_u64), json!("0")] {
            let mut c = ctx.clone();
            c["funding_vout"] = v;
            assert!(verify(&c, &original).is_err());
        }
        let mut c = ctx.clone();
        c["funding_vout"] = json!(u32::MAX);
        assert!(verify(&c, &events_for(&c)).is_ok());
        for v in ["-1", "00", "+0", "4294967296", "0:1", ""] {
            let mut c = ctx.clone();
            c["used_funding_outpoints"] = json!([format!("{}:{v}", "b".repeat(64))]);
            assert_eq!(verify(&c, &original), Err("outpoint encoding"));
        }
        let mut c = ctx.clone();
        let same = format!("{}:1", "b".repeat(64));
        c["used_funding_outpoints"] = json!([same, same]);
        assert_eq!(verify(&c, &original), Err("duplicate history"));
    }

    #[test]
    fn public_synthetic_examples_match_deterministic_generator() {
        let (ctx, events) = fixture();
        let example_context = include_str!("../tests/fixtures/reward-binding-context.json");
        let example_events = include_str!("../tests/fixtures/reward-binding-events.json");
        assert_eq!(example_context, canonical(&ctx).unwrap());
        assert_eq!(example_events, canonical(&events).unwrap());
        assert_eq!(
            verify_reward_bindings(example_context, example_events).unwrap()["recipient_count"],
            2
        );
    }

    #[test]
    fn complete_valid_batch_and_reordering() {
        let (ctx, mut events) = fixture();
        let result = verify(&ctx, &events).unwrap();
        assert_eq!(result["status"], "PASS_SYNTHETIC_REWARD_BINDINGS");
        assert_eq!(result["recipient_count"], 2);
        assert_eq!(result["total_reward_sat"], 20_000);
        assert_eq!(result["payment_authority"], false);
        assert_eq!(result["proves_lnd_key_possession"], false);
        assert_eq!(result["funds_moved"], false);
        events.as_array_mut().unwrap().reverse();
        assert_eq!(verify(&ctx, &events).unwrap(), result);
    }

    #[test]
    fn freshly_signed_substitution_is_rejected_against_external_context() {
        let (ctx, original) = fixture();
        for (k, v) in [
            ("payment_hash", json!("d".repeat(64))),
            (
                "lnd_pubkey",
                json!(PublicKey::from_keypair(&test_key(20)).to_string()),
            ),
            ("amount_sat", json!(11_000)),
            ("session_id", json!("d".repeat(64))),
            ("funding_txid", json!("e".repeat(64))),
            ("funding_vout", json!(1)),
            ("payout_txid", json!("f".repeat(64))),
            ("valid_until", json!(201)),
            ("network", json!("mainnet")),
        ] {
            let mut events = original.clone();
            let mut content = parse(events[0]["content"].as_str().unwrap()).unwrap();
            content[k] = v;
            events[0]["content"] = json!(canonical(&content).unwrap());
            sign(&mut events[0], 1); // Cryptographically correct, wrong context.
            assert_eq!(verify(&ctx, &events), Err("signed payload"), "{k}");
        }
        let mut events = original.clone();
        sign(&mut events[0], 7);
        assert_eq!(verify(&ctx, &events), Err("unexpected signer"));
        let mut wrong_ctx = ctx.clone();
        wrong_ctx["recipients"][0]["amount_sat"] = json!(11_000);
        assert_eq!(verify(&wrong_ctx, &original), Err("signed payload"));
    }

    #[test]
    fn invalid_signature_id_and_domain() {
        let (ctx, original) = fixture();
        let mut e = original.clone();
        e[0]["sig"] = json!("01".repeat(64));
        assert_eq!(verify(&ctx, &e), Err("invalid signature"));
        let mut e = original.clone();
        e[0]["id"] = json!("a".repeat(64));
        assert_eq!(verify(&ctx, &e), Err("event id"));
        let mut e = original.clone();
        e[0]["kind"] = json!(20089);
        sign(&mut e[0], 1);
        assert_eq!(verify(&ctx, &e), Err("event domain"));
        let mut e = original.clone();
        e[0]["tags"][2][1] = json!("VOTE");
        sign(&mut e[0], 1);
        assert_eq!(verify(&ctx, &e), Err("event domain"));
        let mut e = original.clone();
        e[0]["sig"] = json!(e[0]["sig"].as_str().unwrap().to_uppercase());
        assert_eq!(verify(&ctx, &e), Err("hex encoding"));
    }

    #[test]
    fn replay_history_and_duplicate_batch_are_rejected() {
        let (ctx, original) = fixture();
        let mut c = ctx.clone();
        c["used_session_ids"] = json!([ctx["session_id"]]);
        assert_eq!(verify(&c, &original), Err("session replay"));
        let mut c = ctx.clone();
        c["used_event_ids"] = json!([original[0]["id"]]);
        assert_eq!(verify(&c, &original), Err("event replay"));
        let mut c = ctx.clone();
        c["used_payment_hashes"] = json!([ctx["recipients"][0]["payment_hash"]]);
        assert_eq!(verify(&c, &original), Err("invoice replay or duplicate"));
        let mut e = original.clone();
        e[1] = e[0].clone();
        assert_eq!(verify(&ctx, &e), Err("duplicate signer"));
        assert_eq!(
            verify(&ctx, &json!([original[0]])),
            Err("incomplete event batch")
        );
        let mut c = ctx.clone();
        c["recipients"][1]["payment_hash"] = c["recipients"][0]["payment_hash"].clone();
        assert_eq!(verify(&c, &original), Err("invoice replay or duplicate"));
    }

    #[test]
    fn key_material_must_be_distinct_and_valid() {
        let (ctx, original) = fixture();
        for field in ["juror_pubkey", "lnd_pubkey"] {
            let mut c = ctx.clone();
            c["recipients"][1][field] = c["recipients"][0][field].clone();
            assert_eq!(verify(&c, &original), Err("reused identity key"));
        }
        let mut c = ctx.clone();
        c["recipients"][0]["lnd_pubkey"] = json!(PublicKey::from_keypair(&test_key(1)).to_string());
        assert_eq!(verify(&c, &original), Err("reused identity key"));
        let mut c = ctx.clone();
        c["recipients"][0]["lnd_pubkey"] = json!("ff".repeat(33));
        assert_eq!(verify(&c, &original), Err("compressed LND key"));
        let mut c = ctx.clone();
        c["recipients"][0]["juror_pubkey"] = json!("ff".repeat(32));
        assert_eq!(verify(&c, &original), Err("Nostr key"));
    }

    #[test]
    fn canonical_input_and_shape_cannot_be_ambiguous() {
        let (ctx, events) = fixture();
        let c = canonical(&ctx).unwrap();
        let e = canonical(&events).unwrap();
        let dup = format!("{{\"network\":\"OFFLINE_SYNTHETIC\",{}", &c[1..]);
        assert_eq!(verify_reward_bindings(&dup, &e), Err("noncanonical JSON"));
        assert_eq!(
            verify_reward_bindings(&c, &format!("{e}\n")),
            Err("noncanonical JSON")
        );
        assert_eq!(
            verify_reward_bindings(&" ".repeat(MAX_BINDING_BYTES + 1), &e),
            Err("input limit")
        );
        let mut malformed = events.clone();
        malformed[0]["extra"] = json!(true);
        assert_eq!(verify(&ctx, &malformed), Err("object shape"));
        let mut malformed = events.clone();
        let body = malformed[0]["content"].as_str().unwrap();
        malformed[0]["content"] = json!(format!("{{\"amount_sat\":10000,{}", &body[1..]));
        sign(&mut malformed[0], 1);
        assert_eq!(verify(&ctx, &malformed), Err("signed payload"));
    }

    #[test]
    fn time_range_integer_and_total_budget_guards() {
        let (ctx, original) = fixture();
        let mut c = ctx.clone();
        c["observed_at"] = json!(201);
        assert_eq!(verify(&c, &original), Err("time window"));
        let mut e = original.clone();
        e[0]["created_at"] = json!(161); // Future relative to observation.
        sign(&mut e[0], 1);
        assert_eq!(verify(&ctx, &e), Err("event time"));
        for amount in [json!(0), json!(-1), json!(1.5), json!(100_001)] {
            let mut c = ctx.clone();
            c["recipients"][0]["amount_sat"] = amount;
            assert!(verify(&c, &original).is_err());
        }
        let mut c = ctx.clone();
        c["recipients"][0]["amount_sat"] = json!(100_000);
        assert_eq!(verify(&c, &original), Err("batch budget"));
        let mut c = ctx.clone();
        c["funding_txid"] = c["payout_txid"].clone();
        assert_eq!(verify(&c, &original), Err("transaction binding"));
    }
}
