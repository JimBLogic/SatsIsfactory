"""Offline verifier tests using synthetic recorded assertions, not a daemon."""
from copy import deepcopy
import unittest

import native2 as base
from readback_fault import ORDER, verify, verify_stop


def fixture():
    keys = {name: str(i + 1) * 64 for i, name in enumerate(base.NODES)}
    funding = [{"actor": name, "fingerprint": str(i + 4) * 64, "capacity_sat": base.CAPACITY}
               for i, name in enumerate(base.ACTORS)]
    observation = {
        "sender_state": "SUCCEEDED", "receiver_state": "SETTLED",
        "payment_hash_fingerprint": "7" * 64, "amount_sat": base.PAYMENT,
        "fee_msat": 1010, "sender_debit_sat": 10002, "recipient_credit_sat": 10000,
        "sender_payment_records": 1, "other_payment_records": 0,
        "actor_balances_sat": {ORDER[0]: 39998, ORDER[1]: 60000},
        "topology": {"height": 131, "tip_fingerprint": "8" * 64,
                     "node_fingerprints": keys, "funding": funding},
        "retry_authority": False,
    }
    cycle = {k: True for k in ("graceful_exit", "old_rpc_unreachable", "reservation_unchanged",
                                "same_topology", "readback_matches", "replay_readback_matches")}
    cycle.update(retry_authority=False, payment_rpc_attempts_reserved=1)
    return {
        "schema": "satsisfactory-native-f2-readback-v1",
        "status": "PASS_REGTEST_F2_READBACK", "stage": "complete",
        "network": "regtest", "real_funds": False, "public_p2p": False,
        "all_child_processes_stopped": True, "native_loopback_verified": True,
        "automatic_retry": False, "retry_authority": False, "production_ready": False,
        "application_response_discarded": True,
        "core_version": "/Satoshi:32.1.0/", "lnd_versions": ["0.21.8-beta commit=v0.21.8-beta"],
        "upstream_archive_sha256": {**base.ARCHIVE_PINS, "verified_binary_sha256":
                                     {p.name: h for p, h in base.BINARY_PINS.items()}},
        "distinct_node_count": 3, "channel_capacity_total_sat": 200000,
        "payment_rpc_attempts_reserved": 1, "payments_verified": 1,
        "distinct_payment_hashes": 1, "readbacks_verified": 6,
        "payments": [{"state": "CONFIRMED_BY_DUAL_READBACK", "sender": ORDER[0], "receiver": ORDER[1],
                      "amount_sat": 10000, "payment_hash_fingerprint": "7" * 64}],
        "restart_cycles": [dict(cycle, node=name) for name in ORDER],
        "observations": [dict(deepcopy(observation), after_restart=name) for name in ORDER],
        "all_restart_observations_equal": True,
        "before_channels": {name: {"local_sat": 50000} for name in ORDER[:2]},
        "node_identity_fingerprints": keys,
        "funding_proofs": [{"actor": x["actor"], "funding_point_fingerprint": x["fingerprint"],
                           "capacity_sat": x["capacity_sat"]} for x in funding],
    }


class ReadbackTests(unittest.TestCase):
    def test_valid_recorded_only(self):
        actual = verify(fixture())
        self.assertEqual(actual["status"], "PASS_RECORDED_F2_ASSERTIONS_ONLY")
        self.assertFalse(actual["live_daemons_queried"])
        self.assertFalse(actual["retry_authority"])

    def test_stopped_report(self):
        report = fixture()
        report["status"] = "STOP_NO_RETRY"
        with self.assertRaises(ValueError):
            verify(report)

    def stopped_fixture(self):
        report = fixture()
        report.update(status="STOP_NO_RETRY", stage="restart_actor01",
                      observations=[], restart_cycles=[], payments_verified=0)
        report["payments"][0]["state"] = "ATTEMPT_RESERVED"
        return report

    def test_valid_stop_classification_is_not_pass(self):
        result = verify_stop(self.stopped_fixture())
        self.assertEqual(result["status"], "RECORDED_STOP_NO_RETRY")
        self.assertFalse(result["completed_payment_confirmation"])
        self.assertFalse(result["retry_authority"])

    def test_stop_with_confirmed_payment_rejected(self):
        report = self.stopped_fixture()
        report["payments_verified"] = 1
        with self.assertRaises(ValueError):
            verify_stop(report)

    def test_stop_with_changed_reservation_rejected(self):
        report = self.stopped_fixture()
        report["payments"][0]["state"] = "RELEASED"
        with self.assertRaises(ValueError):
            verify_stop(report)

    def test_stop_without_cleanup_rejected(self):
        report = self.stopped_fixture()
        report["all_child_processes_stopped"] = False
        with self.assertRaises(ValueError):
            verify_stop(report)

    def test_duplicate_dispatch_reservation(self):
        report = fixture()
        report["payment_rpc_attempts_reserved"] = 2
        with self.assertRaises(ValueError):
            verify(report)

    def test_missing_restart(self):
        report = fixture()
        report["restart_cycles"].pop()
        with self.assertRaises(ValueError):
            verify(report)

    def test_disagreeing_observation(self):
        report = fixture()
        report["observations"][1]["topology"]["height"] += 1
        with self.assertRaises(ValueError):
            verify(report)

    def test_all_observations_consistently_wrong_amount(self):
        report = fixture()
        for row in report["observations"]:
            row["recipient_credit_sat"] = 9999
        with self.assertRaises(ValueError):
            verify(report)

    def test_all_observations_consistently_above_fee_cap(self):
        report = fixture()
        for row in report["observations"]:
            row["fee_msat"] = 100001
        with self.assertRaises(ValueError):
            verify(report)

    def test_retry_authority(self):
        report = fixture()
        report["restart_cycles"][0]["retry_authority"] = True
        with self.assertRaises(ValueError):
            verify(report)

    def test_missing_cleanup(self):
        report = fixture()
        report["all_child_processes_stopped"] = False
        with self.assertRaises(ValueError):
            verify(report)


if __name__ == "__main__":
    unittest.main()
