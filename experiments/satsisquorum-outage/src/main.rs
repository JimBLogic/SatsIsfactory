fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("{}", outage_ledger_test::run()?);
    Ok(())
}
