//! Combine two independent offline verification gates. Trusted context must
//! come from an independently checked local plan. Not a payment authority.
use crate::lnd_proof::verify_lnd_proof;
use crate::reward_binding::{MAX_BINDING_BYTES, verify_reward_bindings};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

type Result<T> = std::result::Result<T, &'static str>;

/// The same event ID verified against the trusted Nostr context must be signed
/// by the expected LND identity key. No unreported recipients, duplicate proof,
/// missing proof, arbitrary message or untrusted overriding context is allowed.
/// Does not verify an actual invoice, a live chain, daemon or payment itself.
pub fn verify_beneficiary_proofs(context: &str, events: &str, lnd_proofs: &str) -> Result<Value> {
    let binding = verify_reward_bindings(context, events)?;
    let authorizations = binding["authorizations"]
        .as_array()
        .ok_or("invalid binding result")?;
    let mut expected = BTreeMap::new();
    for a in authorizations {
        let id = a["event_id"].as_str().ok_or("missing verified event")?;
        let node = a["lnd_pubkey"].as_str().ok_or("missing verified node")?;
        if expected.insert(id, node).is_some() {
            return Err("duplicate verified event");
        }
    }
    let proofs = crate::json_guard::parse_unique(lnd_proofs.as_bytes(), MAX_BINDING_BYTES)?;
    if serde_json::to_string(&proofs).map_err(|_| "proof serialization")? != lnd_proofs {
        return Err("noncanonical LND proof JSON");
    }
    let proofs = proofs.as_array().ok_or("proof array expected")?;
    if proofs.len() != expected.len() {
        return Err("incomplete proof batch");
    }
    let mut seen = BTreeSet::new();
    for p in proofs {
        let map = p.as_object().ok_or("invalid proof object")?;
        if map.len() != 3
            || !["event_id", "lnd_pubkey", "signature"]
                .iter()
                .all(|k| map.contains_key(*k))
        {
            return Err("unexpected proof shape");
        }
        let event = p["event_id"].as_str().ok_or("invalid event ID")?;
        let node = p["lnd_pubkey"].as_str().ok_or("invalid expected node")?;
        let sig = p["signature"].as_str().ok_or("invalid proof signature")?;
        if expected.get(event) != Some(&node) || !seen.insert(event) {
            return Err("unmatched or duplicate LND proof");
        }
        verify_lnd_proof(event, node, sig)?;
    }
    Ok(
        json!({"schema":"satsisfactory-combined-beneficiary-proof-v1","status":"PASS_SYNTHETIC_DUAL_KEY_BINDING","recipient_count":expected.len(),"nostr_signatures_verified":expected.len(),"lnd_key_signatures_verified":seen.len(),"total_reward_sat":binding["total_reward_sat"],"funds_moved":false,"payment_authority":false,"live_chain_independently_queried":false,"invoice_independently_decoded":false,"proves_independent_humans":false,"limits":"Verified Nostr and matching LND-format event challenge signatures only; trusted context, complete durable replay history, real daemon, invoice, chain, settlement and actual payments must be verified independently."}),
    )
}
