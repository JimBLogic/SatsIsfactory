#!/usr/bin/env python3
"""Local synthetic-only privacy boundary for the CypherLab v2 experiment.

Nothing in this module contacts a relay, Telegram, a carrier, or a Bitcoin node.
No photographs/videos are opened, transmitted, or certified. This produces a
strictly minimized *description* of observations; it does not redact media or
authenticate real-world delivery. No dossier can authorize a BTC release.
"""
from __future__ import annotations

import argparse
import hashlib
import hmac
import json
import re
import secrets
import unicodedata
from dataclasses import dataclass, field
from typing import Final

SCHEMA: Final = "cypherlab-privacy-v2-local"
DOMAIN: Final = b"CypherLab/commitment/privacy-v2\x00"
HEX32: Final = re.compile(r"[0-9a-f]{64}")
MAX_EVIDENCE: Final = 20
MAX_RAW_BYTES: Final = 16_777_216

# Only these deliberately coarse results may leave the in-process vault.
# They are party claims, not independently verified findings.
OBSERVATIONS: Final = {
    "carrier_receipt": {"claimed_delivered", "claimed_not_delivered", "inconclusive"},
    "parcel": {"claimed_intact", "claimed_damaged", "inconclusive"},
    "seal": {"claimed_matches", "claimed_mismatch", "inconclusive"},
    "serial": {"claimed_matches", "claimed_mismatch", "inconclusive"},
    "unboxing": {"claimed_continuous", "claimed_interrupted", "inconclusive"},
    "digital_artifact": {"claimed_matches", "claimed_mismatch", "inconclusive"},
    "service_result": {"claimed_matches", "claimed_mismatch", "inconclusive"},
}
DISP: Final = {"seller", "buyer"}
RECEIPTS: Final = {"unconfirmed", "claimed_received", "claimed_not_received"}
INSPECTIONS: Final = {"not_done", "claimed_accepted", "claimed_refused", "inconclusive"}
EXCLUDED_FIELDS: Final = (
    "legal identity", "postal address", "tracking number", "raw media",
    "phone", "email", "IP", "GPS/EXIF", "original filename", "payment address",
    "stable buyer identity", "wallet balance", "private key", "commitment salt",
)


class PrivacyError(ValueError):
    """Fixed generic messages: never interpolate sensitive input into errors."""


def canonical(obj: object) -> bytes:
    return json.dumps(
        obj, ensure_ascii=True, sort_keys=True, separators=(",", ":"), allow_nan=False
    ).encode("ascii")


def _hex(value: object) -> bool:
    return type(value) is str and HEX32.fullmatch(value) is not None


def _context(case_ref: str, evidence_ref: str, role: str, kind: str) -> bytes:
    if not _hex(case_ref) or not _hex(evidence_ref):
        raise PrivacyError("invalid evidence context")
    if type(role) is not str or role not in DISP or type(kind) is not str or kind not in OBSERVATIONS:
        raise PrivacyError("invalid evidence context")
    return canonical([SCHEMA, case_ref, evidence_ref, role, kind])


def _commit(raw: bytes, salt: bytes, case_ref: str, evidence_ref: str, role: str, kind: str) -> str:
    """Domain and length separated SHA256(secret 256-bit salt, context, original).

    The salt must remain secret to resist low-entropy dictionary guesses.
    Disclosure of the salt may permit guessing a low-entropy original.
    """
    if type(raw) is not bytes or not 1 <= len(raw) <= MAX_RAW_BYTES:
        raise PrivacyError("invalid original size or type")
    if type(salt) is not bytes or len(salt) != 32:
        raise PrivacyError("invalid secret salt")
    ctx = _context(case_ref, evidence_ref, role, kind)
    return hashlib.sha256(
        DOMAIN + salt + len(ctx).to_bytes(4, "big") + ctx +
        len(raw).to_bytes(8, "big") + raw
    ).hexdigest()


