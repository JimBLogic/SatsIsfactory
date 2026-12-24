//! Offline parity CLI and explicit read-only local Regtest diagnostic.
#![forbid(unsafe_code)]

use satsisfactory_core::{EscrowTerms, Outcome, Panel, Sats, Shares, Tally};
use std::error::Error;
use std::io::Read;
use std::str::FromStr;

fn read<T: FromStr>(s: &str) -> Result<T, Box<dyn Error>>
where
    T::Err: Error + 'static,
{
    Ok(s.parse::<T>()?)
}
fn sats(s: &str) -> Result<Sats, Box<dyn Error>> {
    Ok(Sats::new(read(s)?)?)
}
fn outcome(s: &str) -> Result<Outcome, Box<dyn Error>> {
    match s {
        "seller_100" => Ok(Outcome::Seller100),
        "buyer_100" => Ok(Outcome::Buyer100),
        "seller_70" => Ok(Outcome::Seller70),
        _ => Err("unsupported outcome".into()),
    }
}
fn name(o: Outcome) -> &'static str {
    match o {
        Outcome::Seller100 => "seller_100",
        Outcome::Buyer100 => "buyer_100",
        Outcome::Seller70 => "seller_70",
    }
}
fn bounded_context_file(path: &str, limit: usize) -> Result<String, Box<dyn Error>> {
    let path = std::path::Path::new(path);
    let metadata = std::fs::metadata(path).map_err(|_| "input unavailable")?;
    if !metadata.is_file() || metadata.len() > limit as u64 {
        return Err("input must be a bounded regular file".into());
    }
    let mut input = String::new();
    std::fs::File::open(path)
        .map_err(|_| "input unavailable")?
        .take((limit + 1) as u64)
        .read_to_string(&mut input)
        .map_err(|_| "input read failed")?;
    Ok(input)
}
fn run(a: &[String]) -> Result<(), Box<dyn Error>> {
    match a {
        [cmd,context,events,proofs] if cmd=="verify-beneficiary-proofs" => {
            use satsisfactory_core::{beneficiary_proofs::verify_beneficiary_proofs,reward_binding::MAX_BINDING_BYTES};
            let trusted=bounded_context_file(context,MAX_BINDING_BYTES)?; let ev=bounded_context_file(events,MAX_BINDING_BYTES)?;let lnd=bounded_context_file(proofs,MAX_BINDING_BYTES)?;
            println!("{}",serde_json::to_string(&verify_beneficiary_proofs(&trusted,&ev,&lnd)?)?);
        }
        [cmd,event_id,node_pubkey,sig] if cmd=="verify-lnd-proof"=> {
            println!("{}",serde_json::to_string(&satsisfactory_core::lnd_proof::verify_lnd_proof(event_id,node_pubkey,sig)?)?);
        }
        [cmd, context] if cmd == "verify-reward-bindings" => {
            use satsisfactory_core::reward_binding::{MAX_BINDING_BYTES,verify_reward_bindings};
            let path=std::path::Path::new(context);
            let metadata=std::fs::metadata(path).map_err(|_| "trusted context unavailable")?;
            if !metadata.is_file() || metadata.len()>MAX_BINDING_BYTES as u64 {return Err("trusted context must be a bounded regular file".into());}
            let mut trusted=String::new();
            std::fs::File::open(path).map_err(|_| "trusted context unavailable")?.take((MAX_BINDING_BYTES+1) as u64).read_to_string(&mut trusted).map_err(|_| "trusted context read failed")?;
            let mut events=String::new();
            std::io::stdin().take((MAX_BINDING_BYTES+1) as u64).read_to_string(&mut events).map_err(|_| "events read failed")?;
            println!("{}",serde_json::to_string(&verify_reward_bindings(&trusted,&events)?)?);
        }
        [cmd] if cmd == "rpc-doctor" => {
            println!("{}", serde_json::to_string(&satsisfactory_core::rpc_doctor::run()?)?);
        }
        [cmd, summary, rewards] if cmd == "verify-regtest-report" => {
            let result = satsisfactory_core::run_report::verify_files(std::path::Path::new(summary), std::path::Path::new(rewards))?;
            println!("{}", serde_json::to_string(&result)?);
        }
        [cmd] if cmd == "regtest-fixture" => {
            use satsisfactory_core::settlement::{MAX_REQUEST_BYTES, execute};
            let mut input = String::new();
            std::io::stdin().take((MAX_REQUEST_BYTES + 1) as u64).read_to_string(&mut input)?;
            let result = execute(&input)?;
            println!("{}", serde_json::to_string(&result)?);
        }
        [cmd] if cmd == "verify-synthetic-links" => {
            use satsisfactory_core::signed::{MAX_REPORT_BYTES, verify_synthetic_links};
            let mut input = String::new();
            std::io::stdin().take((MAX_REPORT_BYTES + 1) as u64).read_to_string(&mut input)?;
            println!("{}", serde_json::to_string(&verify_synthetic_links(&input)?)?);
        }
        [cmd] if cmd == "verify-synthetic-report" => {
            use satsisfactory_core::signed::{MAX_REPORT_BYTES, verify_synthetic_report};
            let mut input = String::new();
            std::io::stdin().take((MAX_REPORT_BYTES + 1) as u64).read_to_string(&mut input)?;
            let result = verify_synthetic_report(&input)?;
            println!("{}", serde_json::to_string(&result)?);
        }
        [cmd, amount] if cmd == "policy" => {
            let p = Panel::for_amount(sats(amount)?)?;
            println!("{}\t{}\t{}", p.quorum(), p.size(), p.reserves());
        }
        [cmd, amount, result] if cmd == "shares" => {
            let s = Shares::for_outcome(sats(amount)?, outcome(result)?)?;
            println!("{}\t{}", s.buyer.get(), s.seller.get());
        }
        [cmd, amount, fee, size, delay] if cmd == "escrow" => {
            let p = Panel::from_size(read(size)?)?;
            let terms = EscrowTerms::new(sats(amount)?, sats(fee)?, p, read(delay)?)?;
            let partial = terms.shares(Outcome::Seller70)?;
            let recovery = terms.recovery_template()?;
            println!("{}\t{}\t{}\t{}\t{}\t{}", terms.funded()?.get(), p.quorum(),
                partial.buyer.get(), partial.seller.get(), recovery.buyer.get(), recovery.seller.get());
        }
        [cmd, amount, numerator, denominator] if cmd == "fee" => {
            println!("{}", sats(amount)?.ceil_fraction(read(numerator)?, read(denominator)?)?.get());
        }
        [cmd, amount, per_juror, open, deadline, now, votes @ ..] if cmd == "tally-fixture" => {
            let mut tally = Tally::new(sats(amount)?, sats(per_juror)?, read(open)?, read(deadline)?)?;
            for vote in votes {
                let v: Vec<&str> = vote.split(':').collect();
                let [slot, target, signed, observed] = v.as_slice() else { return Err("invalid fixture vote".into()); };
                tally.submit_validated_fixture(read(slot)?, outcome(target)?, read(signed)?, read(observed)?)?;
            }
            let r = tally.finalize(read(now)?)?;
            println!("{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}", r.verdict.map_or("none", name),
                r.counts[0], r.counts[1], r.counts[2], r.completed, r.equivocated, r.missing, r.compensation.get());
        }
        _ => return Err("usage: verify-beneficiary-proofs TRUSTED_CONTEXT EVENTS LND_PROOFS | verify-lnd-proof EVENT_ID EXPECTED_NODE_PUBKEY SIGNATURE | verify-reward-bindings TRUSTED_CONTEXT_JSON (canonical event array stdin) | rpc-doctor (running isolated Docker lab, read-only) | verify-regtest-report SUMMARY_JSON REWARDS_JSON | regtest-fixture (canonical synthetic JSON on stdin) | verify-synthetic-report (canonical JSON on stdin) | policy AMOUNT | shares AMOUNT OUTCOME | escrow AMOUNT FEE SIZE DELAY | fee AMOUNT NUM DEN | tally-fixture AMOUNT PAY OPEN DEADLINE NOW [SLOT:OUTCOME:SIGNED:OBSERVED ...]".into()),
    }
    Ok(())
}
fn main() -> std::process::ExitCode {
    let a: Vec<_> = std::env::args().skip(1).collect();
    match run(&a) {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("rejected: {e}");
            std::process::ExitCode::FAILURE
        }
    }
}
