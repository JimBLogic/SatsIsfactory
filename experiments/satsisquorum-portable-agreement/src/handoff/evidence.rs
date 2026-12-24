//! A3: small local fictional evidence derivative, NIP-44 v2 within a verified
//! signed event. No raw photos, videos, PII, public relays, payments or verdict.
use super::*;
use nostr::{nips::nip44, PublicKey};

const EVIDENCE_DOMAIN: &str = "satsisfactory/portable-evidence/synthetic/v1";
const PURPOSE: &str = "review-minimal-fictional-evidence";
const PROFILE: &str = "synthetic-receipt-and-opening-observation";
const PRIVATE_MARKER: &str = "FICTIONAL_PRIVATE_FIELD_NOT_DISCLOSED";
const MAX_CIPHER: usize = 8192;

fn scope(agreement: &Value, continuation_id: &str) -> Value {
    let t = &agreement["terms"];
    json!({"domain":EVIDENCE_DOMAIN,"case_id":t["case_id"],"listing_id":t["listing_id"],
        "export_id":agreement["export_event"],"import_ack":agreement["import_ack"],
        "continuation_id":continuation_id,"owner":t["buyer"],"recipient":t["coordinator_to"],
        "role":"replacement-coordinator","epoch":1,"purpose":PURPOSE,"profile":PROFILE,
        "valid_from_tick":20,"expires_tick":30,"payment_authority":false})
}
// The sender constructs the allowed derivative; it never includes a tracking
// number, actual image, name, address or the synthetic private marker.
fn derivative(s: &Value) -> Value {
    json!({"scope":s,"evidence":{"reference":"fictional-case-evidence-01",
        "receipt_observation":"fixture-only","opening_observation":"review-required",
        "physical_truth_proven":false}})
}
fn sign_event(key: &Keys, body: &Value) -> Result<Event> {
    Ok(EventBuilder::new(Kind::Custom(30078), body.to_string())
        .tag(Tag::identifier(EVIDENCE_DOMAIN))
        .sign_with_keys(key)?)
}
fn encrypt(key: &Keys, recipient: &PublicKey, value: &Value) -> Result<String> {
    Ok(nip44::encrypt(
        key.secret_key(),
        recipient,
        value.to_string(),
        nip44::Version::V2,
    )?)
}
fn make_grant(key: &Keys, s: &Value, cipher: &str) -> Result<Value> {
    Ok(serde_json::to_value(sign_event(
        key,
        &json!({"action":"grant-review","scope":s,"ciphertext":cipher}),
    )?)?)
}
fn validate_event(raw: &Value, signer: &str) -> Result<(Event, Value)> {
    let e = event(raw)?;
    require(
        e.pubkey.to_hex() == signer
            && e.kind == Kind::Custom(30078)
            && serde_json::to_value(&e)?["tags"] == json!([["d", EVIDENCE_DOMAIN]]),
        "evidence signer or domain mismatch",
    )?;
    let body: Value = serde_json::from_str(&e.content)?;
    let canonical = body.to_string();
    require(canonical == e.content, "noncanonical evidence event")?;
    Ok((e, body))
}
fn verify_grant(raw: &Value, s: &Value, tick: u64) -> Result<(Event, String)> {
    let owner = s["owner"].as_str().ok_or("owner")?;
    let (e, b) = validate_event(raw, owner)?;
    require((20..30).contains(&tick), "grant outside logical validity")?;
    let cipher = b["ciphertext"].as_str().ok_or("ciphertext")?;
    require(
        !cipher.is_empty() && cipher.len() <= MAX_CIPHER,
        "ciphertext size",
    )?;
    require(
        b == json!({"action":"grant-review","scope":s,"ciphertext":cipher}),
        "grant scope or action mismatch",
    )?;
    Ok((e, cipher.to_owned()))
}
fn open_grant(key: &Keys, raw: &Value, s: &Value, tick: u64) -> Result<Event> {
    // Signature and all scope fields are checked before any decryption.
    let (grant, cipher) = verify_grant(raw, s, tick)?;
    require(
        s["recipient"] == key.public_key().to_hex(),
        "wrong recipient key",
    )?;
    let plain = nip44::decrypt(key.secret_key(), &grant.pubkey, cipher)
        .map_err(|_| "encrypted evidence authentication failed")?;
    // Exact allowlisted canonical fixture. No plaintext in diagnostic strings.
    let expected = derivative(s).to_string();
    require(plain == expected, "unexpected evidence derivative")?;
    Ok(grant)
}
fn receipt_body(s: &Value, grant: &Event) -> Value {
    json!({"action":"acknowledge-minimal-evidence","scope":s,"grant_id":grant.id.to_hex(),
        "status":"RECEIVED_SYNTHETIC_EVIDENCE","verdict":null,"payment_authority":false})
}
fn verified_context(dir: &Path, anchor: &Value) -> Result<Value> {
    let imported = read(&dir.join("imported.json"))?;
    let agreement = verify_at(anchor, &imported, TICK)?;
    require(
        read(&dir.join("reservation.json"))?
            == json!({"export_id":agreement["export_event"],
        "recipient":agreement["terms"]["coordinator_to"]}),
        "agreement reservation mismatch",
    )?;
    let ack = event(&imported["coordinator_import"])?;
    let c = check_signature(
        &read(&dir.join("continuation.json"))?,
        agreement["terms"]["coordinator_to"]
            .as_str()
            .ok_or("recipient")?,
        &next_body(&agreement["terms"], &ack),
    )?;
    Ok(scope(&agreement, &c.id.to_hex()))
}
pub(super) fn receive(dir: &Path, key: &Keys, anchor: &Value, raw: &Value) -> Result<Value> {
    require(
        !dir.join("evidence-reservation.json").exists()
            && !dir.join("evidence-receipt.json").exists()
            && !dir.join("evidence-grant.json").exists(),
        "evidence already reserved or recorded; no retry",
    )?;
    let s = verified_context(dir, anchor)?;
    let grant = open_grant(key, raw, &s, TICK)?;
    write(
        &dir.join("evidence-reservation.json"),
        &json!({"grant_id":grant.id.to_hex(),"recipient":key.public_key().to_hex()}),
    )?;
    write(&dir.join("evidence-grant.json"), raw)?;
    let receipt = sign_event(key, &receipt_body(&s, &grant))?;
    write(
        &dir.join("evidence-receipt.json"),
        &serde_json::to_value(&receipt)?,
    )?;
    Ok(
        json!({"status":"RECEIVED_SYNTHETIC_EVIDENCE","receipt_id":receipt.id.to_hex(),"payment_authority":false}),
    )
}
fn public_evidence(dir: &Path) -> Result<Value> {
    let prior = public_readback(dir)?;
    let a = read(&dir.join("setup-anchor.json"))?;
    let s = verified_context(&dir.join("b"), &a)?;
    let (grant, _) = verify_grant(&read(&dir.join("b/evidence-grant.json"))?, &s, TICK)?;
    require(
        read(&dir.join("b/evidence-reservation.json"))?
            == json!({"grant_id":grant.id.to_hex(),"recipient":s["recipient"]}),
        "evidence reservation mismatch",
    )?;
    let (receipt, body) = validate_event(
        &read(&dir.join("b/evidence-receipt.json"))?,
        s["recipient"].as_str().ok_or("recipient")?,
    )?;
    require(
        body == receipt_body(&s, &grant),
        "signed receipt does not match scoped grant",
    )?;
    Ok(
        json!({"status":"VERIFIED_SYNTHETIC_EVIDENCE_RECEIPT","prior":prior,
       "grant_id":grant.id.to_hex(),"receipt_id":receipt.id.to_hex(),"scope":s,
       "readback_decrypts":false,"verdict":null,"payment_authority":false,"funds_moved":false}),
    )
}
pub(crate) fn readback(dir: &Path) -> Result<()> {
    println!("{}", serde_json::to_string_pretty(&public_evidence(dir)?)?);
    Ok(())
}
pub(crate) fn run(dir: &Path) -> Result<()> {
    fs::create_dir(dir)?;
    let mut a = Peer::start("A", &dir.join("a"))?;
    let mut b = Peer::start("B", &dir.join("b"))?;
    require(
        a.child.id() != b.child.id() && a.public != b.public,
        "distinct local workers",
    )?;
    let seller = Keys::generate();
    let buyer = Keys::generate();
    let l = listing(&seller)?;
    let t = terms(
        &l.id.to_hex(),
        &seller.public_key().to_hex(),
        &buyer.public_key().to_hex(),
        &a.public,
        &b.public,
    );
    let initial = json!({"listing":l,"terms":t,"seller_acceptance":signed(&seller,&t)?,"buyer_acceptance":signed(&buyer,&t)?});
    let anchor = json!({"terms":t});
    write(&dir.join("setup-anchor.json"), &anchor)?;
    expect(&b.call(&json!({"op":"pin","anchor":anchor}))?, "PINNED")?;
    let mut checks = Vec::new();
    negative(
        &mut b,
        json!({"op":"review-evidence","grant":null}),
        "evidence before import",
        &mut checks,
    )?;
    expect(
        &a.call(&json!({"op":"export","anchor":anchor,"bundle":initial}))?,
        "EXPORT_SYNCED",
    )?;
    let export = read(&dir.join("a/export.json"))?;
    verify_export(&anchor, &export, TICK)?;
    write(&dir.join("retained-export.json"), &export)?;
    let before = fs::read(dir.join("retained-export.json"))?;
    require(
        before == fs::read(dir.join("a/export.json"))?,
        "retention mismatch",
    )?;
    let a_exit = a.interrupt()?;
    fs::rename(dir.join("a"), dir.join("a-retired"))?;
    require(!dir.join("a").exists(), "A still at active path")?;
    expect(
        &b.call(&json!({"op":"import","bundle":export}))?,
        "IMPORTED",
    )?;
    negative(
        &mut b,
        json!({"op":"review-evidence","grant":null}),
        "evidence before review state",
        &mut checks,
    )?;
    expect(
        &b.call(&json!({"op":"continue"}))?,
        "AWAITING_SYNTHETIC_EVIDENCE",
    )?;
    let s = verified_context(&dir.join("b"), &anchor)?;
    let b_pub = PublicKey::from_hex(&b.public)?;
    let plain = derivative(&s);
    let approved_cipher = encrypt(&buyer, &b_pub, &plain)?;
    let grant = make_grant(&buyer, &s, &approved_cipher)?;
    require(
        nip44::decrypt(seller.secret_key(), &buyer.public_key(), &approved_cipher).is_err(),
        "unselected seller decrypted B ciphertext",
    )?;
    // Positive grant has the allowlisted derivative; private original stays
    // with the synthetic owner. For negative testing ONLY, encrypt the private
    // marker to the seller and present the wrong-recipient ciphertext to B.
    let private_cipher = encrypt(
        &buyer,
        &seller.public_key(),
        &json!({"private":PRIVATE_MARKER}),
    )?;
    let private_expected = json!({"private":PRIVATE_MARKER}).to_string();
    require(
        nip44::decrypt(seller.secret_key(), &buyer.public_key(), &private_cipher)?
            == private_expected,
        "private fixture decrypt",
    )?;
    let wrong_key_grant = make_grant(&buyer, &s, &private_cipher)?;
    negative(
        &mut b,
        json!({"op":"review-evidence","grant":wrong_key_grant}),
        "wrong encryption recipient",
        &mut checks,
    )?;
    let mut damaged = approved_cipher.clone();
    let replacement = if damaged.as_bytes()[40] == b'A' {
        "B"
    } else {
        "A"
    };
    damaged.replace_range(40..41, replacement);
    negative(
        &mut b,
        json!({"op":"review-evidence","grant":make_grant(&buyer,&s,&damaged)?}),
        "signed but damaged ciphertext",
        &mut checks,
    )?;
    negative(
        &mut b,
        json!({"op":"review-evidence","grant":make_grant(&buyer,&s,&approved_cipher[..40])?}),
        "truncated signed ciphertext",
        &mut checks,
    )?;
    let mut tampered = grant.clone();
    tampered["content"] = json!("changed");
    negative(
        &mut b,
        json!({"op":"review-evidence","grant":tampered}),
        "invalid grant signature",
        &mut checks,
    )?;
    for (field, val) in [
        ("export_id", json!("different-export")),
        ("case_id", json!("wrong-case")),
        ("recipient", json!(a.public)),
        ("purpose", json!("unrelated-purpose")),
        ("epoch", json!(0)),
        ("expires_tick", json!(19)),
        ("continuation_id", json!("wrong-state")),
    ] {
        let mut wrong = s.clone();
        wrong[field] = val;
        negative(
            &mut b,
            json!({"op":"review-evidence","grant":make_grant(&buyer,&wrong,&approved_cipher)?}),
            &format!("scope {field}"),
            &mut checks,
        )?;
    }
    negative(
        &mut b,
        json!({"op":"review-evidence","grant":make_grant(&seller,&s,&approved_cipher)?}),
        "wrong evidence owner",
        &mut checks,
    )?;
    // A compliant receiver rejects unexpected fields after decryption.
    // The test deliberately sends a fictional extra field; real exposure
    // must be prevented by sender-side minimisation, not a receiver filter.
    let mut excessive = plain.clone();
    excessive["extra"] = json!(PRIVATE_MARKER);
    let extra_cipher = encrypt(&buyer, &b_pub, &excessive)?;
    negative(
        &mut b,
        json!({"op":"review-evidence","grant":make_grant(&buyer,&s,&extra_cipher)?}),
        "overbroad derivative rejected",
        &mut checks,
    )?;
    require(
        !dir.join("b/evidence-reservation.json").exists()
            && !dir.join("b/evidence-grant.json").exists()
            && !dir.join("b/evidence-receipt.json").exists(),
        "negative test wrote evidence state",
    )?;
    let imported_before = fs::read(dir.join("b/imported.json"))?;
    let continuation_before = fs::read(dir.join("b/continuation.json"))?;
    expect(
        &b.call(&json!({"op":"review-evidence","grant":grant}))?,
        "RECEIVED_SYNTHETIC_EVIDENCE",
    )?;
    let receipt_before = fs::read(dir.join("b/evidence-receipt.json"))?;
    negative(
        &mut b,
        json!({"op":"review-evidence","grant":grant}),
        "duplicate evidence grant",
        &mut checks,
    )?;
    require(
        fs::read(dir.join("b/evidence-receipt.json"))? == receipt_before
            && fs::read(dir.join("b/imported.json"))? == imported_before
            && fs::read(dir.join("b/continuation.json"))? == continuation_before
            && fs::read(dir.join("retained-export.json"))? == before
            && fs::read(dir.join("a-retired/export.json"))? == before,
        "signed state changed",
    )?;
    let b_exit = b.interrupt()?;
    let public = public_evidence(dir)?;
    // Inspect only this fixture's stored files for the known synthetic marker;
    // no claim of general redaction, memory erasure or OS-level isolation.
    for file in [
        "b/evidence-grant.json",
        "b/evidence-reservation.json",
        "b/evidence-receipt.json",
        "b/imported.json",
        "b/continuation.json",
        "retained-export.json",
        "setup-anchor.json",
    ] {
        let data = fs::read_to_string(dir.join(file))?;
        require(!data.contains(PRIVATE_MARKER), "private marker persisted")?;
    }
    let report = json!({"status":"PASS_SYNTHETIC_SCOPED_EVIDENCE","a_interrupted_before_import":a_exit,
        "b_exited_after_receipt":b_exit,"retained_export_unchanged":true,"import_and_continuation_unchanged":true,
        "private_marker_absent_in_checked_files":true,"unselected_seller_decrypt_rejected":true,"successful_receipt_without_plaintext_return":true,
        "negative_grants_before_reservation":true,"checks":checks,"readback":public,
        "same_host_and_operator":true,"network":false,"funds_moved":false,"verdict":null});
    write(&dir.join("report.json"), &report)?;
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn logical_expiry_is_not_cryptographic_revocation() {
        let from = Keys::generate();
        let to = Keys::generate();
        let s = json!({"owner":from.public_key().to_hex(),"recipient":to.public_key().to_hex()});
        let c = encrypt(&from, &to.public_key(), &derivative(&s)).unwrap();
        let g = make_grant(&from, &s, &c).unwrap();
        assert!(open_grant(&to, &g, &s, 20).is_ok());
        assert!(open_grant(&to, &g, &s, 29).is_ok());
        assert!(open_grant(&to, &g, &s, 19).is_err());
        assert!(open_grant(&to, &g, &s, 30).is_err());
        // A recipient retaining the secret can still decrypt previous bytes.
        assert_eq!(
            nip44::decrypt(to.secret_key(), &from.public_key(), &c).unwrap(),
            derivative(&s).to_string()
        );
    }
}
