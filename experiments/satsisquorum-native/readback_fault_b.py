#!/usr/bin/env python3
"""Verify recorded F2b assertions; never query or control a node."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import sys

import native2 as base
from native_fault_readback_b import PAYMENT, classify, channel_gate_ready


def verify(report):
    def require(condition, label):
        if not condition:
            raise ValueError(label)
    def integer(value):
        return type(value) is int and value >= 0
    require(report["schema"] == "satsisfactory-native-f2b-history-first-v1", "schema")
    require(report["network"] == "regtest" and report["real_funds"] is False
            and report["public_p2p"] is False, "network")
    require(report["core_version"] == "/Satoshi:32.1.0/"
            and report["lnd_versions"] == ["0.21.8-beta commit=v0.21.8-beta"], "versions")
    require(report["upstream_archive_sha256"] == {
        **base.ARCHIVE_PINS, "verified_binary_sha256": {p.name: h for p, h in base.BINARY_PINS.items()}
    }, "binary pins")
    require(report["all_child_processes_stopped"] is True and report["native_loopback_verified"] is True, "cleanup/isolation")
    require(report["retry_authority"] is False and report["automatic_retry"] is False
            and report["production_ready"] is False, "authority")
    require(report["application_response_discarded"] is True and report["payment_rpc_attempts_reserved"] == 1
            and len(report["payments"]) == 1, "attempt reservation")
    journal = report["payments"][0]
    require(journal["amount_sat"] == PAYMENT and journal["sender"] == "actor01" and journal["receiver"] == "actor02"
            and re.fullmatch(r"[a-f0-9]{64}", journal["payment_hash_fingerprint"]), "payment reservation")
    require(report["distinct_node_count"] == 3 and report["channel_capacity_total_sat"] == 200000, "topology")
    require(len(report["funding_proofs"]) == 2, "funding proofs count")
    require(len(report["restart_cycles"]) == 1, "restart count")
    restart = report["restart_cycles"][0]
    require(restart["node"] == "actor01" and restart["graceful_exit"] is True
            and restart["old_rpc_unreachable"] is True and restart["retry_authority"] is False, "restart evidence")
    early, late = report["observations"]
    require(early["phase"] == "before_channel_gate" and late["phase"] == "after_channel_gate", "readback phases")
    data = []
    for row in (early, late):
        require(row["retry_authority"] is False and row["payment_hash_fingerprint"] == journal["payment_hash_fingerprint"],
                "history binding")
        require(row["other_complete_and_incomplete_record_count"] == 0
                and row["sender_complete_and_incomplete_record_count"] in (0, 1), "history count")
        require(row["sender_state"] in ("NO_RECORD", "UNKNOWN", "IN_FLIGHT", "SUCCEEDED", "FAILED")
                and row["receiver_state"] in ("OPEN", "SETTLED", "CANCELED", "ACCEPTED"), "history states")
        require(integer(row["receiver_record_paid_sat"]), "receiver amount type")
        if row["matching_dual_history"]:
            require(row["sender_complete_and_incomplete_record_count"] == 1 and
                    row["sender_state"] == "SUCCEEDED" and row["receiver_state"] == "SETTLED"
                    and row["sender_record_amount_sat"] == PAYMENT and row["receiver_record_paid_sat"] == PAYMENT
                    and integer(row["sender_record_fee_msat"]) and row["sender_record_fee_msat"] <= 100000,
                    "history amount, fee, or status mismatch")
        else:
            require(not (row["sender_state"] == "SUCCEEDED" and row["receiver_state"] == "SETTLED"), "contradictory status flag")
        data.append({k: v for k, v in row.items() if k != "phase"})
    unchanged = data[0] == data[1]
    require(report["history_unchanged"] is unchanged and report["history_match"] is data[1]["matching_dual_history"],
            "history verdict")
    require(integer(report["channel_samples"]) and report["channel_samples"] >= 1, "channel sample count")
    for reading in (report["early_channels"], report["last_channels"]):
        require(reading["same_chain_and_funding"] is True, "chain/funding observation")
        require([r["actor"] for r in reading["readings"]] == list(base.ACTORS), "channel roster")
        for r in reading["readings"]:
            require(all(type(r[k]) is bool for k in ("actor_active", "router_active", "reciprocal_balances")), "channel flags")
            amount_keys = ("actor_pending_htlcs", "router_pending_htlcs", "actor_unsettled_sat", "router_unsettled_sat",
                           "actor_local_sat", "actor_remote_sat", "router_local_sat", "router_remote_sat")
            require(all(integer(r[k]) for k in amount_keys), "channel amounts")
            reciprocal = r["actor_local_sat"] == r["router_remote_sat"] and r["actor_remote_sat"] == r["router_local_sat"]
            require(r["reciprocal_balances"] is reciprocal, "reciprocal balance flag")
        ready = channel_gate_ready(reading["readings"])
        require(reading["channel_gate_ready"] is ready, "channel readiness flag")
        a, b = reading["readings"]
        require(report["before_channels"]["actor01"]["local_sat"] - a["actor_local_sat"] == reading["sender_debit_sat"],
                "sender channel delta")
        require(b["actor_local_sat"] - report["before_channels"]["actor02"]["local_sat"] == reading["receiver_credit_sat"],
                "receiver channel delta")
    channels = report["last_channels"]
    outcome, confirmed = classify(data[1], channels, unchanged)
    require(report["payment_outcome"] == outcome and report["completed_payment_confirmation"] is confirmed
            and report["transport_ready"] is channels["channel_gate_ready"], "outcome classification")
    if confirmed:
        require(report["status"] == "PASS_REGTEST_F2B_DUAL_BALANCE" and report["stage"] == "complete"
                and journal["state"] == "CONFIRMED_BY_DUAL_READBACK" and report["payments_verified"] == 1,
                "confirmed classification inconsistent")
    else:
        require(report["status"] == "STOP_F2B_NO_RETRY" and report["stage"] == "finished_observation_no_retry"
                and journal["state"] == "ATTEMPT_RESERVED" and not report.get("payments_verified", 0), "unresolved classification inconsistent")
    return {
        "status": "RECORDED_F2B_COMPLETE" if confirmed else "RECORDED_F2B_STOP_NO_RETRY",
        "source_status": report["status"],
        "live_daemons_queried": False, "retry_authority": False, "real_funds": False,
        "distinct_attempts_reserved": 1, "unchanged_dual_history": unchanged,
        "matching_dual_history": data[1]["matching_dual_history"],
        "sender_state": data[1]["sender_state"], "receiver_state": data[1]["receiver_state"],
        "amount_sat": data[1]["sender_record_amount_sat"],
        "fee_msat": data[1]["sender_record_fee_msat"],
        "sender_debit_sat": channels["sender_debit_sat"], "receiver_credit_sat": channels["receiver_credit_sat"],
        "transport_ready": channels["channel_gate_ready"],
        "completed_payment_confirmation": confirmed,
        "payment_outcome": outcome, "all_child_processes_stopped": True,
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path)
    args = parser.parse_args()
    if not 0 < args.report.stat().st_size < 1024 * 1024:
        parser.error("report must be smaller than 1 MiB")
    try:
        raw = args.report.read_bytes()
        result = verify(json.loads(raw))
    except (ValueError, KeyError, TypeError, IndexError) as err:
        print(f"STOP: recorded assertions not verified ({type(err).__name__})", file=sys.stderr)
        return 1
    result["source_report_sha256"] = hashlib.sha256(raw).hexdigest()
    print(json.dumps(result, indent=2, sort_keys=True))
    return 0 if result["completed_payment_confirmation"] else 2


if __name__ == "__main__":
    raise SystemExit(main())
