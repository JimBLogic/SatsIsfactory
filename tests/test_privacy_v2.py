"""Synthetic-only tests for strict evidence minimization and commitments."""
import copy
import hashlib
import unittest

from scripts import privacy_v2 as p


class PrivacyV2Tests(unittest.TestCase):
    def setUp(self):
        self.case = p.SyntheticCase()
        self.needles = tuple(p.SYNTHETIC_PRIVATE.values())
        self.raw = p.canonical(p.SYNTHETIC_PRIVATE)
        self.item = self.case.add_claim(
            role="buyer", kind="parcel", observation="claimed_intact", raw=self.raw
        )

    def test_strict_minimized_dossier_and_no_authority(self):
        out = self.case.dossier(canaries=self.needles)
        self.assertTrue(p.validate_dossier(out))
        self.assertEqual(out["evidence"], [self.item])
        self.assertIs(out["settlement_authority"], False)
        self.assertNotIn("raw", self.item)
        self.assertNotIn("salt", self.item)
        self.assertNotIn("file", self.item)
        self.assertNotIn("npub", out)

    def test_all_canaries_remain_in_private_fixture_only(self):
        out = p.canonical(self.case.dossier(canaries=self.needles))
        for needle in self.needles:
            self.assertIn(needle.encode(), self.raw)
            self.assertNotIn(needle.encode(), out)

    def test_injected_private_fields_rejected_separately(self):
        malicious = {**self.case.dossier(), "private_data": p.SYNTHETIC_PRIVATE}
        with self.assertRaises(p.PrivacyError):
            p.validate_dossier(malicious)
        with self.assertRaisesRegex(p.PrivacyError, "canary leaked"):
            p.assert_no_canary(malicious, self.needles)

    def test_nested_metadata_not_allowed(self):
        for key in ("gps", "exif", "tracking", "filename", "address", "notes", "url", "media"):
            altered = self.case.dossier()
            altered["evidence"][0][key] = {"fixture": self.needles[0]}
            with self.assertRaises(p.PrivacyError):
                p.validate_dossier(altered)

    def test_no_raw_or_bytes_anywhere_in_export(self):
        with self.assertRaises(p.PrivacyError):
            p.assert_no_canary({"metadata": [b"raw bytes"]}, ())

    def test_canary_in_keys_case_insensitive(self):
        with self.assertRaisesRegex(p.PrivacyError, "canary leaked"):
            p.assert_no_canary({self.needles[0].lower(): 123}, self.needles)

    def test_canary_compatibility_normalization(self):
        with self.assertRaisesRegex(p.PrivacyError, "canary leaked"):
            p.assert_no_canary({"value": "ｅｘａｍｐｌｅ．ｃｏｍ"}, ("example.com",))

    def test_same_original_different_cases_and_aliases(self):
        case2 = p.SyntheticCase()
        item2 = case2.add_claim(
            role="buyer", kind="parcel", observation="claimed_intact", raw=self.raw
        )
        self.assertNotEqual(case2.case_ref, self.case.case_ref)
        self.assertNotEqual(case2.buyer_alias, self.case.buyer_alias)
        self.assertNotEqual(item2["commitment"], self.item["commitment"])

    def test_duplicate_original_new_salt_and_reference(self):
        item2 = self.case.add_claim(
            role="buyer", kind="parcel", observation="claimed_intact", raw=self.raw
        )
        self.assertNotEqual(item2["evidence_ref"], self.item["evidence_ref"])
        self.assertNotEqual(item2["commitment"], self.item["commitment"])

    def test_hash_original_is_not_commitment(self):
        # A plain hash would enable testing dictionary guesses for a known
        # tracking number. The commitment requires the private random salt.
        self.assertNotEqual(hashlib.sha256(self.raw).hexdigest(), self.item["commitment"])

    def test_opening_local_uses_correct_context(self):
        entry = self.case._entries[0]
        kwargs = dict(raw=entry.raw, salt=entry.salt, case_ref=self.case.case_ref,
                      evidence_ref=entry.evidence_ref, role=entry.role, kind=entry.kind)
        self.assertTrue(p.verify_opening(entry.commitment, **kwargs))
        self.assertTrue(self.case.verify_original_locally(entry.evidence_ref))
        self.assertFalse(self.case.verify_original_locally("0" * 64))
        for field, altered in (("raw", b"modified"),
                               ("salt", b"\x00" * 32),
                               ("case_ref", "a" * 64),
                               ("evidence_ref", "b" * 64),
                               ("role", "seller"),
                               ("kind", "serial")):
            with self.subTest(field=field):
                self.assertFalse(p.verify_opening(entry.commitment, **{**kwargs, field: altered}))

    def test_opening_rejects_malformed_commitment_salt(self):
        entry = self.case._entries[0]
        args = dict(raw=entry.raw, salt=entry.salt, case_ref=self.case.case_ref,
                    evidence_ref=entry.evidence_ref, role=entry.role, kind=entry.kind)
        for malformed in ("x", "g" * 64, None, 123):
            self.assertFalse(p.verify_opening(malformed, **args))
        self.assertFalse(p.verify_opening(entry.commitment, **{**args, "salt": b"short"}))

    def test_observation_enum_rejects_freetext(self):
        with self.assertRaises(p.PrivacyError):
            self.case.add_claim(role="buyer", kind="parcel", observation=self.needles[1], raw=self.raw)
        out = self.case.dossier()
        out["evidence"][0]["observation"] = self.needles[2]
        with self.assertRaises(p.PrivacyError):
            p.validate_dossier(out)

    def test_dossier_rejects_duplicate_evidence_and_over_cap(self):
        out = self.case.dossier()
        out["evidence"].append(copy.deepcopy(out["evidence"][0]))
        with self.assertRaises(p.PrivacyError):
            p.validate_dossier(out)
        out["evidence"] = [out["evidence"][0]] * (p.MAX_EVIDENCE + 1)
        with self.assertRaises(p.PrivacyError):
            p.validate_dossier(out)

    def test_dossier_rejects_reference_and_role_substitution(self):
        for key, value in (("evidence_ref", self.case.buyer_alias), ("kind", "url"),
                           ("role", "operator"), ("commitment", "evil"),
                           ("commitment", None), ("observation", ["nested"]), ("kind", {})):
            out = self.case.dossier()
            out["evidence"][0][key] = value
            with self.assertRaises(p.PrivacyError):
                p.validate_dossier(out)

    def test_dossier_rejects_authority_or_public_claim(self):
        for update in ({"settlement_authority": True}, {"settlement_authority": 0},
                       {"audience": "public"}, {"schema": "unknown"},
                       {"case_ref": "bad"}, {"buyer_alias": self.case.case_ref}):
            with self.assertRaises(p.PrivacyError):
                p.validate_dossier({**self.case.dossier(), **update})

    def test_receipt_not_acceptance_and_neither_settles(self):
        self.case.set_claims(receipt="claimed_received", inspection="not_done")
        received = self.case.dossier()
        self.assertEqual(received["receipt_claim"], "claimed_received")
        self.assertEqual(received["inspection_claim"], "not_done")
        self.assertIs(received["settlement_authority"], False)
        self.case.set_claims(receipt="claimed_received", inspection="claimed_accepted")
        accepted = self.case.dossier()
        self.assertNotEqual(accepted["inspection_claim"], received["inspection_claim"])
        self.assertIs(accepted["settlement_authority"], False)

    def test_inspection_requires_receipt(self):
        for receipt in ("unconfirmed", "claimed_not_received"):
            for inspection in ("claimed_accepted", "claimed_refused", "inconclusive"):
                with self.assertRaises(p.PrivacyError):
                    self.case.set_claims(receipt=receipt, inspection=inspection)

    def test_negative_delivery_and_acceptance_distinct(self):
        self.case.set_claims(receipt="claimed_not_received", inspection="not_done")
        self.assertEqual(self.case.dossier()["receipt_claim"], "claimed_not_received")
        self.case.set_claims(receipt="claimed_received", inspection="claimed_refused")
        self.assertEqual(self.case.dossier()["inspection_claim"], "claimed_refused")

    def test_public_no_identifiers_suppressed_small_count(self):
        report = p.public_metrics([self.case.dossier()])
        self.assertEqual(report["case_count"], "suppressed_under_5")
        p.assert_no_canary(report, self.needles + (self.case.case_ref, self.case.buyer_alias))
        self.assertEqual(set(report), {"schema", "audience", "case_count"})

    def test_metrics_deduplicate_reject_and_count_five(self):
        dossier = self.case.dossier()
        with self.assertRaises(p.PrivacyError):
            p.public_metrics([dossier, dossier])
        cases = [dossier] + [p.SyntheticCase().dossier() for _ in range(4)]
        self.assertEqual(p.public_metrics(cases)["case_count"], 5)

    def test_vault_binary_input_strict_and_bounded(self):
        for raw in ("external path", b"", bytearray(b"secret"), b"x" * (p.MAX_RAW_BYTES + 1)):
            with self.assertRaises(p.PrivacyError):
                self.case.add_claim(role="buyer", kind="parcel", observation="claimed_intact", raw=raw)

    def test_max_original_count(self):
        for _ in range(p.MAX_EVIDENCE - 1):
            self.case.add_claim(role="buyer", kind="parcel", observation="claimed_intact", raw=b"test")
        with self.assertRaises(p.PrivacyError):
            self.case.add_claim(role="buyer", kind="parcel", observation="claimed_intact", raw=b"test")

    def test_original_and_salt_not_in_object_repr(self):
        entry = self.case._entries[0]
        self.assertNotIn(entry.salt.hex(), repr(entry))
        self.assertNotIn(self.needles[0], repr(entry))
        self.assertNotIn(self.needles[0], repr(self.case))

    def test_demo_all_checks_and_opt_in_local_fixtures(self):
        default = p.run_demo()
        self.assertTrue(all(default["checks"].values()))
        self.assertNotIn("local_synthetic_fixture_only", default)
        p.assert_no_canary(default, self.needles)
        explicit = p.run_demo(show_synthetic_private=True)
        self.assertEqual(explicit["local_synthetic_fixture_only"], p.SYNTHETIC_PRIVATE)
        p.assert_no_canary(explicit["juror_view"], self.needles)
        self.assertTrue(all(explicit["checks"].values()))


if __name__ == "__main__":
    unittest.main()
