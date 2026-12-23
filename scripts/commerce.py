#!/usr/bin/env python3
"""CypherLab local commerce evidence exercise. Synthetic identities only; no relays."""
import argparse
import hashlib
import json
import re
import secrets
import sys
import time
from dataclasses import dataclass, field
from pathlib import Path

from coincurve import PrivateKey, PublicKeyXOnly

LAB = "cypherlab-regtest-v1"
KIND = 20088  # local experimental event only, not a standardized NIP kind
FEE_SAT = 5_000  # research parameter, never a fee guarantee
BOND_SAT = 20_000  # simulated availability deposit, not locked funds
ROOT = Path(__file__).resolve().parents[1]
HEX32 = re.compile(r"[0-9a-f]{64}")
HEX64 = re.compile(r"[0-9a-f]{128}")


class EvidenceError(ValueError):
    pass


def canonical(obj):
    return json.dumps(obj, ensure_ascii=False, sort_keys=True, separators=(",", ":"), allow_nan=False)


def digest(obj):
    return hashlib.sha256(canonical(obj).encode("utf-8")).hexdigest()


def pub(key):
    return key.public_key_xonly.format().hex()


def event_id(event):
    # NIP-01 serialization is a fixed-order ARRAY, not a sorted object.
    return digest([0, event["pubkey"], event["created_at"], event["kind"], event["tags"], event["content"]])


def sign_event(key, order, action, payload, ts):
    event = {"pubkey": pub(key), "created_at": ts, "kind": KIND,
             "tags": [["t", LAB], ["order", order], ["action", action]],
             "content": canonical(payload)}
    event["id"] = event_id(event)
    event["sig"] = key.sign_schnorr(bytes.fromhex(event["id"])).hex()
    return event


def verify_event(event, *, key, order, action, payload, now, earliest=0):
    try:
        if set(event) != {"pubkey", "created_at", "kind", "tags", "content", "id", "sig"}:
            raise EvidenceError("event shape")
        if type(event["created_at"]) is not int or not earliest <= event["created_at"] <= now:
            raise EvidenceError("event timestamp")
        if event["kind"] != KIND or event["pubkey"] != key:
            raise EvidenceError("wrong kind or signing key")
        if event["tags"] != [["t", LAB], ["order", order], ["action", action]]:
            raise EvidenceError("wrong lab, order or action")
        if event["content"] != canonical(payload):
            raise EvidenceError("payload mismatch")
        if not HEX32.fullmatch(event["id"]) or not HEX64.fullmatch(event["sig"]):
            raise EvidenceError("invalid signature encoding")
        if event_id(event) != event["id"]:
            raise EvidenceError("event digest mismatch")
        if not PublicKeyXOnly(bytes.fromhex(key)).verify(bytes.fromhex(event["sig"]), bytes.fromhex(event["id"])):
            raise EvidenceError("signature verification failed")
    except (KeyError, TypeError, ValueError, UnicodeError) as exc:
        raise EvidenceError(str(exc)) from exc
    return True


def jury_rules(amount_sat):
    if type(amount_sat) is not int or not 1 <= amount_sat <= 1_000_000_000:
        raise EvidenceError("amount must be integer sats, 1..1,000,000,000")
    # Provisional sat-native boundary, to be validated; not a fiat conversion.
    return (5, 7, 5) if amount_sat < 100_000_000 else (7, 10, 6)


def make_roster(order, keys, now, expiry):
    if expiry <= now:
        raise EvidenceError("availability window is empty")
    out = []
    for key in keys:
        data = {"expires_at": expiry, "available_from": now, "bond_sats_modelled": BOND_SAT}
        out.append(sign_event(key, order, "AVAILABLE", data, now))
    return out


