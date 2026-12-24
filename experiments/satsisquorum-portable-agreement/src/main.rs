//! Offline fixture only. No wallet, relay, payment or production authority.
use nostr::{Event, EventBuilder, Keys, Kind, Tag};
use serde_json::{json, Value};
use std::{error::Error, fs, io::Read, path::Path};

mod handoff;

type Result<T> = std::result::Result<T, Box<dyn Error>>;
const DOMAIN: &str = "satsisfactory/portable-agreement/synthetic/v1";
const AMOUNT: u64 = 50_000_000;
const LIMIT: usize = 64 * 1024;

fn require(ok: bool, message: &str) -> Result<()> {
    if !ok {
        return Err(message.to_owned().into());
    }
    Ok(())
}
fn event(v: &Value) -> Result<Event> {
    let e: Event = serde_json::from_value(v.clone())?;
    e.verify()?;
    require(serde_json::to_value(&e)? == *v, "event schema")?;
    Ok(e)
}
fn listing(keys: &Keys) -> Result<Event> {
    let tags: Vec<Tag> = serde_json::from_value(json!([
        ["d", "fictional-widget"],
        ["title", "Fictional widget"],
        ["price", AMOUNT.to_string(), "SAT"],
        ["status", "active"]
    ]))?;
    Ok(EventBuilder::new(
        Kind::Custom(30402),
        "Synthetic one-time listing, not for sale",
    )
    .tags(tags)
    .sign_with_keys(keys)?)
}
fn signed(keys: &Keys, body: &Value) -> Result<Event> {
    Ok(EventBuilder::new(Kind::Custom(30078), body.to_string())
        .tag(Tag::identifier(DOMAIN))
        .sign_with_keys(keys)?)
}
fn terms(listing_id: &str, seller: &str, buyer: &str, from: &str, to: &str) -> Value {
    json!({
        "domain":DOMAIN,"case_id":"synthetic-case-001","listing_id":listing_id,
        "seller":seller,"buyer":buyer,"coordinator_from":from,"coordinator_to":to,"price_sats":AMOUNT,"currency":"SAT",
        "review_budget_sats":50_000,"fee_cap_sats":3_000,
        "buyer_bond_sats":100_000,"seller_bond_sats":100_000,
        "jurors":7,"threshold":5,"review_window_hours":24,
        "acceptance":"synthetic-evidence-only","recovery":"refer-no-quorum-no-spend",
        "valid_from_tick":10,"expires_tick":100,"funding_authorized":false
    })
}
fn fixture() -> Result<(Value, Value)> {
    let seller = Keys::generate();
    let buyer = Keys::generate();
    let from = Keys::generate();
    let to = Keys::generate();
    let sale = listing(&seller)?;
    let t = terms(
        &sale.id.to_hex(),
        &seller.public_key().to_hex(),
        &buyer.public_key().to_hex(),
        &from.public_key().to_hex(),
        &to.public_key().to_hex(),
    );
    // Each participant has the context independently of the untrusted exported bundle.
    let anchor = json!({"terms":t});
    let seller_acceptance = signed(&seller, &t)?;
    let buyer_acceptance = signed(&buyer, &t)?;
    let export = signed(
        &from,
        &export_body(&t, &seller_acceptance, &buyer_acceptance),
    )?;
    let mut bundle = json!({"listing":sale,"terms":t,"seller_acceptance":seller_acceptance,
        "buyer_acceptance":buyer_acceptance,"coordinator_export":export});
    // Verify export before the separate synthetic recipient key signs its acknowledgment.
    verify_export(&anchor, &bundle, 20)?;
    bundle["coordinator_import"] = serde_json::to_value(signed(&to, &import_body(&t, &export))?)?;
    Ok((anchor, bundle))
}
fn export_body(t: &Value, s: &Event, b: &Event) -> Value {
    json!({"domain":DOMAIN,"action":"export","terms":t,
        "seller_acceptance":s.id.to_hex(),"buyer_acceptance":b.id.to_hex()})
}
fn import_body(t: &Value, x: &Event) -> Value {
    json!({"domain":DOMAIN,"action":"acknowledge-import","terms":t,
        "export_id":x.id.to_hex(),"payment_authority":false})
}
fn check_signature(value: &Value, key: &str, body: &Value) -> Result<Event> {
    let e = event(value)?;
    let canonical = body.to_string();
    require(
        e.pubkey.to_hex() == key
            && e.kind == Kind::Custom(30078)
            && e.content == canonical
            && serde_json::to_value(&e)?["tags"] == json!([["d", DOMAIN]]),
        "signer, content or scope mismatch",
    )?;
    Ok(e)
}
fn verify_export(anchor: &Value, bundle: &Value, tick: u64) -> Result<Value> {
    let t = &anchor["terms"];
    require(
        anchor.as_object().is_some_and(|o| o.len() == 1),
        "anchor shape",
    )?;
    let b = bundle.as_object().ok_or("bundle object")?;
    require(
        (b.len() == 5 || (b.len() == 6 && b.contains_key("coordinator_import")))
            && b.contains_key("listing")
            && b.contains_key("terms")
            && b.contains_key("seller_acceptance")
            && b.contains_key("buyer_acceptance")
            && b.contains_key("coordinator_export"),
        "bundle shape",
    )?;
    let l = event(&bundle["listing"])?;
    let seller = t["seller"].as_str().ok_or("seller")?;
    let buyer = t["buyer"].as_str().ok_or("buyer")?;
    let from = t["coordinator_from"].as_str().ok_or("exporter")?;
    let to = t["coordinator_to"].as_str().ok_or("importer")?;
    let keys = std::collections::BTreeSet::from([seller, buyer, from, to]);
    require(keys.len() == 4, "distinct participants")?;
    require((10..100).contains(&tick), "logical expiry")?;
    require(seller == l.pubkey.to_hex(), "listing author")?;
    require(l.kind == Kind::Custom(30402), "active listing kind")?;
    let list = serde_json::to_value(&l)?;
    require(
        list["tags"]
            == json!([
                ["d", "fictional-widget"],
                ["title", "Fictional widget"],
                ["price", AMOUNT.to_string(), "SAT"],
                ["status", "active"]
            ]),
        "restricted listing profile",
    )?;
    // Only the exact fixture policy is supported; no silent defaults or coercions.
    let expected = terms(&l.id.to_hex(), seller, buyer, from, to);
    require(
        t == &expected && bundle["terms"] == expected,
        "exact trusted terms",
    )?;
    let sa = check_signature(&bundle["seller_acceptance"], seller, &expected)?;
    let ba = check_signature(&bundle["buyer_acceptance"], buyer, &expected)?;
    check_signature(
        &bundle["coordinator_export"],
        from,
        &export_body(&expected, &sa, &ba),
    )?;
    Ok(expected)
}
fn verify_at(anchor: &Value, bundle: &Value, tick: u64) -> Result<Value> {
    let expected = verify_export(anchor, bundle, tick)?;
    let export = event(&bundle["coordinator_export"])?;
    let to = expected["coordinator_to"].as_str().ok_or("importer")?;
    let ack = check_signature(
        &bundle["coordinator_import"],
        to,
        &import_body(&expected, &export),
    )?;
    Ok(
        json!({"status":"VERIFIED_SYNTHETIC_AGREEMENT","listing_id":expected["listing_id"],
        "export_event":export.id.to_hex(),"import_ack":ack.id.to_hex(),
        "terms":expected,"funds_moved":false,"live_relay":false,"payment_authority":false}),
    )
}
fn verify(anchor: &Value, bundle: &Value) -> Result<Value> {
    verify_at(anchor, bundle, 20)
}
fn read(path: &Path) -> Result<Value> {
    require(fs::metadata(path)?.len() <= LIMIT as u64, "file size")?;
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(LIMIT as u64 + 1)
        .read_to_end(&mut bytes)?;
    require(bytes.len() <= LIMIT, "file size")?;
    // Require canonical serialization of our own exports; duplicate keys and
    // ambiguous number representations cannot survive an exact round trip.
    let parsed: Value = serde_json::from_slice(&bytes)?;
    require(bytes == serde_json::to_vec(&parsed)?, "noncanonical export")?;
    Ok(parsed)
}
fn write(path: &Path, v: &Value) -> Result<()> {
    use std::io::Write;
    let mut f = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)?;
    f.write_all(&serde_json::to_vec(v)?)?;
    f.sync_all()?;
    Ok(())
}
fn run() -> Result<()> {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match args.as_slice() {
        [cmd, dir] if cmd == "export" => {
            let dir = Path::new(dir);
            fs::create_dir(dir)?;
            let (anchor, bundle) = fixture()?;
            let result = verify(&anchor, &bundle)?;
            write(&dir.join("anchor.json"), &anchor)?;
            write(&dir.join("bundle.json"), &bundle)?;
            println!("{}", serde_json::to_string_pretty(&result)?);
        }
        [cmd, anchor, bundle] if cmd == "verify" => {
            let result = verify(&read(Path::new(anchor))?, &read(Path::new(bundle))?)?;
            println!("{}", serde_json::to_string_pretty(&result)?);
        }
        [cmd, dir] if cmd == "handoff" => handoff::run(Path::new(dir))?,
        [cmd, dir] if cmd == "verify-handoff" => handoff::readback(Path::new(dir))?,
        [cmd, dir] if cmd == "handoff-evidence" => handoff::evidence::run(Path::new(dir))?,
        [cmd, dir] if cmd == "verify-evidence" => handoff::evidence::readback(Path::new(dir))?,
        [cmd, role, dir] if cmd == "--synthetic-worker" => {
            handoff::worker(role.to_str().ok_or("role")?,Path::new(dir))?
        }
        _ => return Err("usage: export NEW_DIRECTORY | verify ANCHOR_JSON BUNDLE_JSON | handoff NEW_DIRECTORY | verify-handoff DIRECTORY | handoff-evidence NEW_DIRECTORY | verify-evidence DIRECTORY".into()),
    }
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("STOP: {e}");
        std::process::exit(1);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_roundtrip() {
        let (a, b) = fixture().unwrap();
        assert!(verify(&a, &b).is_ok());
    }
    #[test]
    fn unrelated_anchor() {
        let (a, _) = fixture().unwrap();
        let (_, b) = fixture().unwrap();
        assert!(verify(&a, &b).is_err());
    }
    #[test]
    fn changed_terms() {
        let (a, mut b) = fixture().unwrap();
        b["terms"]["price_sats"] = json!(AMOUNT + 1);
        assert!(verify(&a, &b).is_err());
    }
    #[test]
    fn changed_evidence() {
        let (a, mut b) = fixture().unwrap();
        b["terms"]["acceptance"] = json!("unapproved");
        assert!(verify(&a, &b).is_err());
    }
    #[test]
    fn repeated_signer() {
        let (a, mut b) = fixture().unwrap();
        b["buyer_acceptance"] = b["seller_acceptance"].clone();
        assert!(verify(&a, &b).is_err());
    }
    #[test]
    fn missing_signature() {
        let (a, mut b) = fixture().unwrap();
        b.as_object_mut().unwrap().remove("buyer_acceptance");
        assert!(verify(&a, &b).is_err());
    }
    #[test]
    fn changed_listing() {
        let (a, mut b) = fixture().unwrap();
        b["listing"]["content"] = json!("changed");
        assert!(verify(&a, &b).is_err());
    }
    #[test]
    fn substituted_listing() {
        let (a, mut b) = fixture().unwrap();
        b["listing"] = fixture().unwrap().1["listing"].clone();
        assert!(verify(&a, &b).is_err());
    }
    #[test]
    fn modified_acceptance() {
        let (a, mut b) = fixture().unwrap();
        b["buyer_acceptance"]["content"] = json!("changed");
        assert!(verify(&a, &b).is_err());
    }
    #[test]
    fn extra_fields() {
        let (a, mut b) = fixture().unwrap();
        b["override"] = json!(true);
        assert!(verify(&a, &b).is_err());
    }
    #[test]
    fn rejected_funding() {
        let (mut a, mut b) = fixture().unwrap();
        a["terms"]["funding_authorized"] = json!(true);
        b["terms"]["funding_authorized"] = json!(true);
        assert!(verify(&a, &b).is_err());
    }
    #[test]
    fn expiry_boundary() {
        let (a, b) = fixture().unwrap();
        assert!(verify_at(&a, &b, 9).is_err());
        assert!(verify_at(&a, &b, 10).is_ok());
        assert!(verify_at(&a, &b, 99).is_ok());
        assert!(verify_at(&a, &b, 100).is_err());
    }
    #[test]
    fn wrong_coordinator() {
        let (a, mut b) = fixture().unwrap();
        b["coordinator_import"] = b["coordinator_export"].clone();
        assert!(verify(&a, &b).is_err());
    }
    #[test]
    fn missing_export() {
        let (a, mut b) = fixture().unwrap();
        b.as_object_mut().unwrap().remove("coordinator_export");
        assert!(verify(&a, &b).is_err());
    }
    #[test]
    fn missing_import() {
        let (a, mut b) = fixture().unwrap();
        b.as_object_mut().unwrap().remove("coordinator_import");
        assert!(verify(&a, &b).is_err());
    }
    #[test]
    fn invalid_anchors() {
        let (mut a, b) = fixture().unwrap();
        a["terms"]["coordinator_to"] = a["terms"]["coordinator_from"].clone();
        assert!(verify(&a, &b).is_err());
    }

    #[test]
    fn same_seller_new_listing_version_is_not_agreed() {
        let seller = Keys::generate();
        let buyer = Keys::generate();
        let from = Keys::generate();
        let to = Keys::generate();
        let original = listing(&seller).unwrap();
        let t = terms(
            &original.id.to_hex(),
            &seller.public_key().to_hex(),
            &buyer.public_key().to_hex(),
            &from.public_key().to_hex(),
            &to.public_key().to_hex(),
        );
        let sa = signed(&seller, &t).unwrap();
        let ba = signed(&buyer, &t).unwrap();
        let x = signed(&from, &export_body(&t, &sa, &ba)).unwrap();
        let ack = signed(&to, &import_body(&t, &x)).unwrap();
        let replacement =
            EventBuilder::new(Kind::Custom(30402), "New version of the fictional listing")
                .tags(original.tags.iter().cloned())
                .sign_with_keys(&seller)
                .unwrap();
        assert_ne!(replacement.id, original.id);
        let a = json!({"terms":t});
        let mut b = json!({"listing":original,"terms":t,"seller_acceptance":sa,"buyer_acceptance":ba,
            "coordinator_export":x,"coordinator_import":ack});
        assert!(verify(&a, &b).is_ok());
        b["listing"] = serde_json::to_value(replacement).unwrap();
        assert!(verify(&a, &b).is_err());
    }
}
