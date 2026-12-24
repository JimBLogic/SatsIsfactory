//! Offline signed synthetic allocation fixtures. No wallet, relay, or network.
//! A Nostr signature commits to an allocation assertion, not Bitcoin spend
//! authority. Test keys, events and allocation fingerprints never leave memory.

use nostr::prelude::*;
use serde_json::{Value, json};
use std::collections::BTreeSet;
use std::error::Error;

type LabResult<T> = Result<T, Box<dyn Error + Send + Sync>>;
const PARTICIPANTS: usize = 500;
const COIN: u64 = 100_000_000;
const ABOUT: &str = "OFFLINE SYNTHETIC SatsIsquorum mining allocation fixture; not a human, public account, or independent miner";
const ALLOCATION_KIND: Kind = Kind::Custom(30078);

fn require(ok: bool, message: &'static str) -> LabResult<()> {
    if ok { Ok(()) } else { Err(message.into()) }
}

fn subsidy(height: usize) -> u64 {
    // Default Bitcoin Core Regtest subsidy halving interval, not mainnet.
    (50 * COIN) >> (height / 150)
}

pub(crate) fn fixture_alias(height: usize) -> String {
    let names = [
        "Alice",
        "Bob",
        "Faketoshi",
        "Carol",
        "Dave",
        "Erin",
        "Frank",
        "Grace",
    ];
    let name = names[(height - 1) % names.len()];
    format!("SYNTHETIC-{name}-{height:03}")
}

#[derive(Clone)]
struct Allocation {
    height: usize,
    reward: u64,
    output_digest: Option<String>,
}

/// Produce a signed *planned* allocation fixture; does not launch Bitcoin
/// Core or prove any output exists.
pub fn run() -> LabResult<Value> {
    let allocations = (1..=PARTICIPANTS)
        .map(|height| Allocation {
            height,
            reward: subsidy(height),
            output_digest: None,
        })
        .collect();
    execute(allocations, false)
}

/// Accept a private, independently produced readback JSON array with one row
/// per isolated synthetic coinbase: height, reward_sats, output_digest.
/// Signing such a row is an after-the-fact association. The caller must
/// validate the readback against Core; this function validates only shape,
/// uniqueness and expected subsidy values. It cannot prove BTC ownership.
pub fn run_with_readback(readback: &Value) -> LabResult<Value> {
    let rows = readback.as_array().ok_or("expected readback array")?;
    require(rows.len() == PARTICIPANTS, "expected exactly 500 rows")?;
    let mut allocations = Vec::with_capacity(PARTICIPANTS);
    let mut digests = BTreeSet::new();
    for (i, row) in rows.iter().enumerate() {
        let obj = row.as_object().ok_or("invalid readback row")?;
        require(obj.len() == 3, "unexpected readback fields")?;
        let height = i + 1;
        require(
            row["height"].as_u64() == Some(height as u64),
            "readback heights not contiguous",
        )?;
        let reward = row["reward_sats"].as_u64().ok_or("invalid reward")?;
        require(reward == subsidy(height), "unexpected coinbase subsidy")?;
        let digest = row["output_digest"]
            .as_str()
            .ok_or("missing output digest")?;
        require(
            digest.len() == 64
                && digest
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)),
            "invalid opaque digest",
        )?;
        require(digests.insert(digest), "duplicate output digest")?;
        allocations.push(Allocation {
            height,
            reward,
            output_digest: Some(digest.to_owned()),
        });
    }
    execute(allocations, true)
}

