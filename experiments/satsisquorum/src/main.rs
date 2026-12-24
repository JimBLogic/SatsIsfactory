//! Explicitly offline, synthetic research runner. No relay or payment authority.
#![forbid(unsafe_code)]

use serde_json::{Value, json};
use std::process::ExitCode;

fn run() -> Result<Value, &'static str> {
    if std::env::args_os().count() != 1 {
        return Err("fixed laboratory accepts no arguments or endpoints");
    }
    let nostr = satsisquorum::nostr_lab::run().map_err(|_| "offline Nostr crypto check failed")?;
    let case = satsisquorum::case_flow::run().map_err(|_| "case-flow check failed")?;
    let receipt_smoke = satsisquorum::case_flow::run_authenticated_receipt_smoke()
        .map_err(|_| "authenticated receipt smoke check failed")?;
    let channels = satsisquorum::channel_model::run().map_err(|_| "channel ledger check failed")?;
    let scheduler =
        satsisquorum::scheduler_model::run().map_err(|_| "availability scheduler check failed")?;
    let mined_economy =
        satsisquorum::mined_economy_model::run().map_err(|_| "mined economy model check failed")?;
    let mined_identities =
        satsisquorum::mined_identities::run().map_err(|_| "500 identity fixture check failed")?;
    let peer_mesh =
        satsisquorum::peer_mesh_model::run().map_err(|_| "peer mesh model check failed")?;
    let lottery250 =
        satsisquorum::lottery250_model::run().map_err(|_| "250-case lottery model check failed")?;
    Ok(json!({
        "schema": "satsisquorum-offline-lab-v1",
        "synthetic_only": true,
        "public_accounts_created": 0,
        "public_events_sent": 0,
        "real_funds": false,
        "payment_authority": false,
        "nostr_crypto": nostr,
        "case_flow": case,
        "authenticated_receipt_smoke": receipt_smoke,
        "channel_model": channels,
        "scheduler_model": scheduler,
        "mined_economy_model": mined_economy,
        "mined_identities": mined_identities,
        "peer_mesh_model": peer_mesh,
        "lottery250_model": lottery250,
        "scope": "Independent offline test modules plus one authenticated local receipt transition; no integrated live network, encrypted full-case flow, settlement or human adjudication proof"
    }))
}

fn main() -> ExitCode {
    match run().and_then(|report| {
        serde_json::to_string_pretty(&report).map_err(|_| "report serialization failed")
    }) {
        Ok(result) => {
            println!("{result}");
            ExitCode::SUCCESS
        }
        Err(reason) => {
            // Fixed stage labels only: never print crypto errors or raw fixtures.
            eprintln!("STOP: {reason}");
            ExitCode::FAILURE
        }
    }
}
