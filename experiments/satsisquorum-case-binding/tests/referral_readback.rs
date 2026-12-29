//! Offline CLI regression: a complete synthetic referral versus an interrupted
//! write. No payment path, network, external keys, or prior records involved.
use serde_json::Value;
use std::fs;
use std::io::Write;
use std::path::PathBuf;
use std::process::Command;

type Res<T> = Result<T, Box<dyn std::error::Error>>;

struct OwnedTemp(PathBuf);
impl Drop for OwnedTemp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn referral_cli_readback_is_idempotent_and_incomplete_file_stops() -> Res<()> {
    let binary = env!("CARGO_BIN_EXE_satsisquorum-case-binding");
    let generated = Command::new(binary).arg("--referral-fixture").output()?;
    assert!(generated.status.success());
    assert!(!generated.stdout.is_empty());
    let path = std::env::temp_dir().join(format!(
        "n02-referral-readback-{}",
        nostr::Keys::generate().public_key().to_hex()
    ));
    fs::create_dir(&path)?;
    let temp = OwnedTemp(path);
    let complete = temp.0.join("referral.json");
    let incomplete = temp.0.join("incomplete.json");
    let mut file = fs::File::create_new(&complete)?;
    file.write_all(&generated.stdout)?;
    file.sync_all()?;
    drop(file);
    let mut file = fs::File::create_new(&incomplete)?;
    file.write_all(&generated.stdout[..generated.stdout.len() / 2])?;
    file.sync_all()?;
    drop(file);

    let read = || Command::new(binary).arg("--verify").arg(&complete).output();
    let first = read()?;
    assert!(first.status.success());
    let observed: Value = serde_json::from_slice(&first.stdout)?;
    assert_eq!(observed["outcome"], "referral");
    assert_eq!(observed["review_credit_sats"], 49_994);
    assert_eq!(observed["unused_budget_sats"], 6);
    for flag in [
        "directional_principal_proposed",
        "payment_authorized",
        "actual_payment",
        "actual_bitcoin_signatures",
        "funding_observed",
    ] {
        assert_eq!(observed[flag], false);
    }
    let repeated = read()?;
    assert!(repeated.status.success());
    assert_eq!(first.stdout, repeated.stdout);
    let interrupted = Command::new(binary)
        .arg("--verify")
        .arg(&incomplete)
        .output()?;
    assert!(!interrupted.status.success());
    assert!(interrupted.stdout.is_empty());
    assert_eq!(generated.stdout, fs::read(&complete)?);
    Ok(())
}
