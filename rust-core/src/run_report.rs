//! Offline consistency audit of the exact Phase 3 full-run report format.
//! This does not query Core or LND, authenticate a report's provenance, or
//! authorize a payment. Never emit report values, hashes, keys or paths.
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::Read;
use std::path::Path;

const MAX_REPORT_BYTES: usize = 2 * 1024 * 1024;
const TEST_SCENARIOS: [&str; 7] = [
    "cooperative",
    "seller-win",
    "buyer-win",
    "partial",
    "no-quorum",
    "receipt-only",
    "timeout",
];
const NEGATIVE: [&str; 5] = [
    "one_cooperative_signer",
    "cross_branch_replay",
    "jury_redirected_output",
    "jury_insufficient_quorum",
    "recovery_before_delay",
];
const POSITIVE: [&str; 4] = [
    "jury_seller",
    "jury_buyer",
    "jury_partial",
    "chosen_settlement_preflight",
];
const MARKERS: [&str; 3] = [
    "preauthorized_outcomes_signatures",
    "core_recovery_decoder",
    "native_witness_funding",
];
const COUNTS: [(&str, u64); 6] = [
    ("offline_cases_passed", 14),
    ("negative_key_link_checks", 70),
    ("confirmed_settlements", 9),
    ("core_rejections_verified", 45),
    ("core_acceptances_verified", 41),
    ("lightning_payments_confirmed", 7),
];
type Result<T> = std::result::Result<T, &'static str>;

fn ensure(ok: bool, reason: &'static str) -> Result<()> {
    if ok { Ok(()) } else { Err(reason) }
}

