"""NIP-01 evidence and jury tests. Install requirements-commerce.txt to enable."""
import copy
import unittest
from unittest.mock import patch

try:
    from coincurve import PrivateKey
except ImportError as exc:
    raise unittest.SkipTest("Install requirements-commerce.txt for real BIP340 tests") from exc

from scripts import commerce as c
from scripts import commerce_regtest as r


NOW = 1_700_000_000


def setup_case(amount=50_000_000):
    buyer, seller = PrivateKey(), PrivateKey()
    keys = [PrivateKey() for _ in range(24)]
    by_pub = {c.pub(k): k for k in keys}
    order = "0" * 64
    seed = "a" * 64
    roster = c.make_roster(order, keys, NOW, NOW + 1000)
    frozen, ranked = c.rank_roster(order, roster, seed, NOW)
    q, n, s = c.jury_rules(amount)
    invitees = ranked[:n + s]
    ready = [c.sign_event(by_pub[k], order, "READY", {"roster_hash": frozen, "seed": seed}, NOW)
             for k in invitees[2:]]
    jury = c.select_jury(order, roster, seed, ready, amount, NOW)
    terms = c.contract_terms(order, c.pub(buyer), c.pub(seller), c.digest("demo serial"), amount,
                             jury, NOW, NOW + 1000)
    agreements = c.agree(terms, buyer, seller, NOW)
    return buyer, seller, roster, seed, ready, jury, c.EvidenceSession(terms, agreements)


