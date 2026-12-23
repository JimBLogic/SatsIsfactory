"""Actual subprocess tests. No Docker, network, money, external services or real identities."""
import copy
import os
import unittest
from unittest import mock

from scripts import actors_v3 as a, jury_v2 as j


class ActorTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.reports = {scenario: a.demo(scenario) for scenario in a.SCENARIOS}
        cls.large = a.demo("seller", 100_000_000)
        cls.large_absence = a.demo("vote-absence", 100_000_000)

    def test_signed_transcripts_and_process_metadata(self):
        for scenario, report in self.reports.items():
            with self.subTest(scenario=scenario):
                self.assertEqual(a.verify_report(report), report["result"])
                actors = report["actor_processes"]
                self.assertEqual(len(actors), 14)  # 12 candidates + buyer/seller
                self.assertEqual(len({x["pid"] for x in actors} | {report["coordinator_pid"]}), 15)
                self.assertEqual(len({x["pubkey"] for x in actors} | {report["policy"]["coordinator"]}), 15)
                self.assertTrue(all(set(x) == {"role", "mode", "pid", "pubkey"} for x in actors))
                self.assertFalse(report["result"]["principal_moved"])
                self.assertFalse(report["result"]["lightning_paid"])
                self.assertEqual(report["result"]["slashed_sat"], 0)

    def test_honest_actors_derive_three_outcomes(self):
        for scenario, expected in (("seller", "seller_100"), ("buyer", "buyer_100"), ("partial", "seller_70")):
            with self.subTest(scenario=scenario):
                report = self.reports[scenario]
                r = report["result"]
                self.assertEqual(r["status"], "VERDICT")
                self.assertEqual(r["verdict"], expected)
                self.assertEqual(r["evidence_rule_verdict"], expected)
                self.assertEqual(r["valid_reviews"], 7)
                self.assertEqual(r["reward_sat_modelled"], 70_000)
                jr = report["jury_report"]
                self.assertEqual(jr["result"]["vote_counts"][expected], 7)
                self.assertEqual(jr["result"]["completed_jurors"], sorted(jr["panel"]["selected"]))

    def test_large_7_of_10(self):
        r = a.verify_report(self.large)
        self.assertEqual(r["actor_count"], 18)
        self.assertEqual(r["distinct_process_ids_locally_reported"], 19)
        self.assertEqual(self.large["policy"]["quorum"], 7)
        self.assertEqual(r["selected"], 10)
        self.assertEqual(r["valid_reviews"], 10)
        self.assertEqual(r["reward_sat_modelled"], 100_000)

    def test_dissent_and_minority_remuneration(self):
        report = self.reports["dissent"]
        jr = report["jury_report"]["result"]
        self.assertGreater(jr["vote_counts"]["seller_100"], 0)
        self.assertGreater(jr["vote_counts"]["buyer_100"], 0)
        self.assertEqual(sum(jr["vote_counts"].values()), 7)
        self.assertTrue(all(v == 10_000 for v in jr["compensation_sat_modelled"].values()))

    def test_readiness_process_exit_uses_reserves(self):
        report = self.reports["no-show"]
        missing = {x["pubkey"] for x in report["actor_processes"] if x["mode"] == "no-ready"}
        panel = report["jury_report"]["panel"]
        self.assertEqual(set(panel["not_ready"]), missing)
        self.assertFalse(set(panel["selected"]) & missing)
        self.assertEqual(report["result"]["ready_responses"], 10)
        self.assertEqual(report["result"]["valid_reviews"], 7)

    def test_post_selection_process_exits_no_quorum_no_slash(self):
        for report in (self.reports["vote-absence"], self.large_absence):
            r = report["result"]
            self.assertEqual(r["status"], "NO_QUORUM_TIMEOUT")
            self.assertIsNone(r["verdict"])
            self.assertLess(r["valid_reviews"], report["policy"]["quorum"])
            self.assertEqual(r["reward_sat_modelled"], r["valid_reviews"] * 10_000)
            self.assertEqual(r["slashed_sat"], 0)
            self.assertIsNone(report["jury_report"]["result"]["settlement_modelled"])

    def test_equivocation_objective_signed_proofs(self):
        report = self.reports["equivocation"]
        r = report["result"]
        self.assertGreaterEqual(r["equivocations"], 1)
        self.assertEqual(r["valid_reviews"] + r["equivocations"], r["selected"])
        jr = report["jury_report"]["result"]
        self.assertEqual(len(jr["equivocation_proofs"]), r["equivocations"])
        self.assertEqual(r["reward_sat_modelled"], r["valid_reviews"] * 10_000)
        self.assertEqual(r["slashed_sat"], 0)

    def test_insufficient_ready_never_creates_case(self):
        report = self.reports["insufficient-ready"]
        self.assertIsNone(report["jury_report"])
        self.assertIsNone(report["evidence"])
        self.assertEqual(report["result"]["status"], "NO_FUNDS")
        self.assertEqual(report["result"]["selected"], 0)

    def test_cross_contract_transcript_and_evidence_rejected(self):
        original, other = self.reports["seller"], self.reports["buyer"]
        for field in ("jury_report", "evidence", "freeze", "offers", "policy"):
            bad = copy.deepcopy(original)
            bad[field] = copy.deepcopy(other[field])
            with self.subTest(field=field), self.assertRaises((a.ActorError, j.JuryError)):
                a.verify_report(bad)

    def test_vote_signature_tamper(self):
        bad = copy.deepcopy(self.reports["seller"])
        bad["jury_report"]["votes"][0]["event"]["sig"] = "0"*128
        with self.assertRaises(j.JuryError):
            a.verify_report(bad)

    def test_actor_metadata_collision_and_unknown_fields(self):
        bad = copy.deepcopy(self.reports["seller"])
        bad["actor_processes"][1]["pid"] = bad["actor_processes"][0]["pid"]
        with self.assertRaises(a.ActorError):
            a.verify_report(bad)
        bad = copy.deepcopy(self.reports["seller"])
        bad["actor_processes"][0]["private_key"] = "NOT-A-REAL-KEY"
        with self.assertRaises(a.ActorError):
            a.verify_report(bad)
        bad = copy.deepcopy(self.reports["seller"])
        bad["private_address"] = "SYNTHETIC UNKNOWN FIELD"
        with self.assertRaises(a.ActorError):
            a.verify_report(bad)

    def test_actor_rejects_secret_export_and_raw_signing(self):
        with a.ActorClient("juror", "honest") as actor:
            self.assertNotEqual(actor.process.pid, os.getpid())
            with self.assertRaises(a.ActorError):
                actor.ask("export_private_key", {})
        self.assertIsNotNone(actor.process.poll())
        with a.ActorClient("juror", "honest") as actor:
            with self.assertRaises(a.ActorError):
                actor.ask("sign_raw", {"data": "SYNTHETIC"})
        self.assertIsNotNone(actor.process.poll())

    def test_out_of_phase_and_wrong_policy_rejected(self):
        with a.ActorClient("juror", "honest") as actor:
            with self.assertRaises(a.ActorError):
                actor.ask("vote", {})
        with a.ActorClient("buyer", "match") as actor:
            with self.assertRaises(a.ActorError):
                actor.ask("agree", {"context": {
                    k: self.reports["seller"]["jury_report"][k] for k in
                    ("policy", "offers", "freeze", "seed", "checkins", "panel")}})

    def test_child_does_not_inherit_typical_secret_env(self):
        with mock.patch.dict(os.environ, {"GITHUB_TOKEN": "SYNTHETIC_SECRET",
                                         "BTC_RPC_PASSWORD": "SYNTHETIC_SECRET",
                                         "OPENAI_API_KEY": "SYNTHETIC_SECRET"}):
            child = a.child_environment()
            self.assertFalse({"GITHUB_TOKEN", "BTC_RPC_PASSWORD", "OPENAI_API_KEY"} & set(child))
            self.assertEqual(child["PYTHONDONTWRITEBYTECODE"], "1")

    def test_children_are_reaped_even_after_injected_fault(self):
        started = []
        real = a.ActorClient
        class Recorded(real):
            def __init__(self, *args):
                super().__init__(*args)
                started.append(self.process)
        with mock.patch.object(a, "ActorClient", Recorded):
            result = a.demo("insufficient-ready")["result"]
        self.assertEqual(result["status"], "NO_FUNDS")
        self.assertEqual(len(started), 14)
        self.assertTrue(all(p.poll() is not None for p in started))
