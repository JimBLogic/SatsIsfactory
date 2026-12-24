#!/usr/bin/env python3
"""CypherLab v2 local jury protocol, signed Nostr-shaped events. No funds or network."""
from __future__ import annotations

import argparse
import copy
import hashlib
import json
import re
import secrets
import sys
from pathlib import Path

from coincurve import PrivateKey, PublicKey, PublicKeyXOnly

SCHEMA = "cypherlab-jury-v2"
KIND = 20089  # experimental local kind; not an assigned NIP kind
HEX32 = re.compile(r"[0-9a-f]{64}")
HEX64 = re.compile(r"[0-9a-f]{128}")
COMPRESSED = re.compile(r"0[23][0-9a-f]{64}")
OUTCOMES = ("seller_100", "buyer_100", "seller_70")
MAX_CANDIDATES = 1000
HIGH_AMOUNT_SAT = 100_000_000  # research parameter, not accepted standard
ROOT = Path(__file__).resolve().parents[1]


class JuryError(ValueError):
    """Invalid or inconsistent local protocol transcript."""


def need(condition, reason):
    if not condition:
        raise JuryError(reason)


def uint(value, low=0, high=2**63 - 1):
    return type(value) is int and low <= value <= high


def hex32(value):
    return isinstance(value, str) and HEX32.fullmatch(value) is not None


def canonical(obj):
    return json.dumps(obj, ensure_ascii=False, sort_keys=True, separators=(",", ":"), allow_nan=False)


def sha(obj):
    return hashlib.sha256(canonical(obj).encode()).hexdigest()


def pub(key):
    return key.public_key_xonly.format().hex()


def event_id(event):
    return sha([0, event["pubkey"], event["created_at"], event["kind"], event["tags"], event["content"]])


def sign_event(key, order, action, payload, ts):
    need(hex32(order) and uint(ts), "invalid order/time")
    event = {"pubkey": pub(key), "created_at": ts, "kind": KIND,
             "tags": [["t", SCHEMA], ["order", order], ["action", action]],
             "content": canonical(payload)}
    event["id"] = event_id(event)
    event["sig"] = key.sign_schnorr(bytes.fromhex(event["id"])).hex()
    return event


def payload_of(event):
    try:
        payload = json.loads(event["content"])
    except (ValueError, KeyError, TypeError) as exc:
        raise JuryError("invalid event payload") from exc
    need(isinstance(payload, dict), "payload must be object")
    return payload


def verify_event(event, *, key, order, action, payload, earliest, latest):
    try:
        need(set(event) == {"pubkey", "created_at", "kind", "tags", "content", "id", "sig"}, "event shape")
        need(hex32(key) and key == event["pubkey"] and type(event["kind"]) is int and event["kind"] == KIND,
             "wrong key/kind")
        need(uint(event["created_at"], earliest, latest), "event timestamp outside window")
        need(event["tags"] == [["t", SCHEMA], ["order", order], ["action", action]], "event context mismatch")
        need(event["content"] == canonical(payload), "payload mismatch")
        need(hex32(event["id"]) and isinstance(event["sig"], str) and HEX64.fullmatch(event["sig"]),
             "signature encoding")
        need(event_id(event) == event["id"], "event hash mismatch")
        need(PublicKeyXOnly(bytes.fromhex(key)).verify(bytes.fromhex(event["sig"]), bytes.fromhex(event["id"])),
             "signature mismatch")
    except (KeyError, TypeError, ValueError, UnicodeError) as exc:
        raise JuryError(str(exc)) from exc
    return True


def rules(amount_sat):
    need(uint(amount_sat, 1, 21_000_000 * 100_000_000), "invalid amount in integer sats")
    return (5, 7, 5) if amount_sat < HIGH_AMOUNT_SAT else (7, 10, 6)


