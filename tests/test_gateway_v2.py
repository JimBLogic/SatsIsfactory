"""Gateway state/crypto tests (real coincurve dependency; no network)."""
import contextlib
import copy
import io
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from coincurve import PrivateKey
from scripts import gateway_v2 as g

NOW = 1_800_000_000


class GatewayTests(unittest.TestCase):
    def test_interactive_expired_quote(self):
        with patch("builtins.input",return_value="1"), patch.object(g.time,"time",return_value=NOW+301), contextlib.redirect_stdout(io.StringIO()):
            with self.assertRaises((ValueError,RuntimeError)):
                g.demo(50_000_000,"digital-good","cooperative",NOW,interactive=True)

    def test_interactive_timestamps_actual_choice(self):
        with patch("builtins.input",return_value="1"), patch.object(g.time,"time",return_value=NOW+60), contextlib.redirect_stdout(io.StringIO()):
            r=g.demo(50_000_000,"digital-good","cooperative",NOW,interactive=True)
        self.assertEqual(r["observed_at"],NOW+60)
        g.verify_report(r,NOW+60,trusted_operator=r["pinned_operator_pubkey_demo"])

    def setUp(self):
        self.buyer, self.seller, self.a, self.b = [PrivateKey() for _ in range(4)]
        self.key = g.pub(self.a)
        self.intent = g.make_intent(self.buyer, self.seller, 50_000_000, "physical-good", NOW)
        self.ra = g.registry(self.a, "operator-a", "@synthetic_operator_abot", 2, NOW)
        self.rb = g.registry(self.b, "operator-b", "@synthetic_operator_bbot", 1, NOW)
        self.qa = g.make_quote(self.a, self.ra, self.intent, NOW)
        self.bundle = g.create_bundle(self.intent, self.ra, self.qa, self.buyer, self.seller, NOW)

    def verify(self, bundle=None, when=NOW + 5, **kw):
        return g.verify_bundle(bundle if bundle is not None else self.bundle, when,
                               trusted_operator=self.key, **kw)

    def status(self, bundle, key, action, when=NOW + 1):
        return g.append_status(bundle, key, action, when, trusted_operator=self.key)

    def test_fee_ceiling(self):
        self.assertEqual(g.operator_fee(50_000_000, 2), 10_000)
        self.assertEqual(g.operator_fee(50_000_000, 1), 5_000)
        self.assertEqual(g.operator_fee(1, 1), 1)
        self.assertEqual(g.operator_fee(1, 0), 0)
        for v in (False, 1.0, -1, 1_000_000_001):
            with self.assertRaises(g.EvidenceError):
                g.operator_fee(v, 1)

    def test_two_operator_competing_quotes(self):
        r = g.demo(50_000_000, "physical-good", "cooperative", NOW)
        self.assertEqual(r["result"]["fee_sat_modelled"], 5_000)
        self.assertNotEqual(r["observer"]["pubkey"], r["pinned_operator_pubkey_demo"])
        self.assertEqual(g.verify_report(r, NOW + 3,
                         trusted_operator=r["pinned_operator_pubkey_demo"])["state"], "ACCEPTED")

    def test_explicit_operator_choice(self):
        r = g.demo(50_000_000, "physical-good", "dispute", NOW, "a")
        self.assertEqual(r["result"]["fee_sat_modelled"], 10_000)
        self.assertEqual(r["result"]["state"], "DISPUTED")
        self.assertEqual(r["result"]["settlement"], "NOT_RUN")

    def test_all_contract_kinds_and_outcomes(self):
        expected = {"unconfirmed": "AGREED", "received": "RECEIVED",
                    "cooperative": "ACCEPTED", "dispute": "DISPUTED"}
        for k in sorted(g.KINDS):
            for scenario, state in expected.items():
                with self.subTest(kind=k, scenario=scenario):
                    r = g.demo(10_000_000, k, scenario, NOW)
                    self.assertEqual(r["result"]["state"], state)
                    self.assertEqual(r["result"]["proof_of_delivery"], "NOT_ESTABLISHED_BY_STATUS")
                    self.assertEqual(r["result"]["settlement"], "NOT_RUN")

    def test_expired_quote_not_accepted(self):
        with self.assertRaises(g.EvidenceError):
            g.create_bundle(self.intent, self.ra, self.qa, self.buyer, self.seller, NOW + 300)

    def test_old_accepted_quote_verifies_historically(self):
        result = self.verify(when=NOW + 3599)
        self.assertFalse(result["expired_now"])
        self.assertEqual(result["state"], "AGREED")
        self.assertTrue(self.verify(when=NOW + 3600)["expired_now"])

    def test_registry_expired(self):
        with self.assertRaises(g.EvidenceError):
            g.verify_registry(self.ra, NOW + 3600, self.key)

    def test_quote_bound_to_registry_and_order(self):
        with self.assertRaises(g.EvidenceError):
            g.verify_quote(self.qa, self.rb, self.intent, NOW, g.pub(self.b))
        other = g.make_intent(self.buyer, self.seller, 50_000_000, "physical-good", NOW)
        with self.assertRaises(g.EvidenceError):
            g.verify_quote(self.qa, self.ra, other, NOW, self.key)

    def test_signed_false_fee_rejected(self):
        data = g.decode(self.qa)
        data["fee_sat"] = 1
        self.assertFalse(data["fee_sat"] == g.operator_fee(data["amount_sat"], data["fee_bps"]))
        forged = g.sign_event(self.a, self.intent["order"], "FEE_QUOTE", data, NOW)
        with self.assertRaises(g.EvidenceError):
            g.verify_quote(forged, self.ra, self.intent, NOW, self.key)

    def test_forged_operator_signature_rejected(self):
        bad = copy.deepcopy(self.ra)
        bad["sig"] = "00" * 64
        with self.assertRaises(g.EvidenceError):
            g.verify_registry(bad, NOW, self.key)

    def test_registry_only_synthetic_handle(self):
        with self.assertRaises(g.EvidenceError):
            g.registry(self.a, "operator-a", "@real_person", 2, NOW)

    def test_unknown_intent_fields_rejected(self):
        bad = copy.deepcopy(self.intent)
        bad["delivery_address"] = "SYNTHETIC-CANARY"
        with self.assertRaises(g.EvidenceError):
            g.check_intent(bad, NOW)

    def test_wrong_trusted_operator_key(self):
        with self.assertRaises(g.EvidenceError):
            g.verify_bundle(self.bundle, NOW, trusted_operator=g.pub(self.b))

    def test_operator_cannot_claim_any_status(self):
        for action in ("RECEIVED", "DISPUTED"):
            with self.subTest(action=action), self.assertRaises(g.EvidenceError):
                self.status(self.bundle, self.a, action)
        received = self.status(self.bundle, self.buyer, "RECEIVED")
        with self.assertRaises(g.EvidenceError):
            self.status(received, self.a, "ACCEPTED")
        self.assertEqual(self.bundle["journal"], [])

    def test_seller_may_dispute_but_not_acknowledge_receipt(self):
        with self.assertRaises(g.EvidenceError):
            self.status(self.bundle, self.seller, "RECEIVED")
        disputed = self.status(self.bundle, self.seller, "DISPUTED")
        self.assertEqual(self.verify(disputed)["state"], "DISPUTED")

    def test_receipt_not_acceptance_or_settlement(self):
        received = self.status(self.bundle, self.buyer, "RECEIVED")
        self.assertEqual(self.verify(received)["state"], "RECEIVED")
        self.assertEqual(self.verify(received)["settlement"], "NOT_RUN")
        with self.assertRaises(g.EvidenceError):
            self.status(self.bundle, self.buyer, "ACCEPTED")

    def test_terminal_status_rejects_repeated_and_late_transitions(self):
        received = self.status(self.bundle, self.buyer, "RECEIVED")
        accepted = self.status(received, self.buyer, "ACCEPTED", NOW + 2)
        with self.assertRaises(g.EvidenceError):
            self.status(accepted, self.buyer, "ACCEPTED", NOW + 3)
        with self.assertRaises(g.EvidenceError):
            self.status(received, self.buyer, "REFUSED", NOW + 3600)

    def test_journal_replay(self):
        received = self.status(self.bundle, self.buyer, "RECEIVED")
        received["journal"].append(copy.deepcopy(received["journal"][0]))
        with self.assertRaises(g.EvidenceError):
            self.verify(received)

    def test_cross_order_replay(self):
        received = self.status(self.bundle, self.buyer, "RECEIVED")
        other = g.make_intent(self.buyer, self.seller, 50_000_000, "physical-good", NOW)
        quote = g.make_quote(self.a, self.ra, other, NOW)
        target = g.create_bundle(other, self.ra, quote, self.buyer, self.seller, NOW)
        target["journal"] = copy.deepcopy(received["journal"])
        with self.assertRaises(g.EvidenceError):
            self.verify(target)

    def test_journal_wrong_previous_even_with_valid_signer(self):
        received = self.status(self.bundle, self.buyer, "RECEIVED")
        p = g.decode(received["journal"][0])
        p["previous"] = "00" * 32
        received["journal"][0] = g.sign_event(self.buyer, self.intent["order"], "RECEIVED", p, NOW + 1)
        with self.assertRaises(g.EvidenceError):
            self.verify(received)

    def test_known_checkpoint_detects_truncation(self):
        received = self.status(self.bundle, self.buyer, "RECEIVED")
        pinned = self.verify(received)["head"]
        with self.assertRaises(g.EvidenceError):
            self.verify(known_head=pinned)
        accepted = self.status(received, self.buyer, "ACCEPTED", NOW + 2)
        self.assertEqual(self.verify(accepted, known_head=pinned)["state"], "ACCEPTED")

    def test_known_checkpoint_detects_fork(self):
        received = self.status(self.bundle, self.buyer, "RECEIVED")
        accepted = self.status(received, self.buyer, "ACCEPTED", NOW + 2)
        alternate = self.status(received, self.buyer, "REFUSED", NOW + 2)
        with self.assertRaises(g.EvidenceError):
            self.verify(alternate, known_head=self.verify(accepted)["head"])

    def test_future_event_rejected(self):
        received = self.status(self.bundle, self.buyer, "RECEIVED", NOW + 10)
        with self.assertRaises(g.EvidenceError):
            self.verify(received, when=NOW + 9)

    def test_incomplete_dual_agreement_rejected(self):
        bad = copy.deepcopy(self.bundle)
        bad["agreements"] = bad["agreements"][:1]
        with self.assertRaises(g.EvidenceError):
            self.verify(bad)

    def test_report_tampering_detected(self):
        r = g.demo(50_000_000, "physical-good", "received", NOW)
        r["result"]["state"] = "ACCEPTED"
        with self.assertRaises(g.EvidenceError):
            g.verify_report(r, NOW + 3, trusted_operator=r["pinned_operator_pubkey_demo"])

    def test_observer_attestation_is_signed(self):
        r = g.demo(50_000_000, "physical-good", "received", NOW)
        r["observer"]["attestation"]["sig"] = "ff" * 64
        with self.assertRaises(g.EvidenceError):
            g.verify_report(r, NOW + 3, trusted_operator=r["pinned_operator_pubkey_demo"])

    def test_duplicate_operator_not_independent(self):
        r = g.demo(50_000_000, "physical-good", "received", NOW)
        r["profiles"][1] = r["profiles"][0]
        r["fee_quotes"][1] = r["fee_quotes"][0]
        with self.assertRaises(g.EvidenceError):
            g.verify_report(r, NOW + 3, trusted_operator=r["pinned_operator_pubkey_demo"])

    def test_per_contract_keys_and_no_plaintext_secrets(self):
        a = g.demo(50_000_000, "digital-good", "cooperative", NOW)
        b = g.demo(50_000_000, "digital-good", "cooperative", NOW)
        self.assertNotEqual(a["bundle"]["intent"]["buyer"], b["bundle"]["intent"]["buyer"])
        self.assertNotEqual(a["bundle"]["intent"]["order"], b["bundle"]["intent"]["order"])
        content = g.canonical(a)
        for forbidden in ("nsec", "private_key", "bot_token", "shipping_address",
                          "delivery_address", "phone_number", "seed_phrase"):
            self.assertNotIn(forbidden, content)

    def test_archived_report_validates_after_contract_expiry(self):
        r = g.demo(50_000_000, "physical-good", "cooperative", NOW)
        state = g.verify_report(r, NOW + 5000, trusted_operator=r["pinned_operator_pubkey_demo"])
        self.assertTrue(state["expired_now"])
        self.assertEqual(state["state"], "ACCEPTED")

    def test_cli_export_and_verify(self):
        with tempfile.TemporaryDirectory() as tmp, patch.object(g, "ROOT", Path(tmp)):
            output = io.StringIO()
            with contextlib.redirect_stdout(output):
                self.assertEqual(g.main(["demo", "--out", "demo"]), 0)
            meta = json.loads(output.getvalue())
            self.assertTrue(Path(meta["report"]).is_file())
            with contextlib.redirect_stdout(io.StringIO()):
                self.assertEqual(g.main(["verify", meta["report"],
                                         "--trusted-operator", meta["selected_operator"],
                                         "--known-head", meta["head"]]), 0)
            with contextlib.redirect_stderr(io.StringIO()):
                self.assertEqual(g.main(["demo", "--out", "demo"]), 1)
                self.assertEqual(g.main(["demo", "--out", "../escape"]), 1)


if __name__ == "__main__":
    unittest.main()
