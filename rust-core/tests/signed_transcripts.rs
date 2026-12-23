#![allow(clippy::unwrap_used, clippy::expect_used)]
use bitcoin::hashes::{Hash, sha256};
use bitcoin::secp256k1::{Message, Secp256k1, XOnlyPublicKey, schnorr::Signature};
use satsisfactory_core::signed::verify_synthetic_report;
use serde_json::{Value, json};

const SELLER: &str = include_str!("fixtures/synthetic-seller.json");
const EQUIVOCATION: &str = include_str!("fixtures/synthetic-equivocation.json");

#[test]
fn official_bip340_public_vectors() {
    // Official BIP340 public test vectors, 32-byte message subset.
    // No secret keys are included or used here.
    let secp = Secp256k1::verification_only();
    let mut count = 0;
    for line in include_str!("fixtures/bip340-public-32.tsv").lines() {
        let v: Vec<&str> = line.split('\t').collect();
        assert_eq!(v.len(), 5);
        let valid = (|| {
            let pk = v[1].parse::<XOnlyPublicKey>().ok()?;
            let msg = v[2].parse::<sha256::Hash>().ok()?.to_byte_array();
            let sig = v[3].parse::<Signature>().ok()?;
            secp.verify_schnorr(&sig, &Message::from_digest(msg), &pk)
                .ok()
        })()
        .is_some();
        assert_eq!(valid, v[4] == "TRUE", "BIP340 vector {}", v[0]);
        count += 1;
    }
    assert_eq!(count, 15);
}

#[test]
fn valid_signed_reports_without_python() {
    let a = verify_synthetic_report(SELLER).unwrap();
    assert_eq!(a["verdict"], "seller_100");
    assert_eq!(
        a["vote_counts"],
        json!({"seller_100":5,"buyer_100":2,"seller_70":0})
    );
    assert_eq!(a["total_compensation_sat_modelled"], 70_000);
    let b = verify_synthetic_report(EQUIVOCATION).unwrap();
    assert_eq!(b["verdict"], Value::Null);
    assert_eq!(b["status"], "NO_QUORUM_TIMEOUT");
    assert_eq!(b["equivocator_keys"].as_array().unwrap().len(), 1);
    assert_eq!(b["total_compensation_sat_modelled"], 90_000);
    assert_eq!(a["funds_moved"], false);
    assert_eq!(b["funds_moved"], false);
}
#[test]
fn reject_tampered_signature_and_cross_case_replay() {
    let mut a: Value = serde_json::from_str(SELLER).unwrap();
    a["votes"][0]["event"]["sig"] = json!("00".repeat(64));
    assert!(verify_synthetic_report(&serde_json::to_string(&a).unwrap()).is_err());
    let mut a: Value = serde_json::from_str(SELLER).unwrap();
    let b: Value = serde_json::from_str(EQUIVOCATION).unwrap();
    a["votes"][0] = b["votes"][0].clone();
    assert!(verify_synthetic_report(&serde_json::to_string(&a).unwrap()).is_err());
}
#[test]
fn reject_ambiguous_json_and_wrong_claims() {
    let duplicate = format!("{{\"network\":\"OFFLINE_SYNTHETIC\",{}", &SELLER[1..]);
    assert!(verify_synthetic_report(&duplicate).is_err());
    let mut a: Value = serde_json::from_str(SELLER).unwrap();
    a["result"]["funds_moved"] = json!(true);
    assert!(verify_synthetic_report(&serde_json::to_string(&a).unwrap()).is_err());
}