def make_policy(order, amount_sat, buyer, seller, coordinator, pool_open, freeze_at,
                ready_deadline, vote_open, vote_deadline, fee_sat=10_000, bond_sat=20_000):
    q, n, reserves = rules(amount_sat)
    need(all(hex32(k) for k in (order, buyer, seller, coordinator)), "invalid public identifier")
    need(len({buyer, seller, coordinator}) == 3, "participants must be distinct keys")
    times = (pool_open, freeze_at, ready_deadline, vote_open, vote_deadline)
    need(all(uint(t) for t in times) and all(a < b for a, b in zip(times, times[1:])), "invalid time windows")
    need(uint(fee_sat, 0, amount_sat) and uint(bond_sat, 1), "invalid fee/bond")
    return {"schema": SCHEMA, "order": order, "amount_sat": amount_sat,
            "buyer": buyer, "seller": seller, "coordinator": coordinator,
            "pool_open": pool_open, "freeze_at": freeze_at, "ready_deadline": ready_deadline,
            "vote_open": vote_open, "vote_deadline": vote_deadline,
            "quorum": q, "jury_size": n, "reserve_count": reserves,
            "fee_per_completed_sat_modelled": fee_sat, "bond_sat_modelled": bond_sat,
            "outcomes": list(OUTCOMES), "penalty_policy": "evidence_only_no_automatic_slash",
            "funds_policy": "simulated_never_moves_funds", "beacon_policy": "local_seed_not_distributed"}


def validate_policy(p):
    expected = make_policy(p["order"], p["amount_sat"], p["buyer"], p["seller"], p["coordinator"],
                           p["pool_open"], p["freeze_at"], p["ready_deadline"],
                           p["vote_open"], p["vote_deadline"],
                           p["fee_per_completed_sat_modelled"], p["bond_sat_modelled"])
    need(canonical(p) == canonical(expected), "policy mismatch")
    return expected


def offer(key, policy, ts):
    payload = {"policy_hash": sha(policy), "availability_through": policy["vote_deadline"],
               "bond_sat_modelled": policy["bond_sat_modelled"]}
    return sign_event(key, policy["order"], "AVAILABLE", payload, ts)


def pool_keys(policy, offers):
    validate_policy(policy)
    need(isinstance(offers, list) and 1 <= len(offers) <= MAX_CANDIDATES, "invalid roster size")
    expected = {"policy_hash": sha(policy), "availability_through": policy["vote_deadline"],
                "bond_sat_modelled": policy["bond_sat_modelled"]}
    keys = set()
    for e in offers:
        key = e["pubkey"]
        need(key not in keys and key not in (policy["buyer"], policy["seller"], policy["coordinator"]),
             "duplicate or participant key in roster")
        verify_event(e, key=key, order=policy["order"], action="AVAILABLE",
                     payload=expected, earliest=policy["pool_open"], latest=policy["freeze_at"] - 1)
        keys.add(key)
    return keys


def freeze_pool(policy, offers, coordinator_key):
    keys = pool_keys(policy, offers)
    need(len(keys) >= policy["jury_size"] + policy["reserve_count"], "insufficient standby pool")
    need(pub(coordinator_key) == policy["coordinator"], "wrong coordinator")
    # Freeze all candidate event IDs, not merely a list of claimed identities. Timestamp locally modelled.
    return sign_event(coordinator_key, policy["order"], "FROZEN",
                      {"policy_hash": sha(policy), "offer_ids": sorted(e["id"] for e in offers)},
                      policy["freeze_at"])


def rank_pool(policy, offers, freeze, seed):
    keys = pool_keys(policy, offers)
    need(hex32(seed), "seed must be 32-byte lowercase hex")
    expected = {"policy_hash": sha(policy), "offer_ids": sorted(e["id"] for e in offers)}
    verify_event(freeze, key=policy["coordinator"], order=policy["order"], action="FROZEN",
                 payload=expected, earliest=policy["freeze_at"], latest=policy["freeze_at"])
    # Anyone holding the frozen roster can reproduce this ranking. Coordinator can bias local seed
    # or omit offers before freeze; non-decentralized demonstrator, no security claim.
    ranked = sorted(keys, key=lambda k: (sha([SCHEMA, freeze["id"], seed, k]), k))
    required = policy["jury_size"] + policy["reserve_count"]
    need(len(ranked) >= required, "insufficient standby pool")
    return ranked[:required]


def checkin(key, policy, freeze, seed, ts):
    data = {"policy_hash": sha(policy), "freeze_id": freeze["id"], "seed": seed}
    return sign_event(key, policy["order"], "READY", data, ts)


