"""Offline F2b saved-report reader regressions with invented assertions only.
These are not actual run receipts, node state or payment authorization tests.
"""
from copy import deepcopy
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

import native2 as base
from native_fault_readback_b import PAYMENT
from readback_fault_b import verify as historical_verify
from readback_fault_b_strict import verify as strict_verify


def fixture(complete=False):
    """Invent a settled-history report; pending transport is STOP by default."""
    journal = {
        "state": "CONFIRMED_BY_DUAL_READBACK" if complete else "ATTEMPT_RESERVED",
        "amount_sat": PAYMENT, "payment_hash_fingerprint": "7" * 64,
        "sender": "actor01", "receiver": "actor02",
    }
    history = {
        "sender_state": "SUCCEEDED", "receiver_state": "SETTLED",
        "sender_record_amount_sat": PAYMENT, "receiver_record_paid_sat": PAYMENT,
        "sender_record_fee_msat": 1010, "sender_complete_and_incomplete_record_count": 1,
        "other_complete_and_incomplete_record_count": 0, "matching_dual_history": True,
        "payment_hash_fingerprint": journal["payment_hash_fingerprint"], "retry_authority": False,
    }
    before = {name: {"local_sat": 50000, "remote_sat": 49000,
                     "local_reserve_sat": 1000, "remote_reserve_sat": 1000}
              for name in base.ACTORS}

    def channel(actor, ready):
        debit = PAYMENT + 2 if actor == "actor01" else -PAYMENT
        return {"actor": actor, "actor_active": ready, "router_active": ready,
                "actor_pending_htlcs": 0, "router_pending_htlcs": 0,
                "actor_unsettled_sat": 0, "router_unsettled_sat": 0,
                "actor_local_sat": 50000 - debit, "actor_remote_sat": 49000 + debit,
                "router_local_sat": 49000 + debit, "router_remote_sat": 50000 - debit,
                "reciprocal_balances": True}

    channels = {"same_chain_and_funding": True, "channel_gate_ready": complete,
                "sender_debit_sat": PAYMENT + 2, "receiver_credit_sat": PAYMENT,
                "readings": [channel(actor, complete) for actor in base.ACTORS]}
    report = {
        "schema": "satsisfactory-native-f2b-history-first-v1", "network": "regtest",
        "real_funds": False, "public_p2p": False, "core_version": "/Satoshi:32.1.0/",
        "lnd_versions": ["0.21.8-beta commit=v0.21.8-beta"],
        "upstream_archive_sha256": {**base.ARCHIVE_PINS, "verified_binary_sha256":
                                     {p.name: h for p, h in base.BINARY_PINS.items()}},
        "all_child_processes_stopped": True, "native_loopback_verified": True,
        "retry_authority": False, "automatic_retry": False, "production_ready": False,
        "application_response_discarded": True, "payment_rpc_attempts_reserved": 1,
        "payments": [journal], "distinct_node_count": 3, "channel_capacity_total_sat": 200000,
        "node_identity_fingerprints": {name: str(i + 1) * 64 for i, name in enumerate(base.NODES)},
        "funding_proofs": [{"actor": name, "funding_point_fingerprint": str(i + 4) * 64,
                            "confirmations": 10, "capacity_sat": base.CAPACITY}
                           for i, name in enumerate(base.ACTORS)],
        "restart_cycles": [{"node": "actor01", "graceful_exit": True,
                             "old_rpc_unreachable": True, "retry_authority": False}],
        "observations": [dict(history, phase=phase) for phase in ("before_channel_gate", "after_channel_gate")],
        "history_unchanged": True, "history_match": True, "channel_samples": 2,
        "early_channels": deepcopy(channels), "last_channels": deepcopy(channels),
        "before_channels": before,
        "status": "PASS_REGTEST_F2B_DUAL_BALANCE" if complete else "STOP_F2B_NO_RETRY",
        "stage": "complete" if complete else "finished_observation_no_retry",
        "payment_outcome": "MATCHING_DUAL_HISTORY_AND_BALANCE" if complete else "MATCHING_DUAL_HISTORY_TRANSPORT_PENDING",
        "completed_payment_confirmation": complete, "transport_ready": complete,
    }
    if complete:
        report.update(payments_verified=1, distinct_payment_hashes=1)
    return report


