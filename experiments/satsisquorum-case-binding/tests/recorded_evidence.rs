//! Optional private recorded-evidence regression. Never starts or pays a node.
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn run(report: &Path, evidence: &Path, verifier: &Path) -> bool {
    let output = Command::new(env!("CARGO_BIN_EXE_n01-readback"))
        .args([report, evidence, verifier])
        .output()
        .unwrap_or_else(|e| panic!("readback start: {e}"));
    output.status.success() && !output.stdout.is_empty()
}
fn env_path(name: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(name).unwrap_or_else(|| panic!("{name} required")))
}
#[test]
#[ignore = "requires the original private synthetic report and reward evidence; no live nodes"]
fn recorded_n01_integrity() {
    let report = env_path("N01_PRIVATE_REPORT");
    let evidence = env_path("N01_PRIVATE_REWARD_EVIDENCE");
    let verifier = PathBuf::from(env!("CARGO_BIN_EXE_satsisquorum-case-binding"));
    assert!(run(&report, &evidence, &verifier));
    let raw_r = fs::read(&report).unwrap_or_else(|e| panic!("report: {e}"));
    let raw_e = fs::read(&evidence).unwrap_or_else(|e| panic!("evidence: {e}"));
    let r: Value = serde_json::from_slice(&raw_r).unwrap_or_else(|e| panic!("report JSON: {e}"));
    let e: Value = serde_json::from_slice(&raw_e).unwrap_or_else(|e| panic!("evidence JSON: {e}"));
    let dir = std::env::temp_dir().join(format!(
        "n01-readback-{}",
        nostr::Keys::generate().public_key().to_hex()
    ));
    fs::create_dir(&dir).unwrap_or_else(|e| panic!("temporary dir: {e}"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))
            .unwrap_or_else(|e| panic!("private dir: {e}"));
    }
    let report_copy = dir.join("mutated-report.json");
    let evidence_copy = dir.join("mutated-evidence.json");
    for i in 0..17 {
        let mut rr = r.clone();
        let mut ee = e.clone();
        match i {
            0 => rr["closure_event"] = json!("0".repeat(64)),
            1 => rr["payments"][0]["payment_hash_fingerprint"] = json!("0".repeat(64)),
            2 => rr["payments"][0]["recipient_identity_fingerprint"] = json!("0".repeat(64)),
            3 => rr["payments"][1]["seat"] = json!(1),
            4 => {
                rr["actual_routing_fee_msat"] =
                    json!(rr["actual_routing_fee_msat"].as_u64().unwrap_or_default() + 1)
            }
            5 => {
                rr["actual_payer_debit_sat"] =
                    json!(rr["actual_payer_debit_sat"].as_u64().unwrap_or_default() + 1)
            }
            6 => rr["all_child_processes_stopped"] = json!(false),
            7 => {
                rr["payments"]
                    .as_array_mut()
                    .unwrap_or_else(|| panic!("payment array"))
                    .pop();
            }
            8 => rr["unused_reward_budget_sat"] = json!(7),
            9 => rr["principal_paid_sat"] = json!(49_999_999),
            10 => rr["reward_evidence_sha256"] = json!("0".repeat(64)),
            11 => rr["funding_proofs"][0]["confirmations"] = json!(0),
            12 => rr["native_loopback_verified"] = json!(false),
            13 => ee["invoices"][0]["amount_sat"] = json!(7143),
            14 => {
                ee["bundle"]["funding"]["vout"] =
                    json!(ee["bundle"]["funding"]["vout"].as_u64().unwrap_or_default() + 1)
            }
            15 => ee["events"][1] = ee["events"][0].clone(),
            16 => ee["lnd_proofs"][0]["signature"] = json!("invalid proof"),
            _ => panic!("unexpected test index"),
        }
        assert!(rr != r || ee != e, "test must change its input");
        fs::write(&report_copy, rr.to_string()).unwrap_or_else(|e| panic!("report copy: {e}"));
        fs::write(&evidence_copy, format!("{ee}\n"))
            .unwrap_or_else(|e| panic!("evidence copy: {e}"));
        let selected_report = if rr == r {
            report.as_path()
        } else {
            report_copy.as_path()
        };
        let selected_evidence = if ee == e {
            evidence.as_path()
        } else {
            evidence_copy.as_path()
        };
        let output = Command::new(env!("CARGO_BIN_EXE_n01-readback"))
            .args([selected_report, selected_evidence, verifier.as_path()])
            .output()
            .unwrap_or_else(|e| panic!("readback start: {e}"));
        assert!(
            !output.status.success() && output.stdout.is_empty(),
            "unexpected acceptance {i}"
        );
    }
    assert_eq!(
        fs::read(&report).unwrap_or_else(|e| panic!("report: {e}")),
        raw_r
    );
    assert_eq!(
        fs::read(&evidence).unwrap_or_else(|e| panic!("evidence: {e}")),
        raw_e
    );
    // Only the two explicitly created mutation copies and unique test folder.
    fs::remove_file(report_copy).unwrap_or_else(|e| panic!("cleanup: {e}"));
    fs::remove_file(evidence_copy).unwrap_or_else(|e| panic!("cleanup: {e}"));
    fs::remove_dir(dir).unwrap_or_else(|e| panic!("cleanup: {e}"));
}
