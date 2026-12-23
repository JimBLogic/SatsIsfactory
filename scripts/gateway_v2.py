#!/usr/bin/env python3
"""Offline CypherLab operator competition and portable contract-state exercise.

Synthetic keys, prices and public aliases only. No Telegram, relay, Bitcoin or
Lightning calls. A signed user status is NOT payment, escrow or delivery proof.
"""
import argparse
import copy
import json
import re
import secrets
import sys
import time
from pathlib import Path

from coincurve import PrivateKey

if __package__:
    from .commerce import EvidenceError, canonical, digest, pub, sign_event, verify_event
else:
    from commerce import EvidenceError, canonical, digest, pub, sign_event, verify_event

SCHEMA = "cypherlab-gateway-v2-offline"
REGISTRY_ORDER = digest([SCHEMA, "operator-registry"])
POOL = "shared-regtest-pool-v1"
ROOT = Path(__file__).resolve().parents[1]
HEX32 = re.compile(r"[a-f0-9]{64}\Z")
ALIAS = re.compile(r"[a-z0-9-]{3,32}\Z")
HANDLE = re.compile(r"@synthetic_[a-z0-9_]{3,24}bot\Z")
KINDS = {"btc-exchange", "physical-good", "digital-good", "service"}
MAX_SATS = 1_000_000_000
MAX_REGISTRY_TTL = 24 * 3600
MAX_QUOTE_TTL = 600
MAX_CONTRACT_TTL = 7 * 86400
MAX_FILE = 256 * 1024
ACTIONS = {"RECEIVED", "ACCEPTED", "REFUSED", "DISPUTED"}
TRANSITIONS = {
    "AGREED": {"RECEIVED", "DISPUTED"},
    "RECEIVED": {"ACCEPTED", "REFUSED", "DISPUTED"},
    "REFUSED": {"DISPUTED"},
    "ACCEPTED": set(),
    "DISPUTED": set(),
}


def require(cond, msg):
    if not cond:
        raise EvidenceError(msg)


def exact(value, fields):
    require(type(value) is dict and set(value) == set(fields), "unknown or missing fields")


def num(value, lo, hi):
    require(type(value) is int and lo <= value <= hi, "integer out of bounds")
    return value


def hex32(value):
    require(type(value) is str and HEX32.fullmatch(value) is not None, "invalid 32-byte hex")
    return value


def timestamp(value):
    return num(value, 0, 2**53 - 1)


def decode(event):
    exact(event, ["pubkey", "created_at", "kind", "tags", "content", "id", "sig"])
    require(type(event["content"]) is str and len(event["content"]) <= MAX_FILE,
            "event too large or invalid content")
    try:
        payload = json.loads(event["content"])
        require(canonical(payload) == event["content"], "noncanonical content")
    except (ValueError, TypeError, RecursionError) as err:
        raise EvidenceError("malformed event content") from err
    return payload


def operator_fee(amount, bps):
    """Integer ceiling, including sub-satoshi rounding, no floats or fiat."""
    num(amount, 1, MAX_SATS)
    num(bps, 0, 100)
    return (amount * bps + 9999) // 10_000


def registry(key, alias, handle, bps, now, ttl=3600):
    num(ttl, 1, MAX_REGISTRY_TTL)
    timestamp(now)
    data = {"schema": SCHEMA, "alias": alias, "telegram_hint": handle,
            "fee_bps": bps, "pool": POOL, "binding": "SELF_CLAIM_LOCAL_ONLY",
            "from": now, "until": now + ttl}
    ev = sign_event(key, REGISTRY_ORDER, "OPERATOR_REGISTRY", data, now)
    verify_registry(ev, now, pub(key))
    return ev


