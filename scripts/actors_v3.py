#!/usr/bin/env python3
"""Offline synthetic process-separated jury exercise; no funds, network or real identities."""
from __future__ import annotations

import argparse
import contextlib
import json
import os
import queue
import re
import secrets
import subprocess
import sys
import threading
from pathlib import Path

from coincurve import PrivateKey
try:
    from . import jury_v2 as j
except ImportError:
    import jury_v2 as j

SCHEMA = "cypherlab-actors-v3-local"
ROOT = Path(__file__).resolve().parents[1]
START = 1_800_100_000  # logical fixture clock, NOT certified wall time
MAX_LINE = 512_000
TIMEOUT = 8.0
SCENARIOS = ("seller", "buyer", "partial", "dissent", "no-show", "vote-absence",
             "equivocation", "insufficient-ready")
LIMITS = ["One machine; PIDs are local observations, not remote identity attestation.",
          "Fault modes are injected by this harness before the draw.",
          "Signed fixture hash comparisons do not prove commercial delivery.",
          "No UTXOs, invoices, slashing, funds or networking."]
PARTS = [j.sha(["SYNTHETIC", i]) for i in ("part-A", "part-B")]
WRONG = [j.sha(["SYNTHETIC", i]) for i in ("wrong-A", "wrong-B")]
MODES = {
    "juror": {"honest", "dissent", "no-ready", "no-vote", "equivocate"},
    "buyer": {"match", "mismatch", "partial"},
    "seller": {"fixed"},
}


class ActorError(ValueError):
    pass


class ActorUnavailable(ActorError):
    pass


def need(x, why):
    if not x:
        raise ActorError(why)


def shape(obj, fields):
    need(type(obj) is dict and set(obj) == set(fields), "unexpected message fields")


def bounded_line(stream):
    line = stream.readline(MAX_LINE + 1)
    if not line:
        return None
    need(len(line) <= MAX_LINE and line.endswith("\n"), "oversized or unframed IPC")
    value = json.loads(line)
    need(type(value) is dict, "IPC object required")
    return value


def send_line(stream, obj):
    line = j.canonical(obj) + "\n"
    need(len(line) <= MAX_LINE, "IPC output too large")
    stream.write(line)
    stream.flush()


def verified_panel(context):
    shape(context, ("policy", "offers", "freeze", "seed", "checkins", "panel"))
    p = j.validate_policy(context["policy"])
    panel = j.finalize_jury(p, context["offers"], context["freeze"], context["seed"],
                            context["checkins"], p["ready_deadline"])
    need(panel == context["panel"], "panel mismatch")
    return p, panel


def prefund_hash(policy, panel):
    return j.sha(j.prefund_terms(j.contract(policy, panel, "0" * 64)))


def declaration_payload(policy, panel, role, digests):
    return {"prefund_hash": prefund_hash(policy, panel), "role": role,
            "fixture": "two-item-digital-demo", "digests": digests}


def verdict_from_evidence(policy, panel, evidence):
    """Known synthetic acceptance policy, independently applied inside each juror."""
    shape(evidence, ("seller", "buyer"))
    actual = {}
    for role in ("seller", "buyer"):
        event = evidence[role]
        data = j.payload_of(event)
        shape(data, ("prefund_hash", "role", "fixture", "digests"))
        digests = data["digests"]
        need(type(digests) is list and len(digests) == 2 and all(j.hex32(d) for d in digests),
             "invalid synthetic digests")
        if role == "seller":
            need(digests == PARTS, "seller committed to unknown fixture")
        else:
            need(digests in (PARTS, WRONG, [PARTS[0], WRONG[1]]), "buyer declared unknown fixture")
        expected = declaration_payload(policy, panel, role, digests)
        ts = policy["ready_deadline"] + 2
        j.verify_event(event, key=policy[role], order=policy["order"], action="ACTOR_DECLARATION",
                       payload=expected, earliest=ts, latest=ts)
        actual[role] = digests
    matches = sum(a == b for a, b in zip(actual["seller"], actual["buyer"]))
    return ("buyer_100", "seller_70", "seller_100")[matches]