fn parse(raw: &[u8]) -> Result<Value> {
    crate::json_guard::parse_unique(raw, MAX_REPORT_BYTES)
}
fn read(path: &Path) -> Result<Vec<u8>> {
    // Refuse device files, sockets and pipes before opening a local report.
    let meta = std::fs::metadata(path).map_err(|_| "report unavailable")?;
    ensure(
        meta.is_file() && meta.len() <= MAX_REPORT_BYTES as u64,
        "report must be a bounded regular file",
    )?;
    let file = File::open(path).map_err(|_| "report unavailable")?;
    let mut raw = Vec::new();
    file.take((MAX_REPORT_BYTES + 1) as u64)
        .read_to_end(&mut raw)
        .map_err(|_| "report read failed")?;
    ensure(raw.len() <= MAX_REPORT_BYTES, "report too large")?;
    Ok(raw)
}
fn hex(v: &Value, size: usize) -> Result<&str> {
    let s = v.as_str().ok_or("missing identifier")?;
    ensure(
        s.len() == size
            && s.bytes()
                .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c)),
        "invalid identifier",
    )?;
    Ok(s)
}
fn integer(v: &Value) -> Result<u64> {
    v.as_u64().ok_or("invalid integer")
}
fn rpc_integer(v: &Value) -> Result<u64> {
    let n = if let Some(s) = v.as_str() {
        ensure(
            !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit()),
            "invalid RPC integer",
        )?;
        s.parse::<u64>().map_err(|_| "invalid RPC integer")?
    } else {
        integer(v)?
    };
    ensure(n <= crate::MAX_MONEY, "monetary bound")?;
    Ok(n)
}
fn sum(a: u64, b: u64) -> Result<u64> {
    a.checked_add(b).ok_or("arithmetic overflow")
}
fn array(v: &Value) -> Result<&[Value]> {
    v.as_array().map(Vec::as_slice).ok_or("missing array")
}
fn object(v: &Value) -> Result<&Map<String, Value>> {
    v.as_object().ok_or("missing object")
}
fn channel<'a>(v: &'a Value, service: &str, count: usize) -> Result<&'a [Value]> {
    let a = array(&v[service])?;
    ensure(a.len() == count, "unexpected channel topology")?;
    for c in a {
        ensure(
            c["active"] == true
                && array(&c["pending_htlcs"])?.is_empty()
                && rpc_integer(&c["unsettled_balance"])? == 0,
            "inactive or unsettled channel",
        )?;
        let peer = hex(&c["remote_pubkey"], 66)?;
        peer.parse::<bitcoin::secp256k1::PublicKey>()
            .map_err(|_| "invalid compressed peer key")?;
        let point = c["channel_point"].as_str().ok_or("missing channel point")?;
        let (tx, idx) = point.split_once(':').ok_or("invalid channel point")?;
        ensure(
            tx.len() == 64
                && tx
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                && idx.parse::<u32>().is_ok(),
            "invalid channel point",
        )?;
        ensure(
            rpc_integer(&c["capacity"])? == 200_000,
            "unexpected capacity",
        )?;
        ensure(
            sum(
                rpc_integer(&c["local_balance"])?,
                rpc_integer(&c["remote_balance"])?,
            )? <= rpc_integer(&c["capacity"])?,
            "channel balances exceed capacity",
        )?;
    }
    Ok(a)
}
fn matching<'a>(channels: &'a [Value], peer_channel: &Value) -> Result<&'a Value> {
    let mut m = channels
        .iter()
        .filter(|c| c["channel_point"] == peer_channel["channel_point"]);
    let found = m.next().ok_or("channel counterpart missing")?;
    ensure(
        m.next().is_none()
            && rpc_integer(&found["local_balance"])?
                == rpc_integer(&peer_channel["remote_balance"])?
            && rpc_integer(&found["remote_balance"])?
                == rpc_integer(&peer_channel["local_balance"])?,
        "inconsistent channel counterpart",
    )?;
    Ok(found)
}
fn topology(v: &Value) -> Result<(&Value, &Value, &Value, &Value)> {
    let buyer = &channel(v, "buyer", 1)?[0];
    let seller = &channel(v, "seller", 1)?[0];
    let router = channel(v, "router", 2)?;
    ensure(
        array(&v["adversary"])?.is_empty()
            && buyer["channel_point"] != seller["channel_point"]
            && buyer["remote_pubkey"] == seller["remote_pubkey"],
        "unexpected topology",
    )?;
    let rb = matching(router, buyer)?;
    let rs = matching(router, seller)?;
    let peer = hex(&buyer["remote_pubkey"], 66)?;
    let buyer_key = hex(&rb["remote_pubkey"], 66)?;
    let seller_key = hex(&rs["remote_pubkey"], 66)?;
    ensure(
        BTreeSet::from([peer, buyer_key, seller_key]).len() == 3,
        "duplicate node key",
    )?;
    Ok((buyer, rb, rs, seller))
}
fn rust_calls(case: &Value) -> Result<()> {
    for command in [
        "regtest-fixture",
        "script",
        "verify-synthetic-links",
        "digest",
        "sign",
        "wire",
        "tx",
    ] {
        ensure(
            integer(&case["rust_calls"][command])? > 0,
            "Rust invocation evidence missing",
        )?;
    }
    Ok(())
}
fn core_check(v: &Value, allowed: bool) -> Result<()> {
    ensure(
        v["expected"] == allowed && v["allowed"] == allowed && v["result"] == "PASS",
        "mempool expectation mismatch",
    )?;
    hex(&v["txid"], 64)?;
    if allowed {
        ensure(
            v["reject_reason"].is_null() && integer(&v["vsize"])? > 0,
            "invalid accepted check",
        )?;
    } else {
        ensure(
            v["reject_reason"].as_str().is_some_and(|s| !s.is_empty()) && v["vsize"].is_null(),
            "invalid rejected check",
        )?;
    }
    Ok(())
}

