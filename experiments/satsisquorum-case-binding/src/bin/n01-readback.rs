#![recursion_limit = "256"]
//! Reconcile the original private, local Regtest evidence after shutdown.
//! Verifies recorded observations and case-scoped signatures, not a live
//! network, independent custody, human judgment, or payment authorization.
use nostr::hashes::{Hash, sha256};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::error::Error;
use std::io::Read;
use std::path::Path;
use std::process::Command;

type Res<T> = Result<T, Box<dyn Error + Send + Sync>>;
const MAX: u64 = 512 * 1024;
fn ck(ok: bool, msg: &'static str) -> Res<()> {
    if ok { Ok(()) } else { Err(msg.into()) }
}
fn n(v: &Value) -> Res<u64> {
    v.as_u64().ok_or_else(|| "integer required".into())
}
fn st(v: &Value) -> Res<&str> {
    v.as_str().ok_or_else(|| "text required".into())
}
fn read(p: &Path, limit: u64) -> Res<Vec<u8>> {
    let m = std::fs::symlink_metadata(p)?;
    ck(
        m.is_file() && m.len() <= limit,
        "bounded regular file required",
    )?;
    let mut b = Vec::new();
    std::fs::File::open(p)?
        .take(limit + 1)
        .read_to_end(&mut b)?;
    ck(b.len() as u64 <= limit, "size exceeded")?;
    Ok(b)
}
fn hash(b: &[u8]) -> String {
    sha256::Hash::hash(b).to_string()
}
fn canonical_file_hash(v: &Value) -> String {
    hash(format!("{v}\n").as_bytes())
}
fn fingerprint(v: &Value, len: usize) -> Res<String> {
    let s = st(v)?;
    ck(
        s.len() == 2 * len
            && s.bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
        "invalid lowercase hex reference",
    )?;
    let mut bytes = Vec::with_capacity(len);
    for i in 0..len {
        bytes.push(u8::from_str_radix(&s[i * 2..i * 2 + 2], 16)?);
    }
    Ok(hash(&bytes))
}
fn reconcile(r: &Value, e: &Value, verified: &Value, evidence_hash: &str) -> Res<Value> {
    let b = &e["bundle"];
    let closure: Value = serde_json::from_str(st(&b["closure"]["content"])?)?;
    ck(
        closure["seller_votes"] == 5 && closure["buyer_votes"] == 2,
        "fixed 5/7 closure count differs",
    )?;
    let p = &b["prefunding"];
    let f = &b["funding"];
    let pay = &e["payout_observation"];
    ck(
        r["schema"] == "satsisfactory-n01-native-local-v1"
            && r["status"] == "PASS_REGTEST_N01_CASE_BOUND_5_OF_7"
            && r["stage"] == "complete"
            && r["network"] == "regtest"
            && r["real_funds"] == false
            && r["public_p2p"] == false
            && r["native_loopback_verified"] == true
            && r["all_child_processes_stopped"] == true,
        "not a completed guarded local run",
    )?;
    for k in [
        "prefunding_verified",
        "prefunded_templates_verified",
        "escrow_funding_confirmed",
        "closed_case_verified",
        "escrow_payout_confirmed",
        "final_receipt_readback_verified",
    ] {
        ck(r[k] == true, "missing actual local readback gate")?;
    }
    ck(
        verified["status"] == "PASS_CASE_SCOPED_SIGNED_REWARD_AND_NODE_KEY_PROOFS"
            && verified["actual_payment"] == false
            && verified["payment_authorized"] == false
            && verified["verified_distinct_reward_bindings"] == 7
            && verified["verified_distinct_lnd_key_proofs"] == 7,
        "signed case proof verifier did not pass",
    )?;
    ck(
        r["case_commitment"] == p["commitment"]
            && r["closure_event"] == b["closure"]["id"]
            && verified["commitment"] == r["case_commitment"]
            && verified["closure_event"] == r["closure_event"]
            && verified["payout_txid"] == pay["txid"],
        "case/closure/payout identity differs",
    )?;
    ck(
        r["prefunding_sha256"] == canonical_file_hash(p)
            && r["closed_case_sha256"] == canonical_file_hash(b)
            && r["reward_evidence_sha256"] == evidence_hash,
        "private artifact digest differs",
    )?;
    ck(
        r["funding_candidate_fingerprint"] == fingerprint(&f["txid"], 32)?
            && r["payout_candidate_fingerprint"] == fingerprint(&pay["txid"], 32)?,
        "Core transaction fingerprint differs",
    )?;
    ck(
        r["principal_paid_sat"] == 50_000_000
            && r["principal_paid_sat"] == pay["output_sat"]
            && r["payout_fee_sat"] == pay["fee_sat"]
            && f["amount_sats"] == 50_002_000
            && r["reward_bindings_verified"] == 7
            && r["lnd_key_proofs_verified"] == 7
            && r["payment_count"] == 7
            && r["unused_reward_budget_sat"] == 6
            && verified["unused_budget_sats"] == 6,
        "principal or reward accounting differs",
    )?;
    let channels = r["funding_proofs"]
        .as_array()
        .ok_or("channel observations required")?;
    let mut channel_points = BTreeSet::new();
    for row in channels {
        ck(
            n(&row["confirmations"])? >= 1
                && row["capacity_sat"] == 200_000
                && channel_points.insert(st(&row["funding_point_fingerprint"])?),
            "funding point not unique and confirmed",
        )?;
    }
    ck(
        r["distinct_node_count"] == 9
            && channels.len() == 8
            && r["channel_capacity_total_sat"] == 1_600_000,
        "actual transport size mismatch",
    )?;
    let invoices = e["invoices"]
        .as_array()
        .ok_or("invoice references required")?;
    let payments = r["payments"]
        .as_array()
        .ok_or("payment observations required")?;
    ck(
        invoices.len() == 7 && payments.len() == 7,
        "payment count differs",
    )?;
    let mut pay_hashes = BTreeSet::new();
    let mut rec_keys = BTreeSet::new();
    let mut fee = 0u64;
    let mut credit = 0u64;
    let mut debit = 0u64;
    let mut fees_each = Vec::new();
    for (i, (row, refrow)) in payments.iter().zip(invoices).enumerate() {
        let h = fingerprint(&refrow["payment_hash"], 32)?;
        let node = fingerprint(&refrow["lnd_key"], 33)?;
        ck(
            row["seat"] == i + 1
                && refrow["seat"] == i + 1
                && row["case_commitment"] == r["case_commitment"]
                && row["payment_hash_fingerprint"] == h
                && row["recipient_identity_fingerprint"] == node
                && pay_hashes.insert(h)
                && rec_keys.insert(node)
                && row["amount_sat"] == 7142
                && refrow["amount_sat"] == 7142
                && row["state"] == "PASS"
                && row["sender_state"] == "SUCCEEDED"
                && row["receiver_state"] == "SETTLED",
            "receipt is not unique, successful and linked to this seat",
        )?;
        let f = n(&row["fee_msat"])?;
        let c = n(&row["recipient_delta_sat"])?;
        let d = n(&row["payer_delta_sat"])?;
        ck(
            f <= 100_000 && c == 7142 && d >= c + f / 1000 && d <= c + f.div_ceil(1000),
            "payment fee/value/balance delta mismatch",
        )?;
        fee += f;
        credit += c;
        debit += d;
        fees_each.push(f);
    }
    ck(
        credit == 49_994
            && r["rewards_paid_sat"] == credit
            && r["actual_routing_fee_msat"] == fee
            && r["actual_payer_debit_sat"] == debit
            && verified["review_credit_sats"] == credit
            && credit + 6 == 50_000,
        "final aggregate differs",
    )?;
    let cost = (n(&r["funding_fee_sat"])? + n(&r["payout_fee_sat"])? + credit) * 1000 + fee;
    let resource = &r["resources"];
    ck(
        resource["peak_system_used_fraction"]
            .as_f64()
            .is_some_and(|x| (0.0..=0.7).contains(&x))
            && n(&resource["min_disk_available_bytes"])? as f64
                >= resource["minimum_disk_available_bytes"]
                    .as_f64()
                    .ok_or("resource threshold")?,
        "resource guard evidence differs",
    )?;
    Ok(
        json!({"status":"PASS_RECONCILED_RECORDED_SYNTHETIC_REGTEST_OBSERVATIONS",
        "scope":"post-run readback of one fixed local case; independent signed artifact verification, recorded observations not independently queried live",
        "case_commitment":r["case_commitment"],"closure_event":r["closure_event"],"core_version":r["core_version"],"lnd_versions":r["lnd_versions"],
        "principal_sats":50_000_000,"funded_output_sats":50_002_000,"eligible_review_count":7,"directional_votes_seller":5,"directional_votes_buyer":2,
        "distinct_lnd_nodes":9,"confirmed_channels":8,"confirmed_core_funding":true,"confirmed_core_payout":true,
        "distinct_reward_bindings":7,"actual_recorded_settled_receipts":7,"per_review_reward_sats":7142,
        "review_credit_paid_sats":credit,"unused_reward_budget_sats":6,"total_routing_fee_msat":fee,
        "integer_payer_balance_debit_sats":debit,"routing_fee_each_msat":fees_each,"funding_fee_sat":r["funding_fee_sat"],
        "settlement_fee_sat":r["payout_fee_sat"],"direct_test_cost_msat":cost,"payout_vsize":r["payout_vsize"],
        "peak_system_used_fraction":resource["peak_system_used_fraction"],"min_disk_available_bytes":resource["min_disk_available_bytes"],
        "elapsed_seconds":r["elapsed_seconds"],"all_child_processes_stopped":true,"private_reward_evidence_sha256":evidence_hash,
        "private_prefunding_sha256":r["prefunding_sha256"],"private_closed_case_sha256":r["closed_case_sha256"],
        "runner_source_sha256":r["runner_source_sha256"],"executed_rust_binary_sha256":r["rust_binary_sha256"],
        "actual_human_review_proven":false,"actual_evidence_truth_proven":false,"mainnet_ready":false,"windows_verified":false,
        "real_funds":false,"payment_authority":false,"fee_scope":"direct observed fees/rewards only; excludes LN channel setup/closing, liquidity, labor, hosting"}),
    )
}
fn main() -> Res<()> {
    let a: Vec<_> = std::env::args().skip(1).collect();
    let [report, evidence, verifier] = a.as_slice() else {
        return Err(
            "Usage: n01-readback REPORT PRIVATE_REWARD_EVIDENCE LOCAL_CASE_BINDING_BINARY".into(),
        );
    };
    let rb = read(Path::new(report), MAX)?;
    let eb = read(Path::new(evidence), MAX)?;
    let r: Value = serde_json::from_slice(&rb)?;
    let e: Value = serde_json::from_slice(&eb)?;
    let vp = Path::new(verifier);
    ck(vp.is_absolute(), "local absolute verifier path required")?;
    let verifier_hash = hash(&read(vp, 128 * 1024 * 1024)?);
    let output = Command::new(vp)
        .arg("--verify-reward-evidence")
        .arg(evidence)
        .output()?;
    ck(
        output.status.success() && output.stdout.len() <= MAX as usize,
        "case binding verifier failed",
    )?;
    let verified: Value = serde_json::from_slice(&output.stdout)?;
    let mut summary = reconcile(&r, &e, &verified, &hash(&eb))?;
    summary["private_original_report_sha256"] = json!(hash(&rb));
    summary["readback_verifier_binary_sha256"] = json!(verifier_hash);
    summary["same_verifier_binary_as_run"] =
        json!(summary["executed_rust_binary_sha256"] == summary["readback_verifier_binary_sha256"]);
    println!("{}", serde_json::to_string_pretty(&summary)?);
    Ok(())
}