class Worker:
    """One signer in its own subprocess; no raw signing RPC or secret export."""
    def __init__(self, role, mode):
        need(role in MODES and mode in MODES[role], "unknown actor mode")
        self.role, self.mode = role, mode
        self.key = PrivateKey()
        self.public = j.pub(self.key)
        self.phase = "NEW"
        self.policy = self.offer_event = self.ready_event = self.prefund = None

    def request(self, data):
        shape(data, ("verb", "value"))
        verb, value = data["verb"], data["value"]
        if verb == "hello":
            need(self.phase == "NEW" and value == {}, "hello out of phase")
            self.phase = "HELLO"
            return {"pubkey": self.public, "pid": os.getpid(), "role": self.role, "mode": self.mode}
        if self.role == "juror":
            if verb == "offer":
                need(self.phase == "HELLO", "offer out of phase")
                shape(value, ("policy",))
                self.policy = j.validate_policy(value["policy"])
                need(self.public not in {self.policy[k] for k in ("buyer", "seller", "coordinator")},
                     "juror role conflict")
                self.offer_event = j.offer(self.key, self.policy, self.policy["pool_open"] + 1)
                self.phase = "OFFER"
                return {"event": self.offer_event}
            if verb == "ready":
                need(self.phase == "OFFER", "ready out of phase")
                shape(value, ("policy", "offers", "freeze", "seed"))
                p = j.validate_policy(value["policy"])
                need(p == self.policy and self.offer_event in value["offers"], "own offer omitted or policy changed")
                invited = j.rank_pool(p, value["offers"], value["freeze"], value["seed"])
                need(self.public in invited, "uninvited actor")
                if self.mode == "no-ready":
                    self.phase = "ABSENT_READY"
                    raise ActorUnavailable("simulated readiness exit")
                self.ready_event = j.checkin(self.key, p, value["freeze"], value["seed"], p["freeze_at"] + 1)
                self.phase = "READY"
                return {"event": self.ready_event}
            if verb == "vote":
                need(self.phase == "READY", "vote out of phase")
                shape(value, ("context", "terms", "agreements", "snapshot", "evidence"))
                ctx = value["context"]
                p, panel = verified_panel(ctx)
                need(p == self.policy and self.offer_event in ctx["offers"] and
                     self.ready_event in [r["event"] for r in ctx["checkins"]] and
                     self.public in panel["selected"], "not selected or own messages omitted")
                terms = value["terms"]
                need(terms == j.contract(p, panel, j.sha(value["evidence"])), "evidence/terms mismatch")
                # Independently validate the roster, panel, bilateral signatures and signed dossier snapshot.
                j.JuryCase(p, ctx["offers"], ctx["freeze"], ctx["seed"], ctx["checkins"],
                           terms["evidence_hash"], value["agreements"], value["snapshot"])
                outcome = verdict_from_evidence(p, panel, value["evidence"])
                self.phase = "VOTED"
                if self.mode == "no-vote":
                    raise ActorUnavailable("simulated vote exit")
                if self.mode == "dissent":
                    outcome = "buyer_100" if outcome == "seller_100" else "seller_100"
                ts = p["vote_open"] + 1
                votes = [j.sign_vote(self.key, terms, outcome, ts)]
                if self.mode == "equivocate":
                    other = "buyer_100" if outcome != "buyer_100" else "seller_100"
                    votes.append(j.sign_vote(self.key, terms, other, ts + 1))
                return {"events": votes}
        else:
            if verb == "agree":
                need(self.phase == "HELLO", "agreement out of phase")
                shape(value, ("context",))
                p, panel = verified_panel(value["context"])
                need(p[self.role] == self.public, "party identity mismatch")
                self.policy = p
                self.prefund = prefund_hash(p, panel)
                placeholder = j.contract(p, panel, "0" * 64)
                self.phase = "AGREED"
                return {"event": j.agree(self.key, p, placeholder, p["ready_deadline"] + 1)}
            if verb == "declare":
                need(self.phase == "AGREED", "declaration out of phase")
                shape(value, ("context",))
                p, panel = verified_panel(value["context"])
                need(p == self.policy and prefund_hash(p, panel) == self.prefund, "party context changed")
                digests = PARTS if self.role == "seller" or self.mode == "match" else (
                    WRONG if self.mode == "mismatch" else [PARTS[0], WRONG[1]])
                payload = declaration_payload(p, panel, self.role, digests)
                self.phase = "DECLARED"
                return {"event": j.sign_event(self.key, p["order"], "ACTOR_DECLARATION", payload,
                                               p["ready_deadline"] + 2)}
        raise ActorError("unsupported actor operation")