/// Audits two saved Phase 3 JSON files without a wallet, networking, or writes.
/// Exact fixture counts are intentional. Failure/incomplete/other schema is
/// NOT a consistent full-run report, and must never be treated as permission to retry.
pub fn verify(summary_bytes: &[u8], rewards_bytes: &[u8]) -> Result<Value> {
    let summary = parse(summary_bytes)?;
    let rewards = parse(rewards_bytes)?;
    ensure(
        summary["network"] == "regtest"
            && summary["status"] == "PASS"
            && summary["regtest"] == "PASS"
            && summary["lightning"] == "PASS"
            && summary["stage"] == "complete"
            && summary["lock_retained"] == false
            && summary["real_funds"] == false,
        "not a completed lab run",
    )?;
    hex(&summary["rust_binary_sha256"], 64)?;
    let fingerprints = object(&summary["source_sha256"])?;
    for path in [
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
    ] {
        hex(
            fingerprints.get(path).ok_or("missing source fingerprint")?,
            64,
        )?;
    }
    ensure(
        fingerprints.len() <= 100 && fingerprints.values().all(|v| hex(v, 64).is_ok()),
        "invalid source fingerprint",
    )?;
    let mut by_name = BTreeMap::new();
    let cases = array(&summary["cases"])?;
    ensure(cases.len() == 24, "unexpected case count")?;
    for case in cases {
        let name = case["name"].as_str().ok_or("missing case name")?;
        ensure(by_name.insert(name, case).is_none(), "duplicate case")?;
    }
    for n in [7, 10] {
        for sc in TEST_SCENARIOS {
            let name = format!("offline-{n}-{sc}");
            let c = by_name.get(name.as_str()).ok_or("missing offline case")?;
            ensure(
                c["status"] == "OFFLINE_SIGNATURES_ONLY"
                    && integer(&c["negative_key_link_checks"])? == 5,
                "incomplete offline case",
            )?;
            rust_calls(c)?;
        }
    }
    let mut funding = BTreeSet::new();
    let mut payouts = BTreeSet::new();
    let mut good = 0u64;
    let mut bad = 0u64;
    for (n, scenarios) in [
        (7, TEST_SCENARIOS.as_slice()),
        (10, ["seller-win", "no-quorum"].as_slice()),
    ] {
        for sc in scenarios {
            let name = format!("regtest-{n}-{sc}");
            let c = by_name.get(name.as_str()).ok_or("missing confirmed case")?;
            ensure(
                c["status"] == "CONFIRMED" && integer(&c["payout_confirmations"])? >= 1,
                "unconfirmed case",
            )?;
            rust_calls(c)?;
            let f = hex(&c["funding_txid"], 64)?;
            let p = hex(&c["payout_txid"], 64)?;
            ensure(
                funding.insert(f) && payouts.insert(p),
                "duplicate settlement identifiers",
            )?;
            let checks = object(&c["core_checks"])?;
            let extra = match *sc {
                "cooperative" => Some("two_cooperative_signers_after_acceptance"),
                "no-quorum" | "receipt-only" | "timeout" => Some("recovery_after_delay"),
                _ => None,
            };
            ensure(
                checks.len()
                    == MARKERS.len()
                        + NEGATIVE.len()
                        + POSITIVE.len()
                        + usize::from(extra.is_some()),
                "unexpected mempool checks",
            )?;
            for marker in MARKERS {
                ensure(c["core_checks"][marker] == "PASS", "missing Core marker")?;
            }
            for name in NEGATIVE {
                core_check(&c["core_checks"][name], false)?;
                bad += 1;
            }
            for name in POSITIVE {
                core_check(&c["core_checks"][name], true)?;
                good += 1;
            }
            if let Some(name) = extra {
                core_check(&c["core_checks"][name], true)?;
                good += 1;
            }
            let checks = &c["core_checks"];
            let seller = hex(&checks["jury_seller"]["txid"], 64)?;
            let buyer = hex(&checks["jury_buyer"]["txid"], 64)?;
            let partial = hex(&checks["jury_partial"]["txid"], 64)?;
            ensure(
                BTreeSet::from([seller, buyer, partial]).len() == 3,
                "distinct dispute outcomes required",
            )?;
            for negative in [
                "one_cooperative_signer",
                "cross_branch_replay",
                "jury_insufficient_quorum",
            ] {
                ensure(
                    checks[negative]["txid"] == seller,
                    "rejected witness not bound to seller template",
                )?;
            }
            ensure(
                checks["jury_redirected_output"]["txid"] != seller,
                "redirected payout not distinct",
            )?;
            let expected = match *sc {
                "seller-win" => seller,
                "buyer-win" => buyer,
                "partial" => partial,
                "cooperative" => hex(
                    &checks["two_cooperative_signers_after_acceptance"]["txid"],
                    64,
                )?,
                _ => {
                    let matured = hex(&checks["recovery_after_delay"]["txid"], 64)?;
                    ensure(
                        checks["recovery_before_delay"]["txid"] == matured,
                        "recovery template changed after delay",
                    )?;
                    matured
                }
            };
            ensure(
                checks["chosen_settlement_preflight"]["txid"] == p && expected == p,
                "chosen transaction differs from scenario or payout",
            )?;
        }
    }
    ensure(
        funding.is_disjoint(&payouts) && good == 41 && bad == 45,
        "settlement counters inconsistent",
    )?;
    let reward_case = by_name.get("rewards").ok_or("reward summary missing")?;
    ensure(
        reward_case["status"] == "PASS_REGTEST_FIXTURE_PAYMENTS"
            && reward_case["payment_count"] == 7,
        "reward summary incomplete",
    )?;
    let reported_counts = object(&summary["counts"])?;
    ensure(
        reported_counts.len() == COUNTS.len()
            && COUNTS.iter().all(|(k, n)| summary["counts"][k] == *n),
        "reported counts differ",
    )?;
    ensure(
        rewards["schema"] == "cypherlab-rewards-v2"
            && rewards["mode"] == "regtest"
            && rewards["network"] == "regtest"
            && rewards["status"] == "PASS_REGTEST_FIXTURE_PAYMENTS"
            && rewards["internal_network"] == true
            && rewards["synthetic_only"] == true
            && rewards["production_ready"] == false,
        "not a completed synthetic reward report",
    )?;
    let plan = &rewards["plan"];
    ensure(
        plan["recipient_count"] == 7
            && plan["total_reward_sat"] == 70_000
            && plan["max_total_sat"] == 100_000
            && plan["binding"] == "FIXED_SYNTHETIC_NOSTR_ECDSA_PANEL_BOUND_TO_ESCROW_TEMPLATE",
        "reward plan mismatch",
    )?;
    hex(&plan["escrow_fixture_id"], 64)?;
    hex(&plan["jury_fixture_id"], 64)?;
    let matched = by_name
        .get("regtest-7-seller-win")
        .ok_or("missing reward source case")?;
    let settlement = &rewards["settlement"];
    ensure(
        settlement["funding_txid"] == matched["funding_txid"]
            && settlement["payout_txid"] == matched["payout_txid"]
            && integer(&settlement["payout_confirmations"])?
                >= integer(&matched["payout_confirmations"])?
            && integer(&settlement["funding_vout"])? <= u64::from(u32::MAX),
        "reward source mismatch",
    )?;
    hex(&settlement["blockhash"], 64)?;
    let mut recipients = BTreeSet::new();
    let planned = array(&plan["recipients"])?;
    ensure(planned.len() == 7, "reward recipient count")?;
    for p in planned {
        ensure(
            recipients.insert(hex(&p["test_pubkey"], 64)?) && integer(&p["amount_sat"])? == 10_000,
            "invalid planned recipient",
        )?;
    }
    let before = topology(&rewards["before_channels"])?;
    let after = topology(&rewards["after_channels"])?;
    for (a, b) in [before.0, before.1, before.2, before.3]
        .into_iter()
        .zip([after.0, after.1, after.2, after.3])
    {
        ensure(
            a["channel_point"] == b["channel_point"] && a["remote_pubkey"] == b["remote_pubkey"],
            "channel changed during run",
        )?;
    }
    let via = &before.0["remote_pubkey"];
    let to = &before.2["remote_pubkey"];
    let mut hashes = BTreeSet::new();
    let mut seen = BTreeSet::new();
    let mut fees = 0u64;
    let mut exact_msat = 0u64;
    let mut exact_count = 0usize;
    let mut total = 0u64;
    let payments = array(&rewards["payments"])?;
    ensure(payments.len() == 7, "payment count mismatch")?;
    for p in payments {
        let who = hex(&p["synthetic_juror"], 64)?;
        ensure(
            recipients.contains(who)
                && seen.insert(who)
                && hashes.insert(hex(&p["payment_hash"], 64)?),
            "duplicate or unplanned payment",
        )?;
        ensure(
            p["status"] == "PASS"
                && p["sender_state"] == "SUCCEEDED"
                && p["receiver_state"] == "SETTLED"
                && integer(&p["amount_sat"])? == 10_000,
            "payment not settled",
        )?;
        let fee = rpc_integer(&p["fee_sat"])?;
        ensure(fee <= 100, "fee limit exceeded")?;
        if let Some(value) = p.get("fee_msat") {
            let msat = rpc_integer(value)?;
            ensure(
                msat <= 100_000 && msat / 1000 == fee,
                "exact msat fee contradicts reported sats",
            )?;
            exact_msat = sum(exact_msat, msat)?;
            exact_count += 1;
        }
        let routes = array(&p["routes"])?;
        ensure(
            !routes.is_empty() && routes.iter().all(|r| r == &json!([via, to])),
            "route mismatch",
        )?;
        fees = sum(fees, fee)?;
        total = sum(total, integer(&p["amount_sat"])?)?;
    }
    ensure(
        exact_count == 0 || exact_count == payments.len(),
        "mixed fee evidence",
    )?;
    // Legacy LND reports record each truncated fee_sat; exact fees may have
    // sub-sat parts. New reports preserve fee_msat, leaving only integer
    // channel-balance rounding. Never claim exact fees from legacy data.
    let (fee_min, fee_max) = if exact_count == payments.len() {
        (exact_msat / 1000, exact_msat.div_ceil(1000))
    } else {
        (fees, sum(fees, payments.len() as u64)?)
    };
    let payer_delta = rpc_integer(&before.0["local_balance"])?
        .checked_sub(rpc_integer(&after.0["local_balance"])?)
        .ok_or("payer balance increased")?;
    ensure(
        (sum(total, fee_min)?..=sum(total, fee_max)?).contains(&payer_delta)
            && rpc_integer(&after.3["local_balance"])?
                .checked_sub(rpc_integer(&before.3["local_balance"])?)
                == Some(total),
        "channel balance changes do not reconcile",
    )?;
    Ok(
        json!({"status":"CONSISTENT_REPORTS_ONLY","schema":"phase3-full-run-offline-audit-v1","case_count":24,"offline_cases":14,"negative_key_link_checks":70,"confirmed_settlements_reported":9,"mempool_rejections_reported":45,"mempool_acceptances_reported":41,"payments_reported":7,"reward_sat_reported":total,"fee_sat_reported":fees,"fee_msat_reported":if exact_count==payments.len(){Some(exact_msat)}else{None},"payer_delta_sat":payer_delta,"fee_rounding_bound_sat":[fee_min,fee_max],"independent_receiver_nodes":1,"real_funds":false,"live_chain_independently_queried":false,"source_hashes_independently_compared":false,"provenance_authenticated":false}),
    )
}

pub fn verify_files(summary: &Path, rewards: &Path) -> Result<Value> {
    verify(&read(summary)?, &read(rewards)?)
}
