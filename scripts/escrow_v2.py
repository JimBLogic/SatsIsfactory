#!/usr/bin/env python3
"""CypherLab v2: isolated Regtest or offline signing demo, NEVER live money."""
import argparse
from dataclasses import dataclass
from decimal import Decimal
import hashlib
import json
from pathlib import Path
import re
import struct
import subprocess
import sys

# Prefer the branch's pinned libsecp256k1 binding; optional OpenSSL backend
# permits independent offline checks where coincurve is unavailable.
try:
    from coincurve import PrivateKey, PublicKey
    BACKEND = "coincurve"
except ImportError:
    from cryptography.hazmat.primitives import hashes, serialization
    from cryptography.hazmat.primitives.asymmetric import ec, utils
    from cryptography.exceptions import InvalidSignature
    BACKEND = "cryptography"

ROOT = Path(__file__).resolve().parents[1]
SECP_N = 0xFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFFEBAAEDCE6AF48A03BBFD25E8CD0364141
SCENARIOS = ("cooperative", "seller-win", "buyer-win", "partial", "no-quorum", "receipt-only", "timeout")
QUORUMS = {7: 5, 10: 7}
SIGHASH_ALL = 1
IMMEDIATE = 0xfffffffe


class EscrowError(RuntimeError):
    pass


def check(condition, message):
    if not condition:
        raise EscrowError(message)


def sha256(x):
    return hashlib.sha256(x).digest()


def hash256(x):
    return sha256(sha256(x))


def canonical(obj):
    return json.dumps(obj, sort_keys=True, separators=(",", ":"), ensure_ascii=True).encode()


def cs(i):
    """Bitcoin CompactSize encoding (not a script push)."""
    check(type(i) is int and 0 <= i < 2**64, "invalid CompactSize")
    if i < 253:
        return bytes([i])
    if i <= 0xffff:
        return b"\xfd" + struct.pack("<H", i)
    if i <= 0xffffffff:
        return b"\xfe" + struct.pack("<I", i)
    return b"\xff" + struct.pack("<Q", i)


def vb(x):
    return cs(len(x)) + x


def u32(x):
    return struct.pack("<I", x)


def u64(x):
    return struct.pack("<Q", x)


def push(x):
    check(0 < len(x) <= 75, "unsupported short script push")
    return bytes([len(x)]) + x


