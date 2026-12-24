fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os()
        .nth(1)
        .ok_or("Usage: finite-ledger-test OFFLINE_REPORT.json")?;
    if std::env::args_os().count() != 2 {
        return Err("Supply exactly one offline report path".into());
    }
    let root: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path)?)?;
    println!(
        "{}",
        finite_ledger_test::finite_stake_model::run(&root["lottery250_model"])?
    );
    Ok(())
}
