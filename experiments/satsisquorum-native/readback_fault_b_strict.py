#!/usr/bin/env python3
"""Optional stricter F2b saved-report schema gate. No node or payment access.

The historical verifier is unchanged. This gate establishes schema and internal
consistency of a local recorded assertion; it cannot establish external truth.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import sys

import native2 as base
from native_fault_readback_b import PAYMENT
from readback_fault_b import verify as historical_verify

MAX_REPORT = 1024 * 1024


def require(condition, label):
    if not condition:
        raise ValueError(label)


def integer(value, label, *, minimum=0, maximum=None):
    require(type(value) is int and value >= minimum
            and (maximum is None or value <= maximum), label)


def boolean(value, label):
    require(type(value) is bool, label)


def obj(value, required, label):
    require(type(value) is dict and all(k in value for k in required), label)


def rows(value, count, label):
    require(type(value) is list and len(value) == count, label)


def fingerprint(value, label):
    require(type(value) is str and re.fullmatch(r"[a-f0-9]{64}", value) is not None, label)


def verify(report):
    """Strict recorded schema check followed by the historical outcome check."""
    obj(report, ("funding_proofs", "node_identity_fingerprints", "before_channels", "payments",
                 "restart_cycles", "observations", "early_channels", "last_channels"), "report object")
    for key in ("distinct_node_count", "channel_capacity_total_sat", "payment_rpc_attempts_reserved", "channel_samples"):
        integer(report[key], key)
    for key in ("payments_verified", "distinct_payment_hashes"):
        if key in report:
            integer(report[key], key, maximum=1)
    for key in ("real_funds", "public_p2p", "all_child_processes_stopped", "native_loopback_verified",
                "retry_authority", "automatic_retry", "production_ready", "application_response_discarded",
                "history_unchanged", "history_match", "transport_ready", "completed_payment_confirmation"):
        boolean(report[key], key)
    rows(report["funding_proofs"], len(base.ACTORS), "funding proof rows")
    funding_keys = set()
    for actor, row in zip(base.ACTORS, report["funding_proofs"]):
        obj(row, ("actor", "funding_point_fingerprint", "confirmations", "capacity_sat"), "funding proof fields")
        require(row["actor"] == actor, "funding proof roster")
        fingerprint(row["funding_point_fingerprint"], "funding proof fingerprint")
        funding_keys.add(row["funding_point_fingerprint"])
        integer(row["confirmations"], "funding proof confirmations", minimum=1)
        integer(row["capacity_sat"], "funding proof capacity", minimum=base.CAPACITY, maximum=base.CAPACITY)
    require(len(funding_keys) == len(base.ACTORS), "distinct funding proof fingerprints")
    identities = report["node_identity_fingerprints"]
    require(type(identities) is dict and set(identities) == set(base.NODES), "node identity roster")
    for value in identities.values():
        fingerprint(value, "node identity fingerprint")
    require(len(set(identities.values())) == len(base.NODES), "distinct node fingerprints")
    before = report["before_channels"]
    require(type(before) is dict and set(before) == set(base.ACTORS), "before channels roster")
    for row in before.values():
        keys = ("local_sat", "remote_sat", "local_reserve_sat", "remote_reserve_sat")
        obj(row, keys, "before channel fields")
        for key in keys:
            integer(row[key], key, maximum=base.CAPACITY)
    rows(report["payments"], 1, "payment reservations")
    journal = report["payments"][0]
    obj(journal, ("amount_sat", "payment_hash_fingerprint"), "reservation fields")
    integer(journal["amount_sat"], "reservation amount", minimum=PAYMENT, maximum=PAYMENT)
    fingerprint(journal["payment_hash_fingerprint"], "payment fingerprint")
    rows(report["restart_cycles"], 1, "restart rows")
    rows(report["observations"], 2, "history rows")
    for row in report["observations"]:
        keys = ("sender_complete_and_incomplete_record_count", "other_complete_and_incomplete_record_count",
                "receiver_record_paid_sat", "sender_state", "sender_record_amount_sat", "sender_record_fee_msat",
                "matching_dual_history", "retry_authority", "payment_hash_fingerprint")
        obj(row, keys, "history row fields")
        count = row["sender_complete_and_incomplete_record_count"]
        integer(count, "sender history count", maximum=1)
        integer(row["other_complete_and_incomplete_record_count"], "other history count", maximum=0)
        integer(row["receiver_record_paid_sat"], "receiver observed amount")
        fingerprint(row["payment_hash_fingerprint"], "history fingerprint")
        boolean(row["matching_dual_history"], "history match flag")
        boolean(row["retry_authority"], "history retry authority")
        if row["sender_state"] == "NO_RECORD":
            require(count == 0 and row["sender_record_amount_sat"] is None, "no record consistency")
        else:
            require(count == 1, "sender record count consistency")
            integer(row["sender_record_amount_sat"], "sender observed amount", minimum=PAYMENT, maximum=PAYMENT)
        if row["sender_state"] == "SUCCEEDED":
            integer(row["sender_record_fee_msat"], "sender observed fee", maximum=base.FEE_CAP * 1000)
        else:
            require(row["sender_record_fee_msat"] is None, "unconfirmed record fee")
    for channels in (report["early_channels"], report["last_channels"]):
        obj(channels, ("same_chain_and_funding", "channel_gate_ready", "sender_debit_sat", "receiver_credit_sat", "readings"), "channel report fields")
        for key in ("same_chain_and_funding", "channel_gate_ready"):
            boolean(channels[key], key)
        # A recorded STOP may have negative deltas; the historical verifier
        # recomputes them. Do not construe a valid signed integer as payment.
        for key in ("sender_debit_sat", "receiver_credit_sat"):
            require(type(channels[key]) is int, key)
        rows(channels["readings"], len(base.ACTORS), "channel readings")
        for row in channels["readings"]:
            obj(row, ("actor_pending_htlcs", "router_pending_htlcs", "actor_unsettled_sat", "router_unsettled_sat",
                      "actor_local_sat", "actor_remote_sat", "router_local_sat", "router_remote_sat"), "channel reading fields")
            for key in ("actor_local_sat", "actor_remote_sat", "router_local_sat", "router_remote_sat"):
                integer(row[key], key, maximum=base.CAPACITY)
            for key in ("actor_pending_htlcs", "router_pending_htlcs", "actor_unsettled_sat", "router_unsettled_sat"):
                integer(row[key], key)
    result = historical_verify(report)
    # The producer omits distinct_payment_hashes on a STOP. If present it
    # must agree with final confirmation; do not manufacture a missing count.
    if result["completed_payment_confirmation"]:
        require(report.get("distinct_payment_hashes") == 1, "confirmed distinct payment count")
    else:
        require(report.get("distinct_payment_hashes", 0) == 0, "stopped distinct payment count")
    return {**result, "strict_recorded_schema_gate": True, "external_authenticity_proven": False}


def unique_fields(pairs):
    obj = {}
    for key, value in pairs:
        require(key not in obj, "duplicate JSON key")
        obj[key] = value
    return obj


def reject_constant(value):
    raise ValueError("nonfinite JSON value")


def read(path):
    require(path.is_file() and not path.is_symlink(), "bounded local regular file required")
    with path.open("rb") as handle:
        raw = handle.read(MAX_REPORT)
    require(0 < len(raw) < MAX_REPORT, "report must be smaller than 1 MiB")
    report = json.loads(raw, object_pairs_hook=unique_fields, parse_constant=reject_constant)
    result = verify(report)
    return {**result, "source_report_sha256": hashlib.sha256(raw).hexdigest()}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path)
    args = parser.parse_args()
    try:
        result = read(args.report)
    except (ValueError, KeyError, TypeError, IndexError, OSError, RecursionError) as err:
        print(f"STOP: recorded strict schema not verified ({type(err).__name__})", file=sys.stderr)
        return 1
    print(json.dumps(result, indent=2, sort_keys=True))
    return 0 if result["completed_payment_confirmation"] else 2


if __name__ == "__main__":
    raise SystemExit(main())