def verify_registry(event, now, expected_key):
    timestamp(now)
    data = decode(event)
    exact(data, ["schema", "alias", "telegram_hint", "fee_bps", "pool", "binding",
                 "from", "until"])
    require(data["schema"] == SCHEMA and data["pool"] == POOL
            and data["binding"] == "SELF_CLAIM_LOCAL_ONLY", "unknown registry scope")
    require(type(data["alias"]) is str and ALIAS.fullmatch(data["alias"]) is not None,
            "invalid synthetic alias")
    require(type(data["telegram_hint"]) is str and HANDLE.fullmatch(data["telegram_hint"]) is not None,
            "only explicitly synthetic Telegram aliases allowed")
    num(data["fee_bps"], 0, 100)
    start, end = timestamp(data["from"]), timestamp(data["until"])
    require(0 < end - start <= MAX_REGISTRY_TTL and start <= now < end,
            "registry expired, future or duration invalid")
    require(event["created_at"] == start, "registry timestamp mismatch")
    verify_event(event, key=hex32(expected_key), order=REGISTRY_ORDER,
                 action="OPERATOR_REGISTRY", payload=data, now=now, earliest=start)
    return data


def make_intent(buyer_key, seller_key, amount_sat, trade_kind, now, ttl=3600):
    """Random per-contract order and deliverable salt; only synthetic values."""
    num(ttl, 1, MAX_CONTRACT_TTL)
    timestamp(now)
    order = secrets.token_hex(32)
    data = {"schema": SCHEMA, "order": order, "buyer": pub(buyer_key),
            "seller": pub(seller_key), "amount_sat": amount_sat, "trade_kind": trade_kind,
            "deliverable_commitment": digest([SCHEMA, "synthetic-deliverable", secrets.token_hex(32)]),
            "created": now, "expires": now + ttl}
    check_intent(data, now)
    return data


def check_intent(data, now):
    timestamp(now)
    exact(data, ["schema", "order", "buyer", "seller", "amount_sat", "trade_kind",
                 "deliverable_commitment", "created", "expires"])
    require(data["schema"] == SCHEMA and type(data["trade_kind"]) is str
            and data["trade_kind"] in KINDS, "unknown trade category")
    for field in ("order", "buyer", "seller", "deliverable_commitment"):
        hex32(data[field])
    require(data["buyer"] != data["seller"], "buyer == seller")
    num(data["amount_sat"], 1, MAX_SATS)
    start, end = timestamp(data["created"]), timestamp(data["expires"])
    require(0 < end - start <= MAX_CONTRACT_TTL and start <= now < end,
            "intent expired, future or duration invalid")


def make_quote(key, reg, intent, now, ttl=300):
    num(ttl, 1, MAX_QUOTE_TTL)
    timestamp(now)
    check_intent(intent, now)
    profile = verify_registry(reg, now, pub(key))
    end = min(now + ttl, profile["until"], intent["expires"])
    data = {"schema": SCHEMA, "intent_hash": digest(intent), "registry_id": reg["id"],
            "amount_sat": intent["amount_sat"], "fee_bps": profile["fee_bps"],
            "fee_sat": operator_fee(intent["amount_sat"], profile["fee_bps"]),
            "nonce": secrets.token_hex(32), "from": now, "until": end}
    ev = sign_event(key, intent["order"], "FEE_QUOTE", data, now)
    verify_quote(ev, reg, intent, now, pub(key))
    return ev


def verify_quote(quote, reg, intent, when, expected_key):
    timestamp(when)
    data = decode(quote)
    exact(data, ["schema", "intent_hash", "registry_id", "amount_sat", "fee_bps",
                 "fee_sat", "nonce", "from", "until"])
    start, end = timestamp(data["from"]), timestamp(data["until"])
    require(0 < end - start <= MAX_QUOTE_TTL and start <= when < end,
            "quote expired, future or duration invalid")
    require(quote["created_at"] == start, "quote timestamp mismatch")
    check_intent(intent, when)
    check_intent(intent, start)
    profile = verify_registry(reg, start, expected_key)
    require(end <= min(profile["until"], intent["expires"]), "quote outlives registry or intent")
    require(data["schema"] == SCHEMA and data["intent_hash"] == digest(intent)
            and data["registry_id"] == reg["id"], "quote for wrong intent/registry")
    hex32(data["nonce"])
    num(data["amount_sat"], 1, MAX_SATS)
    num(data["fee_bps"], 0, 100)
    num(data["fee_sat"], 0, MAX_SATS)
    require(data["amount_sat"] == intent["amount_sat"]
            and data["fee_bps"] == profile["fee_bps"]
            and data["fee_sat"] == operator_fee(intent["amount_sat"], profile["fee_bps"]),
            "incorrect fee, amount or tariff")
    verify_event(quote, key=expected_key, order=intent["order"], action="FEE_QUOTE",
                 payload=data, now=when, earliest=start)
    return data


