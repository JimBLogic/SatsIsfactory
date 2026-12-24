use serde_json::Value;
use std::{
    fs,
    path::PathBuf,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};
const BIN: &str = env!("CARGO_BIN_EXE_satsisquorum-portable-agreement");
struct Scratch(PathBuf);
impl Scratch {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "satsisquorum-a2-test-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn separate_processes_and_readback() {
    let tmp = Scratch::new();
    let dir = tmp.0.join("case with spaces");
    let run = Command::new(BIN).arg("handoff").arg(&dir).output().unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let report: Value = serde_json::from_slice(&run.stdout).unwrap();
    assert_eq!(report["status"], "PASS_SYNTHETIC_LOCAL_HANDOFF");
    assert_ne!(report["a_interrupted"]["pid"], report["b_pid"]);
    assert_eq!(report["a_exited_before_import"], true);
    assert_eq!(report["a_original_directory_retired"], true);
    assert_eq!(report["synthetic_reservation_only_stop"], true);
    assert_eq!(report["checks"].as_array().unwrap().len(), 10);
    assert_eq!(report["funds_moved"], false);
    assert!(!dir.join("a").exists());
    // Retired A's disk is not consulted by readback: retain it outside the case.
    fs::rename(dir.join("a-retired"), tmp.0.join("a archived")).unwrap();
    let verify = Command::new(BIN)
        .arg("verify-handoff")
        .arg(&dir)
        .output()
        .unwrap();
    assert!(
        verify.status.success(),
        "{}",
        String::from_utf8_lossy(&verify.stderr)
    );
    let v: Value = serde_json::from_slice(&verify.stdout).unwrap();
    assert_eq!(v, report["readback"]);
    let repeat = Command::new(BIN).arg("handoff").arg(&dir).output().unwrap();
    assert!(!repeat.status.success());
    // Corruption of a separate disposable copy of the complete result fails closed.
    let broken = tmp.0.join("broken");
    fs::create_dir(&broken).unwrap();
    fs::create_dir(broken.join("b")).unwrap();
    for p in [
        "retained-export.json",
        "setup-anchor.json",
        "b/anchor.json",
        "b/reservation.json",
        "b/imported.json",
        "b/continuation.json",
    ] {
        fs::copy(dir.join(p), broken.join(p)).unwrap();
    }
    fs::write(broken.join("retained-export.json"), b"{").unwrap();
    let bad = Command::new(BIN)
        .arg("verify-handoff")
        .arg(&broken)
        .output()
        .unwrap();
    assert!(!bad.status.success());
    let last = Command::new(BIN)
        .arg("verify-handoff")
        .arg(&dir)
        .output()
        .unwrap();
    assert!(last.status.success());
    assert_eq!(last.stdout, verify.stdout);
}

#[test]
fn scoped_ciphertext_after_real_local_handoff() {
    let tmp = Scratch::new();
    let dir = tmp.0.join("evidence case with spaces");
    let run = Command::new(BIN)
        .arg("handoff-evidence")
        .arg(&dir)
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let report: Value = serde_json::from_slice(&run.stdout).unwrap();
    assert_eq!(report["status"], "PASS_SYNTHETIC_SCOPED_EVIDENCE");
    assert_eq!(report["retained_export_unchanged"], true);
    assert_eq!(report["import_and_continuation_unchanged"], true);
    assert_eq!(report["unselected_seller_decrypt_rejected"], true);
    assert_eq!(report["checks"].as_array().unwrap().len(), 16);
    assert_eq!(report["verdict"], Value::Null);
    assert_eq!(report["funds_moved"], false);
    assert!(!dir.join("a").exists());
    fs::rename(dir.join("a-retired"), tmp.0.join("archived a")).unwrap();
    let verify = Command::new(BIN)
        .arg("verify-evidence")
        .arg(&dir)
        .output()
        .unwrap();
    assert!(
        verify.status.success(),
        "{}",
        String::from_utf8_lossy(&verify.stderr)
    );
    let r: Value = serde_json::from_slice(&verify.stdout).unwrap();
    assert_eq!(r, report["readback"]);
    assert_eq!(r["readback_decrypts"], false);
    let prior = Command::new(BIN)
        .arg("verify-handoff")
        .arg(&dir)
        .output()
        .unwrap();
    assert!(prior.status.success());
    assert_eq!(
        serde_json::from_slice::<Value>(&prior.stdout).unwrap(),
        r["prior"]
    );
    let files = [
        "retained-export.json",
        "setup-anchor.json",
        "b/anchor.json",
        "b/reservation.json",
        "b/imported.json",
        "b/continuation.json",
        "b/evidence-reservation.json",
        "b/evidence-grant.json",
        "b/evidence-receipt.json",
        "report.json",
    ];
    for p in &files {
        let s = fs::read_to_string(dir.join(p)).unwrap();
        assert!(!s.contains("FICTIONAL_PRIVATE_FIELD_NOT_DISCLOSED"));
        assert!(!s.contains("receipt_observation") && !s.contains("opening_observation"));
    }
    let repeat = Command::new(BIN)
        .arg("handoff-evidence")
        .arg(&dir)
        .output()
        .unwrap();
    assert!(!repeat.status.success());
    for corrupt in [
        "b/evidence-grant.json",
        "b/evidence-receipt.json",
        "b/evidence-reservation.json",
    ] {
        let broken = tmp.0.join(format!("broken-{}", corrupt.replace('/', "_")));
        fs::create_dir(&broken).unwrap();
        fs::create_dir(broken.join("b")).unwrap();
        for p in &files {
            fs::copy(dir.join(p), broken.join(p)).unwrap();
        }
        fs::write(broken.join(corrupt), b"{}").unwrap();
        let bad = Command::new(BIN)
            .arg("verify-evidence")
            .arg(&broken)
            .output()
            .unwrap();
        assert!(!bad.status.success());
    }
    let last = Command::new(BIN)
        .arg("verify-evidence")
        .arg(&dir)
        .output()
        .unwrap();
    assert!(last.status.success());
    assert_eq!(last.stdout, verify.stdout);
}