def finalize_jury(policy, offers, freeze, seed, checkins, observed_at):
    need(uint(observed_at, policy["ready_deadline"]), "cannot finalize before readiness deadline")
    invited = rank_pool(policy, offers, freeze, seed)
    checked = {}
    data = {"policy_hash": sha(policy), "freeze_id": freeze["id"], "seed": seed}
    need(isinstance(checkins, list) and len(checkins) <= len(invited), "invalid check-in count")
    for record in checkins:
        need(set(record) == {"event", "observed_at"}, "check-in record shape")
        event, arrived = record["event"], record["observed_at"]
        key = event["pubkey"]
        need(key in invited and key not in checked, "uninvited or duplicate check-in")
        need(uint(arrived, policy["freeze_at"], policy["ready_deadline"] - 1), "check-in arrived outside window")
        verify_event(event, key=key, order=policy["order"], action="READY", payload=data,
                     earliest=policy["freeze_at"], latest=arrived)
        checked[key] = event["id"]
    selected = [k for k in invited if k in checked][:policy["jury_size"]]
    need(len(selected) == policy["jury_size"], "NO_FUNDS: full jury unavailable")
    return {"freeze_id": freeze["id"], "seed": seed, "invitees": invited,
            "checkin_ids": sorted(checked.values()), "selected": selected,
            "not_ready": [k for k in invited if k not in checked]}


def contract(policy, panel, evidence_hash):
    need(hex32(evidence_hash), "invalid blinded evidence commitment")
    return {"schema": SCHEMA, "policy_hash": sha(policy), "order": policy["order"],
            "panel": panel, "evidence_hash": evidence_hash,
            "amount_sat": policy["amount_sat"], "quorum": policy["quorum"],
            "outcomes": outcome_amounts(policy["amount_sat"])}


def outcome_amounts(amount_sat):
    rules(amount_sat)
    seller70 = amount_sat * 70 // 100
    return {"seller_100": {"buyer_sat": 0, "seller_sat": amount_sat},
            "buyer_100": {"buyer_sat": amount_sat, "seller_sat": 0},
            "seller_70": {"buyer_sat": amount_sat - seller70, "seller_sat": seller70}}


def prefund_terms(terms):
    # Both parties agree to escrow terms BEFORE shipping or dispute.
    # A later dossier must never require the losing party's approval to open a dispute.
    return {k: v for k, v in terms.items() if k != "evidence_hash"}


def agree(key, policy, terms, ts):
    return sign_event(key, policy["order"], "AGREED",
                      {"contract_hash": sha(prefund_terms(terms))}, ts)


def snapshot_evidence(key, policy, terms, ts):
    """Model the binding of one blinded dossier to an already-agreed contract.

    A coordinator's signature proves its assertion, not completeness/fairness of the
    dossier. Signed party manifests/reviewer access and independent timestamp witnesses
    are later requirements; this fixture has no real evidence.
    """
    need(pub(key) == policy["coordinator"], "wrong snapshot coordinator")
    payload = {"contract_hash": sha(prefund_terms(terms)),
               "evidence_hash": terms["evidence_hash"], "case_hash": sha(terms)}
    return sign_event(key, policy["order"], "EVIDENCE_FROZEN", payload, ts)


def verify_snapshot(policy, terms, snapshot):
    payload = {"contract_hash": sha(prefund_terms(terms)),
               "evidence_hash": terms["evidence_hash"], "case_hash": sha(terms)}
    verify_event(snapshot, key=policy["coordinator"], order=policy["order"],
                 action="EVIDENCE_FROZEN", payload=payload,
                 earliest=policy["vote_open"], latest=policy["vote_open"])


def verify_agreement(policy, terms, agreements):
    need(isinstance(agreements, list) and len(agreements) == 2, "two agreements required")
    signers = set()
    for e in agreements:
        key = e["pubkey"]
        need(key in (policy["buyer"], policy["seller"]) and key not in signers, "invalid agreeing party")
        verify_event(e, key=key, order=policy["order"], action="AGREED",
                     payload={"contract_hash": sha(prefund_terms(terms))}, earliest=policy["ready_deadline"],
                     latest=policy["vote_open"] - 1)
        signers.add(key)