def agreement_payload(intent, reg, quote):
    return {"schema": SCHEMA, "intent_hash": digest(intent), "registry_id": reg["id"],
            "quote_id": quote["id"], "operator": reg["pubkey"],
            "authority": "NOT_ESCROW_NO_OPERATOR_RELEASE"}


def genesis(bundle):
    return digest([SCHEMA, digest(bundle["intent"]), bundle["registry"]["id"],
                   bundle["quote"]["id"], [e["id"] for e in bundle["agreements"]]])


def create_bundle(intent, reg, quote, buyer_key, seller_key, now):
    data = agreement_payload(intent, reg, quote)
    agreements = [sign_event(k, intent["order"], "AGREED_GATEWAY", data, now)
                  for k in (buyer_key, seller_key)]
    bundle = {"schema": SCHEMA, "intent": copy.deepcopy(intent), "registry": copy.deepcopy(reg),
              "quote": copy.deepcopy(quote), "agreements": agreements, "journal": []}
    verify_bundle(bundle, now, trusted_operator=reg["pubkey"])
    return bundle


def verify_bundle(bundle, now, *, trusted_operator, known_head=None):
    """Portable offline state. A trusted operator key must be pinned by caller.

    known_head is an optional checkpoint that MUST appear in the ancestry.
    Without a prior checkpoint, historical truncation/forking is undetectable.
    """
    exact(bundle, ["schema", "intent", "registry", "quote", "agreements", "journal"])
    require(bundle["schema"] == SCHEMA, "unknown protocol")
    timestamp(now)
    hex32(trusted_operator)
    if known_head is not None:
        hex32(known_head)
    intent = bundle["intent"]
    reg, quote, agreements = bundle["registry"], bundle["quote"], bundle["agreements"]
    require(type(agreements) is list and len(agreements) == 2, "two signatures required")
    exact(intent, ["schema", "order", "buyer", "seller", "amount_sat", "trade_kind",
                   "deliverable_commitment", "created", "expires"])
    require(trusted_operator not in {intent["buyer"], intent["seller"]},
            "operator cannot be a trade participant in this demo")
    for e in agreements:
        decode(e)
    agreed_time = max(timestamp(e["created_at"]) for e in agreements)
    require(agreed_time <= now, "agreement in future")
    # Verify both signatures were made while the same quote was valid.
    q = verify_quote(quote, reg, intent, agreed_time, trusted_operator)
    data = agreement_payload(intent, reg, quote)
    for event, key in zip(agreements, (intent["buyer"], intent["seller"])):
        require(q["from"] <= timestamp(event["created_at"]) <= agreed_time, "agreement before quote")
        verify_event(event, key=key, order=intent["order"], action="AGREED_GATEWAY",
                     payload=data, now=agreed_time, earliest=q["from"])
    prev = genesis(bundle)
    chain = [prev]
    state = "AGREED"
    last_time = agreed_time
    journal = bundle["journal"]
    require(type(journal) is list and len(journal) <= 10, "journal size invalid")
    for i, event in enumerate(journal, 1):
        p = decode(event)
        exact(p, ["schema", "agreement_root", "sequence", "previous", "action"])
        sequence = num(p["sequence"], 1, 10)
        require(p["schema"] == SCHEMA and p["agreement_root"] == chain[0]
                and sequence == i and p["previous"] == prev, "broken journal sequence or previous hash")
        action = p["action"]
        require(type(action) is str and action in ACTIONS and action in TRANSITIONS[state],
                "illegal status transition")
        signer = event["pubkey"]
        allowed = {intent["buyer"], intent["seller"]} if action == "DISPUTED" else {intent["buyer"]}
        require(signer in allowed and signer != trusted_operator, "status signer not authorized")
        ts = timestamp(event["created_at"])
        require(last_time <= ts < intent["expires"] and ts <= now, "status expired, replayed or future")
        verify_event(event, key=signer, order=intent["order"], action=action,
                     payload=p, now=now, earliest=last_time)
        require(event["id"] not in chain, "duplicate status event")
        last_time = ts
        prev = event["id"]
        chain.append(prev)
        state = action
    require(known_head is None or known_head in chain, "rollback/fork against pinned checkpoint")
    return {"state": state, "head": prev, "journal_length": len(journal),
            "expired_now": now >= intent["expires"], "fee_sat_modelled": q["fee_sat"],
            "contract_amount_sat_modelled": intent["amount_sat"],
            "funding": "NOT_RUN", "settlement": "NOT_RUN",
            "operator_release": "IMPOSSIBLE_IN_THIS_STATE_MODEL",
            "proof_of_delivery": "NOT_ESTABLISHED_BY_STATUS"}


