#!/usr/bin/env python3
"""F2b: distinct synthetic payment; read history before the channel gate.

Fresh private native Regtest only. Never reuse F2's journal or wallet data.
One payment RPC, deliberate application acknowledgement discard, owned sender
graceful restart, early read-only history observation, bounded channel check.
"""
import argparse
import hashlib
import json
import os
import subprocess
import time
import traceback
from pathlib import Path

import native2 as base
from native_fault_readback import FaultLab, SENDER, RECEIVER, digest

RESULT = Path(__file__).resolve().parent / "actual-f2b-history-first"
PAYMENT = 1234
CHANNEL_WAIT_SECONDS = 30


class HistoryFirstLab(FaultLab):
    def __init__(self, path, archive_hashes):
        super().__init__(path, archive_hashes)
        self.report.update(
            schema="satsisfactory-native-f2b-history-first-v1",
            fixed_test_payment_sat=PAYMENT,
            fault_scope="synthetic application acknowledgement loss, actual owned sender graceful restart",
            planned_channel_wait_seconds=CHANNEL_WAIT_SECONDS,
            history_match=False,
            transport_ready=False,
            completed_payment_confirmation=False,
            payment_outcome="NOT_OBSERVED",
        )

    def restart_for_readback(self, name, command):
        self.guard()
        f = (self.path / f"{name}.history-first.stdout.log").open("xb")
        self.handles.append(f)
        env = os.environ.copy()
        env.update(HOME=str(self.path), GOMAXPROCS="2", GOMEMLIMIT="180MiB")
        p = subprocess.Popen(command, cwd=base.BASE, env=env, stdout=f,
                             stderr=subprocess.STDOUT, start_new_session=True)
        with self.lock:
            self.procs[name] = p
        # The channel gate is intentionally NOT called here. All RPCs are
        # bound to their original local endpoints; verify same chain/identity
        # before querying any payment history.
        self.wait("restarted sender RPC", lambda: self.node_info(name), seconds=120)
        self.verify_runtime()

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

    def observe_channels(self, expected):
        self.verify_runtime()
        chain = self.core_chain()
        base.check(chain["blocks"] == expected["height"]
                   and digest(chain["bestblockhash"]) == expected["tip_fingerprint"]
                   and self.report["node_identity_fingerprints"] == expected["node_fingerprints"],
                   "chain or identities changed")
        points = []
        readings = []
        for actor in base.ACTORS:
            local = self.channels(actor)
            remote = [ch for ch in self.channels("router") if ch["remote_pubkey"] == self.keys[actor]]
            base.check(len(local) == len(remote) == 1, "wrong channel roster")
            a, b = local[0], remote[0]
            base.check(a["remote_pubkey"] == self.keys["router"] and a["channel_point"] == b["channel_point"],
                       "channel counterpart mismatch")
            base.check(base.integer(a["capacity"]) == base.integer(b["capacity"]) == base.CAPACITY,
                       "capacity changed")
            txid, index = a["channel_point"].rsplit(":", 1)
            tx = self.btc("getrawtransaction", txid, "true")
            matching = [o for o in tx["vout"] if o["n"] == int(index)]
            base.check(tx["confirmations"] >= 1 and len(matching) == 1
                       and base.sats(matching[0]["value"]) == base.CAPACITY
                       and matching[0]["scriptPubKey"]["type"] == "witness_v0_scripthash",
                       "funding outpoint mismatch")
            points.append({"actor": actor, "fingerprint": digest(a["channel_point"]), "capacity_sat": base.CAPACITY})
            rec = {
                "actor": actor, "actor_active": a["active"], "router_active": b["active"],
                "actor_pending_htlcs": len(a.get("pending_htlcs", [])),
                "router_pending_htlcs": len(b.get("pending_htlcs", [])),
                "actor_unsettled_sat": base.integer(a["unsettled_balance"]),
                "router_unsettled_sat": base.integer(b["unsettled_balance"]),
                "actor_local_sat": base.integer(a["local_balance"]),
                "actor_remote_sat": base.integer(a["remote_balance"]),
                "router_local_sat": base.integer(b["local_balance"]),
                "router_remote_sat": base.integer(b["remote_balance"]),
            }
            rec["reciprocal_balances"] = (rec["actor_local_sat"] == rec["router_remote_sat"]
                                         and rec["actor_remote_sat"] == rec["router_local_sat"])
            readings.append(rec)
        base.check(points == expected["funding"], "funding identities changed")
        before = self.report["before_channels"]
        balances = {row["actor"]: row["actor_local_sat"] for row in readings}
        return {
            "same_chain_and_funding": True,
            "readings": readings,
            "sender_debit_sat": before[SENDER]["local_sat"] - balances[SENDER],
            "receiver_credit_sat": balances[RECEIVER] - before[RECEIVER]["local_sat"],
            "channel_gate_ready": channel_gate_ready(readings),
        }

    def run_fault(self):
        self.stage("preflight_one_distinct_payment")
        before = self.topology()
        for node in base.NODES:
            reply = self.ln(node, "listpayments", "--include_incomplete", "--count_total_payments")
            base.check(not reply.get("payments", []) and base.integer(reply["total_num_payments"]) == 0,
                       "nonfresh payment history")
        def route():
            rows = self.ln(SENDER, "queryroutes", self.keys[RECEIVER], PAYMENT).get("routes", [])
            return any([h["pub_key"] for h in row["hops"]] == [self.keys["router"], self.keys[RECEIVER]] for row in rows)
        self.wait("two-hop route", route)
        invoice = self.ln(RECEIVER, "addinvoice", f"--amt={PAYMENT}", "--memo=isolated-f2b-history-first")
        request = invoice["payment_request"]
        base.check(request.startswith("lnbcrt"), "non-Regtest invoice")
        decoded = self.ln(SENDER, "decodepayreq", request)
        h = decoded["payment_hash"]
        base.check(base.TXID.fullmatch(h) and decoded["destination"] == self.keys[RECEIVER]
                   and base.integer(decoded["num_satoshis"]) == PAYMENT, "invoice mismatch")
        base.check(self.ln(RECEIVER, "lookupinvoice", h)["state"] == "OPEN", "invoice not open")
        self.report["payments"].append({
            "state": "ATTEMPT_RESERVED", "amount_sat": PAYMENT,
            "payment_hash_fingerprint": hashlib.sha256(bytes.fromhex(h)).hexdigest(),
            "sender": SENDER, "receiver": RECEIVER,
        })
        self.report["payment_rpc_attempts_reserved"] = 1
        self.stage("one_distinct_attempt_reserved")
        self.ln(SENDER, "payinvoice", "--force", f"--fee_limit={base.FEE_CAP}", "--timeout=45s", "--json", request)
        self.report["application_response_discarded"] = True
        self.stage("acknowledgement_discarded")
        command = self.stop_owned(SENDER)
        self.report["restart_cycles"].append({"node": SENDER, "graceful_exit": True,
                                              "old_rpc_unreachable": True, "retry_authority": False})
        self.stage("restart_sender_rpc_only")
        self.restart_for_readback(SENDER, command)
        # Independently verify the same chain and local receiver identities
        # before the first history read; do NOT require any active channel.
        chain = self.core_chain()
        base.check(chain["blocks"] == before["height"] and digest(chain["bestblockhash"]) == before["tip_fingerprint"]
                   and self.report["node_identity_fingerprints"] == before["node_fingerprints"], "identity/chain changed")
        self.stage("early_history_before_channel_gate")
        early = self.observe_history(h)
        self.report["observations"].append({"phase": "before_channel_gate", **early})
        self.report["history_match"] = early["matching_dual_history"]
        self.report["payment_outcome"] = ("MATCHING_DUAL_HISTORY_NOT_YET_BALANCED" if early["matching_dual_history"]
                                          else "HISTORY_NOT_CONFIRMED")
        self.file_report()
        self.stage("bounded_channel_gate")
        deadline = time.monotonic() + CHANNEL_WAIT_SECONDS
        samples = 0
        while True:
            channels = self.observe_channels(before)
            samples += 1
            if samples == 1:
                self.report["early_channels"] = channels
            self.report["last_channels"] = channels
            self.report["channel_samples"] = samples
            self.file_report()
            if channels["channel_gate_ready"] or time.monotonic() >= deadline:
                break
            time.sleep(.5)
        # Always repeat independent history, regardless of channel readiness.
        self.stage("final_history_readback")
        final = self.observe_history(h)
        self.report["observations"].append({"phase": "after_channel_gate", **final})
        self.report["history_match"] = final["matching_dual_history"]
        self.report["transport_ready"] = channels["channel_gate_ready"]
        self.report["history_unchanged"] = early == final
        status, confirmed = classify(final, channels, early == final)
        self.report["payment_outcome"] = status
        self.report["completed_payment_confirmation"] = confirmed
        if confirmed:
            self.report["payments"][0]["state"] = "CONFIRMED_BY_DUAL_READBACK"
            self.report.update(payments_verified=1, distinct_payment_hashes=1)
        self.file_report()
        return confirmed


