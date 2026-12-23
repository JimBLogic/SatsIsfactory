"""Protocol adversarial regressions. Requires pinned real coincurve, no network/funds."""
import copy
import unittest

from coincurve import PrivateKey
from scripts.jury_v2 import (
    JuryCase, JuryError, agree, checkin, contract,
    demo, finalize_jury, freeze_pool, make_policy, offer, outcome_amounts,
    pub, rank_pool, rules, sha, sign_vote, snapshot_evidence, verify_key_links, verify_report,
)


class JuryTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.buyer, cls.seller, cls.coord = [PrivateKey() for _ in range(3)]
        cls.keys = {pub(k): k for k in [PrivateKey() for _ in range(24)]}
        cls.p = make_policy("01" * 32, 50_000_000, pub(cls.buyer), pub(cls.seller), pub(cls.coord),
                            1000, 1010, 1020, 1030, 1060)
        cls.offers = [offer(k, cls.p, 1001) for k in cls.keys.values()]
        cls.freeze = freeze_pool(cls.p, cls.offers, cls.coord)
        cls.seed = "02" * 32
        cls.invited = rank_pool(cls.p, cls.offers, cls.freeze, cls.seed)
        cls.checkins = [{"event": checkin(cls.keys[k], cls.p, cls.freeze, cls.seed, 1011), "observed_at": 1012}
                        for k in cls.invited[2:]]
        cls.panel = finalize_jury(cls.p, cls.offers, cls.freeze, cls.seed, cls.checkins, 1020)
        cls.evidence = sha("synthetic dossier")
        cls.terms = contract(cls.p, cls.panel, cls.evidence)
        cls.agreements = [agree(k, cls.p, cls.terms, 1021) for k in (cls.buyer, cls.seller)]
        cls.snapshot = snapshot_evidence(cls.coord, cls.p, cls.terms, 1030)
        cls.good_report = demo("seller")
        cls.large_report = demo("buyer", 100_000_000)

    def case(self, **kw):
        args = {"policy": self.p, "offers": self.offers, "freeze": self.freeze, "seed": self.seed,
                "checkins": self.checkins, "evidence_hash": self.evidence, "agreements": self.agreements,
                "evidence_snapshot": self.snapshot}
        args.update(kw)
        return JuryCase(**args)

    def vote(self, i, outcome="seller_100", time=1040):
        return sign_vote(self.keys[self.panel["selected"][i]], self.terms, outcome, time)

    def test_quorum_boundaries_integer_sats(self):
        self.assertEqual(rules(99_999_999), (5, 7, 5))
        self.assertEqual(rules(100_000_000), (7, 10, 6))
        for bad in (False, 1.0, -1, 0, 21_000_000 * 100_000_000 + 1):
            with self.subTest(bad=bad), self.assertRaises(JuryError):
                rules(bad)

    def test_rank_invariant_under_reordered_roster(self):
        self.assertEqual(self.invited, rank_pool(self.p, list(reversed(self.offers)), self.freeze, self.seed))

    def test_seed_changes_ranking_and_invalidates_checkins(self):
        another = "03" * 32
        self.assertNotEqual(self.invited, rank_pool(self.p, self.offers, self.freeze, another))
        with self.assertRaises(JuryError):
            self.case(seed=another)

    def test_frozen_roster_cannot_omit_candidate(self):
        with self.assertRaises(JuryError):
            rank_pool(self.p, self.offers[:-1], self.freeze, self.seed)

    def test_duplicate_roster_key_rejected(self):
        with self.assertRaises(JuryError):
            freeze_pool(self.p, self.offers + [self.offers[0]], self.coord)

    def test_party_cannot_enter_jury(self):
        with self.assertRaises(JuryError):
            freeze_pool(self.p, self.offers + [offer(self.buyer, self.p, 1001)], self.coord)

    def test_checkins_replace_absent_before_funding(self):
        self.assertEqual(self.panel["selected"], self.invited[2:9])
        self.assertEqual(self.panel["not_ready"], self.invited[:2])
        self.assertEqual(self.panel, finalize_jury(self.p, self.offers, self.freeze, self.seed,
                                                    list(reversed(self.checkins)), 1020))

    def test_insufficient_checkins_prevent_funding(self):
        with self.assertRaisesRegex(JuryError, "NO_FUNDS"):
            self.case(checkins=self.checkins[:6])

    def test_duplicate_and_late_checkins_rejected(self):
        with self.assertRaises(JuryError):
            self.case(checkins=self.checkins + [self.checkins[0]])
        checks = copy.deepcopy(self.checkins)
        checks[0]["observed_at"] = 1020
        with self.assertRaises(JuryError):
            self.case(checkins=checks)

    def test_unsigned_or_wrong_evidence_contract_rejected(self):
        with self.assertRaises(JuryError):
            self.case(agreements=self.agreements[:1])
        with self.assertRaises(JuryError):
            self.case(agreements=[self.agreements[0], self.agreements[0]])
        with self.assertRaises(JuryError):
            self.case(evidence_hash=sha("different case"))

    def test_later_dossier_is_not_subject_to_bilateral_approval(self):
        new_hash = sha("later evidence snapshot")
        terms = contract(self.p, self.panel, new_hash)
        snapshot = snapshot_evidence(self.coord, self.p, terms, 1030)
        # Reuses the original signatures, because the evidence did not exist before funding.
        case = self.case(evidence_hash=new_hash, evidence_snapshot=snapshot)
        self.assertEqual(case.terms["evidence_hash"], new_hash)

    def test_snapshot_must_match_dossier_and_open_time(self):
        late = snapshot_evidence(self.coord, self.p, self.terms, 1031)
        with self.assertRaises(JuryError):
            self.case(evidence_snapshot=late)
        tampered = copy.deepcopy(self.snapshot)
        tampered["sig"] = "00" * 64
        with self.assertRaises(JuryError):
            self.case(evidence_snapshot=tampered)

    def test_dual_key_possession_and_incomplete_links(self):
        captured = {}
        def callback(p, panel, sign_link):
            captured["sign_link"] = sign_link
            links = []
            for juror in panel["selected"]:
                chain = PrivateKey()
                chain_pub = chain.public_key.format().hex()
                event = sign_link(juror, chain_pub)
                links.append({"event": event, "onchain_pub": chain_pub,
                              "ecdsa_sig_hex": chain.sign(bytes.fromhex(event["id"]), hasher=None).hex()})
            captured["links"] = links
            captured["p"] = p
            captured["panel"] = panel
            self.assertTrue(verify_key_links(p, panel, links))
            self.assertRaises(JuryError, verify_key_links, p, panel, links[:-1])
            broken = copy.deepcopy(links)
            broken[1]["ecdsa_sig_hex"] = links[0]["ecdsa_sig_hex"]
            self.assertRaises(JuryError, verify_key_links, p, panel, broken)
        report = demo("seller", link_callback=callback)
        self.assertTrue(verify_key_links(report["policy"], report["panel"], captured["links"]))
        # Retained callback cannot authorize another link after the ceremony.
        self.assertRaises(JuryError, captured["sign_link"], report["panel"]["selected"][0],
                          PrivateKey().public_key.format().hex())
        self.assertRaises(JuryError, demo, "seller", link_callback=lambda *args: None)

    def test_verify_seller_result_and_minority_remuneration(self):
        result = verify_report(self.good_report)
        self.assertEqual(result["verdict"], "seller_100")
        self.assertEqual(result["vote_counts"], {"seller_100": 5, "buyer_100": 2, "seller_70": 0})
        self.assertEqual(result["total_compensation_sat_modelled"], 70_000)
        self.assertTrue(all(v == 10_000 for v in result["compensation_sat_modelled"].values()))
        self.assertFalse(result["funds_moved"])
        self.assertFalse(result["lightning_paid"])

    def test_large_case_7_of_10(self):
        result = verify_report(self.large_report)
        self.assertEqual(result["verdict"], "buyer_100")
        self.assertEqual(result["vote_counts"]["buyer_100"], 7)
        self.assertEqual(result["total_compensation_sat_modelled"], 100_000)

    def test_partial_rounding_conserves_integer_sats(self):
        amounts = outcome_amounts(50_000_003)
        for allocation in amounts.values():
            self.assertEqual(allocation["buyer_sat"] + allocation["seller_sat"], 50_000_003)
        self.assertEqual(amounts["seller_70"], {"seller_sat": 35_000_002, "buyer_sat": 15_000_001})
        self.assertEqual(verify_report(demo("partial"))["verdict"], "seller_70")

    def test_no_quorum_no_automatic_payment_or_absence_slash(self):
        for scenario in ("no-quorum", "split"):
            with self.subTest(scenario=scenario):
                result = verify_report(demo(scenario))
                self.assertEqual(result["status"], "NO_QUORUM_TIMEOUT")
                self.assertIsNone(result["settlement_modelled"])
                self.assertEqual(result["slashed_sat"], 0)
                self.assertTrue(all(v == 20_000 for v in result["bond_returns_sat_modelled"].values()))
        self.assertEqual(verify_report(demo("no-quorum"))["total_compensation_sat_modelled"], 40_000)

    def test_duplicate_vote_never_increases_count(self):
        c = self.case()
        vote = self.vote(0)
        self.assertEqual(c.submit(vote, 1041), "ACCEPTED")
        self.assertEqual(c.submit(vote, 1041), "REPLAY_OR_DUPLICATE_IGNORED")
        self.assertEqual(c.result(1060)["vote_counts"]["seller_100"], 1)

    def test_same_choice_signed_twice_is_not_equivocation(self):
        c = self.case()
        c.submit(self.vote(0, time=1040), 1041)
        self.assertEqual(c.submit(self.vote(0, time=1042), 1043), "REPLAY_OR_DUPLICATE_IGNORED")
        self.assertFalse(c.result(1060)["equivocation_proofs"])

    def test_equivocation_signed_proof_excludes_both_votes(self):
        result = verify_report(demo("equivocation"))
        self.assertEqual(result["status"], "NO_QUORUM_TIMEOUT")
        self.assertEqual(result["vote_counts"]["seller_100"], 4)
        self.assertEqual(len(result["equivocation_proofs"]), 1)
        self.assertEqual(result["total_compensation_sat_modelled"], 60_000)
        self.assertEqual(result["slashed_sat"], 0)

    def test_tampered_signature_and_payload_rejected(self):
        c = self.case()
        vote = self.vote(0)
        tampered = copy.deepcopy(vote)
        tampered["sig"] = "00" * 64
        with self.assertRaises(JuryError):
            c.submit(tampered, 1041)
        tampered = copy.deepcopy(vote)
        tampered["content"] = tampered["content"].replace("seller_100", "buyer_100")
        with self.assertRaises(JuryError):
            c.submit(tampered, 1041)

    def test_correct_signature_wrong_case_rejected(self):
        terms = copy.deepcopy(self.terms)
        terms["evidence_hash"] = sha("unrelated private dossier")
        e = sign_vote(self.keys[self.panel["selected"][0]], terms, "seller_100", 1040)
        with self.assertRaises(JuryError):
            self.case().submit(e, 1041)

    def test_unselected_and_reserved_ineligible_to_vote(self):
        standby = self.invited[-1]
        e = sign_vote(self.keys[standby], self.terms, "seller_100", 1040)
        with self.assertRaisesRegex(JuryError, "not a selected juror"):
            self.case().submit(e, 1041)

    def test_future_backdated_and_late_vote_windows(self):
        c = self.case()
        for event, time in ((self.vote(0, time=1042), 1041), (self.vote(0, time=1029), 1041),
                            (self.vote(0), 1060)):
            with self.subTest(time=time), self.assertRaises(JuryError):
                c.submit(event, time)
        c.submit(self.vote(0), 1041)
        with self.assertRaisesRegex(JuryError, "non-monotonic receipt time"):
            c.submit(self.vote(1), 1040)

    def test_timeout_required_and_result_immutable_after_finalize(self):
        c = self.case()
        with self.assertRaises(JuryError):
            c.result(1059)
        result = c.result(1060)
        result["status"] = "FORGED"
        self.assertEqual(c.result(1061)["status"], "NO_QUORUM_TIMEOUT")
        with self.assertRaises(JuryError):
            c.submit(self.vote(0), 1041)

    def test_forged_result_or_panel_or_policy_fails_readback(self):
        for path, replacement in ((("result", "verdict"), "buyer_100"),
                                  (("terms", "quorum"), 1),
                                  (("policy", "quorum"), 1),
                                  (("panel", "seed"), "99" * 32)):
            with self.subTest(path=path):
                report = copy.deepcopy(self.good_report)
                report[path[0]][path[1]] = replacement
                with self.assertRaises(JuryError):
                    verify_report(report)
