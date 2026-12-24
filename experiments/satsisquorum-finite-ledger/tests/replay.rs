#[test]
#[ignore = "requires a locally reproduced offline-report.json; see README"]
fn actual_250_fixture_replay() -> Result<(), Box<dyn std::error::Error>> {
    let path =
        std::env::var_os("SATSISQUORUM_OFFLINE_REPORT").ok_or("Set SATSISQUORUM_OFFLINE_REPORT")?;
    let root: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path)?)?;
    let r = finite_ledger_test::finite_stake_model::run(&root["lottery250_model"])?;
    let v = r["comparisons"].as_array().ok_or("comparisons")?;
    assert_eq!(v.len(), 36);
    assert!(v.iter().all(|c| c["all_sats_conserved"] == true));
    assert!(
        v.iter()
            .any(|c| c["balance_denials"].as_u64().unwrap_or(0) > 0)
    );
    Ok(())
}
