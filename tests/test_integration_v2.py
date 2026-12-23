"""Cross-module signed transcript tests; no BTC, LN or external APIs."""
import copy
import unittest
from scripts import integration_v2 as m

class IntegrationTests(unittest.TestCase):
    def test_six_cases_both_tiers(self):
        for size in (50_000_000,100_000_000):
            for name,(expected_state,expected_verdict) in m.CASES.items():
                with self.subTest(amount_sat=size,scenario=name):
                    r=m.demo(name,size)
                    actual=m.verify(r)
                    self.assertEqual(actual["gateway_status"],expected_state)
                    self.assertEqual(actual["observed_verdict"],expected_verdict)
                    self.assertFalse(actual["funds_moved"])
                    self.assertEqual(actual["jury_size"],7 if size<100_000_000 else 10)

    def test_cooperative_no_juror_cost(self):
        self.assertEqual(m.demo("cooperative")["result"]["jury_fee_sat_modelled"],0)

    def test_receipt_not_acceptance(self):
        v=m.demo("receipt-only")["result"]
        self.assertEqual(v["gateway_status"],"RECEIVED")
        self.assertEqual(v["onchain_settlement"],"NOT_RUN")
        self.assertIsNone(v["observed_verdict"])

    def test_controlled_artifact_hash(self):
        self.assertTrue(m.demo("seller-win")["result"]["artifact_sha256_matches"])
        self.assertFalse(m.demo("buyer-win")["result"]["artifact_sha256_matches"])

    def test_no_quorum_workers_still_compensated(self):
        result=m.demo("no-quorum")["result"]
        self.assertIsNone(result["observed_verdict"])
        self.assertEqual(result["jury_fee_sat_modelled"],40000)

    def test_canary_absent_from_all_exports(self):
        r=m.demo("partial")
        m.p.assert_no_canary(r,(m.CANARY,))
        self.assertNotEqual(r["gateway"]["intent"]["buyer"],r["evidence"]["minimized_dossier"]["buyer_alias"])

    def test_same_party_new_contract_gets_new_pseudonym(self):
        a,b=m.demo("seller-win"),m.demo("seller-win")
        self.assertNotEqual(a["gateway"]["intent"]["buyer"],b["gateway"]["intent"]["buyer"])
        self.assertNotEqual(a["evidence"]["minimized_dossier"]["case_ref"],b["evidence"]["minimized_dossier"]["case_ref"])

    def test_tampered_contract_amount(self):
        r=m.demo("seller-win");r["prefund_binding"]["amount_sat"]+=1
        with self.assertRaises((ValueError,RuntimeError)): m.verify(r)

    def test_tampered_dossier(self):
        r=m.demo("seller-win")
        r["evidence"]["minimized_dossier"]["evidence"][0]["commitment"]="0"*64
        with self.assertRaises((ValueError,RuntimeError)): m.verify(r)

    def test_tampered_signature(self):
        r=m.demo("seller-win");r["binding_signatures"][0]["sig"]="0"*128
        with self.assertRaises((ValueError,RuntimeError)): m.verify(r)

    def test_other_case_jury(self):
        a,b=m.demo("seller-win"),m.demo("seller-win");a["jury_report"]=b["jury_report"]
        with self.assertRaises((ValueError,RuntimeError)): m.verify(a)

    def test_unknown_private_fields_rejected(self):
        for location in ("outer","evidence","fixture","jury"):
            with self.subTest(location=location):
                r=m.demo("seller-win")
                d={"outer":r,"evidence":r["evidence"],"fixture":r["fixture_artifact"],
                   "jury":r["jury_report"]}[location]
                d["private_address"]="SYNTHETIC_UNEXPECTED_ADDRESS"
                with self.assertRaises((ValueError,RuntimeError)): m.verify(r)

    def test_foreign_escrow_same_amount_verdict_rejected(self):
        a,b=m.demo("seller-win"),m.demo("seller-win")
        a["escrow_fixture"]=b["escrow_fixture"]
        with self.assertRaises((ValueError,RuntimeError)): m.verify(a)

    def test_witness_tamper_same_txid_rejected(self):
        a=m.demo("seller-win")
        a["escrow_fixture"]["payout_raw_tx"]=a["escrow_fixture"]["payout_raw_tx"][:-2]+"ff"
        with self.assertRaises((ValueError,RuntimeError)): m.verify(a)

    def test_linked_reward_plan_same_panel_and_fee(self):
        a=m.demo("seller-win")
        self.assertTrue(a["result"]["linked_chain_juror_keys_verified"])
        self.assertEqual(a["result"]["reward_plan_recipient_count"],7)
        self.assertEqual(a["result"]["jury_fee_sat_modelled"],70000)
        self.assertEqual(a["escrow_fixture"]["linked_jury"]["fixture_transcript"],a["jury_report"])

    def test_operator_cannot_claim_verdict(self):
        a=m.demo("seller-win");a["result"]["observed_verdict"]="buyer_100"
        with self.assertRaises((ValueError,RuntimeError)): m.verify(a)

    def test_stale_operator_handoff_reject(self):
        a=m.demo("seller-win");b=m.demo("seller-win");a["operator_handoff"]=b["operator_handoff"]
        with self.assertRaises((ValueError,RuntimeError)): m.verify(a)

if __name__=="__main__":
    unittest.main()