def channel_gate_ready(readings):
    return len(readings) == len(base.ACTORS) and all(
        r["actor_active"] is True and r["router_active"] is True and r["reciprocal_balances"] is True
        and not any(r[k] for k in ("actor_pending_htlcs", "router_pending_htlcs", "actor_unsettled_sat", "router_unsettled_sat"))
        for r in readings
    )


def classify(history, channels, unchanged):
    """Pure conservative classification: no authority, regardless of status."""
    if not history["matching_dual_history"]:
        return "HISTORY_NOT_CONFIRMED", False
    if not channels["channel_gate_ready"]:
        return "MATCHING_DUAL_HISTORY_TRANSPORT_PENDING", False
    if not unchanged:
        return "HISTORY_CHANGED_REQUIRES_RECONCILIATION", False
    fee = history["sender_record_fee_msat"]
    if channels["receiver_credit_sat"] != PAYMENT or not PAYMENT + fee // 1000 <= channels["sender_debit_sat"] <= PAYMENT + (fee + 999) // 1000:
        return "BALANCE_MISMATCH_REQUIRES_RECONCILIATION", False
    return "MATCHING_DUAL_HISTORY_AND_BALANCE", True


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
    RESULT.mkdir(mode=0o700)  # Distinct fixed reservation, never reuse F2.
    lab = HistoryFirstLab(RESULT, hashes)
    lab.file_report()
    lab.monitor.start()
    try:
        lab.start_network()
        lab.fund()
        lab.open_channels()
        confirmed = lab.run_fault()
        lab.report.update(status="PASS_REGTEST_F2B_DUAL_BALANCE" if confirmed else "STOP_F2B_NO_RETRY",
                          stage="complete" if confirmed else "finished_observation_no_retry",
                          finished_at=base.utc())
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
