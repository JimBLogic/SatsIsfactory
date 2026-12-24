//! Offline association of 500 synthetic Nostr identities to caller-supplied
//! sanitized Regtest coinbase readback commitments. No RPC or payment authority.
#![forbid(unsafe_code)]
use serde_json::Value;
use std::{io::Read, path::Path, process::ExitCode};

const MAX_READBACK_BYTES: u64 = 256 * 1024;

fn run() -> Result<Value, &'static str> {
    let args: Vec<_> = std::env::args_os().collect();
    if args.len() != 2 {
        return Err("expected one local sanitized readback JSON file");
    }
    let path = Path::new(&args[1]);
    let md = std::fs::symlink_metadata(path).map_err(|_| "local readback unavailable")?;
    if !md.is_file() || md.len() > MAX_READBACK_BYTES {
        return Err("readback must be a bounded regular file");
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .map_err(|_| "readback open failed")?
        .take(MAX_READBACK_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| "readback read failed")?;
    if bytes.len() as u64 > MAX_READBACK_BYTES {
        return Err("readback limit exceeded");
    }
    let value: Value = serde_json::from_slice(&bytes).map_err(|_| "invalid readback JSON")?;
    satsisquorum::mined_identities::run_with_readback(&value)
        .map_err(|_| "synthetic allocation commitment validation failed")
}

fn main() -> ExitCode {
    match run().and_then(|result| {
        serde_json::to_string_pretty(&result).map_err(|_| "report serialization failed")
    }) {
        Ok(result) => {
            println!("{result}");
            ExitCode::SUCCESS
        }
        Err(reason) => {
            eprintln!("STOP: {reason}");
            ExitCode::FAILURE
        }
    }
}