def append_status(bundle, key, action, now, *, trusted_operator):
    result = verify_bundle(bundle, now, trusted_operator=trusted_operator)
    require(now < bundle["intent"]["expires"], "cannot update expired contract")
    payload = {"schema": SCHEMA, "agreement_root": genesis(bundle),
               "sequence": len(bundle["journal"]) + 1,
               "previous": result["head"], "action": action}
    event = sign_event(key, bundle["intent"]["order"], action, payload, now)
    # Copy then verify before returning; invalid updates cannot mutate caller state.
    candidate = copy.deepcopy(bundle)
    candidate["journal"].append(event)
    verify_bundle(candidate, now, trusted_operator=trusted_operator,
                  known_head=result["head"])
    return candidate


def demo(amount, trade_kind, scenario, now, choice="cheapest", interactive=False):
    require(scenario in {"unconfirmed", "received", "cooperative", "dispute"}, "unknown scenario")
    require(choice in {"a", "b", "cheapest"}, "unknown operator choice")
    buyer, seller, a, b = [PrivateKey() for _ in range(4)]
    keys = [a, b]
    intent = make_intent(buyer, seller, amount, trade_kind, now)
    profiles = [registry(a, "cypherlab-a", "@synthetic_cypherlab_abot", 2, now),
                registry(b, "cypherlab-b", "@synthetic_cypherlab_bbot", 1, now)]
    quotes = [make_quote(k, r, intent, now) for k, r in zip(keys, profiles)]
    prices = [{"alias": decode(r)["alias"], "fee_sat": decode(q)["fee_sat"]}
              for r, q in zip(profiles, quotes)]
    selector = 0 if choice == "a" else 1 if choice == "b" else min(
        range(2), key=lambda i: (prices[i]["fee_sat"], i))
    if interactive:
        print("Acuerdo sintético:", intent["order"], amount, "sats", trade_kind)
        for i, item in enumerate(prices, 1):
            print(i, item["alias"], item["fee_sat"], "sats (comisión modelada)")
        answer = input("Elige operador: 1 o 2 (cualquier otra entrada cancela): ").strip()
        require(answer in {"1", "2"}, "cancelled")
        selector = int(answer) - 1
    agreement_at = int(time.time()) if interactive else now
    status_at = [agreement_at] * 3 if interactive else [now + 1, now + 2, now + 3]
    selected_key = pub(keys[selector])
    bundle = create_bundle(intent, profiles[selector], quotes[selector], buyer, seller, agreement_at)
    first = verify_bundle(bundle, agreement_at, trusted_operator=selected_key)["head"]
    if scenario != "unconfirmed":
        bundle = append_status(bundle, buyer, "RECEIVED", status_at[0], trusted_operator=selected_key)
    if scenario == "cooperative":
        bundle = append_status(bundle, buyer, "ACCEPTED", status_at[1], trusted_operator=selected_key)
    if scenario == "dispute":
        bundle = append_status(bundle, buyer, "REFUSED", status_at[1], trusted_operator=selected_key)
        bundle = append_status(bundle, seller, "DISPUTED", status_at[2], trusted_operator=selected_key)
    # Serialize/deserialize to simulate independent transport. Registry/quote and fees
    # are not rewritten; the second operator acts as a read-only verifier.
    portable = json.loads(canonical(bundle))
    result = verify_bundle(portable, status_at[2], trusted_operator=selected_key, known_head=first)
    observer = 1 - selector
    observed_at = status_at[2]
    proof = {"schema": SCHEMA, "bundle_hash": digest(portable), "head": result["head"],
             "status": "PORTABLE_STATE_VERIFIED_READ_ONLY", "operator": selected_key}
    witness = sign_event(keys[observer], intent["order"], "PORTABLE_CHECK", proof, observed_at)
    return {"schema": SCHEMA, "network": "OFFLINE_SYNTHETIC", "profiles": profiles,
            "fee_quotes": quotes, "bundle": portable, "pinned_operator_pubkey_demo": selected_key,
            "initial_checkpoint": first, "observed_at": observed_at,
            "observer": {"pubkey": pub(keys[observer]), "alias": prices[observer]["alias"],
                         "status": "PORTABLE_STATE_VERIFIED_READ_ONLY", "attestation": witness},
            "result": result,
            "limitations": ["SELF_CLAIM_NOT_TELEGRAM_OWNERSHIP",
                            "NO_PUBLIC_RELAY_OR_BOT", "NO_ESCROW_OR_LIGHTNING"]}