def vote_payload(terms, outcome):
    need(outcome in OUTCOMES, "unsupported verdict")
    return {"contract_hash": sha(terms), "evidence_hash": terms["evidence_hash"], "outcome": outcome}


def sign_vote(key, terms, outcome, ts):
    return sign_event(key, terms["order"], "VOTE", vote_payload(terms, outcome), ts)


class JuryCase:
    """A selected panel, bound to one signed case. Vote import requires locally observed receipt time."""
    def __init__(self, policy, offers, freeze, seed, checkins, evidence_hash, agreements, evidence_snapshot):
        self.policy = validate_policy(policy)
        self.panel = finalize_jury(policy, offers, freeze, seed, checkins, policy["ready_deadline"])
        self.terms = contract(policy, self.panel, evidence_hash)
        verify_agreement(policy, self.terms, agreements)
        verify_snapshot(policy, self.terms, evidence_snapshot)
        self.all_candidates = sorted(e['pubkey'] for e in offers)
        self.records = {}
        self.last_observed = policy['vote_open']
        self.final_result = None
        self.equivocations = []
        self.equivocator_keys = set()

    def _verify_vote(self, event, observed_at):
        key = event["pubkey"]
        need(key in self.panel["selected"], "not a selected juror")
        need(uint(observed_at, self.policy["vote_open"], self.policy["vote_deadline"] - 1),
             "vote arrived outside voting window")
        data = payload_of(event)
        expected = vote_payload(self.terms, data.get("outcome"))
        verify_event(event, key=key, order=self.policy["order"], action="VOTE",
                     payload=expected, earliest=self.policy["vote_open"], latest=observed_at)
        return key, expected["outcome"]

    def submit(self, event, observed_at):
        need(self.final_result is None, 'jury already finalized')
        need(uint(observed_at, self.last_observed), 'non-monotonic receipt time')
        key, outcome = self._verify_vote(event, observed_at)
        self.last_observed = observed_at
        # Exact-id replay does not penalize. A second valid signature voting differently is
        # objective proof of conflicting statements about this same case, if both were received in time.
        if key in self.records:
            previous = self.records[key]
            if previous["outcome"] != outcome:
                proof = {"first": previous["event"], "second": event}
                ids = {proof["first"]["id"], proof["second"]["id"]}
                if not any({p["first"]["id"], p["second"]["id"]} == ids for p in self.equivocations):
                    self.equivocations.append(proof)
                self.equivocator_keys.add(key)
                return "EQUIVOCATION_RECORDED_VOTE_EXCLUDED"
            return "REPLAY_OR_DUPLICATE_IGNORED"
        self.records[key] = {"event": event, "observed_at": observed_at, "outcome": outcome}
        return "ACCEPTED"

    def result(self, observed_at):
        need(uint(observed_at, self.policy["vote_deadline"]), "result not final before voting deadline")
        if self.final_result is not None:
            return copy.deepcopy(self.final_result)
        counts = {o: 0 for o in OUTCOMES}
        valid = {k: v for k, v in self.records.items() if k not in self.equivocator_keys}
        for vote in valid.values():
            counts[vote["outcome"]] += 1
        winners = [o for o, count in counts.items() if count >= self.policy["quorum"]]
        need(len(winners) <= 1, "ambiguous terminal verdict")
        winner = winners[0] if winners else None
        fee = self.policy["fee_per_completed_sat_modelled"]
        bond = self.policy["bond_sat_modelled"]
        compensation = {k: fee if k in valid else 0 for k in self.panel["selected"]}
        # No absent penalty: missing events do not prove misconduct. Evidence of equivocation
        # can justify a separate review, never automatic confiscation by this coordinator.
        self.final_result = {"status": "VERDICT" if winner else "NO_QUORUM_TIMEOUT",
                "verdict": winner, "vote_counts": counts,
                "settlement_modelled": self.terms["outcomes"][winner] if winner else None,
                "next_action": "VERIFY_SEPARATE_SETTLEMENT_PATH" if winner else "NEGOTIATE_OR_PREAGREED_TIMEOUT_PATH",
                "compensation_sat_modelled": compensation,
                "total_compensation_sat_modelled": sum(compensation.values()),
                "completed_jurors": sorted(valid),
                "not_completed": sorted(set(self.panel["selected"]) - set(valid) - self.equivocator_keys),
                "equivocator_keys": sorted(self.equivocator_keys),
                "bond_returns_sat_modelled": {k: bond for k in self.all_candidates},
                "slashed_sat": 0, "equivocation_proofs": self.equivocations,
                "funds_moved": False, "lightning_paid": False}
        return copy.deepcopy(self.final_result)