def worker_main(role, mode):
    """Read one bounded request per line; malformed request fails closed."""
    worker = Worker(role, mode)
    try:
        while True:
            request = bounded_line(sys.stdin)
            if request is None:
                return 0
            send_line(sys.stdout, {"ok": True, "value": worker.request(request)})
    except ActorUnavailable:
        # Fault injection emulates actual process disappearance, not a signed absence statement.
        return 0
    except (ActorError, ValueError, TypeError, KeyError, OSError):
        # No exception text or object repr: it may disclose data in future extensions.
        try:
            send_line(sys.stdout, {"ok": False})
        except (BrokenPipeError, OSError):
            pass
        return 2


def worker_command(role, mode):
    return [sys.executable, "-B", str(Path(__file__).resolve()), "--worker", role, mode]


def child_environment():
    # Allow interpreter/OS startup but do not inherit wallet RPC tokens, API keys, etc.
    allowed = {"PATH", "SYSTEMROOT", "WINDIR", "TMP", "TEMP", "TMPDIR", "PYTHONPATH",
               "SYSTEMDRIVE", "LANG", "LC_ALL"}
    env = {k: v for k, v in os.environ.items() if k.upper() in allowed}
    env["PYTHONIOENCODING"] = "utf-8"
    env["PYTHONDONTWRITEBYTECODE"] = "1"
    return env


class ActorClient:
    def __init__(self, role, mode):
        self.role, self.mode = role, mode
        self.process = subprocess.Popen(worker_command(role, mode), stdin=subprocess.PIPE,
                                        stdout=subprocess.PIPE, stderr=subprocess.DEVNULL,
                                        text=True, encoding="utf-8", bufsize=1,
                                        env=child_environment())
        self.inbox = queue.Queue(maxsize=2)
        self.reader = threading.Thread(target=self._read, daemon=True)
        self.reader.start()
        self.closed = False
        try:
            info = self.ask("hello", {})
            shape(info, ("pubkey", "pid", "role", "mode"))
            need(info["role"] == role and info["mode"] == mode and info["pid"] == self.process.pid
                 and j.hex32(info["pubkey"]), "actor hello mismatch")
            self.info = info
        except BaseException:
            self.close()
            raise

    def _read(self):
        try:
            while True:
                value = bounded_line(self.process.stdout)
                if value is None:
                    self.inbox.put(None, timeout=1)
                    return
                self.inbox.put(value, timeout=1)
        except (ActorError, ValueError, OSError, queue.Full):
            try:
                self.inbox.put({"ok": False}, timeout=1)
            except queue.Full:
                pass

    @property
    def pubkey(self):
        return self.info["pubkey"]

    def ask(self, verb, value):
        need(not self.closed, "actor already closed")
        sent = threading.Event()
        errors = []
        def write():
            try:
                send_line(self.process.stdin, {"verb": verb, "value": value})
            except (BrokenPipeError, OSError, ActorError) as exc:
                errors.append(exc)
            finally:
                sent.set()
        writer = threading.Thread(target=write, daemon=True)
        writer.start()
        if not sent.wait(TIMEOUT):
            self.close(force=True)
            raise ActorUnavailable("actor IPC write timed out")
        if errors:
            self.close(force=True)
            raise ActorUnavailable("actor IPC write failed") from errors[0]
        try:
            response = self.inbox.get(timeout=TIMEOUT)
        except queue.Empty as exc:
            self.close(force=True)
            raise ActorUnavailable("actor unavailable; no synthetic vote inferred") from exc
        if response is None:
            self.close()
            raise ActorUnavailable("actor exited")
        need(response.get("ok") is True and set(response) == {"ok", "value"}, "actor rejected request")
        return response["value"]

    def close(self, force=False):
        if getattr(self, "closed", False):
            return
        self.closed = True
        if force and self.process.poll() is None:
            self.process.kill()
            self.process.wait()
        try:
            self.process.stdin.close()
        except (BrokenPipeError, OSError):
            pass
        try:
            self.process.wait(timeout=2)
        except subprocess.TimeoutExpired:
            self.process.terminate()
            try:
                self.process.wait(timeout=2)
            except subprocess.TimeoutExpired:
                self.process.kill()
                self.process.wait()
        self.reader.join(timeout=2)
        self.process.stdout.close()

    def __enter__(self):
        return self

    def __exit__(self, *exc):
        self.close()