def scriptnum(n):
    check(type(n) is int and 1 <= n <= 0xffff, "invalid positive script number")
    if n <= 16:
        return bytes([0x50 + n])
    enc = n.to_bytes((n.bit_length() + 7) // 8, "little")
    if enc[-1] & 0x80:
        enc += b"\x00"
    return push(enc)


def key_generate():
    if BACKEND == "coincurve":
        return PrivateKey()
    return ec.generate_private_key(ec.SECP256K1())


def pubkey(key):
    if BACKEND == "coincurve":
        return key.public_key.format(compressed=True)
    return key.public_key().public_bytes(serialization.Encoding.X962, serialization.PublicFormat.CompressedPoint)


def sign(key, digest):
    check(len(digest) == 32, "invalid digest")
    if BACKEND == "coincurve":
        der = key.sign(digest, hasher=None)  # libsecp256k1 uses low-S
    else:
        der = key.sign(digest, ec.ECDSA(utils.Prehashed(hashes.SHA256())))
        r, s = utils.decode_dss_signature(der)
        der = utils.encode_dss_signature(r, min(s, SECP_N - s))
    return der + b"\x01"  # strict SIGHASH_ALL, no ANYONECANPAY


def verify(p, signature, digest):
    if len(digest) != 32 or signature[-1:] != b"\x01":
        return False
    if BACKEND == "coincurve":
        try:
            return PublicKey(p).verify(signature[:-1], digest, hasher=None)
        except ValueError:
            return False
    try:
        r, s = utils.decode_dss_signature(signature[:-1])
        if not (1 <= r < SECP_N and 1 <= s <= SECP_N // 2):
            return False
        ec.EllipticCurvePublicKey.from_encoded_point(ec.SECP256K1(), p).verify(
            signature[:-1], digest, ec.ECDSA(utils.Prehashed(hashes.SHA256())))
        return True
    except (ValueError, InvalidSignature):
        return False


def multisig(m, pubs, verify_only=False):
    check(1 <= m <= len(pubs) <= 16, "bad multisig threshold")
    check(all(len(p) == 33 and p[0] in (2, 3) for p in pubs), "compressed keys required")
    check(len(set(pubs)) == len(pubs), "duplicate multisig keys")
    return scriptnum(m) + b"".join(push(p) for p in pubs) + scriptnum(len(pubs)) + (
        b"\xaf" if verify_only else b"\xae")


def build_script(commitment, coop, templates, recovery, jury, quorum, delay):
    """Separate keys prevent cross-branch replay of pre-signed SIGHASH_ALL signatures.

    32B contract hash DROP
    IF 2/2 coop ELSE IF 2/2 authorized template VERIFY m/n jury
    ELSE CSV DROP 2/2 pre-signed recovery ENDIF ENDIF.
    """
    check(len(commitment) == 32, "invalid contract commitment")
    allkeys = [*coop, *templates, *recovery, *jury]
    check(len(coop) == len(templates) == len(recovery) == 2, "invalid party keys")
    check(len(set(allkeys)) == len(allkeys), "every purpose must use different keys")
    check(QUORUMS.get(len(jury)) == quorum, "allowed quorum is 5/7 or 7/10")
    return (push(commitment) + b"\x75\x63" + multisig(2, coop) + b"\x67\x63" +
            multisig(2, templates, True) + multisig(quorum, jury) + b"\x67" +
            scriptnum(delay) + b"\xb2\x75" + multisig(2, recovery) + b"\x68\x68")


@dataclass(frozen=True)
class Spend:
    """Exactly one input, version 2, locktime 0, outputs pre-agreed; BIP143."""
    txid: str
    vout: int
    sequence: int
    outputs: tuple

    def __post_init__(self):
        check(bool(re.fullmatch(r"[a-f0-9]{64}", self.txid)), "invalid prevout txid")
        check(type(self.vout) is int and 0 <= self.vout <= 0xffffffff, "invalid vout")
        check(type(self.sequence) is int and 0 <= self.sequence <= 0xffffffff, "invalid sequence")
        check(1 <= len(self.outputs) <= 2, "expected one or two settlement outputs")
        check(all(type(a) is int and 1_000 <= a <= 1_000_000_000 and isinstance(s, bytes)
                  and len(s) == 22 and s[:2] == b"\x00\x14" for a, s in self.outputs),
              "expected non-dust P2WPKH outputs")
        check(len({s for _, s in self.outputs}) == len(self.outputs), "duplicate output scripts")

    def outpoint(self):
        return bytes.fromhex(self.txid)[::-1] + u32(self.vout)

    def txouts(self):
        return b"".join(u64(a) + vb(s) for a, s in self.outputs)

    def body(self):
        return cs(1) + self.outpoint() + b"\x00" + u32(self.sequence) + cs(len(self.outputs)) + self.txouts()

    def stripped(self):
        return u32(2) + self.body() + u32(0)

    def txid_hex(self):
        return hash256(self.stripped())[::-1].hex()

    def preimage(self, amount, witness_script):
        check(type(amount) is int and sum(a for a, _ in self.outputs) < amount, "fees must be positive")
        # No OP_CODESEPARATOR is present in build_script.
        return (u32(2) + hash256(self.outpoint()) + hash256(u32(self.sequence)) +
                self.outpoint() + vb(witness_script) + u64(amount) + u32(self.sequence) +
                hash256(self.txouts()) + u32(0) + u32(SIGHASH_ALL))

    def digest(self, amount, script):
        return hash256(self.preimage(amount, script))

    def wire(self, stack, script):
        stack = [*stack, script]
        witness = cs(len(stack)) + b"".join(vb(s) for s in stack)
        return u32(2) + b"\x00\x01" + self.body() + witness + u32(0)


def valid_params(amount, fee, jury_size, delay):
    check(type(amount) is int and 10_000 <= amount <= 1_000_000_000, "amount_sat must be 10,000..1,000,000,000")
    check(type(fee) is int and 1_000 <= fee <= min(100_000, amount // 5), "fee_sat must be 1,000..100,000 and <=20% principal")
    check(type(jury_size) is int and jury_size in QUORUMS, "jury size must be 7 or 10")
    check(type(delay) is int and 2 <= delay <= 144, "delay must be 2..144 blocks")


class Contract:
    spend_type = Spend
    build_script_impl = staticmethod(build_script)

    def signature(self, key, tx):
        return sign(key, tx.digest(self.funded, self.script))

    def __init__(self, amount, fee, size, delay, buyer_spk, seller_spk, adversary_spk, panel_linker=None):
        valid_params(amount, fee, size, delay)
        self.amount, self.fee, self.delay, self.m = amount, fee, delay, QUORUMS[size]
        self.coop = [key_generate(), key_generate()]
        self.templates = [key_generate(), key_generate()]
        self.recovery = [key_generate(), key_generate()]
        self.jury = [key_generate() for _ in range(size)]
        self.dest = {"buyer": buyer_spk, "seller": seller_spk, "adversary": adversary_spk}
        check(len(set(self.dest.values())) == 3, "destinations must be distinct")
        check(all(len(s) == 22 and s[:2] == b"\x00\x14" for s in self.dest.values()),
              "all destination scripts must be native P2WPKH")
        split = amount * 70 // 100
        self.outcomes = {
            "seller": ((amount, seller_spk),),
            "buyer": ((amount, buyer_spk),),
            "partial": ((split, seller_spk), (amount - split, buyer_spk)),
            # Synthetic agreed fallback, NOT a fair-in-all-cases default.
            "recovery": ((amount // 2, seller_spk), (amount - amount // 2, buyer_spk))
        }
        def public_group(keys):
            return [pubkey(k).hex() for k in keys]
        self.manifest = {
            "schema": "cypherlab-escrow-contract-v2", "principal_sat": amount,
            "spend_fee_sat": fee, "relative_recovery_delay_blocks": delay,
            "cooperative_keys": public_group(self.coop), "template_keys": public_group(self.templates),
            "recovery_keys": public_group(self.recovery), "jury_keys": public_group(self.jury),
            "juror_quorum": self.m,
            "outcomes": {name: [[sat, spk.hex()] for sat, spk in outputs]
                         for name, outputs in self.outcomes.items()},
            "notice": "synthetic terms; 50/50 fallback expressly agreed in this lab only"
        }
        self.linked_jury = panel_linker(self.jury) if panel_linker else None
        if self.linked_jury is not None:
            self.manifest["jury_link_hash"] = sha256(canonical(self.linked_jury["prefunding_bundle"])).hex()
            self.manifest["jury_link_status"] = "SYNTHETIC_DUAL_KEY_POSSESSION"
        self.commitment = sha256(canonical(self.manifest))
        self.script = self.build_script_impl(self.commitment, *([pubkey(k) for k in group]
            for group in (self.coop, self.templates, self.recovery, self.jury)), self.m, delay)
        self.spk = b"\x00\x20" + sha256(self.script)
        self.signed_templates = {}

    @property
    def funded(self):
        return self.amount + self.fee

    def reserve_templates(self, txid, vout):
        check(not self.signed_templates, "templates have already been authorized")
        for outcome, outputs in self.outcomes.items():
            tx = self.spend_type(txid, vout, self.delay if outcome == "recovery" else IMMEDIATE, outputs)
            keys = self.recovery if outcome == "recovery" else self.templates
            digest = tx.digest(self.funded, self.script)
            signatures = [self.signature(k, tx) for k in keys]
            check(all(verify(pubkey(k), sig, digest) for k, sig in zip(keys, signatures)),
                  "pre-signed outcome failed independent local verification")
            self.signed_templates[outcome] = (tx, signatures)
        return self

    def jury_sigs(self, tx, count=None, indices=None):
        count = self.m if count is None else count
        check(type(count) is int and 0 <= count <= self.m, "invalid vote count")
        # Ordered signature subset, skipping first juror when possible; CHECKMULTISIG
        # can skip non-signing keys. No adaptive jury replacement in this exercise.
        if indices is None:
            selected = self.jury[1:1+count]
        else:
            check(isinstance(indices, list) and len(indices) == count and
                  all(type(i) is int and 0 <= i < len(self.jury) for i in indices) and
                  indices == sorted(set(indices)), "invalid ordered jury signer index set")
            selected = [self.jury[i] for i in indices]
        digest = tx.digest(self.funded, self.script)
        sigs = [self.signature(k, tx) for k in selected]
        check(all(verify(pubkey(k), sig, digest) for k, sig in zip(selected, sigs)), "jury signature failed")
        return sigs

    def dispute(self, outcome, count=None, indices=None):
        check(outcome in ("seller", "buyer", "partial"), "invalid jury outcome")
        tx, paired = self.signed_templates[outcome]
        sigs = self.jury_sigs(tx, count, indices)
        # Stack bottom ... top. Dummy per CHECKMULTISIG, MINIMALIF true/false.
        # Missing signatures become empty items; Core must reject sub-quorum.
        stack = [b"", *sigs, *([b""] * (self.m - len(sigs))), b"", *paired, b"\x01", b""]
        return tx, tx.wire(stack, self.script)

    def cooperative(self, full=True):
        tx, _ = self.signed_templates["seller"]
        digest = tx.digest(self.funded, self.script)
        sigs = [self.signature(k, tx) for k in self.coop[:2 if full else 1]]
        check(all(verify(pubkey(k), sig, digest) for k, sig in zip(self.coop, sigs)), "coop signature failed")
        return tx, tx.wire([b"", *sigs, *([b""] * (2 - len(sigs))), b"\x01"], self.script)

    def recovery_tx(self):
        tx, paired = self.signed_templates["recovery"]
        return tx, tx.wire([b"", *paired, b"", b""], self.script)

    def redirected(self):
        original, paired = self.signed_templates["seller"]
        # Malicious jury knows all its own keys and can sign a different output,
        # but cannot obtain valid template signatures for it.
        changed = self.spend_type(original.txid, original.vout, original.sequence,
                        ((self.amount, self.dest["adversary"]),))
        votes = self.jury_sigs(changed)
        check(not any(verify(pubkey(k), sig, changed.digest(self.funded, self.script))
                      for k, sig in zip(self.templates, paired)), "tampered outcome unexpectedly verifies")
        return changed.wire([b"", *votes, b"", *paired, b"\x01", b""], self.script)

    def cross_branch(self):
        tx, paired = self.signed_templates["seller"]
        # These two pre-signatures are NOT cooperative signatures.
        check(not any(verify(pubkey(k), sig, tx.digest(self.funded, self.script))
                      for k, sig in zip(self.coop, paired)), "branch key reuse")
        return tx.wire([b"", *paired, b"\x01"], self.script)

    def evidence(self):
        recovery, raw = self.recovery_tx()
        return {
            "contract_hash": self.commitment.hex(), "manifest": self.manifest,
            "witness_script_hex": self.script.hex(), "escrow_script_pub_key": self.spk.hex(),
            "funded_sat": self.funded, "recovery_raw_tx": raw.hex(),
            "recovery_candidate_txid": recovery.txid_hex(),
            "template_candidate_txids": {n: tx.txid_hex() for n, (tx, _) in self.signed_templates.items()},
            "template_authorizations": {n: [s.hex() for s in paired]
                                        for n, (_, paired) in self.signed_templates.items()},
            "linked_jury": self.linked_jury
        }



def make_linker(args):
    """Optional real dual-key possession fixture, not a live arbitration ceremony."""
    if not getattr(args, "link_jury", False):
        return None
    check(BACKEND == "coincurve", "linked jury requires pinned coincurve")
    if __package__:
        from . import jury_v2 as j
    else:
        import jury_v2 as j
    check(j.rules(args.amount_sat)[:2] == (QUORUMS[args.jury], args.jury),
          "linked-jury threshold mismatch: amount <100,000,000 sats selects 5/7, otherwise 7/10; use matching --jury")
    fixture_scenario = {"seller-win": "seller", "buyer-win": "buyer", "partial": "partial",
                        "cooperative": "no-quorum", "no-quorum": "no-quorum",
                        "receipt-only": "no-quorum", "timeout": "no-quorum"}[args.scenario]

    def link(keys):
        links = []

        def cb(policy, panel, sign_link):
            check(len(panel["selected"]) == len(keys), "selection and chain key counts differ")
            for nostr_pub, chain_key in zip(panel["selected"], keys):
                p = pubkey(chain_key).hex()
                event = sign_link(nostr_pub, p)
                # Same event signed by independently generated compressed ECDSA
                # key; this proof is DER only (not a Bitcoin transaction signature).
                proof = sign(chain_key, bytes.fromhex(event["id"]))[:-1].hex()
                links.append({"event": event, "onchain_pub": p, "ecdsa_sig_hex": proof})
            check(j.verify_key_links(policy, panel, links) is True, "key link invalid")

        report = j.demo(fixture_scenario, amount_sat=args.amount_sat,
                        fee_sat=getattr(args, "juror_fee_sat", 10_000), link_callback=cb,
                        reward_signer_sink=getattr(args,"reward_signer_sink",None))
        verified = j.verify_report(report)
        check(j.verify_key_links(report["policy"], report["panel"], links) is True, "linked jury read-back invalid")
        check([l["onchain_pub"] for l in links] == [pubkey(k).hex() for k in keys] and
              [l["event"]["pubkey"] for l in links] == report["panel"]["selected"],
              "committee key order mismatch")
        expected = {"seller": "seller_100", "buyer": "buyer_100", "partial": "seller_70",
                    "no-quorum": None}[fixture_scenario]
        check(verified["verdict"] == expected, "synthetic signed jury does not match expected scenario")
        completed = set(verified["completed_jurors"])
        winners = {rec["event"]["pubkey"] for rec in report["votes"] if expected is not None and
                   rec["event"]["pubkey"] in completed and json.loads(rec["event"]["content"])["outcome"] == expected}
        indices = [i for i, pk in enumerate(report["panel"]["selected"]) if pk in winners]
        if expected is not None:
            check(len(indices) >= QUORUMS[args.jury], "verified fixture verdict lacks quorum")
            indices = indices[:QUORUMS[args.jury]]
        # Do not commit the future evidence snapshot/votes into prefunding terms.
        # The fixture creates those synthetically in this process, not in real
        # delivery order. Production must split selection and later voting.
        bundle = {"policy": report["policy"], "panel": report["panel"], "key_links": links,
                  "prefund_terms": j.prefund_terms(report["terms"])}
        return {"prefunding_bundle": bundle, "fixture_transcript": report,
                "fixture_verdict_chain_indices": indices,
                "key_links_verified": True, "signed_fixture_verified": True,
                "limitation": "synthetic transcript generated before funding; only fixed panel/key binding verified, no real adjudication"}

    return link




def read_payout_stack(tx, raw):
    """Strictly parse witness for the one-input transaction template; no VM."""
    prefix = u32(2) + b"\x00\x01" + tx.body()
    check(isinstance(raw, bytes) and len(raw) <= 5000 and raw.startswith(prefix),
          "payout transaction not the authorized template")
    pos = len(prefix)

    def compact():
        nonlocal pos
        start = pos
        check(pos < len(raw), "truncated CompactSize")
        lead = raw[pos]
        pos += 1
        if lead < 253:
            value = lead
        else:
            width = {253: 2, 254: 4, 255: 8}[lead]
            check(pos + width <= len(raw), "truncated CompactSize")
            value = int.from_bytes(raw[pos:pos+width], "little")
            pos += width
        check(raw[start:pos] == cs(value), "noncanonical CompactSize")
        return value

    count = compact()
    check(1 <= count <= 20, "bad payout witness item count")
    items = []
    for _ in range(count):
        size = compact()
        check(size <= 3600 and pos + size <= len(raw), "invalid payout witness item size")
        items.append(raw[pos:pos+size])
        pos += size
    check(raw[pos:] == bytes(4), "payout locktime/trailing bytes mismatch")
    return items


def verify_payout_artifact(report, manifest, script, groups, outcomes, funding_txid, vout):
    """Verify raw payout's structure, signatures, template and claimed branch.
    Core must still verify consensus (including CSV relative maturity and UTXO).
    """
    raw_hex = report.get("payout_raw_tx")
    if raw_hex is None:
        check(report.get("status") != "CONFIRMED", "claimed confirmed payout has no raw transaction")
        return "NOT_PRESENT"
    check(isinstance(raw_hex, str) and len(raw_hex) <= 10_000, "oversized payout")
    scenario = report["scenario"]
    check(scenario in SCENARIOS and report["outcome"] == scenario_outcome(scenario),
          "payout outcome inconsistent with scenario")
    outcome = report["outcome"]
    amount, fee, delay = manifest["principal_sat"], manifest["spend_fee_sat"], manifest["relative_recovery_delay_blocks"]
    tx = Spend(funding_txid, vout, delay if outcome == "recovery" else IMMEDIATE, outcomes[outcome])
    txid = tx.txid_hex()
    check(report["payout_candidate_txid"] == txid and report.get("payout_txid", txid) == txid,
          "payout txid differs from template")
    items = read_payout_stack(tx, bytes.fromhex(raw_hex))
    check(items[-1:] == [script], "payout witness script changed")
    digest = tx.digest(amount + fee, script)
    if scenario == "cooperative":
        check(len(items) == 5 and items[0] == b"" and items[3] == b"\x01" and
              all(verify(p, sig, digest) for p, sig in zip(groups[0], items[1:3])),
              "invalid cooperative payout signatures/selector")
    elif outcome == "recovery":
        check(raw_hex == report["recovery_raw_tx"], "payout differs from preauthorized recovery")
    else:
        m = manifest["juror_quorum"]
        check(len(items) == m+7 and items[0] == b"" and items[m+1] == b"" and
              items[-3:-1] == [b"\x01", b""], "invalid dispute payout selectors/stack")
        votes, pair = items[1:m+1], items[m+2:m+4]
        check(pair == [bytes.fromhex(s) for s in report["template_authorizations"][outcome]] and
              all(verify(p, sig, digest) for p, sig in zip(groups[1], pair)),
              "dispute payout not jointly preauthorized")
        linked = report.get("linked_jury")
        if linked is not None:
            indices = linked["fixture_verdict_chain_indices"]
            expected = {"seller": "seller_100", "buyer": "buyer_100", "partial": "seller_70"}[outcome]
            check(linked["fixture_transcript"]["result"]["verdict"] == expected and
                  len(indices) == m and all(verify(groups[3][i], sig, digest)
                                            for i, sig in zip(indices, votes)),
                  "payout jury signatures differ from verified synthetic verdict")
        else:
            offset = 0
            for sig in votes:
                while offset < len(groups[3]) and not verify(groups[3][offset], sig, digest):
                    offset += 1
                check(offset < len(groups[3]), "invalid or out-of-order jury signature")
                offset += 1
    if report.get("status") == "CONFIRMED":
        check(report.get("funding_txid") == funding_txid and report.get("payout_txid") == txid and
              type(report.get("payout_confirmations")) is int and report["payout_confirmations"] >= 1 and
              report.get("funding_utxo_spent") is True and report.get("network") == "regtest" and
              report.get("payout_outputs") == [{"sat": a, "script_pub_key": spk.hex()}
                                              for a, spk in tx.outputs], "claimed confirmed payout evidence inconsistent")
    return "PASS_OFFLINE_SIGNATURES_AND_STRUCTURE"


def verify_saved_report(report):
    """Reconstruct script and outcome authorizations from a saved public test artifact.

    No Docker, no trust in reported chain confirmations: this checks cryptographic
    commitments and synthetic jury transcript, NOT a Bitcoin node's UTXO state.
    """
    check(isinstance(report, dict) and isinstance(report["manifest"], dict), "invalid report")
    m = report["manifest"]
    check(m["schema"] == "cypherlab-escrow-contract-v2", "wrong contract schema")
    amount, fee, delay = (m["principal_sat"], m["spend_fee_sat"], m["relative_recovery_delay_blocks"])
    groups = [[bytes.fromhex(k) for k in m[name]]
              for name in ("cooperative_keys", "template_keys", "recovery_keys", "jury_keys")]
    valid_params(amount, fee, len(groups[3]), delay)
    check(report["funded_sat"] == amount + fee and
          report.get("amount_sat", amount) == amount and report.get("fee_sat", fee) == fee and
          report.get("jury_size", len(groups[3])) == len(groups[3]) and
          report.get("quorum", m["juror_quorum"]) == m["juror_quorum"], "reported parameters differ")
    commit = sha256(canonical(m))
    script = build_script(commit, *groups, m["juror_quorum"], delay)
    check(report["contract_hash"] == commit.hex() and report["witness_script_hex"] == script.hex() and
          report["escrow_script_pub_key"] == (b"\x00\x20" + sha256(script)).hex(), "script/contract commitment mismatch")
    outcomes = {n: tuple((a, bytes.fromhex(spk)) for a, spk in outs) for n, outs in m["outcomes"].items()}
    check(set(outcomes) == {"seller", "buyer", "partial", "recovery"} and
          len(outcomes["seller"]) == len(outcomes["buyer"]) == 1, "invalid settlement options")
    seller_spk, buyer_spk = outcomes["seller"][0][1], outcomes["buyer"][0][1]
    split = amount * 70 // 100
    expected = {"seller": ((amount, seller_spk),), "buyer": ((amount, buyer_spk),),
                "partial": ((split, seller_spk), (amount-split, buyer_spk)),
                "recovery": ((amount//2, seller_spk), (amount-amount//2, buyer_spk))}
    check(seller_spk != buyer_spk and outcomes == expected, "settlement distributions differ from policy")
    funding_txid = report.get("funding_txid", report.get("funding_candidate_txid", report.get("fixture_funding_txid")))
    vout = report.get("funding_vout", report.get("fixture_funding_vout"))
    for name, outputs in outcomes.items():
        tx = Spend(funding_txid, vout, delay if name == "recovery" else IMMEDIATE, outputs)
        auth = [bytes.fromhex(x) for x in report["template_authorizations"][name]]
        pubs = groups[2] if name == "recovery" else groups[1]
        check(len(auth) == 2 and all(verify(p, sig, tx.digest(amount+fee, script))
                                     for p, sig in zip(pubs, auth)), f"invalid saved signatures for {name}")
        check(tx.txid_hex() == report["template_candidate_txids"][name], "candidate txid mismatch")
        if name == "recovery":
            check(tx.txid_hex() == report["recovery_candidate_txid"] and
                  tx.wire([b"", *auth, b"", b""], script).hex() == report["recovery_raw_tx"],
                  "saved recovery transaction altered")

    link = report.get("linked_jury")
    if link is not None:
        if __package__:
            from . import jury_v2 as j
        else:
            import jury_v2 as j
        bundle, fixture = link["prefunding_bundle"], link["fixture_transcript"]
        verified = j.verify_report(fixture)
        check(bundle["policy"] == fixture["policy"] and bundle["panel"] == fixture["panel"] and
              bundle["prefund_terms"] == j.prefund_terms(fixture["terms"]), "fixture linkage mismatch")
        check(j.verify_key_links(bundle["policy"], bundle["panel"], bundle["key_links"]) is True, "bad saved key links")
        check([l["onchain_pub"] for l in bundle["key_links"]] == m["jury_keys"] and
              [l["event"]["pubkey"] for l in bundle["key_links"]] == bundle["panel"]["selected"] and
              bundle["policy"]["amount_sat"] == amount and bundle["policy"]["quorum"] == m["juror_quorum"] and
              m.get("jury_link_hash") == sha256(canonical(bundle)).hex(), "saved jury differs from committed keys")
        verdict = verified["verdict"]
        winners = {rec["event"]["pubkey"] for rec in fixture["votes"] if verdict is not None and
                   rec["event"]["pubkey"] in verified["completed_jurors"] and
                   json.loads(rec["event"]["content"])["outcome"] == verdict}
        indices = [i for i, pk in enumerate(bundle["panel"]["selected"]) if pk in winners][:m["juror_quorum"]]
        check(indices == link["fixture_verdict_chain_indices"], "saved jury signer indices differ from verified votes")
    else:
        check("jury_link_hash" not in m, "committed jury links missing from report")
    payout_check=verify_payout_artifact(report,m,script,groups,outcomes,funding_txid,vout)
    return {"script_commitment": "PASS", "preauthorized_templates": "PASS",
            "payout_witness": payout_check,
            "synthetic_jury_links": "PASS" if link is not None else "NOT_REQUESTED",
            "bitcoin_core_chain_state": "NOT_TESTED_BY_OFFLINE_VERIFIER"}


def sats_btc(sats):
    return f"{Decimal(sats) / Decimal(100_000_000):.8f}"


def as_sats(amount):
    sats = Decimal(str(amount)) * 100_000_000
    check(sats == sats.to_integral_value(), "non-integral satoshi RPC amount")
    return int(sats)


def report_path(out):
    check(isinstance(out, str) and re.fullmatch(r"[a-zA-Z0-9][a-zA-Z0-9._-]{0,80}", out),
          "output must be a new name (no paths)")
    base = ROOT / "results"
    base.mkdir(exist_ok=True)
    check(base.resolve() == base.absolute(), "results may not be a symlink")
    d = base / out
    d.mkdir(exist_ok=False)
    return d / "report.json"


def record(path, report):
    tmp = path.with_suffix(".tmp")
    tmp.write_text(json.dumps(report, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    tmp.replace(path)


def scenario_outcome(scenario):
    return {"seller-win": "seller", "buyer-win": "buyer", "partial": "partial",
            "cooperative": "seller", "no-quorum": "recovery", "receipt-only": "recovery",
            "timeout": "recovery"}[scenario]


def offline(args, report, contract_factory=Contract):
    c = contract_factory(args.amount_sat, args.fee_sat, args.jury, args.delay_blocks,
                 b"\x00\x14" + bytes([1])*20, b"\x00\x14" + bytes([2])*20,
                 b"\x00\x14" + bytes([3])*20, panel_linker=make_linker(args)).reserve_templates("ab"*32, 0)
    # Exercise all branches, including rejected-by-local-signature checks.
    for name in ("seller", "buyer", "partial"):
        c.dispute(name)
        c.dispute(name, c.m - 1)
    c.cooperative(full=False)
    c.redirected()
    c.cross_branch()
    chosen=scenario_outcome(args.scenario)
    if args.scenario=="cooperative":
        payout,raw=c.cooperative()
    elif chosen=="recovery":
        payout,raw=c.recovery_tx()
    else:
        indices=c.linked_jury["fixture_verdict_chain_indices"] if c.linked_jury is not None else None
        payout,raw=c.dispute(chosen,indices=indices)
    report.update(c.evidence())
    report.update(scenario=args.scenario,payout_raw_tx=raw.hex(),payout_candidate_txid=payout.txid_hex(),
                  status="OFFLINE_SIGNATURES_ONLY", outcome=chosen,
                  fixture_funding_txid="ab"*32, fixture_funding_vout=0,
                  checks={"preauthorized_outcomes_signatures": "PASS",
                          "tampered_output_template_signatures": "REJECTED",
                          "cross_branch_replay": "REJECTED_BY_KEY_VERIFICATION",
                          "bitcoin_core_consensus": "NOT_TESTED",
                          "onchain_funding_and_payout": "NOT_TESTED"})
    report["saved_report_verification"] = verify_saved_report(report)
    return report


def regtest(args, report, path, contract_factory=Contract):
    if __package__:
        from . import lab
    else:
        import lab
    lab.preflight()
    lab.verify_runtime_network()
    info = lab.chain_info()
    lab.miner_wallet()
    check(info["blocks"] >= 105, "run scripts/lab.py up and setup first")
    # Only local miner wallet destinations; private keys remain inside this process or lab.
    def local_dest():
        addr = lab.miner("getnewaddress", "", "bech32")
        check(addr.startswith("bcrt1"), "non-Regtest destination")
        decoded = lab.data(lab.btc("validateaddress", addr))
        check(decoded.get("isvalid"), "invalid local address")
        return bytes.fromhex(decoded["scriptPubKey"])

    c = contract_factory(args.amount_sat, args.fee_sat, args.jury, args.delay_blocks,
                 local_dest(), local_dest(), local_dest(), panel_linker=make_linker(args))
    script_dec = lab.data(lab.btc("decodescript", c.script.hex()))
    addr = script_dec.get("segwit", {}).get("address", "")
    check(addr.startswith("bcrt1"), "Core did not derive Regtest P2WSH")
    validation = lab.data(lab.btc("validateaddress", addr))
    check(validation.get("scriptPubKey") == c.spk.hex(), "Core witness commitment mismatch")
    # Prepare and sign funding, derive its txid, then prepare every payout before
    # broadcast. Require native witness inputs (no mutable scriptSig).
    blank = lab.btc("createrawtransaction", "[]", json.dumps({addr: sats_btc(c.funded)}))
    funded = lab.data(lab.miner("fundrawtransaction", blank, '{"fee_rate":2,"replaceable":false}'))
    signed = lab.data(lab.miner("signrawtransactionwithwallet", funded["hex"]))
    check(signed.get("complete") is True, "funding wallet could not sign")
    fundhex = signed["hex"]
    decoded = lab.data(lab.btc("decoderawtransaction", fundhex))
    check(decoded.get("vin") and all(v.get("txinwitness") and
          v.get("scriptSig", {}).get("hex", "") == "" for v in decoded["vin"]),
          "require native witness funding inputs; no third-party scriptSig malleability")
    outs = [o for o in decoded["vout"] if o["scriptPubKey"]["hex"] == c.spk.hex()
            and as_sats(o["value"]) == c.funded]
    check(len(outs) == 1, "unique funding output not found")
    funding_txid, funding_vout = decoded["txid"], outs[0]["n"]
    c.reserve_templates(funding_txid, funding_vout)

    def mempool(raw):
        result = lab.data(lab.btc("testmempoolaccept", json.dumps([raw.hex()])))[0]
        check(type(result.get("allowed")) is bool, "Core acceptance result incomplete")
        return result

    # Independent decoder confirms recovery's txid and sequence before any funding.
    recovery, recovery_raw = c.recovery_tx()
    dec = lab.data(lab.btc("decoderawtransaction", recovery_raw.hex()))
    check(dec["txid"] == recovery.txid_hex() and dec["version"] == 2 and
          dec["vin"][0]["txid"] == funding_txid and dec["vin"][0]["vout"] == funding_vout and
          dec["vin"][0]["sequence"] == c.delay and len(dec["vout"]) == len(recovery.outputs) and
          [(as_sats(o["value"]), bytes.fromhex(o["scriptPubKey"]["hex"]))
           for o in dec["vout"]] == list(recovery.outputs), "Core recovery decoder mismatch")
    chosen = scenario_outcome(args.scenario)
    report.update(c.evidence())
    report.update(status="PRE_FUNDING_READY", outcome=chosen, funding_candidate_txid=funding_txid,
                  funding_vout=funding_vout, escrow_address=addr,
                  funding_candidate_fee_sat=as_sats(funded["fee"]),
                  checks={"preauthorized_outcomes_signatures": "PASS",
                          "core_recovery_decoder": "PASS", "native_witness_funding": "PASS"})
    report["saved_report_verification"] = verify_saved_report(report)
    record(path, report)  # store fully signed recovery before sending anything
    check(mempool(bytes.fromhex(fundhex))["allowed"], "funding preflight rejected")
    report["status"] = "FUNDING_ATTEMPT"
    record(path, report)
    actual = lab.btc("sendrawtransaction", fundhex)
    check(actual == funding_txid, "funding TXID mismatch; do not retry")
    report["funding_txid"] = actual
    record(path, report)
    lab.mine(1)
    tx = lab.data(lab.btc("getrawtransaction", actual, "true"))
    check(tx.get("confirmations", 0) >= 1, "funding not confirmed")
    utxo = lab.data(lab.btc("gettxout", actual, funding_vout, "true"))
    check(utxo and as_sats(utxo["value"]) == c.funded and
          utxo["scriptPubKey"]["hex"] == c.spk.hex(), "funded UTXO mismatch")
    report["status"] = "FUNDED_CONFIRMED"
    report["funding_confirmations"] = tx["confirmations"]
    report["synthetic_delivery_after_funding"] = (
        "ACCEPTED" if args.scenario == "cooperative" else
        "RECEIVED_NOT_ACCEPTED" if args.scenario == "receipt-only" else
        "DISPUTED_OR_NO_ACCEPTANCE")
    record(path, report)

    def expect(name, raw, allowed):
        result = mempool(raw)
        report["checks"][name] = {
            "allowed": result["allowed"], "expected": allowed,
            "result": "PASS" if result["allowed"] is allowed else "FAIL",
            "reject_reason": result.get("reject-reason"), "txid": result.get("txid"),
            "vsize": result.get("vsize")}
        record(path, report)
        check(result["allowed"] is allowed, f"Core expectation failed: {name}")
        return result

    # Actual Core Script policy/consensus checks, nonbroadcast alternatives.
    expect("one_cooperative_signer", c.cooperative(False)[1], False)
    expect("cross_branch_replay", c.cross_branch(), False)
    expect("jury_redirected_output", c.redirected(), False)
    expect("jury_insufficient_quorum", c.dispute("seller", c.m-1)[1], False)
    expect("recovery_before_delay", recovery_raw, False)
    # All preauthorized dispute outcomes are validated but exactly ONE may settle.
    for name in ("seller", "buyer", "partial"):
        expect("jury_" + name, c.dispute(name)[1], True)

    if chosen == "recovery":
        # No quorum/receipt alone is NOT guilt. Execute only the synthetic
        # fallback expressly authorized by both parties before funding.
        lab.mine(c.delay)
        expect("recovery_after_delay", recovery_raw, True)
        payout, raw = recovery, recovery_raw
    elif args.scenario == "cooperative":
        payout, raw = c.cooperative()
        expect("two_cooperative_signers_after_acceptance", raw, True)
    else:
        indices = (c.linked_jury["fixture_verdict_chain_indices"] if c.linked_jury is not None else None)
        payout, raw = c.dispute(chosen, indices=indices)
    result = expect("chosen_settlement_preflight", raw, True)
    check(result.get("txid") == payout.txid_hex(), "Core payout hash disagrees with serialization")
    report.update(status="PAYOUT_ATTEMPT", payout_candidate_txid=payout.txid_hex(),
                  payout_raw_tx=raw.hex())
    report["saved_report_verification"]=verify_saved_report(report)
    record(path, report)
    settlement = lab.btc("sendrawtransaction", raw.hex())
    check(settlement == payout.txid_hex(), "unexpected payout TXID; do not retry")
    report["payout_txid"] = settlement
    record(path, report)
    lab.mine(1)
    confirmed = lab.data(lab.btc("getrawtransaction", settlement, "true"))
    check(confirmed.get("confirmations", 0) >= 1 and len(confirmed["vin"]) == 1 and
          confirmed["vin"][0]["txid"] == actual and confirmed["vin"][0]["vout"] == funding_vout and
          confirmed["vin"][0].get("txinwitness", [])[-1:] == [c.script.hex()] and
          [(as_sats(o["value"]), bytes.fromhex(o["scriptPubKey"]["hex"]))
           for o in confirmed["vout"]] == list(payout.outputs), "confirmed settlement evidence mismatch")
    check(as_sats(utxo["value"]) - sum(as_sats(o["value"]) for o in confirmed["vout"]) == c.fee,
          "settlement fee mismatch")
    spent_rpc = lab.btc("gettxout", actual, funding_vout, "true")
    check(not spent_rpc.strip() or lab.data(spent_rpc) is None, "escrow UTXO not spent")
    report.update(status="CONFIRMED", payout_confirmations=confirmed["confirmations"],
                  payout_vsize=confirmed["vsize"], payout_outputs=[{
                      "sat": as_sats(o["value"]), "script_pub_key": o["scriptPubKey"]["hex"]}
                      for o in confirmed["vout"]],
                  funding_utxo_spent=True,
                  bitcoin_version=lab.data(lab.btc("getnetworkinfo"))["subversion"])
    report["saved_report_verification"]=verify_saved_report(report)
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--mode", choices=("offline", "regtest"), default="offline")
    parser.add_argument("--yes-regtest", action="store_true", help="permit fictional local chain changes")
    parser.add_argument("--scenario", choices=SCENARIOS, default="cooperative")
    parser.add_argument("--amount-sat", type=int, default=100_000)
    parser.add_argument("--fee-sat", type=int, default=2_000)
    parser.add_argument("--jury", type=int, choices=tuple(QUORUMS), default=7)
    parser.add_argument("--delay-blocks", type=int, default=6)
    parser.add_argument("--link-jury", action="store_true", help="bind synthetic jury_v2 Nostr keys to fixed chain juror keys")
    parser.add_argument("--verify-file", type=Path, help="verify saved report's commitments/signatures, not chain state")
    parser.add_argument("--out", default="escrow-v2-01")
    args = parser.parse_args()
    path = None
    report = {"schema": "cypherlab-escrow-v2", "network": args.mode, "status": "NOT_STARTED",
              "scenario": args.scenario, "amount_sat": args.amount_sat, "fee_sat": args.fee_sat,
              "jury_size": args.jury, "quorum": QUORUMS[args.jury], "delay_blocks": args.delay_blocks,
              "crypto_backend": BACKEND, "synthetic_only": True}
    try:
        if args.verify_file is not None:
            print(json.dumps(verify_saved_report(json.loads(args.verify_file.read_text(encoding="utf-8"))), indent=2))
            return 0
        valid_params(args.amount_sat, args.fee_sat, args.jury, args.delay_blocks)
        check(args.mode == "offline" or args.yes_regtest, "--mode regtest requires --yes-regtest")
        path = report_path(args.out)
        record(path, report)
        if args.mode == "offline":
            offline(args, report)
        else:
            regtest(args, report, path)
        record(path, report)
        print(f"{report['status']}: {path}")
        return 0
    except (EscrowError, ValueError, RuntimeError, KeyError, OSError, ImportError, subprocess.TimeoutExpired) as exc:
        # Never retry ambiguously broadcast transactions or leak private keys/arguments.
        if path is not None:
            report["status"] = "FAILED_OR_UNCERTAIN_DO_NOT_RETRY"
            report["failure_class"] = type(exc).__name__
            record(path, report)
        msg = str(exc) if isinstance(exc, EscrowError) else type(exc).__name__
        print(f"STOP: {msg}. Inspect original report before another attempt.", file=sys.stderr)
        return 1


if __name__ == "__main__":
    sys.exit(main())