def verify_opening(commitment: str, *, raw: bytes, salt: bytes, case_ref: str,
                   evidence_ref: str, role: str, kind: str) -> bool:
    """Only for a locally authorized opening. True proves bytes, not truth."""
    if not _hex(commitment):
        return False
    try:
        actual = _commit(raw, salt, case_ref, evidence_ref, role, kind)
    except PrivacyError:
        return False
    return hmac.compare_digest(commitment, actual)


@dataclass(frozen=True)
class _PrivateEntry:
    evidence_ref: str
    role: str
    kind: str
    observation: str
    commitment: str
    raw: bytes = field(repr=False)
    salt: bytes = field(repr=False)

    def minimized(self) -> dict:
        return {
            "evidence_ref": self.evidence_ref,
            "role": self.role,
            "kind": self.kind,
            "observation": self.observation,
            "commitment": self.commitment,
        }


@dataclass
class SyntheticCase:
    """Fresh, local case identifiers. Buyer token is not a Nostr pubkey.

    Integration must generate and retain an actual fresh buyer Nostr keypair
    per contract using the existing commerce module; this token is the blind
    alias for the juror dossier. Never derive from a buyer's reusable npub,
    Telegram ID, email, phone or address. Do not serialize this entire object.
    """
    case_ref: str = field(default_factory=lambda: secrets.token_hex(32), init=False)
    buyer_alias: str = field(default_factory=lambda: secrets.token_hex(32), init=False)
    _entries: list[_PrivateEntry] = field(default_factory=list, init=False, repr=False)
    _receipt: str = field(default="unconfirmed", init=False, repr=False)
    _inspection: str = field(default="not_done", init=False, repr=False)

    def add_claim(self, *, role: str, kind: str, observation: str, raw: bytes) -> dict:
        """Store an original locally, derive a secret salted commitment.

        No raw media parsing. The observation must be selected by the human
        from a coarse enum. A raw original may contain arbitrary private data,
        so only the commitment is eligible for the juror export.
        """
        if len(self._entries) >= MAX_EVIDENCE:
            raise PrivacyError("evidence cap reached")
        if type(role) is not str or role not in DISP:
            raise PrivacyError("invalid role")
        if type(kind) is not str or kind not in OBSERVATIONS:
            raise PrivacyError("invalid evidence kind")
        if type(observation) is not str or observation not in OBSERVATIONS[kind]:
            raise PrivacyError("invalid observation")
        evidence_ref = secrets.token_hex(32)
        salt = secrets.token_bytes(32)
        commitment = _commit(raw, salt, self.case_ref, evidence_ref, role, kind)
        entry = _PrivateEntry(evidence_ref, role, kind, observation, commitment, raw, salt)
        self._entries.append(entry)
        return entry.minimized()

    def set_claims(self, *, receipt: str, inspection: str) -> None:
        # Distinguish receipt from acceptance. Claims do not replace the
        # signed commerce session or the actual Bitcoin release signatures.
        _validate_status(receipt, inspection)
        self._receipt, self._inspection = receipt, inspection

    def dossier(self, *, canaries: tuple[str, ...] = ()) -> dict:
        out = {
            "schema": SCHEMA,
            "audience": "assigned_jurors_only",
            "case_ref": self.case_ref,
            "buyer_alias": self.buyer_alias,
            "receipt_claim": self._receipt,
            "inspection_claim": self._inspection,
            "settlement_authority": False,
            "evidence": [entry.minimized() for entry in self._entries],
        }
        validate_dossier(out)
        assert_no_canary(out, canaries)
        return out

    def verify_original_locally(self, evidence_ref: str) -> bool:
        # No raw or salt returned by the public verifier. Exceptional
        # selective disclosures remain outside the scope of this simulator.
        entry = next((e for e in self._entries if e.evidence_ref == evidence_ref), None)
        return bool(entry and verify_opening(
            entry.commitment, raw=entry.raw, salt=entry.salt, case_ref=self.case_ref,
            evidence_ref=entry.evidence_ref, role=entry.role, kind=entry.kind,
        ))


