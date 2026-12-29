#!/usr/bin/env python3
"""F2d: one deliberate owned sender process crash after a verified drain.

A distinct local Regtest case, not an abrupt in-flight failure or power loss.
Never use a real wallet or old data, and never retry the payment.
"""
import argparse
import hashlib
import json
import os
import signal
import socket
import time
import traceback
from pathlib import Path

import native2 as base
from native_fault_readback import SENDER, RECEIVER
from native_fault_readback_c import PlannedDrainLab

RESULT = Path(__file__).resolve().parent / "actual-f2d-quiescent-process-crash"
PAYMENT = 4321
DRAIN_SECONDS = 45

def evaluate(history, channels, reference_history=None):
    """History disagreement outranks transport pending; no retry authority."""
    if reference_history is not None and history != reference_history:
        return "HISTORY_CHANGED_REQUIRES_RECONCILIATION", False
    if not history["matching_dual_history"]:
        return "HISTORY_NOT_CONFIRMED", False
    if not channels["channel_gate_ready"]:
        return "MATCHING_DUAL_HISTORY_TRANSPORT_PENDING", False
    fee = history["sender_record_fee_msat"]
    if channels["receiver_credit_sat"] != PAYMENT or not PAYMENT + fee // 1000 <= channels["sender_debit_sat"] <= PAYMENT + (fee + 999) // 1000:
        return "BALANCE_MISMATCH_REQUIRES_RECONCILIATION", False
    return "MATCHING_DUAL_HISTORY_AND_BALANCE", True