def verify_report(report, now, *, trusted_operator, known_head=None):
    """Read-only verifier; never trust a pinned key supplied by the report itself."""
    exact(report, ["schema", "network", "profiles", "fee_quotes", "bundle",
                   "pinned_operator_pubkey_demo", "initial_checkpoint", "observed_at",
                   "observer", "result", "limitations"])
    require(report["schema"] == SCHEMA and report["network"] == "OFFLINE_SYNTHETIC",
            "not a synthetic gateway report")
    # Recompute core status from signed events. The outer report is untrusted;
    # neither its advertised operator key nor its displayed result act as authority.
    observed = timestamp(report["observed_at"])
    require(observed <= now, "report from future")
    bundle = report["bundle"]
    result = verify_bundle(bundle, now, trusted_operator=trusted_operator, known_head=known_head)
    require(report["pinned_operator_pubkey_demo"] == trusted_operator
            and report["initial_checkpoint"] == genesis(bundle), "wrong report checkpoint/operator")
    historic = verify_bundle(bundle, observed, trusted_operator=trusted_operator)
    require(historic == report["result"], "displayed result differs from signed state")
    profiles, quotes = report["profiles"], report["fee_quotes"]
    require(type(profiles) is list and type(quotes) is list and len(profiles) == len(quotes) == 2,
            "two competing profiles and quotes required")
    identities, aliases, handles, selected = set(), set(), set(), 0
    agreement_at = max(e["created_at"] for e in bundle["agreements"])
    observer_key = None
    observer_alias = None
    for reg, quote in zip(profiles, quotes):
        key = hex32(reg["pubkey"])
        q = decode(quote)
        quote_time = timestamp(q["from"])
        info = verify_registry(reg, quote_time, key)
        verify_quote(quote, reg, bundle["intent"], agreement_at, key)
        require(key not in identities and info["alias"] not in aliases
                and info["telegram_hint"] not in handles
                and key not in {bundle["intent"]["buyer"], bundle["intent"]["seller"]},
                "duplicate or participant operator")
        identities.add(key)
        aliases.add(info["alias"])
        handles.add(info["telegram_hint"])
        if key == trusted_operator:
            require(reg == bundle["registry"] and quote == bundle["quote"], "selected quote differs")
            selected += 1
        else:
            observer_key, observer_alias = key, info["alias"]
    require(selected == 1 and observer_key is not None, "missing distinct observer")
    observer = report["observer"]
    exact(observer, ["pubkey", "alias", "status", "attestation"])
    require(observer["pubkey"] == observer_key and observer["alias"] == observer_alias
            and observer["status"] == "PORTABLE_STATE_VERIFIED_READ_ONLY",
            "observer data mismatch")
    proof = {"schema": SCHEMA, "bundle_hash": digest(bundle), "head": historic["head"],
             "status": observer["status"], "operator": trusted_operator}
    require(observer["attestation"]["created_at"] == observed, "observer timestamp mismatch")
    verify_event(observer["attestation"], key=observer_key, order=bundle["intent"]["order"],
                 action="PORTABLE_CHECK", payload=proof, now=observed, earliest=observed)
    return result


