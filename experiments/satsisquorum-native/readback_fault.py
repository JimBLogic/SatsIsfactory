#!/usr/bin/env python3
"""Read only a recorded F2 summary. No network, RPC or restart authority."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import sys

import native2 as base

ORDER = ("actor01", "actor02", "bitcoin")


def verify(report):
    """Check internally consistent final evidence; does not query any daemon."""
    def require(condition, label):
        if not condition:
            raise ValueError(label)

    def is_digest(value):
        return isinstance(value, str) and re.fullmatch(r"[a-f0-9]{64}", value) is not None

    require(report["schema"] == "satsisfactory-native-f2-readback-v1", "schema")
    require(report["status"] == "PASS_REGTEST_F2_READBACK" and report["stage"] == "complete", "incomplete run")
    require(report["network"] == "regtest" and report["real_funds"] is False
            and report["public_p2p"] is False, "wrong network")
    require(report["all_child_processes_stopped"] is True and report["native_loopback_verified"] is True, "cleanup/isolation")
    require(report["automatic_retry"] is False and report["retry_authority"] is False
            and report["production_ready"] is False, "authority")
    require(report["application_response_discarded"] is True, "missing discarded response marker")
    require(report["core_version"] == "/Satoshi:32.1.0/" and report["lnd_versions"] == ["0.21.8-beta commit=v0.21.8-beta"], "versions")
    require(report["upstream_archive_sha256"] == {
        **base.ARCHIVE_PINS, "verified_binary_sha256": {p.name: h for p, h in base.BINARY_PINS.items()}
    }, "binary pins")
    require(report["distinct_node_count"] == 3 and report["channel_capacity_total_sat"] == 2 * base.CAPACITY, "topology")
    require(report["payment_rpc_attempts_reserved"] == 1 and report["payments_verified"] == 1
            and report["distinct_payment_hashes"] == 1 and report["readbacks_verified"] == 6, "counts")
    require(len(report["payments"]) == 1, "payment journal count")
    row = report["payments"][0]
    require(row["state"] == "CONFIRMED_BY_DUAL_READBACK" and row["sender"] == ORDER[0]
            and row["receiver"] == ORDER[1] and row["amount_sat"] == base.PAYMENT
            and is_digest(row["payment_hash_fingerprint"]), "payment journal")
    require(len(report["restart_cycles"]) == 3 and len(report["observations"]) == 3, "restart counts")
    require(report["all_restart_observations_equal"] is True, "disagreement")
    reference = None
    for name, event, observation in zip(ORDER, report["restart_cycles"], report["observations"]):
        require(name == event["node"] == observation["after_restart"], "restart order")
        for field in ("graceful_exit", "old_rpc_unreachable", "reservation_unchanged", "same_topology",
                      "readback_matches", "replay_readback_matches"):
            require(event[field] is True, f"restart field {field}")
        require(event["retry_authority"] is False and event["payment_rpc_attempts_reserved"] == 1, "restart resubmission")
        data = {k: v for k, v in observation.items() if k != "after_restart"}
        if reference is None:
            reference = data
        require(data == reference, "observation mismatch")
        require(data["sender_state"] == "SUCCEEDED" and data["receiver_state"] == "SETTLED"
                and data["retry_authority"] is False, "settlement evidence")
        require(data["payment_hash_fingerprint"] == row["payment_hash_fingerprint"]
                and data["amount_sat"] == base.PAYMENT and data["recipient_credit_sat"] == base.PAYMENT, "payment value")
        require(data["sender_payment_records"] == 1 and data["other_payment_records"] == 0, "completed history count")
        fee = data["fee_msat"]
        require(type(fee) is int and 0 <= fee <= base.FEE_CAP * 1000, "fee")
        debit = data["sender_debit_sat"]
        require(type(debit) is int and base.PAYMENT + fee // 1000 <= debit <= base.PAYMENT + (fee + 999) // 1000, "sender debit")
        balances = data["actor_balances_sat"]
        require(set(balances) == set(ORDER[:2]) and all(type(v) is int and v >= 0 for v in balances.values()), "balances")
        require(report["before_channels"][ORDER[0]]["local_sat"] - balances[ORDER[0]] == debit, "sender balance delta")
        require(balances[ORDER[1]] - report["before_channels"][ORDER[1]]["local_sat"] == base.PAYMENT, "receiver balance delta")
        topology = data["topology"]
        keys = topology["node_fingerprints"]
        require(type(topology["height"]) is int and topology["height"] >= 1 and is_digest(topology["tip_fingerprint"]), "chain evidence")
        require(set(keys) == set(base.NODES) and len(set(keys.values())) == 3
                and all(is_digest(v) for v in keys.values()), "identity evidence")
        require(keys == report["node_identity_fingerprints"], "identity changed")
        points = topology["funding"]
        expected = report["funding_proofs"]
        require(len(expected) == len(points) == 2, "funding count")
        require(len({x["fingerprint"] for x in points}) == 2 and
                all(x["capacity_sat"] == base.CAPACITY and is_digest(x["fingerprint"]) for x in points), "funding evidence")
        require(points == [{"actor": x["actor"], "fingerprint": x["funding_point_fingerprint"],
                            "capacity_sat": x["capacity_sat"]} for x in expected], "funding changed")
    return {
        "status": "PASS_RECORDED_F2_ASSERTIONS_ONLY",
        "live_daemons_queried": False, "retry_authority": False,
        "regtest_only": True, "payments_verified_in_source_report": 1,
        "graceful_restart_cycles_recorded": 3, "dual_readbacks_recorded": 6,
        "amount_sat": reference["amount_sat"], "fee_msat": reference["fee_msat"],
        "sender_debit_sat": reference["sender_debit_sat"], "recipient_credit_sat": reference["recipient_credit_sat"],
        "chain_height": reference["topology"]["height"],
        "all_child_processes_stopped": True,
    }



def verify_stop(report):
    """Classify a stopped post-dispatch reservation; no payment conclusion."""
    def require(condition, label):
        if not condition:
            raise ValueError(label)
    require(report["schema"] == "satsisfactory-native-f2-readback-v1", "schema")
    require(report["status"] in ("STOP_NO_RETRY", "STOP_RESOURCE_NO_RETRY")
            and report["stage"] != "complete", "not a stopped incomplete run")
    require(report["network"] == "regtest" and report["real_funds"] is False
            and report["public_p2p"] is False, "wrong network")
    require(report["automatic_retry"] is False and report["retry_authority"] is False
            and report["production_ready"] is False, "authority")
    require(report["all_child_processes_stopped"] is True, "cleanup not recorded")
    require(report["application_response_discarded"] is True, "no discarded response marker")
    require(report["payment_rpc_attempts_reserved"] == 1 and len(report["payments"]) == 1, "attempt count")
    row = report["payments"][0]
    require(row["state"] == "ATTEMPT_RESERVED" and row["sender"] == ORDER[0]
            and row["receiver"] == ORDER[1] and row["amount_sat"] == base.PAYMENT, "reservation missing")
    require(isinstance(row["payment_hash_fingerprint"], str)
            and re.fullmatch(r"[a-f0-9]{64}", row["payment_hash_fingerprint"]), "payment fingerprint")
    require(not report.get("payments_verified", 0), "unexpected final confirmation")
    return {
        "status": "RECORDED_STOP_NO_RETRY",
        "source_status": report["status"],
        "stage": report["stage"],
        "live_daemons_queried": False,
        "regtest_only": True,
        "payment_rpc_attempts_reserved": 1,
        "payment_outcome": "UNCONFIRMED_REQUIRES_INDEPENDENT_RECONCILIATION",
        "dual_observation_count": len(report.get("observations", [])),
        "completed_payment_confirmation": False,
        "all_child_processes_stopped": True,
        "retry_authority": False,
    }

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("report", type=Path)
    args = parser.parse_args()
    size = args.report.stat().st_size
    if not 0 < size < 1024 * 1024:
        parser.error("report must be smaller than 1 MiB")
    try:
        raw = args.report.read_bytes()
        report = json.loads(raw)
        stopped = report.get("status", "").startswith("STOP_")
        result = verify_stop(report) if stopped else verify(report)
    except (ValueError, KeyError, TypeError, IndexError) as err:
        print(f"STOP: recorded assertions not verified ({type(err).__name__})", file=sys.stderr)
        return 1
    result["source_report_sha256"] = hashlib.sha256(raw).hexdigest()
    print(json.dumps(result, indent=2, sort_keys=True))
    return 2 if stopped else 0


if __name__ == "__main__":
    raise SystemExit(main())
