"""Offline tests of the F2b separation of history and transport readiness."""
from copy import deepcopy
import unittest

from native_fault_readback_b import PAYMENT, classify, channel_gate_ready


def channel():
    return {
        "actor_active": True, "router_active": True, "reciprocal_balances": True,
        "actor_pending_htlcs": 0, "router_pending_htlcs": 0,
        "actor_unsettled_sat": 0, "router_unsettled_sat": 0,
    }


def history():
    return {"matching_dual_history": True, "sender_record_fee_msat": 1001}


def channels():
    return {"channel_gate_ready": True, "sender_debit_sat": PAYMENT + 2, "receiver_credit_sat": PAYMENT}


class PolicyTests(unittest.TestCase):
    def test_two_ready_channels(self):
        self.assertTrue(channel_gate_ready([channel(), channel()]))

    def test_wrong_channel_count(self):
        self.assertFalse(channel_gate_ready([channel()]))

    def test_inactive_channel(self):
        r = channel()
        r["actor_active"] = False
        self.assertFalse(channel_gate_ready([r, channel()]))

    def test_pending_htlc(self):
        r = channel()
        r["router_pending_htlcs"] = 1
        self.assertFalse(channel_gate_ready([r, channel()]))

    def test_unsettled_balance(self):
        r = channel()
        r["router_unsettled_sat"] = PAYMENT
        self.assertFalse(channel_gate_ready([r, channel()]))

    def test_nonreciprocal_balance(self):
        r = channel()
        r["reciprocal_balances"] = False
        self.assertFalse(channel_gate_ready([r, channel()]))

    def test_matching_history_with_transport_pending(self):
        c = channels()
        c["channel_gate_ready"] = False
        self.assertEqual(classify(history(), c, True),
                         ("MATCHING_DUAL_HISTORY_TRANSPORT_PENDING", False))

    def test_unconfirmed_history_with_ready_transport(self):
        h = history()
        h["matching_dual_history"] = False
        self.assertEqual(classify(h, channels(), True), ("HISTORY_NOT_CONFIRMED", False))

    def test_changed_history(self):
        self.assertEqual(classify(history(), channels(), False),
                         ("HISTORY_CHANGED_REQUIRES_RECONCILIATION", False))

    def test_balance_mismatch(self):
        c = channels()
        c["receiver_credit_sat"] = PAYMENT - 1
        self.assertEqual(classify(history(), c, True), ("BALANCE_MISMATCH_REQUIRES_RECONCILIATION", False))

    def test_outside_debit_rounding(self):
        c = channels()
        c["sender_debit_sat"] = PAYMENT + 3
        self.assertEqual(classify(history(), c, True), ("BALANCE_MISMATCH_REQUIRES_RECONCILIATION", False))

    def test_match_requires_full_channel_balance(self):
        self.assertEqual(classify(history(), channels(), True), ("MATCHING_DUAL_HISTORY_AND_BALANCE", True))


if __name__ == "__main__":
    unittest.main()