def rank_roster(order, roster, seed, now):
    if not HEX32.fullmatch(seed):
        raise EvidenceError("random seed must be 32 bytes")
    keys = []
    for event in roster:
        data = json.loads(event["content"])
        key = event["pubkey"]
        if (set(data) != {"expires_at", "available_from", "bond_sats_modelled"}
                or data["bond_sats_modelled"] != BOND_SAT
                or not data["available_from"] <= now < data["expires_at"]):
            raise EvidenceError("availability out of range")
        verify_event(event, key=key, order=order, action="AVAILABLE", payload=data, now=now)
        keys.append(key)
    if len(set(keys)) != len(keys):
        raise EvidenceError("duplicate roster keys")
    frozen = digest(sorted(event["id"] for event in roster))
    ranked = sorted(keys, key=lambda key: (digest([LAB, "rank", frozen, seed, key]), key))
    return frozen, ranked


def select_jury(order, roster, seed, ready, amount_sat, now):
    """Fixed roster -> independent seed model -> signed check-in -> final immutable jury."""
    quorum, size, standbys = jury_rules(amount_sat)
    frozen, ranked = rank_roster(order, roster, seed, now)
    invitees = ranked[:size + standbys]
    if len(invitees) != size + standbys:
        raise EvidenceError("insufficient candidates for planned standby pool")
    checked = set()
    for event in ready:
        key = event["pubkey"]
        if key not in invitees or key in checked:
            raise EvidenceError("uninvited or duplicate check-in")
        data = {"roster_hash": frozen, "seed": seed}
        verify_event(event, key=key, order=order, action="READY", payload=data, now=now)
        checked.add(key)
    selected = [k for k in invitees if k in checked][:size]
    if len(selected) != size:
        raise EvidenceError("NO_FUNDS: full jury not available before funding")
    return {"roster_hash": frozen, "seed": seed, "invitees": invitees,
            "selected": selected, "not_ready": [k for k in invitees if k not in checked],
            "quorum": quorum, "size": size, "standbys": standbys}


