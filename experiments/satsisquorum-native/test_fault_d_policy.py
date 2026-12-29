"""Offline typed F2d report checks and conservative process-crash policy."""
import unittest

from native_fault_readback_d import PAYMENT, evaluate
from readback_fault_d import PHASES, verify
from test_fault_c_policy import fixture as planned_fixture


def fixture():
    # Entirely synthetic, not a copied daemon report.
    r = planned_fixture()
    r.update(schema="satsisfactory-native-f2d-quiescent-crash-v1",
             status="PASS_REGTEST_F2D_QUIESCENT_PROCESS_CRASH",
             payment_outcome="MATCHING_DUAL_HISTORY_AND_BALANCE_AFTER_QUIESCENT_PROCESS_CRASH",
             actual_inflight_failure_tested=False, physical_power_loss_tested=False,
             owned_sender_crash_reconciled=True)
    r.pop("all_planned_restarts_completed")
    r["payments"][0]["amount_sat"] = PAYMENT
    r["restart_cycles"] = [{"node": "actor01", "termination_signal": "SIGKILL",
                           "expected_signal_exit_observed": True,
                           "graceful_exit": False, "old_rpc_unreachable": True,
                           "reservation_unchanged": True, "retry_authority": False,
                           "same_complete_snapshot_after_restart": True}]
    r["stable_gate_results"] = r["stable_gate_results"][:2]
    for phase, gate in zip(PHASES, r["stable_gate_results"]):
        gate["phase"] = phase
        for sample in (gate["first"], gate["last"]):
            sample["history"].update(sender_record_amount_sat=PAYMENT, receiver_record_paid_sat=PAYMENT,
                                     sender_record_fee_msat=1004)
            sample["channels"].update(sender_debit_sat=PAYMENT+2, receiver_credit_sat=PAYMENT)
            a, b = sample["channels"]["readings"]
            a.update(actor_local_sat=50000-PAYMENT-2, router_remote_sat=50000-PAYMENT-2,
                     actor_remote_sat=50000+PAYMENT+1, router_local_sat=50000+PAYMENT+1)
            b.update(actor_local_sat=50000+PAYMENT, router_remote_sat=50000+PAYMENT,
                     actor_remote_sat=50000-PAYMENT, router_local_sat=50000-PAYMENT)
    return r


class CrashTests(unittest.TestCase):
    def test_valid(self):
        actual = verify(fixture())
        self.assertEqual(actual["status"], "PASS_RECORDED_F2D_ASSERTIONS_ONLY")
        self.assertFalse(actual["live_daemons_queried"])
        self.assertFalse(actual["retry_authority"])

    def test_graceful_exit_not_crash(self):
        r = fixture()
        r["restart_cycles"][0]["graceful_exit"] = True
        with self.assertRaises(ValueError):
            verify(r)

    def test_wrong_signal(self):
        r = fixture()
        r["restart_cycles"][0]["termination_signal"] = "SIGTERM"
        with self.assertRaises(ValueError):
            verify(r)

    def test_missing_signal_exit_evidence(self):
        r = fixture()
        r["restart_cycles"][0]["expected_signal_exit_observed"] = False
        with self.assertRaises(ValueError):
            verify(r)

    def test_no_inflight_claim(self):
        r = fixture()
        r["actual_inflight_failure_tested"] = True
        with self.assertRaises(ValueError):
            verify(r)

    def test_no_power_loss_claim(self):
        r = fixture()
        r["physical_power_loss_tested"] = True
        with self.assertRaises(ValueError):
            verify(r)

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

    def test_nonquiescent_snapshot(self):
        r = fixture()
        s = r["stable_gate_results"][0]["last"]
        s["channels"]["readings"][0]["router_pending_htlcs"] = 1
        with self.assertRaises(ValueError):
            verify(r)

    def test_changed_history_higher_priority_than_pending_transport(self):
        r = fixture()
        old = r["stable_gate_results"][0]["last"]["history"]
        later = r["stable_gate_results"][1]["last"]
        later["history"]["sender_record_fee_msat"] = 1005
        later["channels"]["channel_gate_ready"] = False
        self.assertEqual(evaluate(later["history"], later["channels"], old),
                         ("HISTORY_CHANGED_REQUIRES_RECONCILIATION", False))

    def test_actor_delta_mismatch_rejected(self):
        r = fixture()
        r["stable_gate_results"][0]["last"]["channels"]["sender_debit_sat"] += 1
        with self.assertRaises(ValueError):
            verify(r)

    def test_missing_cleanup_rejected(self):
        r = fixture()
        r["all_child_processes_stopped"] = False
        with self.assertRaises(ValueError):
            verify(r)


if __name__ == "__main__":
    unittest.main()