def _validate_status(receipt: str, inspection: str) -> None:
    if type(receipt) is not str or receipt not in RECEIPTS:
        raise PrivacyError("invalid receipt claim")
    if type(inspection) is not str or inspection not in INSPECTIONS:
        raise PrivacyError("invalid inspection claim")
    if receipt != "claimed_received" and inspection != "not_done":
        raise PrivacyError("inspection requires a separate receipt claim")


def _fields(obj: object, allowed: set[str]) -> bool:
    return type(obj) is dict and set(obj) == allowed


def validate_dossier(dossier: object) -> bool:
    """Strict schema: reject unknown and nested attributes, arbitrary text,
    unsupported claim types and duplicate evidence IDs. This is not access
    control; the caller must encrypt and authorize the assigned recipient.
    """
    if not _fields(dossier, {
        "schema", "audience", "case_ref", "buyer_alias", "receipt_claim",
        "inspection_claim", "settlement_authority", "evidence",
    }):
        raise PrivacyError("dossier shape")
    if (dossier["schema"] != SCHEMA or dossier["audience"] != "assigned_jurors_only"
            or dossier["settlement_authority"] is not False):
        raise PrivacyError("dossier marker or authority")
    case_ref, alias = dossier["case_ref"], dossier["buyer_alias"]
    if not _hex(case_ref) or not _hex(alias) or case_ref == alias:
        raise PrivacyError("dossier case identifiers")
    _validate_status(dossier["receipt_claim"], dossier["inspection_claim"])
    entries = dossier["evidence"]
    if type(entries) is not list or len(entries) > MAX_EVIDENCE:
        raise PrivacyError("dossier evidence shape")
    seen: set[str] = set()
    for entry in entries:
        if not _fields(entry, {"evidence_ref", "role", "kind", "observation", "commitment"}):
            raise PrivacyError("evidence shape")
        ref, role, kind, obs, commitment = (
            entry["evidence_ref"], entry["role"], entry["kind"], entry["observation"], entry["commitment"]
        )
        _context(case_ref, ref, role, kind)
        if ref in seen or ref in {case_ref, alias} or not _hex(commitment):
            raise PrivacyError("invalid or duplicate evidence reference")
        if type(obs) is not str or obs not in OBSERVATIONS[kind]:
            raise PrivacyError("invalid evidence observation")
        seen.add(ref)
    return True


def assert_no_canary(obj: object, canaries: tuple[str, ...]) -> None:
    """Synthetic leak trap, not a production PII classifier.

    Check dictionary keys and all leaves directly, before serialization, to
    avoid JSON escape bypasses. Unicode case/compatibility normalization helps
    known canaries. Unknown content or encoded/split forms may still evade it.
    """
    def norm(s: str) -> str:
        return unicodedata.normalize("NFKC", s).casefold()

    needles = [norm(s) for s in canaries if type(s) is str and s]
    if len(needles) != len(canaries):
        raise PrivacyError("invalid canary configuration")

    def walk(value: object) -> None:
        if type(value) is str:
            if any(n in norm(value) for n in needles):
                raise PrivacyError("synthetic private canary leaked")
        elif type(value) is dict:
            for k, v in value.items():
                walk(k)
                walk(v)
        elif type(value) in (list, tuple):
            for v in value:
                walk(v)
        elif type(value) is bytes:
            # Raw bytes must not be in exported objects at all.
            raise PrivacyError("raw bytes in export")
    walk(obj)


def public_metrics(dossiers: list[dict]) -> dict:
    """Only anonymous total, suppressed under 5. No statuses to correlate.
    Even aggregate timing/counts may leak activity over repeated queries;
    this function provides no publication scheduler or differential privacy.
    """
    refs = set()
    for dossier in dossiers:
        validate_dossier(dossier)
        if dossier["case_ref"] in refs:
            raise PrivacyError("duplicate case in metrics")
        refs.add(dossier["case_ref"])
    return {
        "schema": SCHEMA,
        "audience": "public",
        "case_count": len(refs) if len(refs) >= 5 else "suppressed_under_5",
    }