def key_link_payload(policy, panel, onchain_pub):
    need(isinstance(onchain_pub, str) and COMPRESSED.fullmatch(onchain_pub), "invalid compressed chain public key")
    try:
        # Valid curve point rather than only syntactically compressed bytes.
        PublicKey(bytes.fromhex(onchain_pub))
    except ValueError as exc:
        raise JuryError("invalid chain public key") from exc
    return {"policy_hash": sha(policy), "panel_hash": sha(panel), "onchain_pub": onchain_pub}


def verify_key_link(policy, panel, event, onchain_pub, ecdsa_sig_hex):
    """Check possession of both synthetic communication and chain keys, not a UTXO binding."""
    payload = key_link_payload(policy, panel, onchain_pub)
    need(event["pubkey"] in panel["selected"], "not selected for key link")
    need(onchain_pub[2:] not in panel["selected"], "reuse of juror communication key")
    need(isinstance(ecdsa_sig_hex, str) and re.fullmatch(r"[0-9a-f]{16,144}", ecdsa_sig_hex),
         "invalid chain key proof encoding")
    verify_event(event, key=event["pubkey"], order=policy["order"], action="KEY_LINK",
                 payload=payload, earliest=policy["ready_deadline"], latest=policy["ready_deadline"])
    try:
        valid = PublicKey(bytes.fromhex(onchain_pub)).verify(bytes.fromhex(ecdsa_sig_hex),
                                                            bytes.fromhex(event["id"]), hasher=None)
    except (ValueError, TypeError) as exc:
        raise JuryError("invalid chain key proof") from exc
    need(valid, "chain key possession signature mismatch")
    return True


def verify_key_links(policy, panel, links):
    """Require one distinct compressed chain key per selected Nostr juror."""
    need(isinstance(links, list) and len(links) == len(panel["selected"]), "incomplete key links")
    nostr_keys, chain_keys = set(), set()
    for link in links:
        need(set(link) == {"event", "onchain_pub", "ecdsa_sig_hex"}, "invalid link shape")
        event, chain = link["event"], link["onchain_pub"]
        need(event["pubkey"] not in nostr_keys and chain[2:] not in chain_keys, "duplicate key links")
        verify_key_link(policy, panel, event, chain, link["ecdsa_sig_hex"])
        nostr_keys.add(event["pubkey"])
        chain_keys.add(chain[2:])
    need(nostr_keys == set(panel["selected"]), "key links do not match selected panel")
    return True


