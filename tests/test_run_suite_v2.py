from __future__ import annotations

import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import sys

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
import run_suite_v2 as runner


def proof_fixture():
    return {
        "network": "regtest", "result": "SETTLED_TWO_HOP",
        "payment_hash": "a" * 64, "amount_sat": 10_000, "sender_fee_sat": "2",
        "routes": [["02" + "b" * 64, "03" + "c" * 64]],
        "funding_proofs": [{"funding_txid": c * 64, "confirmations": 6,
                            "capacity_sat": "200000"} for c in ("d", "e")],
        "bitcoin_version": "/Satoshi:32.1.0/",
        "password": "do-not-export", "raw": {"nsec": "nsec1secret"},
    }


class RunnerTests(unittest.TestCase):
    def test_strict_source_name(self):
        for name in ("../../test_a.py", "integration_test.py", "test_.py",
                     "test_a.py.exe", "test_a-b.py"):
            self.assertIsNone(runner.OFFLINE_TEST.fullmatch(name))
        self.assertIsNotNone(runner.OFFLINE_TEST.fullmatch("test_jury_v2.py"))

    def test_sensitive_id_never_serialized(self):
        for value in ("nsec1supersecrets", "token=abc", "someone@example.invalid", "x/y"):
            self.assertNotEqual(runner.safe_id(value), value)

    def test_regtest_payment_evidence_allowlist(self):
        obj = proof_fixture()
        proof = runner.payment_evidence("untrusted line\n" + json.dumps(obj, indent=2))
        self.assertEqual(proof["amount_sat"], 10_000)
        self.assertEqual(proof["sender_fee_sat"], 2)
        self.assertEqual(len(proof["funding_proofs"]), 2)
        self.assertNotIn("do-not-export", json.dumps(proof))
        self.assertNotIn("nsec", json.dumps(proof))

    def test_reject_mainnet_proof(self):
        obj = proof_fixture()
        obj["network"] = "mainnet"
        self.assertIsNone(runner.payment_evidence(json.dumps(obj)))

    def test_reject_wrong_amount(self):
        obj = proof_fixture()
        obj["amount_sat"] = True
        self.assertIsNone(runner.payment_evidence(json.dumps(obj)))

    def test_reject_missing_confirmation_or_route(self):
        for field in ("routes", "funding_proofs"):
            obj = proof_fixture()
            obj[field] = []
            self.assertIsNone(runner.payment_evidence(json.dumps(obj)))

    def test_reject_payment_missing_fee(self):
        obj = proof_fixture()
        obj.pop("sender_fee_sat")
        self.assertIsNone(runner.payment_evidence(json.dumps(obj)))

    def test_local_docker_endpoints(self):
        for host in ("unix:///var/run/docker.sock", "npipe:////./pipe/docker_engine"):
            self.assertTrue(runner.local_docker_host(host))
        for host in ("ssh://root@remote", "tcp://localhost:2375", "", None):
            self.assertFalse(runner.local_docker_host(host))

    def test_without_regtest_no_docker(self):
        with patch.object(runner, "command", side_effect=AssertionError("must not execute")):
            records = runner.regtest_suite(False)
        self.assertEqual(len(records), 4)
        self.assertTrue(all(r["status"] == "NOT TESTED" for r in records))

    def test_preflight_failure_blocks_chain_commands(self):
        with patch.object(runner, "docker_preflight", return_value=("FAIL", "guard denied")), \
             patch.object(runner, "command", side_effect=AssertionError("must not execute")):
            records = runner.regtest_suite(True)
        self.assertEqual([x["status"] for x in records],
                         ["FAIL", "NOT TESTED", "NOT TESTED", "NOT TESTED"])

    def test_successful_command_without_payment_evidence_fails(self):
        ok = {"returncode": 0, "execution": "completed", "elapsed_seconds": 0,
              "stdout": "", "stderr": ""}
        with patch.object(runner, "docker_preflight", return_value=("PASS", "synthetic preflight")), \
             patch.object(runner, "command", return_value=ok) as command:
            records = runner.regtest_suite(True)
        self.assertEqual(command.call_count, 3)
        self.assertEqual(records[-1]["status"], "FAIL")

    def test_structured_outcomes_no_raw_exception(self):
        class Fixture(unittest.TestCase):
            def test_ok(self):
                self.assertTrue(True)
            def test_fail(self):
                self.fail("PRIVATE-SYNTHETIC-CANARY")
            def test_skip(self):
                self.skipTest("SENSITIVE-SKIP-DETAIL")
            def test_sub(self):
                with self.subTest(secret="secret-subtest"):
                    self.fail("secret-value")
        result = runner.RecordingResult()
        unittest.defaultTestLoader.loadTestsFromTestCase(Fixture).run(result)
        self.assertEqual(runner.summary_counts(result.records),
                         {"PASS": 1, "FAIL": 2, "SKIP": 1, "NOT TESTED": 0})
        encoded = json.dumps(result.records)
        for marker in ("PRIVATE-SYNTHETIC-CANARY", "SENSITIVE-SKIP-DETAIL",
                       "secret-subtest", "secret-value"):
            self.assertNotIn(marker, encoded)


    def test_numeric_model_does_not_export_arbitrary_strings(self):
        self.assertEqual(runner.numeric_model_data({"ratio": {"exact": "1/2", "decimal": "0.5"}}),
                         {"ratio": {"exact": "1/2", "decimal": "0.5"}})
        with self.assertRaises(ValueError):
            runner.numeric_model_data({"description": "free text might contain PII"})
        with self.assertRaises(ValueError):
            runner.numeric_model_data({"private_key": "12345"})
        self.assertIsNone(runner.economics_evidence({"label": "not a synthetic model"}))

    def test_synthetic_fixture_option_is_exact_and_no_raw(self):
        obj = {"synthetic_only": True, "checks": dict.fromkeys(runner.PRIVACY_CHECKS, True),
               "juror_view": {"alias": "opaque"},
               "public_view": {"case_count": "suppressed_under_5", "audience": "public"}}
        proof = runner.privacy_evidence(obj)
        self.assertTrue(proof["all_checks_pass"])
        self.assertNotIn("CYLAB-CANARY", json.dumps(proof))
        obj["local_synthetic_fixture_only"] = dict(runner.SYNTHETIC_PRIVACY)
        shown = runner.privacy_evidence(obj, True)
        self.assertTrue(shown["all_checks_pass"])
        self.assertIn("CYLAB-CANARY-ALICE-TEST", json.dumps(shown))
        obj["juror_view"]["bad"] = runner.SYNTHETIC_PRIVACY["email"]
        self.assertFalse(runner.privacy_evidence(obj)["all_checks_pass"])

    def test_escrow_confirmed_requires_checks_and_expected_amounts(self):
        checks = {k: {"allowed": False, "expected": False, "result": "PASS"}
                  for k in runner.ESCROW_NEGATIVE_CHECKS}
        for k in (*runner.ESCROW_POSITIVE_CHECKS, "recovery_after_delay"):
            checks[k] = {"allowed": True, "expected": True, "result": "PASS"}
        script_a, script_b = "0014" + "aa" * 20, "0014" + "bb" * 20
        obj = {
            "schema": "cypherlab-escrow-v2", "network": "regtest", "status": "CONFIRMED",
            "scenario": "no-quorum", "outcome": "recovery", "jury_size": 7, "quorum": 5,
            "funding_utxo_spent": True, "amount_sat": 100_000, "fee_sat": 2000,
            "funded_sat": 102_000, "payout_confirmations": 1, "funding_vout": 0,
            "contract_hash": "a" * 64, "funding_txid": "b" * 64, "payout_txid": "c" * 64,
            "checks": checks, "payout_outputs": [{"sat": 50_000, "script_pub_key": script_a},
                                                   {"sat": 50_000, "script_pub_key": script_b}],
            "manifest": {"outcomes": {"recovery": [[50_000, script_a], [50_000, script_b]]}},
            "private": "do-not-export",
        }
        proof = runner.escrow_evidence(obj, 7, "no-quorum", 100_000, "recovery")
        self.assertIsNotNone(proof)
        self.assertNotIn("do-not-export", json.dumps(proof))
        obj["checks"]["recovery_before_delay"]["allowed"] = True
        self.assertIsNone(runner.escrow_evidence(obj, 7, "no-quorum", 100_000, "recovery"))

    def test_no_escrow_opt_in_or_failed_baseline_no_commands(self):
        with patch.object(runner, "command", side_effect=AssertionError("must not execute")):
            for enabled, baseline in ((False, True), (True, False)):
                records = runner.escrow_suite(enabled, "fake-run", baseline)
                self.assertEqual(len(records), 9)
                self.assertTrue(all(r["status"] == "NOT TESTED" for r in records))


    def test_progress_reports_state_and_counts_not_arbitrary_details(self):
        import io
        from contextlib import redirect_stderr
        stream = io.StringIO()
        with redirect_stderr(stream):
            runner.progress("escrow.7.seller-win", "START")
            runner.progress("escrow.7.seller-win", "COMPLETE", elapsed=1.5,
                            counts={"PASS": 1, "secret": "not exported"})
            runner.progress("private/secret/path", "FAIL")
        output = stream.getvalue()
        self.assertIn("escrow.7.seller-win: START", output)
        self.assertIn("1.50s | PASS=1", output)
        self.assertNotIn("not exported", output)
        self.assertNotIn("private/secret/path", output)

    def test_phase_completion_is_real_and_returns_original(self):
        import io
        from contextlib import redirect_stderr
        rows = [runner.make_record("fixture", "FAIL", "expected", "observed")]
        with redirect_stderr(io.StringIO()) as stream:
            result = runner.run_phase("phase.test", lambda: rows)
        self.assertIs(result, rows)
        self.assertIn("phase.test: START", stream.getvalue())
        self.assertIn("FAIL=1", stream.getvalue())

    @staticmethod
    def provenance_fixture():
        return {"network": "regtest", "internal": True, "services": {
            service: {
                "image_id": "sha256:" + letter * 64, "expected_ref": True,
                "repo_digests": [expected.rsplit(":", 1)[0] + "@sha256:" + letter * 64,
                                 "private.registry.example/private/repo@sha256:" + "f" * 64],
                "version": "/Satoshi:32.1.0/" if service == "bitcoin" else "0.21.8-beta commit=v0.21.8-beta",
                "password": "do-not-export", "raw": "nsec1secret",
            } for (service, expected), letter in zip(runner.PROVENANCE_IMAGES.items(), "abcde")
        }}

    def test_provenance_only_expected_public_repos_and_versions(self):
        proof = runner.sanitized_docker_provenance(self.provenance_fixture())
        self.assertEqual(proof["status"], "OBSERVED")
        self.assertEqual(proof["services"]["bitcoin"]["binary_version"], "32.1.0")
        self.assertEqual(proof["services"]["buyer"]["binary_version"], "0.21.8-beta")
        serialized = json.dumps(proof)
        for marker in ("do-not-export", "nsec1secret", "private.registry"):
            self.assertNotIn(marker, serialized)

    def test_provenance_partial_not_false_verification(self):
        raw = self.provenance_fixture()
        raw["services"]["buyer"]["repo_digests"] = None
        raw["services"]["buyer"]["version"] = "0.99.0"
        proof = runner.sanitized_docker_provenance(raw)
        self.assertEqual(proof["status"], "PARTIAL")
        self.assertEqual(proof["services"]["buyer"]["local_repo_digests"], [])
        self.assertFalse(proof["services"]["buyer"]["binary_matches_requested_release"])
        raw["services"]["buyer"]["image_id"] = "secret-invalid"
        self.assertIsNone(runner.sanitized_docker_provenance(raw))

    def test_provenance_rejects_non_regtest_or_unexpected_service(self):
        raw = self.provenance_fixture()
        raw["network"] = "mainnet"
        self.assertIsNone(runner.sanitized_docker_provenance(raw))
        raw["network"] = "regtest"
        raw["services"]["extra"] = {}
        self.assertIsNone(runner.sanitized_docker_provenance(raw))

    def test_provenance_probe_failure_is_not_tested_no_raw_output(self):
        result = {"returncode": 1, "stdout": "secret-output", "stderr": "secret-error",
                  "execution": "completed", "elapsed_seconds": 0.1}
        with patch.object(runner, "command", return_value=result) as command:
            proof = runner.docker_provenance()
        self.assertEqual(command.call_count, 1)
        self.assertEqual(proof["status"], "NOT TESTED")
        self.assertNotIn("secret", json.dumps(proof))

    def test_report_per_case_and_manifest(self):
        records = [runner.make_record("fixture.ok", "PASS", "expected", "observed"),
                   runner.make_record("fixture.skip", "SKIP", "expected", "observed")]
        with tempfile.TemporaryDirectory() as tmp:
            run = runner.create_run_dir(tmp)
            other = runner.create_run_dir(tmp)
            self.assertNotEqual(run, other)
            meta = {"git": {"commit": None, "dirty": None}, "started_utc": "test",
                    "ended_utc": "test", "mode": "offline", "python": "test",
                    "os": "test"}
            summary = runner.write_report(run, meta, records)
            self.assertEqual(summary["counts"]["PASS"], 1)
            self.assertTrue((run / "summary.json").is_file())
            self.assertTrue((run / "report.md").is_file())
            self.assertEqual(len(list((run / "tests").glob("*.json"))), 2)
            for record in summary["tests"]:
                self.assertTrue((run / record["log"]).is_file())

    def test_reject_unexpected_worker_field(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "worker.json"
            record = runner.make_record("test_case", "PASS", "all test assertions hold",
                                        "all assertions passed")
            record["password"] = "synthetic-secret"
            runner.write_json(path, [record])
            self.assertEqual(runner.load_worker_records(path), [])

    def test_worker_outcome_roundtrip(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "worker.json"
            record = runner.make_record("test_case", "PASS", "all test assertions hold",
                                        "all assertions passed")
            runner.write_json(path, [record])
            self.assertEqual(runner.load_worker_records(path), [record])


if __name__ == "__main__":
    unittest.main()