# Never replace these with actual identities. The CLI accepts no external
# evidence. Example.com and reserved fictional phone are test fixtures only.
SYNTHETIC_PRIVATE: Final = {
    "legal_identity": "CYLAB-CANARY-ALICE-TEST",
    "postal_address": "CYLAB-CANARY-TEST AVENUE 987",
    "tracking_number": "CYLAB-CANARY-TRACK-0000123",
    "phone": "+1-202-555-0142",
    "email": "cylab-canary@example.com",
    "gps_exif": "CYLAB-CANARY-GPS-00.1234",
    "filename": "CYLAB-CANARY-PRIVATE-PHOTO.jpg",
    "wallet_reference": "CYLAB-CANARY-WALLET-PRIVATE",
}


def run_demo(show_synthetic_private: bool = False) -> dict:
    case = SyntheticCase()
    raw = canonical(SYNTHETIC_PRIVATE)
    entry = case.add_claim(
        role="seller", kind="carrier_receipt", observation="claimed_delivered", raw=raw
    )
    case.add_claim(
        role="buyer", kind="parcel", observation="claimed_intact",
        raw=raw + b" SYNTHETIC-IMAGE-DATA",
    )
    case.set_claims(receipt="claimed_received", inspection="not_done")
    needles = tuple(SYNTHETIC_PRIVATE.values())
    clean = case.dossier(canaries=needles)
    leak = {**clean, "raw_source": SYNTHETIC_PRIVATE}
    schema_blocked = canary_blocked = False
    try:
        validate_dossier(leak)
    except PrivacyError:
        schema_blocked = True
    try:
        assert_no_canary(leak, needles)
    except PrivacyError:
        canary_blocked = True
    public = public_metrics([clean])
    assert_no_canary(public, needles + (case.case_ref, case.buyer_alias))
    # No actual authority is implied even after an ACCEPTED claim; this helps
    # regression tests catch accidental release on receipt or on dossier data.
    case.set_claims(receipt="claimed_received", inspection="claimed_accepted")
    accepted_claim = case.dossier(canaries=needles)
    report = {
        "synthetic_only": True,
        "expected_observed_audience": {
            "local_vault": "raw synthetic original retained in memory, never transmitted",
            "assigned_jurors": "opaque alias, coarse claims, commitments, no raw",
            "public": "total only (suppressed for this single case)",
        },
        "juror_view": clean,
        "public_view": public,
        "checks": {
            "local_opening": case.verify_original_locally(entry["evidence_ref"]),
            "schema_rejected_injected_raw": schema_blocked,
            "canary_rejected_injected_raw": canary_blocked,
            "receipt_not_acceptance": clean["inspection_claim"] == "not_done",
            "receipt_no_release_authority": clean["settlement_authority"] is False,
            "acceptance_claim_no_release_authority": accepted_claim["settlement_authority"] is False,
            "independent_buyer_alias": SyntheticCase().buyer_alias != case.buyer_alias,
        },
        "limitations": [
            "No access-control, signature, encryption or redaction engine implemented here.",
            "A commitment proves integrity only after a controlled opening; not origin or truth.",
            "Synthetic canary checks do not prove absence of all personal data or side channels.",
            "Jury output is not public; do not send it to Telegram or relays.",
        ]
    }
    if show_synthetic_private:
        # Explicit demo-only private display, never call on arbitrary input.
        report["local_synthetic_fixture_only"] = SYNTHETIC_PRIVATE
    return report


def main() -> int:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--show-synthetic-private", action="store_true",
                   help="Print fictional canaries solely for local threat-test inspection")
    args = p.parse_args()
    report = run_demo(args.show_synthetic_private)
    print(json.dumps(report, indent=2, ensure_ascii=False))
    return 0 if all(report["checks"].values()) else 1


if __name__ == "__main__":
    raise SystemExit(main())
