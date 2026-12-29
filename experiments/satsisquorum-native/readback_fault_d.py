#!/usr/bin/env python3
"""Read only recorded F2d quiescent process-crash assertions; no live authority."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import sys

import native2 as base
from native_fault_readback_b import channel_gate_ready
from native_fault_readback import SENDER, RECEIVER
from native_fault_readback_d import PAYMENT, evaluate

ORDER = (SENDER,)

PHASES = ("drain_before_owned_crash", "drain_after_owned_crash")


def verify(report):
    """Validate recorded internally consistent quiescent crash PASS, not daemon authenticity."""
    def require(condition, label):
        if not condition:
            raise ValueError(label)
    def uint(v):
        return type(v) is int and v >= 0
    def exact(v, expected):
        return type(v) is int and v == expected
    def digest(v):
        return isinstance(v, str) and re.fullmatch(r"[a-f0-9]{64}", v) is not None
    require(report["schema"] == "satsisfactory-native-f2d-quiescent-crash-v1", "schema")
    require(report["status"] == "PASS_REGTEST_F2D_QUIESCENT_PROCESS_CRASH" and report["stage"] == "complete", "not a complete quiescent crash")
    require(report["network"] == "regtest" and report["public_p2p"] is False
            and report["real_funds"] is False, "network")
    require(report["production_ready"] is False and report["automatic_retry"] is False
            and report["retry_authority"] is False, "authority")
    require(report["all_child_processes_stopped"] is True and report["native_loopback_verified"] is True, "cleanup/isolation")
    require(report["application_response_discarded"] is True, "discard marker")
    require(report["core_version"] == "/Satoshi:32.1.0/"
            and report["lnd_versions"] == ["0.21.8-beta commit=v0.21.8-beta"], "versions")
    require(report["upstream_archive_sha256"] == {
        **base.ARCHIVE_PINS, "verified_binary_sha256": {p.name: h for p, h in base.BINARY_PINS.items()}
    }, "binary pins")
    require(exact(report["distinct_node_count"], 3) and exact(report["channel_capacity_total_sat"], 200000), "topology counts")
    keys = report["node_identity_fingerprints"]
    require(set(keys) == set(base.NODES) and len(set(keys.values())) == 3 and all(digest(v) for v in keys.values()),
            "node identity roster")
    funding = report["funding_proofs"]
    require([x["actor"] for x in funding] == list(base.ACTORS)
            and len({x["funding_point_fingerprint"] for x in funding}) == 2, "funding roster")
    require(all(digest(x["funding_point_fingerprint"]) and exact(x["capacity_sat"], base.CAPACITY)
                and uint(x["confirmations"]) and x["confirmations"] >= 1 for x in funding), "funding proof")
    require(exact(report["payment_rpc_attempts_reserved"], 1) and exact(report["payments_verified"], 1)
            and exact(report["distinct_payment_hashes"], 1) and len(report["payments"]) == 1, "payment counts")
    row = report["payments"][0]
    require(row["sender"] == SENDER and row["receiver"] == RECEIVER and exact(row["amount_sat"], PAYMENT)
            and row["state"] == "CONFIRMED_BY_DUAL_READBACK" and digest(row["payment_hash_fingerprint"]), "payment journal")
    require(report["history_match"] is True and report["transport_ready"] is True and report["completed_payment_confirmation"] is True
            and report["owned_sender_crash_reconciled"] is True
            and report["payment_outcome"] == "MATCHING_DUAL_HISTORY_AND_BALANCE_AFTER_QUIESCENT_PROCESS_CRASH", "final flags")
    require([x["node"] for x in report["restart_cycles"]] == list(ORDER), "restart order")
    for event in report["restart_cycles"]:
        require(event["graceful_exit"] is False and event["termination_signal"] == "SIGKILL"
                and event["expected_signal_exit_observed"] is True, "owned crash signal evidence")
        for name in ("old_rpc_unreachable", "reservation_unchanged", "same_complete_snapshot_after_restart"):
            require(event[name] is True, f"restart {name}")
        require(event["retry_authority"] is False, "restart authority")
    require(report["actual_inflight_failure_tested"] is False and report["physical_power_loss_tested"] is False,
            "scope overstated")
    require(exact(report["stable_snapshots_required"], 2), "stable gate threshold")
    require([x["phase"] for x in report["stable_gate_results"]] == list(PHASES), "stable gate phases")
    before = report["before_channels"]
    require(set(before) == set(base.ACTORS) and all(uint(before[n]["local_sat"]) for n in before), "initial balances")

    def snapshot(s):
        history, channels = s["history"], s["channels"]
        require(history["sender_state"] == "SUCCEEDED" and history["receiver_state"] == "SETTLED"
                and history["matching_dual_history"] is True and history["retry_authority"] is False, "history states")
        require(history["payment_hash_fingerprint"] == row["payment_hash_fingerprint"], "history binding")
        require(exact(history["sender_complete_and_incomplete_record_count"], 1)
                and exact(history["other_complete_and_incomplete_record_count"], 0)
                and exact(history["sender_record_amount_sat"], PAYMENT)
                and exact(history["receiver_record_paid_sat"], PAYMENT), "history amounts/counts")
        fee = history["sender_record_fee_msat"]
        require(uint(fee) and fee <= base.FEE_CAP * 1000, "fee")
        require(channels["same_chain_and_funding"] is True and exact(channels["confirmed_unspent_funding_count"], 2),
                "chain funding checks")
        require([r["actor"] for r in channels["readings"]] == list(base.ACTORS), "channel roster")
        for r in channels["readings"]:
            require(all(type(r[k]) is bool for k in ("actor_active", "router_active", "reciprocal_balances")), "channel flags")
            amount_keys = ("actor_pending_htlcs", "router_pending_htlcs", "actor_unsettled_sat", "router_unsettled_sat",
                           "actor_local_sat", "actor_remote_sat", "router_local_sat", "router_remote_sat")
            require(all(uint(r[k]) for k in amount_keys), "channel amounts")
            reciprocal = r["actor_local_sat"] == r["router_remote_sat"] and r["actor_remote_sat"] == r["router_local_sat"]
            require(r["reciprocal_balances"] is reciprocal, "reciprocal flag")
        require(channels["channel_gate_ready"] is channel_gate_ready(channels["readings"]), "channel gate flag")
        a, b = channels["readings"]
        require(uint(channels["sender_debit_sat"]) and before["actor01"]["local_sat"] - a["actor_local_sat"] == channels["sender_debit_sat"],
                "sender delta")
        require(uint(channels["receiver_credit_sat"]) and b["actor_local_sat"] - before["actor02"]["local_sat"] == channels["receiver_credit_sat"],
                "receiver delta")
        return evaluate(history, channels)
    reference = report["stable_gate_results"][0]["last"]
    for phase in report["stable_gate_results"]:
        require(phase["status"] == "STABLE_COMPLETE" and uint(phase["samples"]) and phase["samples"] >= 2
                and exact(phase["stable_identical_snapshots"], 2), "stable gate metadata")
        snapshot(phase["first"])
        require(snapshot(phase["last"]) == ("MATCHING_DUAL_HISTORY_AND_BALANCE", True), "last snapshot not complete")
        require(phase["last"] == reference, "changed complete snapshot")
        if phase["samples"] == 2:
            require(phase["first"] == phase["last"], "two-sample gate inconsistent")
    return {
        "status": "PASS_RECORDED_F2D_ASSERTIONS_ONLY", "live_daemons_queried": False,
        "retry_authority": False, "real_funds": False, "quiescent_process_crash_only": True,
        "completed_owned_crash_restart_cycles_recorded": len(ORDER), "stable_gate_count": len(PHASES),
        "snapshot_samples_recorded": sum(p["samples"] for p in report["stable_gate_results"]),
        "stable_identical_snapshots_recorded": sum(p["stable_identical_snapshots"] for p in report["stable_gate_results"]),
        "confirmed_unspent_funding_count_recorded": 2, "payments_verified_in_source_report": 1,
        "amount_sat": PAYMENT, "fee_msat": reference["history"]["sender_record_fee_msat"],
        "sender_debit_sat": reference["channels"]["sender_debit_sat"],
        "receiver_credit_sat": reference["channels"]["receiver_credit_sat"],
        "all_child_processes_stopped": True,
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
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
