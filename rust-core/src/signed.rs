//! Independent verification of the v2 *synthetic* jury transcript.
//! No network, private keys, consensus validation or settlement authority.
//! BIP340 and SHA256 are delegated to upstream rust-bitcoin/libsecp256k1.
use crate::{MAX_TIMESTAMP, Outcome, Panel, Sats, Shares, Tally};
use bitcoin::hashes::{Hash, sha256};
use bitcoin::secp256k1::{Message, Secp256k1, XOnlyPublicKey, schnorr::Signature};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

pub const MAX_REPORT_BYTES: usize = 2 * 1024 * 1024;
const MAX_RECORDS: usize = 1000;
const SCHEMA: &str = "cypherlab-jury-v2";
const KIND: u64 = 20089;
const OUTCOMES: [&str; 3] = ["seller_100", "buyer_100", "seller_70"];

type Result<T> = std::result::Result<T, &'static str>;

fn ensure(ok: bool, why: &'static str) -> Result<()> {
    if ok { Ok(()) } else { Err(why) }
}
fn canonical(v: &Value) -> Result<String> {
    serde_json::to_string(v).map_err(|_| "serialization")
}
fn digest(v: &Value) -> Result<sha256::Hash> {
    Ok(sha256::Hash::hash(canonical(v)?.as_bytes()))
}
fn hash(v: &Value) -> Result<String> {
    Ok(digest(v)?.to_string())
}
fn string(v: &Value) -> Result<&str> {
    v.as_str().ok_or("string")
}
fn number(v: &Value) -> Result<u64> {
    let n = v.as_u64().ok_or("integer")?;
    ensure(n <= MAX_TIMESTAMP, "integer range")?;
    Ok(n)
}
fn hex(v: &Value, n: usize) -> Result<&str> {
    let s = string(v)?;
    ensure(
        s.len() == n
            && s.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
        "hex encoding",
    )?;
    Ok(s)
}
fn key(v: &Value) -> Result<&str> {
    let s = hex(v, 64)?;
    s.parse::<XOnlyPublicKey>()
        .map_err(|_| "invalid public key")?;
    Ok(s)
}
fn array(v: &Value, max: usize) -> Result<&[Value]> {
    let a = v.as_array().ok_or("array")?;
    ensure(a.len() <= max, "array limit")?;
    Ok(a)
}
fn shape(v: &Value, fields: &[&str]) -> Result<()> {
    let m = v.as_object().ok_or("object")?;
    ensure(
        m.len() == fields.len() && fields.iter().all(|f| m.contains_key(*f)),
        "object shape",
    )
}
fn verify_event(
    e: &Value,
    signer: &str,
    order: &str,
    action: &str,
    payload: &Value,
    times: (u64, u64),
) -> Result<()> {
    shape(
        e,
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
    ensure(
        key(&e["pubkey"])? == signer && number(&e["kind"])? == KIND,
        "wrong signer or kind",
    )?;
    let timestamp = number(&e["created_at"])?;
    ensure((times.0..=times.1).contains(&timestamp), "event time")?;
    ensure(
        e["tags"] == json!([["t", SCHEMA], ["order", order], ["action", action]]),
        "event domain",
    )?;
    ensure(
        string(&e["content"])? == canonical(payload)?,
        "signed payload",
    )?;
    let id = digest(&json!([
        0,
        signer,
        timestamp,
        KIND,
        e["tags"],
        e["content"]
    ]))?;
    ensure(hex(&e["id"], 64)? == id.to_string(), "event id")?;
    let sig = hex(&e["sig"], 128)?
        .parse::<Signature>()
        .map_err(|_| "signature encoding")?;
    let pubkey = signer.parse::<XOnlyPublicKey>().map_err(|_| "public key")?;
    Secp256k1::verification_only()
        .verify_schnorr(&sig, &Message::from_digest(id.to_byte_array()), &pubkey)
        .map_err(|_| "invalid signature")
}
fn outcome(name: &str) -> Result<Outcome> {
    match name {
        "seller_100" => Ok(Outcome::Seller100),
        "buyer_100" => Ok(Outcome::Buyer100),
        "seller_70" => Ok(Outcome::Seller70),
        _ => Err("outcome"),
    }
}
fn shares(amount: Sats, o: Outcome) -> Result<Value> {
    let s = Shares::for_outcome(amount, o).map_err(|_| "payout")?;
    Ok(json!({"buyer_sat":s.buyer.get(),"seller_sat":s.seller.get()}))
}

pub fn verify_synthetic_report(input: &str) -> Result<Value> {
    ensure(input.len() <= MAX_REPORT_BYTES, "report limit")?;
    // Require canonical input at this offline interface; this rejects duplicate
    // JSON keys, trailing bytes, alternative escaping and whitespace ambiguity.
    let r: Value = serde_json::from_str(input).map_err(|_| "invalid JSON")?;
    ensure(canonical(&r)? == input, "noncanonical JSON")?;
    shape(
        &r,
        &[
            "network",
            "policy",
            "offers",
            "freeze",
            "seed",
            "checkins",
            "panel",
            "terms",
            "agreements",
            "evidence_snapshot",
            "votes",
            "finalized_at",
            "result",
            "limits",
        ],
    )?;
    ensure(
        r["network"] == "OFFLINE_SYNTHETIC",
        "synthetic reports only",
    )?;
    let p = &r["policy"];
    let order = hex(&p["order"], 64)?;
    let buyer = key(&p["buyer"])?;
    let seller = key(&p["seller"])?;
    let coordinator = key(&p["coordinator"])?;
    ensure(
        BTreeSet::from([buyer, seller, coordinator]).len() == 3,
        "participant keys",
    )?;
    let amount = Sats::new(number(&p["amount_sat"])?).map_err(|_| "amount")?;
    let panel = Panel::for_amount(amount).map_err(|_| "panel")?;
    let fee = Sats::new(number(&p["fee_per_completed_sat_modelled"])?).map_err(|_| "fee")?;
    let bond = number(&p["bond_sat_modelled"])?;
    ensure(fee <= amount && bond > 0, "fee or bond")?;
    let [
        pool_open,
        freeze_at,
        ready_deadline,
        vote_open,
        vote_deadline,
    ] = [
        number(&p["pool_open"])?,
        number(&p["freeze_at"])?,
        number(&p["ready_deadline"])?,
        number(&p["vote_open"])?,
        number(&p["vote_deadline"])?,
    ];
    ensure(
        pool_open < freeze_at
            && freeze_at < ready_deadline
            && ready_deadline < vote_open
            && vote_open < vote_deadline,
        "time windows",
    )?;
    let expected_policy = json!({
        "schema":SCHEMA,"order":order,"amount_sat":amount.get(),"buyer":buyer,"seller":seller,"coordinator":coordinator,
        "pool_open":pool_open,"freeze_at":freeze_at,"ready_deadline":ready_deadline,"vote_open":vote_open,"vote_deadline":vote_deadline,
        "quorum":panel.quorum(),"jury_size":panel.size(),"reserve_count":panel.reserves(),"fee_per_completed_sat_modelled":fee.get(),
        "bond_sat_modelled":bond,"outcomes":OUTCOMES,"penalty_policy":"evidence_only_no_automatic_slash",
        "funds_policy":"simulated_never_moves_funds","beacon_policy":"local_seed_not_distributed"
    });
    ensure(*p == expected_policy, "policy mismatch")?;
    let policy_hash = hash(p)?;
    let offer_payload = json!({"policy_hash":policy_hash,"availability_through":vote_deadline,"bond_sat_modelled":bond});
    let offers = array(&r["offers"], MAX_RECORDS)?;
    let mut candidates = BTreeSet::new();
    let mut offer_ids = Vec::new();
    for e in offers {
        let k = key(&e["pubkey"])?;
        ensure(
            ![buyer, seller, coordinator].contains(&k) && candidates.insert(k),
            "roster key",
        )?;
        verify_event(
            e,
            k,
            order,
            "AVAILABLE",
            &offer_payload,
            (pool_open, freeze_at - 1),
        )?;
        offer_ids.push(hex(&e["id"], 64)?);
    }
    let required = usize::from(panel.size() + panel.reserves());
    ensure(candidates.len() >= required, "standby pool")?;
    offer_ids.sort_unstable();
    let frozen = &r["freeze"];
    verify_event(
        frozen,
        coordinator,
        order,
        "FROZEN",
        &json!({"policy_hash":policy_hash,"offer_ids":offer_ids}),
        (freeze_at, freeze_at),
    )?;
    let freeze_id = hex(&frozen["id"], 64)?;
    let seed = hex(&r["seed"], 64)?;
    let mut ranking = Vec::new();
    for k in &candidates {
        ranking.push((hash(&json!([SCHEMA, freeze_id, seed, k]))?, *k));
    }
    ranking.sort_unstable();
    let invited: Vec<_> = ranking[..required].iter().map(|(_, k)| *k).collect();
    let mut ready = BTreeMap::new();
    let ready_payload = json!({"policy_hash":policy_hash,"freeze_id":freeze_id,"seed":seed});
    for record in array(&r["checkins"], required)? {
        shape(record, &["event", "observed_at"])?;
        let e = &record["event"];
        let k = key(&e["pubkey"])?;
        let t = number(&record["observed_at"])?;
        ensure(
            invited.contains(&k)
                && !ready.contains_key(k)
                && (freeze_at..ready_deadline).contains(&t),
            "invalid checkin",
        )?;
        verify_event(e, k, order, "READY", &ready_payload, (freeze_at, t))?;
        ready.insert(k, hex(&e["id"], 64)?);
    }
    let selected: Vec<_> = invited
        .iter()
        .copied()
        .filter(|k| ready.contains_key(k))
        .take(usize::from(panel.size()))
        .collect();
    ensure(
        selected.len() == usize::from(panel.size()),
        "incomplete panel",
    )?;
    let mut ready_ids: Vec<_> = ready.values().copied().collect();
    ready_ids.sort_unstable();
    let not_ready: Vec<_> = invited
        .iter()
        .copied()
        .filter(|k| !ready.contains_key(k))
        .collect();
    let expected_panel = json!({"freeze_id":freeze_id,"seed":seed,"invitees":invited,"checkin_ids":ready_ids,"selected":selected,"not_ready":not_ready});
    ensure(r["panel"] == expected_panel, "panel mismatch")?;
    let evidence = hex(&r["terms"]["evidence_hash"], 64)?;
    let outcomes = json!({"seller_100":shares(amount,Outcome::Seller100)?,"buyer_100":shares(amount,Outcome::Buyer100)?,"seller_70":shares(amount,Outcome::Seller70)?});
    let mut terms = json!({"schema":SCHEMA,"policy_hash":policy_hash,"order":order,"panel":expected_panel,"amount_sat":amount.get(),"quorum":panel.quorum(),"outcomes":outcomes});
    let prefund_hash = hash(&terms)?;
    terms["evidence_hash"] = json!(evidence);
    ensure(r["terms"] == terms, "contract mismatch")?;
    let case_hash = hash(&terms)?;
    let agreements = array(&r["agreements"], 2)?;
    ensure(agreements.len() == 2, "agreement count")?;
    let mut agreed = BTreeSet::new();
    for e in agreements {
        let k = key(&e["pubkey"])?;
        ensure(
            [buyer, seller].contains(&k) && agreed.insert(k),
            "agreement signer",
        )?;
        verify_event(
            e,
            k,
            order,
            "AGREED",
            &json!({"contract_hash":prefund_hash}),
            (ready_deadline, vote_open - 1),
        )?;
    }
    verify_event(
        &r["evidence_snapshot"],
        coordinator,
        order,
        "EVIDENCE_FROZEN",
        &json!({"contract_hash":prefund_hash,"evidence_hash":evidence,"case_hash":case_hash}),
        (vote_open, vote_open),
    )?;
    let mut tally = Tally::new(amount, fee, vote_open, vote_deadline).map_err(|_| "tally terms")?;
    let mut first: BTreeMap<&str, (&Value, &str)> = BTreeMap::new();
    let mut conflicting = BTreeSet::new();
    let mut seen_conflicts = BTreeSet::new();
    let mut proofs = Vec::new();
    for record in array(&r["votes"], MAX_RECORDS)? {
        shape(record, &["event", "observed_at"])?;
        let e = &record["event"];
        let k = key(&e["pubkey"])?;
        let pos = selected
            .iter()
            .position(|v| *v == k)
            .ok_or("unselected voter")?;
        let observed = number(&record["observed_at"])?;
        ensure(
            (vote_open..vote_deadline).contains(&observed),
            "vote window",
        )?;
        let data: Value =
            serde_json::from_str(string(&e["content"])?).map_err(|_| "vote content")?;
        let name = string(&data["outcome"])?;
        let o = outcome(name)?;
        verify_event(
            e,
            k,
            order,
            "VOTE",
            &json!({"contract_hash":case_hash,"evidence_hash":evidence,"outcome":name}),
            (vote_open, observed),
        )?;
        tally
            .submit_validated_fixture(
                u8::try_from(pos).map_err(|_| "slot")?,
                o,
                number(&e["created_at"])?,
                observed,
            )
            .map_err(|_| "tally vote")?;
        // Obtain the outcome string from the fixed enum table, not a temporary Value.
        let name = OUTCOMES[o.index()];
        if let Some((prev, previous_name)) = first.get(k) {
            if *previous_name != name {
                conflicting.insert(k);
                let mut ids = [hex(&prev["id"], 64)?, hex(&e["id"], 64)?];
                ids.sort_unstable();
                if seen_conflicts.insert(ids) {
                    proofs.push(json!({"first":prev,"second":e}));
                }
            }
        } else {
            first.insert(k, (e, name));
        }
    }
    let actual = tally
        .finalize(number(&r["finalized_at"])?)
        .map_err(|_| "finalization")?;
    let completed: BTreeSet<_> = first
        .keys()
        .copied()
        .filter(|k| !conflicting.contains(k))
        .collect();
    let missing: BTreeSet<_> = selected
        .iter()
        .copied()
        .filter(|k| !completed.contains(k) && !conflicting.contains(k))
        .collect();
    let compensation: BTreeMap<_, _> = selected
        .iter()
        .map(|k| (*k, if completed.contains(k) { fee.get() } else { 0 }))
        .collect();
    let returns: BTreeMap<_, _> = candidates.iter().map(|k| (*k, bond)).collect();
    let verdict = actual.verdict.map(|o| OUTCOMES[o.index()]);
    let result = json!({
        "status":if verdict.is_some(){"VERDICT"}else{"NO_QUORUM_TIMEOUT"},
        "verdict":verdict,"vote_counts":{"seller_100":actual.counts[0],"buyer_100":actual.counts[1],"seller_70":actual.counts[2]},
        "settlement_modelled":actual.verdict.map(|o|shares(amount,o)).transpose()?,
        "next_action":if verdict.is_some(){"VERIFY_SEPARATE_SETTLEMENT_PATH"}else{"NEGOTIATE_OR_PREAGREED_TIMEOUT_PATH"},
        "compensation_sat_modelled":compensation,"total_compensation_sat_modelled":actual.compensation.get(),
        "completed_jurors":completed,"not_completed":missing,"equivocator_keys":conflicting,
        "bond_returns_sat_modelled":returns,"slashed_sat":0,"equivocation_proofs":proofs,"funds_moved":false,"lightning_paid":false
    });
    ensure(r["result"] == result, "result mismatch")?;
    Ok(result)
}

/// Verify synthetic Nostr↔settlement dual-key proofs independently before
/// the fixed jury keys are put into the escrow witness script.
pub fn verify_synthetic_links(input: &str) -> Result<Value> {
    use bitcoin::secp256k1::{PublicKey, ecdsa::Signature as EcdsaSignature};
    ensure(input.len() <= MAX_REPORT_BYTES, "link report limit")?;
    let envelope: Value = serde_json::from_str(input).map_err(|_| "invalid JSON")?;
    ensure(canonical(&envelope)? == input, "noncanonical JSON")?;
    shape(&envelope, &["report", "links"])?;
    let report = &envelope["report"];
    let result = verify_synthetic_report(&canonical(report)?)?;
    let policy = &report["policy"];
    let panel = &report["panel"];
    let selected = array(&panel["selected"], 10)?;
    let links = array(&envelope["links"], 10)?;
    ensure(links.len() == selected.len(), "incomplete key links")?;
    let policy_hash = hash(policy)?;
    let panel_hash = hash(panel)?;
    let order = hex(&policy["order"], 64)?;
    let at = number(&policy["ready_deadline"])?;
    let mut keys = BTreeSet::new();
    let mut chain_keys = Vec::new();
    for (link, juror) in links.iter().zip(selected) {
        shape(link, &["event", "onchain_pub", "ecdsa_sig_hex"])?;
        let signer = key(juror)?;
        let chain = hex(&link["onchain_pub"], 66)?;
        ensure(
            chain.starts_with("02") || chain.starts_with("03"),
            "compressed chain key",
        )?;
        let chain_pub = chain
            .parse::<PublicKey>()
            .map_err(|_| "invalid chain key")?;
        let xonly = chain_pub.x_only_public_key().0.to_string();
        ensure(
            !selected.iter().any(|k| k == &xonly) && keys.insert(xonly),
            "duplicate or reused communication key",
        )?;
        let e = &link["event"];
        verify_event(
            e,
            signer,
            order,
            "KEY_LINK",
            &json!({"policy_hash":policy_hash,"panel_hash":panel_hash,"onchain_pub":chain}),
            (at, at),
        )?;
        let sig_hex = string(&link["ecdsa_sig_hex"])?;
        ensure(
            (16..=144).contains(&sig_hex.len())
                && sig_hex.len() % 2 == 0
                && sig_hex
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
            "ECDSA proof encoding",
        )?;
        let sig = sig_hex
            .parse::<EcdsaSignature>()
            .map_err(|_| "invalid ECDSA DER")?;
        let mut normalized = sig;
        normalized.normalize_s();
        ensure(normalized == sig, "high-S proof")?;
        let hash = hex(&e["id"], 64)?
            .parse::<sha256::Hash>()
            .map_err(|_| "event id")?;
        Secp256k1::verification_only()
            .verify_ecdsa(
                &Message::from_digest(hash.to_byte_array()),
                &sig,
                &chain_pub,
            )
            .map_err(|_| "ECDSA proof mismatch")?;
        chain_keys.push(chain);
    }
    Ok(json!({"chain_keys":chain_keys,"result":result}))
}