fn execute(allocations: Vec<Allocation>, readback_association: bool) -> LabResult<Value> {
    let mut pubkeys = BTreeSet::new();
    let mut names = BTreeSet::new();
    let mut event_ids = BTreeSet::new();
    let mut totals = [0u64; 3];
    let mut modified_rejections = 0;
    for allocation in allocations {
        let keys = Keys::generate();
        let name = fixture_alias(allocation.height);
        require(pubkeys.insert(keys.public_key()), "duplicate pubkey")?;
        require(names.insert(name.clone()), "duplicate alias")?;
        let profile = Metadata::new().name(name.clone()).about(ABOUT);
        let event = EventBuilder::metadata(&profile).sign_with_keys(&keys)?;
        event.verify()?;
        let meta: Value = serde_json::from_str(&event.content)?;
        require(
            event.kind == Kind::Metadata
                && event.pubkey == keys.public_key()
                && meta["name"] == name
                && meta["about"] == ABOUT,
            "metadata binding mismatch",
        )?;
        require(event_ids.insert(event.id), "duplicate metadata event")?;

        let reserve = allocation.reward / 5;
        let budget = allocation.reward - reserve;
        require(reserve * 5 == allocation.reward, "non-integral reserve")?;
        let content = json!({
            "synthetic": true,
            "source": if readback_association { "caller-supplied-readback" } else { "planned-default-regtest-subsidy" },
            "alias": name,
            "height": allocation.height,
            "reward_sats": allocation.reward,
            "reserve_sats": reserve,
            "liquidity_budget_sats": budget,
            "opaque_address_or_output_binding_commitment": allocation.output_digest,
            "metadata_event_id": event.id.to_hex(),
            "spend_authority_proven": false,
        });
        let signed = EventBuilder::new(ALLOCATION_KIND, content.to_string())
            .tag(Tag::identifier(format!(
                "offline-synthetic-allocation-{}",
                allocation.height
            )))
            .sign_with_keys(&keys)?;
        signed.verify()?;
        require(
            signed.kind == ALLOCATION_KIND
                && signed.pubkey == keys.public_key()
                && serde_json::from_str::<Value>(&signed.content)? == content,
            "allocation commitment binding mismatch",
        )?;
        require(event_ids.insert(signed.id), "duplicate allocation event")?;
        let mut tampered = signed;
        tampered.content.push(' ');
        require(
            tampered.verify().is_err(),
            "modified allocation signature accepted",
        )?;
        modified_rejections += 1;

        totals[0] = totals[0]
            .checked_add(allocation.reward)
            .ok_or("reward overflow")?;
        totals[1] = totals[1].checked_add(reserve).ok_or("reserve overflow")?;
        totals[2] = totals[2].checked_add(budget).ok_or("budget overflow")?;
    }
    require(
        pubkeys.len() == PARTICIPANTS
            && names.len() == PARTICIPANTS
            && event_ids.len() == PARTICIPANTS * 2,
        "wrong fixture cardinality",
    )?;
    require(
        totals[1] + totals[2] == totals[0],
        "allocation conservation failure",
    )?;
    Ok(json!({
        "synthetic_nostr_identities": pubkeys.len(),
        "unique_aliases": names.len(),
        "signed_metadata_verified": pubkeys.len(),
        "signed_allocation_commitments_verified": pubkeys.len(),
        "tampered_allocation_rejections": modified_rejections,
        "distinct_events_verified": event_ids.len(),
        "first_height": 1,
        "last_height": PARTICIPANTS,
        "regtest_default_halving_interval": 150,
        "allocation_total_sats": totals[0],
        "reserve_share_pct": 20,
        "reserve_sats": totals[1],
        "liquidity_budget_share_pct": 80,
        "liquidity_budget_sats": totals[2],
        "association": if readback_association {
            "AFTER_READBACK_ASSERTION_SIGNED; caller-supplied mapping; no independent blockchain verification"
        } else {
            "PLANNED_HEIGHT_AND_SUBSIDY_ONLY; no coinbase outpoint linked"
        },
        "coinbase_readback_verified_by_module": false,
        "coinbase_spend_authority_proven": false,
        "independent_miners_proven": false,
        "lightning_channels_funded_by_module": false,
        "public_network_or_relay_used": false,
        "private_keys_exported": false,
        "identities_or_output_digests_exported": false,
        "actual_funds_used": false
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_subsidy_epochs_and_conservation() -> LabResult<()> {
        assert_eq!(subsidy(149), 50 * COIN);
        assert_eq!(subsidy(150), 25 * COIN);
        assert_eq!(subsidy(299), 25 * COIN);
        assert_eq!(subsidy(300), 12 * COIN + COIN / 2);
        assert_eq!(subsidy(449), 12 * COIN + COIN / 2);
        assert_eq!(subsidy(450), 6 * COIN + COIN / 4);
        let report = run()?;
        let total = 149 * 50 * COIN
            + 150 * 25 * COIN
            + 150 * (12 * COIN + COIN / 2)
            + 51 * (6 * COIN + COIN / 4);
        assert_eq!(report["allocation_total_sats"], total);
        assert_eq!(report["reserve_sats"], total / 5);
        assert_eq!(report["liquidity_budget_sats"], total - total / 5);
        assert_eq!(report["signed_metadata_verified"], 500);
        assert_eq!(report["signed_allocation_commitments_verified"], 500);
        assert_eq!(report["tampered_allocation_rejections"], 500);
        assert_eq!(report["distinct_events_verified"], 1000);
        assert_eq!(report["coinbase_readback_verified_by_module"], false);
        assert_eq!(report["coinbase_spend_authority_proven"], false);
        Ok(())
    }

    fn sample_readback() -> Value {
        Value::Array(
            (1..=PARTICIPANTS)
                .map(|height| {
                    json!({
                        "height": height,
                        "reward_sats": subsidy(height),
                        "output_digest": format!("{height:064x}"),
                    })
                })
                .collect(),
        )
    }

    #[test]
    fn readback_association_is_labeled_and_does_not_export_digests() -> LabResult<()> {
        let report = run_with_readback(&sample_readback())?;
        assert_eq!(report["signed_allocation_commitments_verified"], 500);
        assert_eq!(report["coinbase_readback_verified_by_module"], false);
        assert_eq!(report["identities_or_output_digests_exported"], false);
        assert!(
            report
                .to_string()
                .contains("AFTER_READBACK_ASSERTION_SIGNED")
        );
        Ok(())
    }

    #[test]
    fn invalid_readback_fails_before_signing() {
        let mut rows = sample_readback();
        rows[149]["reward_sats"] = json!(50 * COIN);
        assert!(run_with_readback(&rows).is_err());
        let mut rows = sample_readback();
        rows[1]["output_digest"] = rows[0]["output_digest"].clone();
        assert!(run_with_readback(&rows).is_err());
        let mut rows = sample_readback();
        rows[1]["height"] = json!(1);
        assert!(run_with_readback(&rows).is_err());
        let mut rows = sample_readback();
        rows[0]["private_key"] = json!("unexpected");
        assert!(run_with_readback(&rows).is_err());
    }
}
