//! Artificial summary and receipt data, not a network or consensus proof.
use bitcoin::secp256k1::{PublicKey, Secp256k1, SecretKey};
use satsisfactory_core::run_report::verify;
use serde_json::{Value, json};

fn hash(n: u64) -> String {
    format!("{n:064x}")
}
fn pk(n: u8) -> String {
    let mut secret = [0u8; 32];
    secret[31] = n;
    let sec = SecretKey::from_slice(&secret).unwrap_or_else(|_| panic!("fixed test key"));
    PublicKey::from_secret_key(&Secp256k1::new(), &sec).to_string()
}
fn hashes() -> Value {
    let mut m = serde_json::Map::new();
    for (i, key) in [
        "scripts/rust_regtest.py",
        "scripts/escrow_v2.py",
        "scripts/jury_v2.py",
        "scripts/lab.py",
        "scripts/rewards_v2.py",
        "scripts/run_rust_parity.py",
        "compose.yaml",
        "Run-SatsIsfactory-Rust-Regtest.cmd",
        "rust-core/Cargo.toml",
        "rust-core/Cargo.lock",
        "rust-core/src/lib.rs",
        "rust-core/src/main.rs",
        "rust-core/src/settlement.rs",
        "rust-core/src/signed.rs",
    ]
    .iter()
    .enumerate()
    {
        m.insert((*key).to_owned(), json!(hash(1000 + i as u64)));
    }
    Value::Object(m)
}
fn channel(peer: &str, point: &str, l: u64, r: u64) -> Value {
    json!({"active":true,"remote_pubkey":peer,"channel_point":point,"capacity":"200000","local_balance":l.to_string(),"remote_balance":r.to_string(),"pending_htlcs":[],"unsettled_balance":"0"})
}
fn nodes(a: u64, b: u64, c: u64, d: u64) -> Value {
    let point1 = format!("{}:0", hash(90));
    let point2 = format!("{}:1", hash(91));
    json!({"buyer":[channel(&pk(2),&point1,a,b)],"router":[channel(&pk(1),&point1,b,a),channel(&pk(3),&point2,c,d)],"seller":[channel(&pk(2),&point2,d,c)],"adversary":[]})
}
fn calls() -> Value {
    json!({"regtest-fixture":60,"script":1,"verify-synthetic-links":1,"digest":5,"sign":40,"wire":10,"tx":5})
}
fn check(allowed: bool, txid: String) -> Value {
    json!({"allowed":allowed,"expected":allowed,"result":"PASS","reject_reason":if allowed {Value::Null}else{json!("script rejected")},"vsize":if allowed {json!(300)} else {Value::Null},"txid":txid})
}
fn fixture() -> (Value, Value) {
    let scenarios = [
        "cooperative",
        "seller-win",
        "buyer-win",
        "partial",
        "no-quorum",
        "receipt-only",
        "timeout",
    ];
    let mut cases = Vec::new();
    for n in [7, 10] {
        for sc in scenarios {
            cases.push(json!({"name":format!("offline-{n}-{sc}"),"status":"OFFLINE_SIGNATURES_ONLY","rust_calls":calls(),"negative_key_link_checks":5}));
        }
    }
    let mut f = 0;
    for (n, scs) in [
        (7, scenarios.as_slice()),
        (10, ["seller-win", "no-quorum"].as_slice()),
    ] {
        for sc in scs {
            f += 1;
            let payout = hash(100 + f);
            let mut m = serde_json::Map::new();
            for marker in [
                "preauthorized_outcomes_signatures",
                "core_recovery_decoder",
                "native_witness_funding",
            ] {
                m.insert(marker.into(), json!("PASS"));
            }
            let seller = if ["cooperative", "seller-win"].contains(sc) {
                payout.clone()
            } else {
                hash(500 + f)
            };
            let buyer = if *sc == "buyer-win" {
                payout.clone()
            } else {
                hash(600 + f)
            };
            let partial = if *sc == "partial" {
                payout.clone()
            } else {
                hash(700 + f)
            };
            let recovery = if ["no-quorum", "receipt-only", "timeout"].contains(sc) {
                payout.clone()
            } else {
                hash(800 + f)
            };
            for key in [
                "one_cooperative_signer",
                "cross_branch_replay",
                "jury_insufficient_quorum",
            ] {
                m.insert(key.into(), check(false, seller.clone()));
            }
            m.insert("jury_redirected_output".into(), check(false, hash(999)));
            m.insert(
                "recovery_before_delay".into(),
                check(false, recovery.clone()),
            );
            for (key, tx) in [
                ("jury_seller", seller),
                ("jury_buyer", buyer),
                ("jury_partial", partial),
                ("chosen_settlement_preflight", payout.clone()),
            ] {
                m.insert(key.into(), check(true, tx));
            }
            if *sc == "cooperative" {
                m.insert(
                    "two_cooperative_signers_after_acceptance".into(),
                    check(true, payout.clone()),
                );
            } else if ["no-quorum", "receipt-only", "timeout"].contains(sc) {
                m.insert("recovery_after_delay".into(), check(true, recovery));
            }
            cases.push(json!({"name":format!("regtest-{n}-{sc}"),"status":"CONFIRMED","funding_txid":hash(f),"payout_txid":payout,"payout_confirmations":1,"rust_calls":calls(),"core_checks":m}));
        }
    }
    cases
        .push(json!({"name":"rewards","status":"PASS_REGTEST_FIXTURE_PAYMENTS","payment_count":7}));
    let planned: Vec<_> = (1..=7)
        .map(|i| json!({"test_pubkey":hash(200+i),"amount_sat":10000}))
        .collect();
    let pay:Vec<_>=(1..=7).map(|i|json!({"synthetic_juror":hash(200+i),"amount_sat":10000,"status":"PASS","sender_state":"SUCCEEDED","receiver_state":"SETTLED","fee_sat":"1","payment_hash":hash(300+i),"routes":[[pk(2),pk(3)]]})).collect();
    let s = json!({"network":"regtest","status":"PASS","regtest":"PASS","lightning":"PASS","stage":"complete","lock_retained":false,"real_funds":false,"rust_binary_sha256":hash(9999),"source_sha256":hashes(),"cases":cases,"counts":{"offline_cases_passed":14,"negative_key_link_checks":70,"confirmed_settlements":9,"core_rejections_verified":45,"core_acceptances_verified":41,"lightning_payments_confirmed":7}});
    let r = json!({"schema":"cypherlab-rewards-v2","mode":"regtest","network":"regtest","status":"PASS_REGTEST_FIXTURE_PAYMENTS","internal_network":true,"synthetic_only":true,"production_ready":false,"plan":{"binding":"FIXED_SYNTHETIC_NOSTR_ECDSA_PANEL_BOUND_TO_ESCROW_TEMPLATE","recipient_count":7,"total_reward_sat":70000,"max_total_sat":100000,"recipients":planned,"escrow_fixture_id":hash(400),"jury_fixture_id":hash(401)},"settlement":{"funding_txid":hash(2),"payout_txid":hash(102),"funding_vout":0,"payout_confirmations":39,"blockhash":hash(402)},"before_channels":nodes(116521,80008,116530,80000),"after_channels":nodes(46514,150015,46530,150000),"payments":pay});
    (s, r)
}
fn audit(s: &Value, r: &Value) -> Result<Value, &'static str> {
    verify(
        &serde_json::to_vec(s).unwrap_or_default(),
        &serde_json::to_vec(r).unwrap_or_default(),
    )
}
#[test]
fn full_consistency_audit() {
    let (s, r) = fixture();
    let v = audit(&s, &r).unwrap_or_else(|e| panic!("fixture rejected: {e}"));
    assert_eq!(v["status"], "CONSISTENT_REPORTS_ONLY");
    assert_eq!(v["reward_sat_reported"], 70000);
    assert_eq!(v["fee_sat_reported"], 7);
    assert_eq!(v["provenance_authenticated"], false);
    assert_eq!(v["live_chain_independently_queried"], false);
}
#[test]
fn incorrect_stage_or_network() {
    let (s, r) = fixture();
    for (key, v) in [
        ("network", json!("main")),
        ("status", json!("STOP_NO_RETRY")),
        ("regtest", json!("NOT_TESTED")),
        ("lightning", json!("NOT_TESTED")),
        ("lock_retained", json!(true)),
        ("stage", json!("lightning_setup")),
        ("real_funds", json!(true)),
    ] {
        let mut a = s.clone();
        a[key] = v;
        assert!(audit(&a, &r).is_err(), "{key}");
    }
}
#[test]
fn every_case_required_and_no_duplicate() {
    let (s, r) = fixture();
    for i in 0..24 {
        let mut a = s.clone();
        a["cases"]
            .as_array_mut()
            .unwrap_or_else(|| panic!("cases"))
            .remove(i);
        assert!(audit(&a, &r).is_err());
    }
    let mut a = s.clone();
    a["cases"][0] = a["cases"][1].clone();
    assert!(audit(&a, &r).is_err());
}
#[test]
fn forged_summary_counts_and_hashes() {
    let (s, r) = fixture();
    for key in [
        "offline_cases_passed",
        "negative_key_link_checks",
        "confirmed_settlements",
        "core_rejections_verified",
        "core_acceptances_verified",
        "lightning_payments_confirmed",
    ] {
        let mut a = s.clone();
        a["counts"][key] = json!(0);
        assert!(audit(&a, &r).is_err());
    }
    let mut a = s.clone();
    a["source_sha256"]["scripts/lab.py"] = json!("not hash");
    assert!(audit(&a, &r).is_err());
}
#[test]
fn tampered_core_evidence() {
    let (s, r) = fixture();
    for i in 14..23 {
        for key in [
            "one_cooperative_signer",
            "cross_branch_replay",
            "jury_redirected_output",
            "jury_insufficient_quorum",
            "recovery_before_delay",
        ] {
            let mut a = s.clone();
            a["cases"][i]["core_checks"][key]["allowed"] = json!(true);
            assert!(audit(&a, &r).is_err());
        }
        let mut a = s.clone();
        a["cases"][i]["payout_confirmations"] = json!(0);
        assert!(audit(&a, &r).is_err());
        let mut a = s.clone();
        a["cases"][i]["core_checks"]["chosen_settlement_preflight"]["txid"] = json!(hash(849));
        assert!(audit(&a, &r).is_err());
    }
    let mut a = s.clone();
    a["cases"][15]["funding_txid"] = a["cases"][14]["funding_txid"].clone();
    assert!(audit(&a, &r).is_err());
}
#[test]
fn tampered_payments_and_plan() {
    let (s, r) = fixture();
    for i in 0..7 {
        for (key, v) in [
            ("status", json!("IN_FLIGHT")),
            ("amount_sat", json!(10001)),
            ("sender_state", json!("FAILED")),
            ("receiver_state", json!("OPEN")),
            ("fee_sat", json!("101")),
            ("routes", json!([[pk(2), pk(1)]])),
            ("synthetic_juror", json!(hash(898))),
        ] {
            let mut b = r.clone();
            b["payments"][i][key] = v;
            assert!(audit(&s, &b).is_err(), "{key}");
        }
    }
    let mut b = r.clone();
    b["payments"][1]["payment_hash"] = b["payments"][0]["payment_hash"].clone();
    assert!(audit(&s, &b).is_err());
    let mut b = r.clone();
    b["settlement"]["payout_txid"] = json!(hash(101));
    assert!(audit(&s, &b).is_err());
    let mut b = r.clone();
    b["plan"]["total_reward_sat"] = json!(70001);
    assert!(audit(&s, &b).is_err());
}
#[test]
fn mismatched_topology_and_balance() {
    let (s, r) = fixture();
    let mut b = r.clone();
    b["after_channels"]["buyer"][0]["active"] = json!(false);
    assert!(audit(&s, &b).is_err());
    let mut b = r.clone();
    b["after_channels"]["buyer"][0]["local_balance"] = json!("46515");
    b["after_channels"]["router"][0]["remote_balance"] = json!("46515");
    assert!(audit(&s, &b).is_err());
    let mut b = r.clone();
    b["after_channels"]["seller"][0]["pending_htlcs"] = json!([{}]);
    assert!(audit(&s, &b).is_err());
    let mut b = r.clone();
    b["after_channels"]["seller"][0]["remote_pubkey"] = json!(pk(1));
    assert!(audit(&s, &b).is_err());
}
#[test]
fn reject_duplicate_members_and_excess_input() {
    let (s, r) = fixture();
    let raw = serde_json::to_string(&s).unwrap_or_default();
    let bad = raw.replacen(
        "\"status\":\"PASS\"",
        "\"status\":\"STOP\",\"status\":\"PASS\"",
        1,
    );
    assert_ne!(bad, raw);
    let rr = serde_json::to_vec(&r).unwrap_or_default();
    assert!(verify(bad.as_bytes(), &rr).is_err());
    let deep = raw.replacen("\"fee_sat\"", "\"ignored\"", 1);
    assert!(verify(&vec![b' '; 2 * 1024 * 1024 + 1], &rr).is_err());
    assert!(verify(b"{} trailing", &rr).is_err());
    assert!(!deep.is_empty());
}