def demo(scenario, amount_sat=50_000_000, fee_sat=10_000, bond_sat=20_000, link_callback=None, reward_signer_sink=None):
    buyer, seller, coord = (PrivateKey() for _ in range(3))
    order = secrets.token_hex(32)
    policy = make_policy(order, amount_sat, pub(buyer), pub(seller), pub(coord),
                         1000, 1010, 1020, 1030, 1060, fee_sat, bond_sat)
    key_by_pub = {pub(k): k for k in (PrivateKey() for _ in range(24))}
    offers = [offer(k, policy, 1001) for k in key_by_pub.values()]
    freeze = freeze_pool(policy, offers, coord)
    # Local entropy sampled only after freeze in this process.
    seed = secrets.token_hex(32)
    invited = rank_pool(policy, offers, freeze, seed)
    checkins = [{"event": checkin(key_by_pub[k], policy, freeze, seed, 1011), "observed_at": 1012}
                for k in invited[2:]]
    panel = finalize_jury(policy, offers, freeze, seed, checkins, 1020)
    # Optional integration hook for local in-memory proof of possession linking independent
    # ECDSA settlement keys to selected Nostr jurors. No private keys leave this function.
    if link_callback is not None:
        active = True
        linked = {}
        def sign_link(juror_pub, chain_pub):
            need(active and juror_pub in panel["selected"], "key link session inactive or wrong juror")
            payload = key_link_payload(policy, panel, chain_pub)
            need(juror_pub not in linked and chain_pub[2:] not in {v[2:] for v in linked.values()},
                 "duplicate key link")
            need(chain_pub[2:] not in panel["selected"], "reuse of juror communication key")
            linked[juror_pub] = chain_pub
            return sign_event(key_by_pub[juror_pub], policy["order"], "KEY_LINK", payload,
                              policy["ready_deadline"])
        try:
            link_callback(copy.deepcopy(policy), copy.deepcopy(panel), sign_link)
        finally:
            active = False
        need(set(linked) == set(panel["selected"]), "incomplete key-link session")
    evidence_hash = sha(["SYNTHETIC_BLINDED_DOSSIER", order])
    terms = contract(policy, panel, evidence_hash)
    agreements = [agree(k, policy, terms, 1021) for k in (buyer, seller)]
    evidence_snapshot = snapshot_evidence(coord, policy, terms, policy["vote_open"])
    case = JuryCase(policy, offers, freeze, seed, checkins, evidence_hash, agreements, evidence_snapshot)
    q, n = policy["quorum"], policy["jury_size"]
    if scenario == "seller":
        outcomes = ["seller_100"] * q + ["buyer_100"] * (n - q)
    elif scenario == "buyer":
        outcomes = ["buyer_100"] * q + ["seller_100"] * (n - q)
    elif scenario == "partial":
        outcomes = ["seller_70"] * q + ["buyer_100"] * (n - q)
    elif scenario == "no-quorum":
        outcomes = ["seller_100"] * (q - 1)
    elif scenario == "split":
        outcomes = (list(OUTCOMES) * n)[:n]
    elif scenario == "equivocation":
        outcomes = ["seller_100"] * q + ["buyer_100"] * (n - q)
    else:
        raise JuryError("unknown scenario")
    votes = [{"event": sign_vote(key_by_pub[k], terms, outcome, 1040), "observed_at": 1041}
             for k, outcome in zip(panel["selected"], outcomes)]
    if scenario == "equivocation":
        votes.append({"event": sign_vote(key_by_pub[panel["selected"][0]], terms, "buyer_100", 1042),
                      "observed_at": 1043})
    for record in votes:
        case.submit(record["event"], record["observed_at"])
    result = case.result(1060)
    if reward_signer_sink is not None:
        # Private in-memory synthetic key capability, not a durable wallet or
        # an external signer. Once consumed, cannot authorize a replacement batch.
        expected = {k: result["compensation_sat_modelled"][k] for k in result["completed_jurors"]}
        consumed = False
        def sign_reward_batch(context):
            nonlocal consumed
            need(not consumed, "reward signer already consumed")
            consumed = True  # fail closed even if subsequent validation fails
            need(context.get("schema") == "satsisfactory-reward-binding-v1" and
                 context.get("network") == "OFFLINE_SYNTHETIC", "wrong reward fixture domain")
            rows = context.get("recipients")
            need(isinstance(rows,list) and len(rows)==len(expected) and
                 len({r.get("juror_pubkey") for r in rows})==len(rows) and
                 {r.get("juror_pubkey"):r.get("amount_sat") for r in rows}==expected,
                 "reward recipients differ from signed jury result")
            for k in ("session_id","funding_txid","payout_txid"):
                need(hex32(context.get(k)), "invalid reward fixture identifier")
            need(context["funding_txid"]!=context["payout_txid"] and uint(context.get("funding_vout"),0,2**32-1),"invalid funding outpoint")
            vf,vu,obs=(context.get(k) for k in ("valid_from","valid_until","observed_at"))
            need(all(uint(v,1) for v in (vf,vu,obs)) and vf <= obs <= vu and vf < vu,"invalid reward fixture window")
            events=[]
            for r in rows:
                pk=r["juror_pubkey"]
                need(hex32(r.get("payment_hash")) and isinstance(r.get("lnd_pubkey"),str)
                     and re.fullmatch(r"0[23][a-f0-9]{64}",r["lnd_pubkey"]),"invalid beneficiary fixture")
                payload={k:context[k] for k in ("schema","network","session_id","funding_txid","funding_vout","payout_txid","valid_from","valid_until")}
                payload.update({k:r[k] for k in ("lnd_pubkey","payment_hash","amount_sat")})
                ev={"pubkey":pk,"created_at":obs,"kind":20090,
                    "tags":[["t",context["schema"]],["session",context["session_id"]],["action","AUTHORIZE_REWARD"],["payout",context["payout_txid"]]],
                    "content":canonical(payload)}
                ev["id"]=event_id(ev)
                ev["sig"]=key_by_pub[pk].sign_schnorr(bytes.fromhex(ev["id"])).hex()
                events.append(ev)
            return events
        reward_signer_sink(sign_reward_batch)
    return {"network": "OFFLINE_SYNTHETIC", "policy": policy, "offers": offers, "freeze": freeze,
            "seed": seed, "checkins": checkins, "panel": panel, "terms": terms,
            "agreements": agreements, "evidence_snapshot": evidence_snapshot,
            "votes": votes, "finalized_at": 1060,
            "result": result,
            "limits": ["Local observation timestamps are not independently certified.",
                       "Synthetic keys and local seed cannot establish independent humans or unbiased lottery.",
                       "Signed verdicts are not Bitcoin settlement signatures or proof of physical delivery.",
                       "The locally signed evidence snapshot does not establish dossier completeness."]}


