"""Offline planned-maintenance policy and saved-report verifier assertions."""
from copy import deepcopy
import unittest

import native2 as base
from native_fault_readback_c import PAYMENT, ORDER, evaluate
from readback_fault_c import PHASES, verify


def snapshot():
    history = {
        "sender_state": "SUCCEEDED", "receiver_state": "SETTLED",
        "sender_complete_and_incomplete_record_count": 1,
        "other_complete_and_incomplete_record_count": 0,
        "sender_record_amount_sat": PAYMENT, "receiver_record_paid_sat": PAYMENT,
        "sender_record_fee_msat": 1003, "payment_hash_fingerprint": "9" * 64,
        "matching_dual_history": True, "retry_authority": False,
    }
    readings = []
    for name, local, remote in (("actor01", 50000-PAYMENT-2, 50000+PAYMENT+1),
                                ("actor02", 50000+PAYMENT, 50000-PAYMENT)):
        readings.append({"actor": name, "actor_active": True, "router_active": True, "reciprocal_balances": True,
                         "actor_pending_htlcs": 0, "router_pending_htlcs": 0, "actor_unsettled_sat": 0,
                         "router_unsettled_sat": 0, "actor_local_sat": local, "actor_remote_sat": remote,
                         "router_local_sat": remote, "router_remote_sat": local})
    channels = {
        "channel_gate_ready": True, "same_chain_and_funding": True,
        "confirmed_unspent_funding_count": 2, "sender_debit_sat": PAYMENT + 2,
        "receiver_credit_sat": PAYMENT, "readings": readings,
    }
    return {"history": history, "channels": channels}


def fixture():
    keys = {name: str(i + 1) * 64 for i, name in enumerate(base.NODES)}
    funding = [{"actor": name, "funding_point_fingerprint": str(i + 4) * 64,
                "capacity_sat": base.CAPACITY, "confirmations": 10} for i, name in enumerate(base.ACTORS)]
    restarts = [{"node": name, "graceful_exit": True, "old_rpc_unreachable": True,
                 "reservation_unchanged": True, "same_complete_snapshot_after_restart": True,
                 "retry_authority": False} for name in ORDER]
    gates = [{"phase": name, "status": "STABLE_COMPLETE", "samples": 2,
              "stable_identical_snapshots": 2, "first": snapshot(), "last": snapshot()} for name in PHASES]
    return {
        "schema": "satsisfactory-native-f2c-planned-drain-v1", "status": "PASS_REGTEST_F2C_PLANNED_DRAIN",
        "stage": "complete", "network": "regtest", "public_p2p": False, "real_funds": False,
        "production_ready": False, "automatic_retry": False, "retry_authority": False,
        "all_child_processes_stopped": True, "native_loopback_verified": True,
        "application_response_discarded": True,
        "core_version": "/Satoshi:32.1.0/", "lnd_versions": ["0.21.8-beta commit=v0.21.8-beta"],
        "upstream_archive_sha256": {**base.ARCHIVE_PINS, "verified_binary_sha256":
                                     {p.name: h for p, h in base.BINARY_PINS.items()}},
        "distinct_node_count": 3, "channel_capacity_total_sat": 200000,
        "node_identity_fingerprints": keys, "funding_proofs": funding,
        "payment_rpc_attempts_reserved": 1, "payments_verified": 1, "distinct_payment_hashes": 1,
        "payments": [{"sender": "actor01", "receiver": "actor02", "amount_sat": PAYMENT,
                      "state": "CONFIRMED_BY_DUAL_READBACK", "payment_hash_fingerprint": "9" * 64}],
        "history_match": True, "transport_ready": True, "completed_payment_confirmation": True,
        "all_planned_restarts_completed": True, "payment_outcome": "MATCHING_DUAL_HISTORY_AND_BALANCE_AFTER_PLANNED_RESTARTS",
        "restart_cycles": restarts, "stable_snapshots_required": 2, "stable_gate_results": gates,
        "before_channels": {name: {"local_sat": 50000} for name in base.ACTORS},
    }