class CommerceTests(unittest.TestCase):
    def setUp(self):
        self.buyer, self.seller, self.roster, self.seed, self.ready, self.jury, self.state = setup_case()
        self.order = self.state.terms["order"]

    def reply(self, challenge, key=None, at=NOW, action=None, order=None):
        data = challenge["payload"]
        return c.sign_event(key or self.buyer, order or self.order, action or data["action"], data, at)

    def test_receipt_not_acceptance_then_acceptance(self):
        receive = self.state.issue(self.seller, "RECEIVED", NOW)
        self.assertEqual(self.state.submit(receive, self.reply(receive), NOW), "RECEIVED")
        self.assertFalse(self.state.cooperative_eligible)
        accept = self.state.issue(self.seller, "ACCEPTED", NOW)
        self.assertNotEqual(receive["payload"]["nonce"], accept["payload"]["nonce"])
        self.assertEqual(accept["payload"]["previous_receipt"], self.state.receipt_id)
        self.state.submit(accept, self.reply(accept), NOW)
        self.assertTrue(self.state.cooperative_eligible)

    def test_accept_before_receipt_denied(self):
        with self.assertRaises(c.EvidenceError):
            self.state.issue(self.seller, "ACCEPTED", NOW)

    def test_unconfirmed_is_not_proof_of_nondelivery(self):
        report = c.demo(50_000_000, "unconfirmed", "auto-test", NOW, True)
        self.assertEqual(report["state"], "AGREED")
        self.assertEqual(report["receipt_status"], "UNCONFIRMED_NOT_NONDELIVERY")
        self.assertIsNone(report["evidence"][0]["buyer_event"])
        self.assertIsNotNone(report["carrier_claim"])
        self.assertFalse(report["cooperative_eligible"])

    def test_refused_after_received_no_payment(self):
        receive = self.state.issue(self.seller, "RECEIVED", NOW)
        self.state.submit(receive, self.reply(receive), NOW)
        refused = self.state.issue(self.seller, "REFUSED", NOW)
        self.assertEqual(self.state.submit(refused, self.reply(refused), NOW), "REFUSED")
        self.assertFalse(self.state.cooperative_eligible)

    def test_wrong_buyer_key_denied(self):
        challenge = self.state.issue(self.seller, "RECEIVED", NOW)
        with self.assertRaises(c.EvidenceError):
            self.state.submit(challenge, self.reply(challenge, PrivateKey()), NOW)
        self.assertEqual(self.state.state, "AGREED")

    def test_wrong_seller_key_denied(self):
        with self.assertRaises(c.EvidenceError):
            self.state.issue(PrivateKey(), "RECEIVED", NOW)

    def test_wrong_order_denied(self):
        challenge = self.state.issue(self.seller, "RECEIVED", NOW)
        with self.assertRaises(c.EvidenceError):
            self.state.submit(challenge, self.reply(challenge, order="f" * 64), NOW)

    def test_wrong_action_denied(self):
        challenge = self.state.issue(self.seller, "RECEIVED", NOW)
        with self.assertRaises(c.EvidenceError):
            self.state.submit(challenge, self.reply(challenge, action="ACCEPTED"), NOW)

    def test_modified_buyer_event_denied(self):
        challenge = self.state.issue(self.seller, "RECEIVED", NOW)
        event = self.reply(challenge)
        event["sig"] = "0" * 128
        with self.assertRaises(c.EvidenceError):
            self.state.submit(challenge, event, NOW)

    def test_modified_seller_event_denied(self):
        challenge = self.state.issue(self.seller, "RECEIVED", NOW)
        challenge["seller_event"]["sig"] = "0" * 128
        with self.assertRaises(c.EvidenceError):
            self.state.submit(challenge, self.reply(challenge), NOW)

    def test_tampered_deliverable_denied(self):
        challenge = self.state.issue(self.seller, "RECEIVED", NOW)
        changed = copy.deepcopy(challenge)
        changed["payload"]["deliverable_hash"] = "1" * 64
        with self.assertRaises(c.EvidenceError):
            self.state.submit(changed, self.reply(changed), NOW)

    def test_expired_challenge_denied(self):
        challenge = self.state.issue(self.seller, "RECEIVED", NOW, ttl=10)
        with self.assertRaises(c.EvidenceError):
            self.state.submit(challenge, self.reply(challenge), NOW + 10)

    def test_replay_denied(self):
        challenge = self.state.issue(self.seller, "RECEIVED", NOW)
        event = self.reply(challenge)
        self.state.submit(challenge, event, NOW)
        with self.assertRaises(c.EvidenceError):
            self.state.submit(challenge, event, NOW)

    def test_terms_edit_invalidates_both_signatures(self):
        self.state.terms["amount_sat_modelled"] += 1
        with self.assertRaises(c.EvidenceError):
            self.state.issue(self.seller, "RECEIVED", NOW)

    def test_jury_threshold_and_standbys(self):
        self.assertEqual((self.jury["quorum"], self.jury["size"], self.jury["standbys"]), (5, 7, 5))
        self.assertEqual(len(self.jury["not_ready"]), 2)
        self.assertTrue(set(self.jury["selected"]).isdisjoint(self.jury["not_ready"]))
        *_, higher, _state = setup_case(100_000_000)
        self.assertEqual((higher["quorum"], higher["size"], higher["standbys"]), (7, 10, 6))

    def test_jury_deterministic_for_frozen_inputs(self):
        reverse = c.select_jury(self.order, list(reversed(self.roster)), self.seed,
                                list(reversed(self.ready)), 50_000_000, NOW)
        self.assertEqual(reverse, self.jury)

    def test_missing_full_jury_fails_before_funding(self):
        with self.assertRaises(c.EvidenceError):
            c.select_jury(self.order, self.roster, self.seed, self.ready[:6], 50_000_000, NOW)

    def test_duplicate_roster_fails(self):
        with self.assertRaises(c.EvidenceError):
            c.rank_roster(self.order, self.roster + [self.roster[0]], self.seed, NOW)

    def test_modified_checkin_fails(self):
        ready = copy.deepcopy(self.ready)
        ready[0]["sig"] = "0" * 128
        with self.assertRaises(c.EvidenceError):
            c.select_jury(self.order, self.roster, self.seed, ready, 50_000_000, NOW)

    def test_manual_gate_no_fallback(self):
        with patch.object(c.secrets, "token_hex", return_value="abc123"):
            self.assertTrue(c.human_gate("manual", lambda _: "ABC123"))
            self.assertFalse(c.human_gate("manual", lambda _: "wrong"))
            self.assertTrue(c.human_gate("auto-test", lambda _: self.fail("unexpected prompt")))
            self.assertFalse(c.human_gate("production"))

    def test_invalid_amount_not_float_or_fiat(self):
        for amount in (True, 1.5, 0, "50", -1, 1_000_000_001):
            with self.assertRaises(c.EvidenceError):
                c.jury_rules(amount)

    def test_regtest_chain_refuses_nonaccepted_before_rpc(self):
        for state in ("AGREED", "RECEIVED", "REFUSED"):
            with patch.object(r.lab, "preflight") as pre:
                with self.assertRaises(c.EvidenceError):
                    r.cooperative_test({"state": state, "cooperative_eligible": False}, None)
                pre.assert_not_called()

    def test_fixed_regtest_amount_encoding(self):
        self.assertEqual(r.sats_btc(11_000), "0.00011000")
        self.assertEqual(r.sats_btc(1), "0.00000001")
        with self.assertRaises(c.EvidenceError):
            r.sats_btc(0.1)
        key = PrivateKey()
        wif = r.regtest_wif(key)
        decoded = 0
        for char in wif:
            decoded = decoded * 58 + r.BASE58.index(char)
        raw = decoded.to_bytes(38, "big")
        self.assertEqual(raw[:34], b"\xef" + key.secret + b"\x01")
        self.assertEqual(raw[34:], r.hashlib.sha256(r.hashlib.sha256(raw[:34]).digest()).digest()[:4])

    def test_manifest_signature_and_contract_binding(self):
        terms = self.state.terms
        entries = [{"kind": "unboxing_video", "sha256": "a" * 64, "captured_at": NOW,
                    "claimed_source": "synthetic-buyer"}]
        event = c.evidence_manifest(terms, self.buyer, "buyer", entries, NOW)
        self.assertTrue(c.verify_manifest(terms, event, NOW))
        tampered = copy.deepcopy(terms)
        tampered["deliverable_hash"] = "b" * 64
        with self.assertRaises(c.EvidenceError):
            c.verify_manifest(tampered, event, NOW)
        self.assertFalse(self.state.cooperative_eligible)

    def test_manifest_cannot_be_signed_by_other_role(self):
        entries = [{"kind": "unboxing_video", "sha256": "a" * 64, "captured_at": NOW,
                    "claimed_source": "synthetic-buyer"}]
        with self.assertRaises(c.EvidenceError):
            c.evidence_manifest(self.state.terms, self.seller, "buyer", entries, NOW)

    def test_gate_cancel_eof(self):
        def cancelled(_):
            raise EOFError
        self.assertFalse(c.human_gate("manual", cancelled))


if __name__ == "__main__":
    unittest.main()