def profiles(scenario, n, q, reserves):
    count = n + reserves
    result = ["honest"] * count
    if scenario == "dissent":
        result[: count // 2] = ["dissent"] * (count // 2)
    elif scenario == "no-show":
        result[:2] = ["no-ready"] * 2
    elif scenario == "vote-absence":
        # At most q-1 voters available, even if all active candidates win the lottery.
        result[q - 1:] = ["no-vote"] * (count - (q - 1))
    elif scenario == "equivocation":
        result[: reserves + 1] = ["equivocate"] * (reserves + 1)
    elif scenario == "insufficient-ready":
        result[: reserves + 1] = ["no-ready"] * (reserves + 1)
    return result


def demo(scenario, amount_sat=50_000_000):
    need(scenario in SCENARIOS, "unknown scenario")
    q, n, reserves = j.rules(amount_sat)
    buyer_mode = {"buyer": "mismatch", "partial": "partial"}.get(scenario, "match")
    with contextlib.ExitStack() as stack:
        buyer = stack.enter_context(ActorClient("buyer", buyer_mode))
        seller = stack.enter_context(ActorClient("seller", "fixed"))
        workers = [stack.enter_context(ActorClient("juror", m)) for m in profiles(scenario, n, q, reserves)]
        by_pub = {a.pubkey: a for a in workers}
        coordinator = PrivateKey()
        all_actors = [buyer, seller, *workers]
        public = [a.info for a in all_actors]
        need(len({a.pubkey for a in all_actors} | {j.pub(coordinator)}) == len(all_actors) + 1,
             "duplicate actor or coordinator identity")
        need(len({a.process.pid for a in all_actors}) == len(all_actors), "duplicate process")
        p = j.make_policy(secrets.token_hex(32), amount_sat, buyer.pubkey, seller.pubkey,
                          j.pub(coordinator), START, START+10, START+20, START+30, START+60,
                          min(10_000, amount_sat), 20_000)
        offers = [a.ask("offer", {"policy": p})["event"] for a in workers]
        freeze = j.freeze_pool(p, offers, coordinator)
        seed = secrets.token_hex(32)
        invited = j.rank_pool(p, offers, freeze, seed)
        base = {"policy": p, "offers": offers, "freeze": freeze, "seed": seed}
        checks = []
        for key in invited:
            try:
                event = by_pub[key].ask("ready", base)["event"]
            except ActorUnavailable:
                continue  # no response is not a signed proof of misconduct
            checks.append({"event": event, "observed_at": p["freeze_at"]+2})
        report = {"schema": SCHEMA, "network": "OFFLINE_SYNTHETIC", "scenario": scenario,
                  "coordinator_pid": os.getpid(), "actor_processes": public, **base,
                  "checkins": checks, "jury_report": None, "evidence": None,
                  "limitations": LIMITS.copy()}
        try:
            panel = j.finalize_jury(p, offers, freeze, seed, checks, p["ready_deadline"])
        except j.JuryError as exc:
            if not str(exc).startswith("NO_FUNDS"):
                raise
            report["result"] = verify_report(report)
            return report
        ctx = {**base, "checkins": checks, "panel": panel}
        agreements = [a.ask("agree", {"context": ctx})["event"] for a in (buyer, seller)]
        evidence = {a.role: a.ask("declare", {"context": ctx})["event"] for a in (buyer, seller)}
        terms = j.contract(p, panel, j.sha(evidence))
        snapshot = j.snapshot_evidence(coordinator, p, terms, p["vote_open"])
        case = j.JuryCase(p, offers, freeze, seed, checks, terms["evidence_hash"], agreements, snapshot)
        votes = []
        request = {"context": ctx, "terms": terms, "agreements": agreements,
                   "snapshot": snapshot, "evidence": evidence}
        for key in panel["selected"]:
            try:
                events = by_pub[key].ask("vote", request)["events"]
            except ActorUnavailable:
                continue
            need(type(events) is list and 1 <= len(events) <= 2, "invalid actor vote response")
            for event in events:
                need(event["pubkey"] == key, "actor replied under another key")
                # Equal logical observation time preserves monotonicity across independent subprocesses.
                row = {"event": event, "observed_at": p["vote_open"]+3}
                case.submit(event, row["observed_at"])
                votes.append(row)
        report["jury_report"] = {"network": "OFFLINE_SYNTHETIC", **ctx, "terms": terms,
                                 "agreements": agreements, "evidence_snapshot": snapshot,
                                 "votes": votes, "finalized_at": p["vote_deadline"],
                                 "result": case.result(p["vote_deadline"])}
        report["evidence"] = evidence
        report["result"] = verify_report(report)
        return report


def verify_report(report):
    expected = {"schema", "network", "scenario", "coordinator_pid", "actor_processes",
                "policy", "offers", "freeze", "seed", "checkins", "jury_report", "evidence", "limitations"}
    shape(report, expected | ({"result"} if "result" in report else set()))
    need(report["schema"] == SCHEMA and report["network"] == "OFFLINE_SYNTHETIC"
         and report["scenario"] in SCENARIOS and report["limitations"] == LIMITS, "unsupported actor report")
    p = j.validate_policy(report["policy"])
    actors = report["actor_processes"]
    need(type(actors) is list and len(actors) == p["jury_size"]+p["reserve_count"]+2
         and j.uint(report["coordinator_pid"], 1), "wrong actor count or process metadata")
    identities, pids, jurors = set(), {report["coordinator_pid"]}, set()
    roles = []
    for actor in actors:
        shape(actor, ("pubkey", "pid", "role", "mode"))
        key, pid, role, mode = (actor[k] for k in ("pubkey", "pid", "role", "mode"))
        need(j.hex32(key) and j.uint(pid, 1) and key not in identities and pid not in pids and
             key != p["coordinator"] and role in MODES and mode in MODES[role], "actor metadata collision")
        identities.add(key)
        pids.add(pid)
        roles.append(role)
        if role == "juror":
            jurors.add(key)
        else:
            need(p[role] == key, "party metadata mismatch")
    need(roles.count("buyer") == roles.count("seller") == 1 and
         jurors == j.pool_keys(p, report["offers"]), "wrong actor identities")
    common = {"actor_count": len(actors), "distinct_process_ids_locally_reported": len(pids),
              "process_boundary": "SUBPROCESSES_ONE_MACHINE_NOT_REMOTE_ATTESTATION",
              "principal_moved": False, "lightning_paid": False, "slashed_sat": 0}
    try:
        panel = j.finalize_jury(p, report["offers"], report["freeze"], report["seed"],
                                report["checkins"], p["ready_deadline"])
    except j.JuryError as exc:
        if not str(exc).startswith("NO_FUNDS"):
            raise
        need(report["jury_report"] is None and report["evidence"] is None, "unfundable case has verdict evidence")
        result = {**common, "status": "NO_FUNDS", "verdict": None,
                  "selected": 0, "valid_reviews": 0, "reward_sat_modelled": 0,
                  "evidence_rule_verdict": None, "equivocations": 0,
                  "ready_responses": len(report["checkins"])}
    else:
        child = report["jury_report"]
        shape(child, ("network", "policy", "offers", "freeze", "seed", "checkins", "panel",
                      "terms", "agreements", "evidence_snapshot", "votes", "finalized_at", "result"))
        for field in ("policy", "offers", "freeze", "seed", "checkins"):
            need(report[field] == child[field], "jury report belongs to another ceremony")
        need(panel == child["panel"] and child["terms"]["evidence_hash"] == j.sha(report["evidence"]),
             "jury/evidence mismatch")
        expected_verdict = verdict_from_evidence(p, panel, report["evidence"])
        decision = j.verify_report(child)
        result = {**common, "status": decision["status"], "verdict": decision["verdict"],
                  "selected": len(panel["selected"]), "valid_reviews": len(decision["completed_jurors"]),
                  "reward_sat_modelled": decision["total_compensation_sat_modelled"],
                  "evidence_rule_verdict": expected_verdict, "equivocations": len(decision["equivocator_keys"]),
                  "ready_responses": len(report["checkins"])}
    if "result" in report:
        need(report["result"] == result, "reported result differs")
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scenario", choices=SCENARIOS, default="seller")
    parser.add_argument("--amount-sat", type=int, default=50_000_000)
    parser.add_argument("--out", help="unique new path name under results/")
    parser.add_argument("--verify", type=Path)
    parser.add_argument("--worker", nargs=2, metavar=("ROLE", "MODE"), help=argparse.SUPPRESS)
    args = parser.parse_args()
    if args.worker:
        return worker_main(*args.worker)
    try:
        if args.verify:
            need(args.verify.stat().st_size <= 5_000_000, "report too large")
            result = verify_report(json.loads(args.verify.read_text(encoding="utf-8")))
        else:
            report = demo(args.scenario, args.amount_sat)
            result = report["result"]
            if args.out:
                need(re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9_-]{0,79}", args.out), "invalid report name")
                root = (ROOT / "results").resolve()
                need(root.parent == ROOT.resolve(), "results redirected")
                dest = (root / args.out).resolve()
                need(dest.parent == root, "report redirected")
                dest.mkdir(parents=True, exist_ok=False)
                (dest / "report.json").write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
        print(json.dumps(result, indent=2))
    except (ActorError, j.JuryError, KeyError, TypeError, ValueError, OSError) as exc:
        print("STOP: " + type(exc).__name__ + ". No funds moved.", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