def contract_terms(order, buyer, seller, deliverable_hash, amount_sat, jury, now, expiry):
    expected_q, expected_size, _ = jury_rules(amount_sat)
    if (buyer == seller or len(set(jury["selected"])) != expected_size
            or jury["quorum"] != expected_q or {buyer, seller} & set(jury["selected"])):
        raise EvidenceError("ineligible jury or participant")
    if not HEX32.fullmatch(order) or not HEX32.fullmatch(deliverable_hash) or expiry <= now:
        raise EvidenceError("bad terms")
    return {"schema": LAB, "order": order, "buyer": buyer, "seller": seller,
            "deliverable_hash": deliverable_hash, "package_id_hash": digest(["synthetic-package", order]),
            "amount_sat_modelled": amount_sat,
            "created_at": now, "expires_at": expiry,
            "jury_pubkeys": jury["selected"], "quorum": expected_q,
            "roster_hash": jury["roster_hash"], "random_seed": jury["seed"],
            "jury_fee_sat_modelled": FEE_SAT, "bond_sat_modelled": BOND_SAT,
            "outcomes": {"seller_100": [0, amount_sat], "buyer_100": [amount_sat, 0],
                         "seller_70": [amount_sat - (amount_sat * 70 // 100), amount_sat * 70 // 100]},
            "policy": "No automatic payment from RECEIVED; ACCEPTED is separate; no quorum is not guilt."}


def agree(terms, buyer_key, seller_key, now):
    data = {"contract_hash": digest(terms)}
    return [sign_event(k, terms["order"], "AGREED", data, now) for k in (buyer_key, seller_key)]


def verify_agreement(terms, events, now):
    if (terms["schema"] != LAB or not terms["created_at"] <= now < terms["expires_at"]
            or len(events) != 2 or terms["buyer"] == terms["seller"]):
        raise EvidenceError("agreement invalid or expired")
    for event, key in zip(events, (terms["buyer"], terms["seller"])):
        verify_event(event, key=key, order=terms["order"], action="AGREED",
                     payload={"contract_hash": digest(terms)}, now=now, earliest=terms["created_at"])


@dataclass
class EvidenceSession:
    terms: dict
    agreements: list
    state: str = "AGREED"
    consumed: set = field(default_factory=set)
    active: dict = field(default_factory=dict)
    receipt_id: str | None = None

    def issue(self, seller_key, action, now, ttl=300):
        verify_agreement(self.terms, self.agreements, now)
        allowed = {"AGREED": {"RECEIVED"}, "RECEIVED": {"ACCEPTED", "REFUSED"}}
        if action not in allowed.get(self.state, set()) or pub(seller_key) != self.terms["seller"]:
            raise EvidenceError("challenge forbidden in current state or wrong seller")
        if self.active or type(ttl) is not int or not 1 <= ttl <= 900:
            raise EvidenceError("challenge already active or bad ttl")
        payload = {"schema": LAB, "order": self.terms["order"], "contract_hash": digest(self.terms),
                   "deliverable_hash": self.terms["deliverable_hash"], "package_id_hash": self.terms["package_id_hash"],
                   "buyer": self.terms["buyer"],
                   "action": action, "nonce": secrets.token_hex(32), "issued_at": now,
                   "expires_at": min(now + ttl, self.terms["expires_at"]),
                   "previous_receipt": self.receipt_id}
        self.active = payload.copy()
        return {"payload": payload, "seller_event": sign_event(seller_key, self.terms["order"],
                                                              "CHALLENGE", payload, now)}

    def submit(self, challenge, reply, now):
        data = challenge["payload"]
        verify_agreement(self.terms, self.agreements, now)
        if data != self.active or data["nonce"] in self.consumed:
            raise EvidenceError("unknown or replayed challenge")
        if not data["issued_at"] <= now < data["expires_at"]:
            raise EvidenceError("expired challenge")
        verify_event(challenge["seller_event"], key=self.terms["seller"], order=self.terms["order"],
                     action="CHALLENGE", payload=data, now=now, earliest=data["issued_at"])
        verify_event(reply, key=self.terms["buyer"], order=self.terms["order"],
                     action=data["action"], payload=data, now=now, earliest=data["issued_at"])
        self.consumed.add(data["nonce"])
        self.active = {}
        self.state = data["action"]
        if self.state == "RECEIVED":
            self.receipt_id = reply["id"]
        return self.state

    @property
    def cooperative_eligible(self):
        # Evidence of acceptance only; it is NOT a Bitcoin signature or settlement.
        return self.state == "ACCEPTED"


EVIDENCE_ROLES = {
    "seller": {"carrier_receipt", "tracking", "parcel_photo", "seal_photo", "serial_photo"},
    "buyer": {"carrier_receipt", "tracking", "parcel_photo", "seal_photo", "serial_photo", "unboxing_video"},
}


def evidence_manifest(terms, key, role, entries, now):
    """Sign hashes of private synthetic evidence; media is NEVER sent to Nostr here."""
    if role not in EVIDENCE_ROLES or pub(key) != terms[role]:
        raise EvidenceError("manifest role does not match key")
    data = {"contract_hash": digest(terms), "deliverable_hash": terms["deliverable_hash"],
            "role": role, "entries": entries}
    event = sign_event(key, terms["order"], "EVIDENCE_MANIFEST", data, now)
    verify_manifest(terms, event, now)
    return event


def verify_manifest(terms, event, now):
    data = json.loads(event["content"])
    role = data["role"]
    if set(data) != {"contract_hash", "deliverable_hash", "role", "entries"} or role not in EVIDENCE_ROLES:
        raise EvidenceError("invalid manifest")
    if data["contract_hash"] != digest(terms) or data["deliverable_hash"] != terms["deliverable_hash"]:
        raise EvidenceError("manifest belongs to other contract/deliverable")
    entries = data["entries"]
    if not isinstance(entries, list) or not entries or len(entries) > 20:
        raise EvidenceError("invalid manifest entries")
    seen = set()
    for entry in entries:
        if (set(entry) != {"kind", "sha256", "captured_at", "claimed_source"}
                or entry["kind"] not in EVIDENCE_ROLES[role]
                or not HEX32.fullmatch(entry["sha256"])
                or entry["sha256"] in seen
                or type(entry["captured_at"]) is not int
                or not terms["created_at"] <= entry["captured_at"] <= now
                or entry["claimed_source"] not in {"synthetic-seller", "synthetic-buyer", "synthetic-carrier"}):
            raise EvidenceError("invalid or duplicate evidence entry")
        seen.add(entry["sha256"])
    verify_event(event, key=terms[role], order=terms["order"], action="EVIDENCE_MANIFEST",
                 payload=data, now=now, earliest=terms["created_at"])
    return True


def human_gate(mode, reader=input):
    """One local synthetic gate. No external CAPTCHA provider, no real bot resistance."""
    if mode == "auto-test":
        return True
    if mode != "manual":
        return False
    challenge = secrets.token_hex(3).upper()
    try:
        return secrets.compare_digest(reader("Puerta de prueba local. Escribe " + challenge + " para continuar: ").strip(),
                                      challenge)
    except (EOFError, KeyboardInterrupt):
        return False


def demo(amount_sat, scenario, gate, now=None, carrier_claim=False):
    now = int(time.time()) if now is None else now
    if scenario not in ("unconfirmed", "received-only", "accepted", "refused"):
        raise EvidenceError("unknown scenario")
    # Generated, local, ephemeral and independent keys; nothing is imported or broadcast.
    buyer, seller = PrivateKey(), PrivateKey()
    keys = [PrivateKey() for _ in range(24)]
    key_by_pub = {pub(k): k for k in keys}
    order = secrets.token_hex(32)
    roster = make_roster(order, keys, now, now + 3600)
    # The roster must already exist, then fresh local randomness is sampled.
    # This is NOT a distributed beacon; a single-process demo has a trusted coordinator.
    seed = secrets.token_hex(32)
    frozen, ranked = rank_roster(order, roster, seed, now)
    _, n, s = jury_rules(amount_sat)
    invitees = ranked[:n + s]
    ready = [sign_event(key_by_pub[k], order, "READY", {"roster_hash": frozen, "seed": seed}, now)
             for k in invitees if k not in invitees[:2]]  # deterministic absent slots
    jury = select_jury(order, roster, seed, ready, amount_sat, now)
    terms = contract_terms(order, pub(buyer), pub(seller), digest("synthetic-demo-deliverable"),
                           amount_sat, jury, now, now + 3600)
    agreed = agree(terms, buyer, seller, now)
    state = EvidenceSession(terms, agreed)
    challenge = state.issue(seller, "RECEIVED", now)
    evidence = [{"challenge": challenge, "buyer_event": None}]
    if scenario != "unconfirmed":
        signed_receipt = sign_event(buyer, order, "RECEIVED", challenge["payload"], now)
        state.submit(challenge, signed_receipt, now)
        evidence[0]["buyer_event"] = signed_receipt
    assert not state.cooperative_eligible
    if scenario in ("accepted", "refused"):
        action = "ACCEPTED" if scenario == "accepted" else "REFUSED"
        second = state.issue(seller, action, now)
        reply = sign_event(buyer, order, action, second["payload"], now)
        state.submit(second, reply, now)
        evidence.append({"challenge": second, "buyer_event": reply})
    # A claim about a carrier document is separate, not a buyer-signed receipt.
    carrier = None
    if carrier_claim:
        claim = {"contract_hash": digest(terms), "document_hash": digest("synthetic-carrier-record"),
                 "claimed_issuer": "synthetic-carrier"}
        carrier = sign_event(seller, order, "CARRIER_CLAIM", claim, now)
    # Hashes of invented labels, not parcel photos or a real carrier signature.
    def entry(kind, role):
        return {"kind": kind, "sha256": digest(["synthetic-only", order, kind, role]),
                "captured_at": now, "claimed_source": "synthetic-" + role}
    manifests = [evidence_manifest(terms, seller, "seller",
                                   [entry(kind, "seller") for kind in sorted(EVIDENCE_ROLES["seller"])], now)]
    if scenario != "unconfirmed":
        manifests.append(evidence_manifest(terms, buyer, "buyer",
                          [entry(kind, "buyer") for kind in ("parcel_photo", "seal_photo", "serial_photo", "unboxing_video")],
                          now))
    return {"network": "OFFLINE_SYNTHETIC", "gate": gate, "terms": terms,
            "contract_hash": digest(terms), "agreements": agreed, "roster": roster,
            "checkins": ready, "jury": jury, "evidence": evidence, "state": state.state,
            "carrier_claim": carrier, "evidence_manifests": manifests,
            "media": "SYNTHETIC_HASHES_ONLY_NO_REAL_FILES_OR_CARRIER_SIGNATURE",
            "receipt_status": "UNCONFIRMED_NOT_NONDELIVERY" if scenario == "unconfirmed" else state.state,
            "cooperative_eligible": state.cooperative_eligible,
            "fee_and_bond": "MODELLED_ONLY_NOT_LOCKED_OR_PAID",
            "escrow": "NOT_FUNDED", "lightning": "NOT_RUN",
            "disclaimer": "Signed claim by a test key; not proof of package contents or physical delivery."}


def export_report(report, relative):
    # Restrict output to a NEW directory below ignored results/, never overwrite.
    root = (ROOT / "results").resolve()
    if root.parent != ROOT.resolve() or root.name != "results":
        raise EvidenceError("results directory may not be redirected")
    dest = (root / relative).resolve()
    if dest.parent != root or not re.fullmatch(r"[a-zA-Z0-9_-]+", relative):
        raise EvidenceError("choose a single new directory name below results/")
    dest.mkdir(parents=True, exist_ok=False)
    (dest / "report.json").write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
    # QR contains only a signed challenge with synthetic public metadata. No secret keys,
    # physical addresses or package contents. Scanning is NOT accepting the purchase.
    import qrcode
    from qrcode.image.svg import SvgPathImage
    for i, item in enumerate(report["evidence"], 1):
        data = canonical(item["challenge"])
        image = qrcode.make(data, image_factory=SvgPathImage, error_correction=qrcode.constants.ERROR_CORRECT_L)
        image.save(dest / f"challenge-{i}.svg")
    return dest


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--amount-sat", type=int, default=50_000_000, help="fictitious contract price, never funding")
    parser.add_argument("--scenario", choices=("unconfirmed", "received-only", "accepted", "refused"), default="received-only")
    parser.add_argument("--gate", choices=("auto-test", "manual"), default="auto-test")
    parser.add_argument("--carrier-claim", action="store_true", help="separate synthetic seller claim")
    parser.add_argument("--out", default="commerce-01", help="new directory under results/")
    args = parser.parse_args()
    try:
        if not human_gate(args.gate):
            raise EvidenceError("manual gate refused; nothing signed or funded")
        report = demo(args.amount_sat, args.scenario, args.gate, carrier_claim=args.carrier_claim)
        dest = export_report(report, args.out)
        print(json.dumps({"state": report["state"], "cooperative_eligible": report["cooperative_eligible"],
                          "receipt_status": report["receipt_status"],
                          "quorum": report["jury"]["quorum"], "jury_size": report["jury"]["size"],
                          "absent_invitees": len(report["jury"]["not_ready"]),
                          "network": report["network"], "report": str(dest),
                          "settlement": "NOT_RUN"}, indent=2))
    except (EvidenceError, KeyError, TypeError, OSError, ValueError) as exc:
        print(f"STOP: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