class PolicyTests(unittest.TestCase):
    def test_complete(self):
        r = snapshot()
        self.assertEqual(evaluate(r["history"], r["channels"]), ("MATCHING_DUAL_HISTORY_AND_BALANCE", True))

    def test_history_change_higher_priority_than_pending_transport(self):
        old = snapshot()["history"]
        r = snapshot()
        r["history"]["sender_record_fee_msat"] = 1004
        r["channels"]["channel_gate_ready"] = False
        self.assertEqual(evaluate(r["history"], r["channels"], old),
                         ("HISTORY_CHANGED_REQUIRES_RECONCILIATION", False))

    def test_matching_history_pending(self):
        r = snapshot()
        r["channels"]["channel_gate_ready"] = False
        self.assertEqual(evaluate(r["history"], r["channels"]), ("MATCHING_DUAL_HISTORY_TRANSPORT_PENDING", False))

    def test_unconfirmed_history(self):
        r = snapshot()
        r["history"]["matching_dual_history"] = False
        self.assertEqual(evaluate(r["history"], r["channels"]), ("HISTORY_NOT_CONFIRMED", False))

    def test_amount_mismatch(self):
        r = snapshot()
        r["channels"]["receiver_credit_sat"] = PAYMENT-1
        self.assertEqual(evaluate(r["history"], r["channels"]), ("BALANCE_MISMATCH_REQUIRES_RECONCILIATION", False))


class VerifierTests(unittest.TestCase):
    def test_valid(self):
        result = verify(fixture())
        self.assertEqual(result["status"], "PASS_RECORDED_F2C_ASSERTIONS_ONLY")
        self.assertEqual(result["snapshot_samples_recorded"], 16)
        self.assertFalse(result["live_daemons_queried"])
        self.assertFalse(result["retry_authority"])

    def test_bool_attempt_count(self):
        r = fixture()
        r["payment_rpc_attempts_reserved"] = True
        with self.assertRaises(ValueError):
            verify(r)

    def test_duplicate_funding_digest(self):
        r = fixture()
        r["funding_proofs"][1]["funding_point_fingerprint"] = r["funding_proofs"][0]["funding_point_fingerprint"]
        with self.assertRaises(ValueError):
            verify(r)

    def test_wrong_funding_actor(self):
        r = fixture()
        r["funding_proofs"][1]["actor"] = "actor01"
        with self.assertRaises(ValueError):
            verify(r)

    def test_bool_confirmation(self):
        r = fixture()
        r["funding_proofs"][0]["confirmations"] = True
        with self.assertRaises(ValueError):
            verify(r)

    def test_missing_router_restart(self):
        r = fixture()
        r["restart_cycles"].pop(2)
        with self.assertRaises(ValueError):
            verify(r)

    def test_only_one_stable_sample_rejected(self):
        r = fixture()
        r["stable_gate_results"][0]["samples"] = 1
        with self.assertRaises(ValueError):
            verify(r)

    def test_two_sample_gate_must_match(self):
        r = fixture()
        first = r["stable_gate_results"][0]["first"]
        first["channels"]["readings"][0]["actor_active"] = False
        first["channels"]["channel_gate_ready"] = False
        with self.assertRaises(ValueError):
            verify(r)

    def test_unchanged_amount_but_changed_fee(self):
        r = fixture()
        gate = r["stable_gate_results"][1]
        for s in (gate["first"], gate["last"]):
            s["history"]["sender_record_fee_msat"] = 1004
        with self.assertRaises(ValueError):
            verify(r)

    def test_pending_htlc_flag_rejected(self):
        r = fixture()
        r["stable_gate_results"][0]["last"]["channels"]["readings"][0]["router_pending_htlcs"] = 1
        with self.assertRaises(ValueError):
            verify(r)

    def test_bool_zero_unsettled_rejected(self):
        r = fixture()
        r["stable_gate_results"][0]["last"]["channels"]["readings"][0]["router_unsettled_sat"] = False
        with self.assertRaises(ValueError):
            verify(r)

    def test_missing_unspent_funding_assertion(self):
        r = fixture()
        r["stable_gate_results"][0]["last"]["channels"]["confirmed_unspent_funding_count"] = 1
        with self.assertRaises(ValueError):
            verify(r)

    def test_missing_cleanup(self):
        r = fixture()
        r["all_child_processes_stopped"] = False
        with self.assertRaises(ValueError):
            verify(r)


if __name__ == "__main__":
    unittest.main()