class QuiescentCrashLab(PlannedDrainLab):
    def __init__(self, path, archive_hashes):
        super().__init__(path, archive_hashes)
        self.report.update(
            schema="satsisfactory-native-f2d-quiescent-crash-v1",
            fixed_test_payment_sat=PAYMENT,
            fault_scope="synthetic application acknowledgement loss, deliberate owned sender SIGKILL only after verified drain",
            actual_inflight_failure_tested=False,
            physical_power_loss_tested=False,
        )

    def observe_history(self, h):
        payments = {}
        for node in base.NODES:
            result = self.ln(node, "listpayments", "--include_incomplete", "--count_total_payments")
            rows = result.get("payments", [])
            # Fresh bounded fixture: exactly the returned complete/incomplete
            # payment records, without silently ignoring a paginated remainder.
            total = base.integer(result["total_num_payments"])
            base.check(total == len(rows), "payment history count incomplete")
            payments[node] = rows
        base.check(not any(payments[n] for n in base.NODES if n != SENDER), "unexpected extra payment history")
        base.check(len(payments[SENDER]) <= 1, "unexpected sender payment count")
        sender = payments[SENDER][0] if payments[SENDER] else None
        if sender is not None:
            base.check(sender["payment_hash"] == h, "unexpected sender payment hash")
        receiver = self.ln(RECEIVER, "lookupinvoice", h)
        sender_state = sender["status"] if sender else "NO_RECORD"
        receiver_state = receiver["state"]
        base.check(sender_state in ("NO_RECORD", "UNKNOWN", "IN_FLIGHT", "SUCCEEDED", "FAILED"),
                   "unexpected sender state")
        base.check(receiver_state in ("OPEN", "SETTLED", "CANCELED", "ACCEPTED"), "unexpected receiver state")
        # A matching history means the two stored records agree on the
        # intended payment. It is not a channel-balance reconciliation.
        amount = base.integer(sender["value_sat"]) if sender else None
        fee = base.integer(sender["fee_msat"]) if sender and sender_state == "SUCCEEDED" else None
        paid = base.integer(receiver["amt_paid_sat"])
        matched = False
        if sender_state == "SUCCEEDED" and receiver_state == "SETTLED":
            base.check(amount == PAYMENT and paid == PAYMENT and fee <= base.FEE_CAP * 1000,
                       "dual history amount/fee mismatch")
            routes = [[hop["pub_key"] for hop in item["route"]["hops"]]
                      for item in sender["htlcs"] if item["status"] == "SUCCEEDED"]
            base.check(routes and all(path == [self.keys["router"], self.keys[RECEIVER]] for path in routes),
                       "wrong confirmed route")
            matched = True
        return {
            "sender_state": sender_state,
            "receiver_state": receiver_state,
            "sender_record_amount_sat": amount,
            "receiver_record_paid_sat": paid,
            "sender_record_fee_msat": fee,
            "sender_complete_and_incomplete_record_count": len(payments[SENDER]),
            "other_complete_and_incomplete_record_count": 0,
            "matching_dual_history": matched,
            "payment_hash_fingerprint": hashlib.sha256(bytes.fromhex(h)).hexdigest(),
            "retry_authority": False,
        }

    def gate(self, label, h, expected, reference=None):
        self.stage(label)
        deadline = time.monotonic() + DRAIN_SECONDS
        samples = 0
        ready_previous = None
        first = None
        while True:
            sample = self.read_complete_snapshot(h, expected)
            samples += 1
            if first is None:
                first = sample
            outcome, ready = evaluate(sample["history"], sample["channels"], reference["history"] if reference else None)
            if ready and reference is not None and sample != reference:
                outcome, ready = "SNAPSHOT_CHANGED_REQUIRES_RECONCILIATION", False
            if ready and ready_previous == sample:
                result = {"phase": label, "status": "STABLE_COMPLETE", "samples": samples,
                          "stable_identical_snapshots": 2, "first": first, "last": sample}
                self.report["stable_gate_results"].append(result)
                self.file_report()
                return sample
            if outcome in ("HISTORY_CHANGED_REQUIRES_RECONCILIATION", "SNAPSHOT_CHANGED_REQUIRES_RECONCILIATION") or time.monotonic() >= deadline:
                self.report["stable_gate_results"].append({"phase": label, "status": outcome, "samples": samples,
                                                           "stable_identical_snapshots": 0, "first": first, "last": sample})
                self.report["payment_outcome"] = outcome
                self.file_report()
                return None
            ready_previous = sample if ready else None
            time.sleep(.5)

    def stop_exact_owned_sender(self):
        self.guard()
        check = base.check
        p = self.procs[SENDER]
        command = self.cmds[SENDER]
        observed = Path(f"/proc/{p.pid}/cmdline").read_bytes().rstrip(b"\0").decode().split("\0")
        check(observed == command, "owned sender process identity differs")
        with self.lock:
            self.guard()
            # This kills the exact owned local test process, not its peers,
            # process group, any unrelated node, or the user's computer.
            p.kill()
        p.wait(timeout=45)
        check(p.returncode == -signal.SIGKILL, "expected process crash exit not observed")
        with self.lock:
            self.retired.append(p)
            del self.procs[SENDER]
        with socket.socket() as sock:
            sock.settimeout(1)
            check(sock.connect_ex(("127.0.0.1", self.ports[SENDER][0])) != 0, "old RPC still reachable")
        self.guard()
        return command

    def run_fault(self):
        self.stage("preflight_one_distinct_crash_payment")
        before = self.topology()
        for node in base.NODES:
            reply = self.ln(node, "listpayments", "--include_incomplete", "--count_total_payments")
            base.check(not reply.get("payments", []) and base.integer(reply["total_num_payments"]) == 0,
                       "nonfresh payment history")
        def route():
            rows = self.ln(SENDER, "queryroutes", self.keys[RECEIVER], PAYMENT).get("routes", [])
            return any([h["pub_key"] for h in row["hops"]] == [self.keys["router"], self.keys[RECEIVER]] for row in rows)
        self.wait("two-hop route", route)
        invoice = self.ln(RECEIVER, "addinvoice", f"--amt={PAYMENT}", "--memo=isolated-f2d-quiescent-crash")
        request = invoice["payment_request"]
        base.check(request.startswith("lnbcrt"), "non-Regtest invoice")
        decoded = self.ln(SENDER, "decodepayreq", request)
        h = decoded["payment_hash"]
        base.check(base.TXID.fullmatch(h) and decoded["destination"] == self.keys[RECEIVER]
                   and base.integer(decoded["num_satoshis"]) == PAYMENT, "invoice mismatch")
        base.check(self.ln(RECEIVER, "lookupinvoice", h)["state"] == "OPEN", "invoice not open")
        self.report["payments"].append({"state": "ATTEMPT_RESERVED", "amount_sat": PAYMENT,
                                        "payment_hash_fingerprint": hashlib.sha256(bytes.fromhex(h)).hexdigest(),
                                        "sender": SENDER, "receiver": RECEIVER})
        self.report["payment_rpc_attempts_reserved"] = 1
        self.stage("one_distinct_attempt_reserved")
        self.ln(SENDER, "payinvoice", "--force", f"--fee_limit={base.FEE_CAP}", "--timeout=45s", "--json", request)
        self.report["application_response_discarded"] = True
        self.stage("acknowledgement_discarded")
        reference = self.gate("drain_before_owned_crash", h, before)
        if reference is None:
            return False
        self.stage("crash_owned_sender")
        cmd = self.stop_exact_owned_sender()
        event = {"node": SENDER, "termination_signal": "SIGKILL",
                 "expected_signal_exit_observed": True, "graceful_exit": False, "old_rpc_unreachable": True,
                 "retry_authority": False, "reservation_unchanged": self.report["payments"][0]["state"] == "ATTEMPT_RESERVED"}
        base.check(event["reservation_unchanged"], "reserved attempt changed")
        self.report["restart_cycles"].append(event)
        self.stage("restart_after_owned_sender_crash")
        self.restart_local(SENDER, cmd, 1)
        after = self.gate("drain_after_owned_crash", h, before, reference)
        if after is None:
            return False
        event["same_complete_snapshot_after_restart"] = True
        self.report["payments"][0]["state"] = "CONFIRMED_BY_DUAL_READBACK"
        self.report.update(payment_outcome="MATCHING_DUAL_HISTORY_AND_BALANCE_AFTER_QUIESCENT_PROCESS_CRASH",
                           history_match=True, transport_ready=True, completed_payment_confirmation=True,
                           payments_verified=1, distinct_payment_hashes=1, owned_sender_crash_reconciled=True)
        self.file_report()
        return True


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_mutually_exclusive_group(required=True)
    modes.add_argument("--verify-only", action="store_true")
    modes.add_argument("--yes-regtest", action="store_true")
    args = parser.parse_args()
    hashes = base.release_manifest()
    total, available = base.meminfo()
    print(json.dumps({"upstream_sha256": hashes, "memory_total_kib": total,
                      "memory_available_kib": available, "actual_lnd_target": len(base.NODES),
                      "planned_channels": len(base.ACTORS), "planned_payment_rpc_attempts": 1,
                      "planned_distinct_payment_sat": PAYMENT, "regtest_only": True, "real_funds": False,
                      "retry_authority": False, "result_directory": RESULT.name}, indent=2), flush=True)
    if args.verify_only:
        return 0
    base.check(available >= total * base.MIN_AVAILABLE_FRACTION, "memory preflight failed")
    disk = os.statvfs(RESULT.parent)
    base.check(disk.f_frsize * disk.f_bavail > max(2 * 1024**3, disk.f_frsize * disk.f_blocks * base.MIN_AVAILABLE_FRACTION),
               "disk preflight failed (>2 GiB and 30% required)")
    os.umask(0o077)
    RESULT.mkdir(mode=0o700)
    lab = QuiescentCrashLab(RESULT, hashes)
    lab.file_report()
    lab.monitor.start()
    try:
        lab.start_network()
        lab.fund()
        lab.open_channels()
        confirmed = lab.run_fault()
        lab.report.update(status="PASS_REGTEST_F2D_QUIESCENT_PROCESS_CRASH" if confirmed else "STOP_F2D_NO_RETRY",
                          stage="complete" if confirmed else "finished_observation_no_retry", finished_at=base.utc())
        lab.file_report()
        return 0 if confirmed else 2
    except BaseException as e:
        lab.report.update(status="STOP_RESOURCE_NO_RETRY" if isinstance(e, base.ResourceStop) or lab.stop.is_set()
                          else "STOP_NO_RETRY", finished_at=base.utc(), error_class=type(e).__name__, reason=lab.resource_error)
        (RESULT / "exception.private.txt").write_text(traceback.format_exc())
        lab.file_report()
        print(f"STOP: {type(e).__name__}; inspect private report", flush=True)
        return 1
    finally:
        lab.close()


if __name__ == "__main__":
    raise SystemExit(main())