def verify_report(report):
    """Strictly re-evaluate signed transcript, including outcomes and compensation. No keys required."""
    need(report.get("network") == "OFFLINE_SYNTHETIC", "only local synthetic reports accepted")
    p = validate_policy(report["policy"])
    case = JuryCase(p, report["offers"], report["freeze"], report["seed"], report["checkins"],
                    report["terms"]["evidence_hash"], report["agreements"], report["evidence_snapshot"])
    need(canonical(case.terms) == canonical(report["terms"]), "contract differs from transcript")
    need(canonical(case.panel) == canonical(report["panel"]), "panel differs from transcript")
    votes = report["votes"]
    need(isinstance(votes, list) and len(votes) <= MAX_CANDIDATES, "invalid number of vote records")
    previous_time = p["vote_open"]
    for record in votes:
        need(set(record) == {"event", "observed_at"}, "vote record shape")
        need(uint(record["observed_at"], previous_time, p["vote_deadline"] - 1), "non-monotonic receipt time")
        previous_time = record["observed_at"]
        case.submit(record["event"], record["observed_at"])
    actual = case.result(report["finalized_at"])
    need(canonical(actual) == canonical(report["result"]), "claimed result differs from signed transcript")
    return actual


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scenario", choices=("seller", "buyer", "partial", "no-quorum", "split", "equivocation"),
                        default="seller")
    parser.add_argument("--amount-sat", type=int, default=50_000_000)
    parser.add_argument("--fee-sat", type=int, default=10_000)
    parser.add_argument("--bond-sat", type=int, default=20_000)
    parser.add_argument("--out", help="new report directory under results/ (single name), optional")
    parser.add_argument("--verify", type=Path, help="verify an existing local synthetic JSON report")
    args = parser.parse_args()
    try:
        if args.verify:
            output = verify_report(json.loads(args.verify.read_text(encoding="utf-8")))
        else:
            report = demo(args.scenario, args.amount_sat, args.fee_sat, args.bond_sat)
            output = verify_report(report)
            if args.out:
                need(re.fullmatch(r"[a-zA-Z0-9_-]+", args.out), "invalid output name")
                root = (ROOT / "results").resolve()
                need(root.parent == ROOT.resolve(), "results root redirected")
                dest = (root / args.out).resolve()
                need(dest.parent == root, "output path redirected")
                dest.mkdir(parents=True, exist_ok=False)
                (dest / "report.json").write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
        print(json.dumps(output, ensure_ascii=False, indent=2))
    except (JuryError, KeyError, TypeError, OSError, ValueError) as exc:
        print(f"STOP: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