#[test]
fn reject_wrong_scenario_even_if_chosen_matches_payout() {
    let (s, r) = fixture();
    let mut a = s.clone();
    let other = a["cases"][15]["core_checks"]["jury_buyer"]["txid"].clone();
    a["cases"][15]["payout_txid"] = other.clone();
    a["cases"][15]["core_checks"]["chosen_settlement_preflight"]["txid"] = other.clone();
    let mut b = r.clone();
    b["settlement"]["payout_txid"] = other;
    assert!(audit(&a, &b).is_err());
    let mut a = s.clone();
    a["cases"][18]["core_checks"]["recovery_before_delay"]["txid"] = json!(hash(7777));
    assert!(audit(&a, &r).is_err());
}

#[test]
fn exact_millisatoshi_fees_and_legacy_rounding() {
    let (s, r) = fixture();
    let mut b = r.clone();
    for i in 0..7 {
        b["payments"][i]["fee_msat"] = json!("1010");
    }
    b["after_channels"]["buyer"][0]["local_balance"] = json!("46513");
    b["after_channels"]["router"][0]["remote_balance"] = json!("46513");
    let report = audit(&s, &b).unwrap_or_else(|e| panic!("fixture rejected: {e}"));
    assert_eq!(report["fee_msat_reported"], 7070);
    assert_eq!(report["payer_delta_sat"], 70008);
    b["payments"][0]["fee_msat"] = json!("2010");
    assert!(audit(&s, &b).is_err());
    let mut b = r.clone();
    b["payments"][0]["fee_msat"] = json!("1000");
    assert!(audit(&s, &b).is_err());
    let out = audit(&s, &r).unwrap_or_else(|e| panic!("legacy fixture rejected: {e}"));
    assert!(out["fee_msat_reported"].is_null());
}