def save_report(report, name):
    require(type(name) is str and re.fullmatch(r"[a-zA-Z0-9_-]+", name) is not None,
            "choose a single new directory below results/")
    root = ROOT / "results"
    require(root.resolve().parent == ROOT.resolve() and root.resolve().name == "results",
            "results directory redirected")
    dest = root / name
    # New directory only; avoid overwriting existing reports.
    dest.mkdir(parents=True, exist_ok=False)
    (dest / "report.json").write_text(json.dumps(report, ensure_ascii=False, indent=2),
                                      encoding="utf-8")
    return dest / "report.json"


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)
    p = sub.add_parser("demo")
    p.add_argument("--amount-sat", type=int, default=50_000_000)
    p.add_argument("--trade-kind", choices=sorted(KINDS), default="physical-good")
    p.add_argument("--scenario", choices=["unconfirmed", "received", "cooperative", "dispute"],
                   default="cooperative")
    p.add_argument("--operator", choices=["a", "b", "cheapest"], default="cheapest")
    p.add_argument("--interactive", action="store_true")
    p.add_argument("--out", default="gateway-01")
    p = sub.add_parser("verify")
    p.add_argument("report", type=Path)
    p.add_argument("--trusted-operator", required=True,
                   help="Previously pinned 64-character hexadecimal Nostr pubkey")
    p.add_argument("--known-head", help="Previously saved 64-character checkpoint")
    args = parser.parse_args(argv)
    try:
        if args.command == "demo":
            r = demo(args.amount_sat, args.trade_kind, args.scenario,
                     int(time.time()) - 3, args.operator, args.interactive)
            verify_report(r, int(time.time()), trusted_operator=r["pinned_operator_pubkey_demo"],
                          known_head=r["initial_checkpoint"])
            path = save_report(r, args.out)
            print(json.dumps({"report": str(path), "selected_operator": r["pinned_operator_pubkey_demo"],
                              "head": r["result"]["head"], "observer": r["observer"]["alias"],
                              "state": r["result"]["state"],
                              "fee_sat": r["result"]["fee_sat_modelled"],
                              "settlement": r["result"]["settlement"]}, indent=2))
        else:
            require(args.report.stat().st_size <= MAX_FILE, "oversize report")
            r = json.loads(args.report.read_text(encoding="utf-8"))
            result = verify_report(r, int(time.time()), trusted_operator=args.trusted_operator,
                                   known_head=args.known_head)
            print(json.dumps(result, indent=2))
    except (EvidenceError, KeyError, TypeError, OSError, ValueError, RecursionError,
            EOFError, KeyboardInterrupt) as exc:
        print("STOP: " + str(exc), file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