class SavedReportTests(unittest.TestCase):
    def both(self, report):
        a, b = historical_verify(report), strict_verify(report)
        self.assertTrue(b.pop("strict_recorded_schema_gate"))
        self.assertFalse(b.pop("external_authenticity_proven"))
        self.assertEqual(a, b)
        self.assertFalse(a["retry_authority"])
        self.assertFalse(a["live_daemons_queried"])
        return a

    def reject_both(self, report):
        for verify in (historical_verify, strict_verify):
            with self.subTest(reader=verify.__module__):
                with self.assertRaises((ValueError, KeyError, TypeError, IndexError)):
                    verify(report)

    def test_valid_stop_is_not_pass(self):
        result = self.both(fixture())
        self.assertEqual(result["status"], "RECORDED_F2B_STOP_NO_RETRY")
        self.assertTrue(result["matching_dual_history"])
        self.assertFalse(result["transport_ready"])
        self.assertFalse(result["completed_payment_confirmation"])

    def test_complete_is_recorded_only(self):
        result = self.both(fixture(complete=True))
        self.assertEqual(result["status"], "RECORDED_F2B_COMPLETE")
        self.assertTrue(result["completed_payment_confirmation"])

    def test_unavailable_sender_history_remains_stop(self):
        report = fixture()
        for row in report["observations"]:
            row.update(sender_state="NO_RECORD", receiver_state="OPEN", sender_record_amount_sat=None,
                       sender_record_fee_msat=None, receiver_record_paid_sat=0,
                       sender_complete_and_incomplete_record_count=0, matching_dual_history=False)
        report.update(history_match=False, payment_outcome="HISTORY_NOT_CONFIRMED")
        result = self.both(report)
        self.assertEqual(result["payment_outcome"], "HISTORY_NOT_CONFIRMED")
        self.assertFalse(result["completed_payment_confirmation"])

    def test_incomplete_history_array(self):
        report = fixture()
        report["observations"].pop()
        self.reject_both(report)

    def test_missing_channel_observation(self):
        report = fixture()
        del report["last_channels"]
        self.reject_both(report)

    def test_unresolved_mislabeled_pass(self):
        report = fixture()
        report["status"] = "PASS_REGTEST_F2B_DUAL_BALANCE"
        self.reject_both(report)

    def test_unresolved_confirmation_count(self):
        report = fixture()
        report["payments_verified"] = 1
        self.reject_both(report)

    def test_unresolved_confirmation_flag(self):
        report = fixture()
        report["completed_payment_confirmation"] = True
        self.reject_both(report)

    def test_wrong_reserved_attempt_count(self):
        report = fixture()
        report["payment_rpc_attempts_reserved"] = 2
        self.reject_both(report)

    def test_wrong_history_count(self):
        report = fixture()
        report["observations"][1]["sender_complete_and_incomplete_record_count"] = 2
        self.reject_both(report)

    def test_history_status_flag_inconsistent(self):
        report = fixture()
        report["observations"][1]["matching_dual_history"] = False
        self.reject_both(report)

    def test_wrong_sender_balance_delta(self):
        report = fixture()
        report["last_channels"]["sender_debit_sat"] += 1
        self.reject_both(report)

    def test_wrong_receiver_balance_delta(self):
        report = fixture()
        report["last_channels"]["receiver_credit_sat"] -= 1
        self.reject_both(report)

    def test_wrong_gate_flag(self):
        report = fixture()
        report["last_channels"]["channel_gate_ready"] = True
        self.reject_both(report)

    def test_missing_cleanup(self):
        report = fixture()
        report["all_child_processes_stopped"] = False
        self.reject_both(report)

    def test_strict_missing_funding_field(self):
        report = fixture()
        del report["funding_proofs"][0]["confirmations"]
        with self.assertRaises(ValueError):
            strict_verify(report)

    def test_strict_count_requires_integer(self):
        report = fixture()
        report["payment_rpc_attempts_reserved"] = True
        with self.assertRaises(ValueError):
            strict_verify(report)

    def test_strict_no_record_requires_absence(self):
        report = fixture()
        report["observations"][1]["sender_record_amount_sat"] = None
        with self.assertRaises(ValueError):
            strict_verify(report)

    def test_strict_identity_report_requires_roster(self):
        report = fixture()
        del report["node_identity_fingerprints"]["router"]
        with self.assertRaises(ValueError):
            strict_verify(report)

    def test_cli_complete_stop_and_truncated(self):
        directory = Path(__file__).resolve().parent
        scripts = ("readback_fault_b.py", "readback_fault_b_strict.py")
        with tempfile.TemporaryDirectory(prefix="f2b-recorded-only-") as temp:
            stopped, complete, truncated = (Path(temp) / p for p in ("stop.json", "complete.json", "truncated.json"))
            stopped.write_text(json.dumps(fixture()), encoding="utf-8")
            complete.write_text(json.dumps(fixture(complete=True)), encoding="utf-8")
            original = stopped.read_bytes()
            truncated.write_bytes(original[:len(original) // 2])
            for script in scripts:
                for path, code in ((stopped, 2), (complete, 0), (truncated, 1)):
                    with self.subTest(script=script, code=code):
                        result = subprocess.run([sys.executable, str(directory / script), str(path)],
                                                capture_output=True, check=False, timeout=10)
                        self.assertEqual(result.returncode, code)
                        if code == 1:
                            self.assertFalse(result.stdout)
                        else:
                            self.assertEqual(json.loads(result.stdout)["completed_payment_confirmation"], code == 0)
            self.assertEqual(stopped.read_bytes(), original)


    def test_strict_cli_missing_duplicate_and_oversized_file(self):
        script = Path(__file__).resolve().with_name("readback_fault_b_strict.py")
        with tempfile.TemporaryDirectory(prefix="f2b-strict-readback-") as temp:
            missing, duplicate, large = (Path(temp) / p for p in ("missing.json", "duplicate.json", "large.json"))
            duplicate.write_text('{"status":"STOP_F2B_NO_RETRY","status":"STOP_F2B_NO_RETRY"}', encoding="utf-8")
            large.write_bytes(b" " * (1024 * 1024))
            for path in (missing, duplicate, large):
                with self.subTest(path=path.name):
                    result = subprocess.run([sys.executable, str(script), str(path)],
                                            capture_output=True, check=False, timeout=10)
                    self.assertEqual(result.returncode, 1)
                    self.assertFalse(result.stdout)


if __name__ == "__main__":
    unittest.main()
