#!/usr/bin/env python3
"""F2: one local Regtest payment, lost application acknowledgement, planned restarts.

No automatic payment retry, recovery authority, mainnet, or external peers.
Reuse only the pinned native2 transport infrastructure in a new private directory.
"""
import argparse
import hashlib
import json
import os
import signal
import socket
import subprocess
import time
import traceback
from pathlib import Path

import native2 as base

RESULT = Path(__file__).resolve().parent / "actual-f2-readback"
SENDER, RECEIVER = base.ACTORS
RESTART_ORDER = (SENDER, RECEIVER, "bitcoin")


def digest(value):
    return hashlib.sha256(value.encode()).hexdigest()


class FaultLab(base.Lab):
    def __init__(self, path, archive_hashes):
        super().__init__(path, archive_hashes)
        self.retired = []
        self.report.update(
            schema="satsisfactory-native-f2-readback-v1",
            status="NOT_TESTED",
            restart_cycles=[],
            observations=[],
            payment_rpc_attempts_reserved=0,
            application_response_discarded=False,
            automatic_retry=False,
            retry_authority=False,
            production_ready=False,
            fault_scope="synthetic application acknowledgement loss, actual graceful local daemon restarts",
        )

    def stop_owned(self, name):
        self.guard()
        check = base.check
        p = self.procs[name]
        command = self.cmds[name]
        # Verify the exact owned process before sending a signal.
        observed = Path(f"/proc/{p.pid}/cmdline").read_bytes().rstrip(b"\0").decode().split("\0")
        check(observed == command, "owned process identity differs")
        with self.lock:
            self.guard()
            p.send_signal(signal.SIGTERM)
        p.wait(timeout=45)
        check(p.returncode == 0, "graceful exit did not complete successfully")
        with self.lock:
            self.retired.append(p)
            del self.procs[name]
        # No process may now answer the old local RPC endpoint. If another
        # listener appears, stop instead of trusting or contacting it.
        rpc = self.ports[name][0]
        with socket.socket() as sock:
            sock.settimeout(1)
            check(sock.connect_ex(("127.0.0.1", rpc)) != 0, "RPC still reachable after owned stop")
        self.guard()
        return command

    def restart_owned(self, name, command, generation):
        self.guard()
        f = (self.path / f"{name}.restart-{generation}.stdout.log").open("xb")
        self.handles.append(f)
        env = os.environ.copy()
        env.update(HOME=str(self.path), GOMAXPROCS="2", GOMEMLIMIT="180MiB")
        p = subprocess.Popen(
            command, cwd=base.BASE, env=env, stdout=f,
            stderr=subprocess.STDOUT, start_new_session=True,
        )
        with self.lock:
            self.procs[name] = p
        if name == "bitcoin":
            self.wait("restarted Core", self.core_chain, seconds=120)
        else:
            self.wait(f"restarted {name}", lambda: self.node_info(name), seconds=120)
        for node in base.NODES:
            self.wait(f"{node} synchronized", lambda n=node: self.node_info(n)["synced_to_chain"], seconds=120)
        for actor in base.ACTORS:
            self.wait(f"{actor} channel active", lambda n=actor: self.pair(n), seconds=180)

    def verify_funding(self):
        actual = []
        for actor in base.ACTORS:
            a, _ = self.pair(actor)
            txid, index = a["channel_point"].rsplit(":", 1)
            tx = self.btc("getrawtransaction", txid, "true")
            output = [row for row in tx["vout"] if row["n"] == int(index)]
            base.check(tx["confirmations"] >= 1 and len(output) == 1, "funding outpoint missing")
            base.check(base.sats(output[0]["value"]) == base.CAPACITY, "funding capacity changed")
            base.check(output[0]["scriptPubKey"]["type"] == "witness_v0_scripthash", "wrong funding type")
            actual.append({"actor": actor, "fingerprint": digest(a["channel_point"]), "capacity_sat": base.CAPACITY})
        return actual

    def topology(self):
        self.verify_runtime()
        chain = self.core_chain()
        return {
            "height": chain["blocks"],
            "tip_fingerprint": digest(chain["bestblockhash"]),
            "node_fingerprints": dict(self.report["node_identity_fingerprints"]),
            "funding": self.verify_funding(),
        }

    def observe(self, h, expected_topology):
        # Read-only observation. No payinvoice, addinvoice, fund, or mine here.
        topology = self.topology()
        base.check(topology == expected_topology, "chain, funding or node identity changed")
        all_payments = {
            node: self.ln(node, "listpayments").get("payments", []) for node in base.NODES
        }
        base.check(len(all_payments[SENDER]) == 1, "wrong total sender payment history")
        base.check(not any(all_payments[n] for n in base.NODES if n != SENDER), "unexpected extra payments")
        p = all_payments[SENDER][0]
        recv = self.ln(RECEIVER, "lookupinvoice", h)
        base.check(p["payment_hash"] == h and p["status"] == "SUCCEEDED", "sender not confirmed")
        base.check(recv["state"] == "SETTLED" and base.integer(recv["amt_paid_sat"]) == base.PAYMENT, "receiver not settled")
        fee = base.integer(p["fee_msat"])
        base.check(base.integer(p["value_sat"]) == base.PAYMENT and fee <= base.FEE_CAP * 1000, "wrong payment amount or fee")
        paths = [[hop["pub_key"] for hop in item["route"]["hops"]] for item in p["htlcs"] if item["status"] == "SUCCEEDED"]
        base.check(paths and all(path == [self.keys["router"], self.keys[RECEIVER]] for path in paths), "wrong confirmed route")
        before = self.report["before_channels"]
        balances = {actor: base.integer(self.pair(actor)[0]["local_balance"]) for actor in base.ACTORS}
        debit = before[SENDER]["local_sat"] - balances[SENDER]
        credit = balances[RECEIVER] - before[RECEIVER]["local_sat"]
        base.check(credit == base.PAYMENT and base.PAYMENT + fee // 1000 <= debit <= base.PAYMENT + (fee + 999) // 1000,
                   "payment channel deltas do not reconcile")
        return {
            "sender_state": "SUCCEEDED", "receiver_state": "SETTLED",
            "payment_hash_fingerprint": hashlib.sha256(bytes.fromhex(h)).hexdigest(),
            "amount_sat": base.PAYMENT, "fee_msat": fee,
            "sender_debit_sat": debit, "recipient_credit_sat": credit,
            "sender_payment_records": 1, "other_payment_records": 0,
            "actor_balances_sat": balances, "topology": topology,
            "retry_authority": False,
        }

    def run_fault(self):
        self.stage("preflight_one_payment")
        before = self.topology()
        for node in base.NODES:
            base.check(not self.ln(node, "listpayments").get("payments", []), "preexisting payment records")
        def route():
            rows = self.ln(SENDER, "queryroutes", self.keys[RECEIVER], base.PAYMENT).get("routes", [])
            return any([h["pub_key"] for h in row["hops"]] == [self.keys["router"], self.keys[RECEIVER]] for row in rows)
        self.wait("two-hop route", route)
        invoice = self.ln(RECEIVER, "addinvoice", f"--amt={base.PAYMENT}", "--memo=isolated-f2-readback")
        request = invoice["payment_request"]
        base.check(request.startswith("lnbcrt"), "non-Regtest invoice")
        decoded = self.ln(SENDER, "decodepayreq", request)
        h = decoded["payment_hash"]
        base.check(base.TXID.fullmatch(h) and decoded["destination"] == self.keys[RECEIVER]
                   and base.integer(decoded["num_satoshis"]) == base.PAYMENT, "invoice mismatch")
        base.check(self.ln(RECEIVER, "lookupinvoice", h)["state"] == "OPEN", "invoice not open")
        self.report["payments"].append({
            "state": "ATTEMPT_RESERVED", "amount_sat": base.PAYMENT,
            "payment_hash_fingerprint": hashlib.sha256(bytes.fromhex(h)).hexdigest(),
            "sender": SENDER, "receiver": RECEIVER,
        })
        self.report["payment_rpc_attempts_reserved"] = 1
        self.stage("one_attempt_reserved")
        # Dispatch exactly once using the existing bounded Regtest CLI.
        # Deliberately discard the *successful application response*. This is
        # an acknowledgement-loss simulation, not a TCP packet-loss event.
        # If the RPC raises, the outer handler stops with the reservation intact.
        self.ln(SENDER, "payinvoice", "--force", f"--fee_limit={base.FEE_CAP}", "--timeout=45s", "--json", request)
        self.report["application_response_discarded"] = True
        self.stage("acknowledgement_discarded")
        reference = None
        for generation, name in enumerate(RESTART_ORDER, 1):
            self.stage(f"stop_{name}")
            command = self.stop_owned(name)
            event = {"node": name, "graceful_exit": True, "old_rpc_unreachable": True,
                     "retry_authority": False, "payment_rpc_attempts_reserved": 1,
                     "reservation_unchanged": self.report["payments"][0]["state"] == "ATTEMPT_RESERVED"}
            base.check(event["reservation_unchanged"], "reserved attempt unexpectedly changed")
            self.report["restart_cycles"].append(event)
            self.stage(f"restart_{name}")
            self.restart_owned(name, command, generation)
            result = self.observe(h, before)
            if reference is None:
                reference = result
            base.check(result == reference, "readback disagrees across restart")
            # Repeat read-only APIs; not a repeat payment.
            base.check(self.observe(h, before) == reference, "repeated readback differs")
            event.update(same_topology=True, readback_matches=True, replay_readback_matches=True)
            self.report["observations"].append({"after_restart": name, **result})
            self.file_report()
        self.report["payments"][0]["state"] = "CONFIRMED_BY_DUAL_READBACK"
        self.report.update(payments_verified=1, distinct_payment_hashes=1, readbacks_verified=6,
                           all_restart_observations_equal=True)
        self.file_report()

    def close(self):
        super().close()
        self.report["all_child_processes_stopped"] = (
            self.report["all_child_processes_stopped"] and all(p.poll() is not None for p in self.retired)
        )
        self.file_report()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_mutually_exclusive_group(required=True)
    modes.add_argument("--verify-only", action="store_true")
    modes.add_argument("--yes-regtest", action="store_true")
    args = parser.parse_args()
    hashes = base.release_manifest()
    total, available = base.meminfo()
    plan = {
        "upstream_sha256": hashes, "memory_total_kib": total,
        "memory_available_kib": available, "actual_lnd_target": len(base.NODES),
        "planned_channels": len(base.ACTORS), "planned_payment_rpc_attempts": 1,
        "planned_graceful_restart_order": RESTART_ORDER, "regtest_only": True,
        "real_funds": False, "retry_authority": False,
    }
    print(json.dumps(plan, indent=2), flush=True)
    if args.verify_only:
        return 0
    base.check(available >= total * base.MIN_AVAILABLE_FRACTION, "memory preflight failed")
    disk = os.statvfs(RESULT.parent)
    base.check(disk.f_frsize * disk.f_bavail > max(2 * 1024**3, disk.f_frsize * disk.f_blocks * base.MIN_AVAILABLE_FRACTION),
               "disk preflight failed (>2 GiB and 30% required)")
    os.umask(0o077)
    RESULT.mkdir(mode=0o700)  # Existing reservation always stops; never reset.
    lab = FaultLab(RESULT, hashes)
    lab.file_report()
    lab.monitor.start()
    try:
        lab.start_network()
        lab.fund()
        lab.open_channels()
        lab.run_fault()
        lab.report.update(status="PASS_REGTEST_F2_READBACK", stage="complete", finished_at=base.utc())
        lab.file_report()
        return 0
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
