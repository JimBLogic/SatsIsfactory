#!/usr/bin/env python3
"""Read private artifacts from a completed mining500 PASS; export opaque bindings.

No wallet access, daemon launch, chain mutation, network requests or retries.
An association derived after a PASS is not independent proof of ownership.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re


EXPECTED_TOTALS = {
    "participant_coinbases": 500,
    "distinct_addresses": 500,
    "mature_participant_outputs": 500,
    "chain_tip_height": 600,
    "extra_blocks": 100,
    "minimum_confirmations": 101,
    "max_confirmations": 600,
    "participant_minted_sats": 1_339_375_000_000,
    "participant_retained_20pct_sats": 267_875_000_000,
    "liquidity_budget_80pct_sats": 1_071_500_000_000,
    "excluded_maturity_rewards_sats": 62_187_500_000,
    "peer_connections": 0,
    "wallets": 1,
    "actual_channels_opened": 0,
}
EXPECTED_BUCKETS = {
    "5000000000": 149,
    "2500000000": 150,
    "1250000000": 150,
    "625000000": 51,
}
PINS = {
    "core_binary_sha256": "580ac61190154da31aac3f82d13c4254ef453d70e1bf2c39d338dac5129c92ac",
    "core_archive_sha256": "61545c17c3120fb7412f896d248b11993af04ec8817aad3649c55b2afb044963",
}
HEX = re.compile(r"[0-9a-f]{64}")
ADDRESS = re.compile(r"bcrt1q[023456789acdefghjklmnpqrstuvwxyz]{38}")


def require(condition):
    if not condition:
        raise ValueError("Invalid mining500 source artifacts")


def no_duplicate_keys(pairs):
    result = {}
    for key, value in pairs:
        require(key not in result)
        result[key] = value
    return result


def read_json(path, limit):
    require(path.is_file() and not path.is_symlink())
    require(path.stat().st_size <= limit)
    return json.loads(path.read_text(encoding="utf-8"), object_pairs_hook=no_duplicate_keys)


def build_rows(source):
    report = read_json(source / "report.json", 32_768)
    require(isinstance(report, dict) and report.get("result") == "PASS")
    require("failed_stage" not in report and "error_class" not in report)
    require(report.get("scope") == "synthetic local Regtest; one wallet; no spending")
    require(report.get("owned_daemon_stopped") is True
            and report.get("latest_immature_before_extra_blocks") is True)
    for key, expected in EXPECTED_TOTALS.items():
        require(type(report.get(key)) is int and report[key] == expected)
    require(report.get("subsidy_buckets_sats") == EXPECTED_BUCKETS)
    for key, expected in PINS.items():
        require(report.get(key) == expected)
    for key in ("observed_coinbase_commitment_sha256",
                "observed_extra_blocks_commitment_sha256",
                "observed_mature_outputs_commitment_sha256"):
        require(isinstance(report.get(key), str) and HEX.fullmatch(report[key]) is not None)

    private = read_json(source / "private-address-map.json", 128_000)
    require(isinstance(private, list) and len(private) == 500)
    rows, seen_addresses, seen_digests = [], set(), set()
    for height, item in enumerate(private, 1):
        require(isinstance(item, dict) and set(item) == {"height", "participant", "address"})
        require(type(item["height"]) is int and item["height"] == height)
        require(item["participant"] == f"P{height:03d}")
        address = item["address"]
        require(isinstance(address, str) and ADDRESS.fullmatch(address) is not None)
        require(address not in seen_addresses)
        seen_addresses.add(address)
        amount = 5_000_000_000 >> (height // 150)
        label = f"validated-mining500-map-v1|{item['participant']}|{height}|{address}|{amount}|{report['observed_coinbase_commitment_sha256']}"
        commitment = hashlib.sha256(label.encode("ascii")).hexdigest()
        require(commitment not in seen_digests)
        seen_digests.add(commitment)
        rows.append({"height": height, "reward_sats": amount, "output_digest": commitment})
    require(sum(row["reward_sats"] for row in rows) == report["participant_minted_sats"])
    return rows


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input-dir", type=Path, required=True,
                        help="Private completed mining500 directory")
    parser.add_argument("--output", type=Path, required=True,
                        help="New file for exactly 500 opaque commitments; no overwrite")
    args = parser.parse_args()
    try:
        require(not args.output.exists() and not args.output.is_symlink())
        rows = build_rows(args.input_dir)
        os.umask(0o077)
        with args.output.open("x", encoding="utf-8") as out:
            json.dump(rows, out, indent=2)
            out.write("\n")
    except (OSError, ValueError, TypeError, KeyError) as exc:
        # Never expose private content or raw addresses in error text.
        print("STOP: readback rejected (" + type(exc).__name__ + ")")
        return 1
    print("PASS: exported 500 bounded opaque commitments; source report and map only; no chain or ownership assertion.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
