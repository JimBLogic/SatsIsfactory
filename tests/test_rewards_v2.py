"""Offline and mocked evidence gates; no Docker calls or real funds."""
import copy
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"scripts"))
import rewards_v2 as r

KEYS=[f"{i:064x}" for i in range(1,8)]
PAY="a"*64
FUND="b"*64

def payout_rpc():
    return {"txid":PAY,"confirmations":2,"vin":[{"txid":FUND,"vout":0,"txinwitness":["00"]}],
            "vout":[{"value":0.001,"scriptPubKey":{"hex":"0014"+"02"*20}}]}

def funding_rpc():
    return {"txid":FUND,"confirmations":5,"vout":[{"n":0,"value":0.00102,
        "scriptPubKey":{"type":"witness_v0_scripthash","hex":"0020"+"00"*32}}]}

def escrow():
    return {"schema":"cypherlab-escrow-v2","network":"regtest","status":"CONFIRMED",
            "funding_txid":FUND,"payout_txid":PAY,"funding_vout":0,
            "payout_confirmations":2,"amount_sat":100_000,"jury_size":7,
            "outcome":"seller","scenario":"seller-win","contract_hash":"fixture",
            "fee_sat":2000,"witness_script_hex":"00","escrow_script_pub_key":"0020"+"00"*32,
            "template_candidate_txids":{"seller":PAY},
            "payout_outputs":[{"sat":100000,"script_pub_key":"0014"+"02"*20}],
            "manifest":{"outcomes":{"seller":[[100000,"0014"+"02"*20]]}}}

def jury():
    return {"terms":{"amount_sat":100_000,"order":"synthetic-jury","panel":{"selected":KEYS}}}

def result():
    return {"verdict":"seller_100","status":"VERDICT","completed_jurors":KEYS,
            "compensation_sat_modelled":{k:1000 for k in KEYS}}


class RewardTests(unittest.TestCase):
    def test_plan_exact_and_independent(self):
        p=r.plan(escrow(),jury(),result(),10000)
        self.assertEqual(p["total_reward_sat"],7000)
        self.assertEqual(p["recipient_count"],7)
        self.assertIn("NOT_CRYPTOGRAPHICALLY_BOUND",p["binding"])

    def test_cooperative_no_reward(self):
        e=escrow();e["scenario"]="cooperative"
        with self.assertRaises(r.RewardError): r.plan(e,jury(),result(),10000)

    def test_fixture_amount_mismatch(self):
        e=escrow();e["amount_sat"]+=1
        with self.assertRaises(r.RewardError): r.plan(e,jury(),result(),10000)

    def test_fixture_verdict_mismatch(self):
        e=escrow();e["outcome"]="buyer"
        with self.assertRaises(r.RewardError): r.plan(e,jury(),result(),10000)

    def test_budget(self):
        with self.assertRaises(r.RewardError): r.plan(escrow(),jury(),result(),6999)
        with self.assertRaises(r.RewardError): r.plan(escrow(),jury(),result(),150001)

    def test_minority_and_absent(self):
        j=result();j["completed_jurors"]=KEYS[:5];j["compensation_sat_modelled"]={k:1000 if k in KEYS[:5] else 0 for k in KEYS}
        p=r.plan(escrow(),jury(),j,5000)
        self.assertEqual(p["recipient_count"],5)
        self.assertEqual(p["total_reward_sat"],5000)
        j["compensation_sat_modelled"][KEYS[-1]]=1
        with self.assertRaises(r.RewardError): r.plan(escrow(),jury(),j,5001)

    def test_duplicate_juror(self):
        j=result();j["completed_jurors"]=KEYS+[KEYS[0]]
        with self.assertRaises(r.RewardError): r.plan(escrow(),jury(),j,10000)

    def test_no_quorum_recovery_pays_participants(self):
        e=escrow();e.update(outcome="recovery",scenario="no-quorum")
        j=result();j.update(verdict=None,status="NO_QUORUM_TIMEOUT")
        j["completed_jurors"]=KEYS[:3];j["compensation_sat_modelled"]={k:1000 if k in KEYS[:3] else 0 for k in KEYS}
        self.assertEqual(r.plan(e,jury(),j,3000)["total_reward_sat"],3000)

    def test_non_regtest_fails_before_rpc(self):
        e=escrow();e["network"]="mainnet"
        with patch.object(r.lab,"btc",side_effect=AssertionError("RPC must not run")):
            with self.assertRaises(r.RewardError): r.verify_settlement(e)

    def test_checked_spend(self):
        with patch.object(r.lab,"btc",side_effect=[json.dumps(payout_rpc()),json.dumps(funding_rpc())]):
            self.assertEqual(r.verify_settlement(escrow())["payout_txid"],PAY)

    def test_missing_prevout(self):
        p=payout_rpc();p["vin"][0]["vout"]=1
        with patch.object(r.lab,"btc",return_value=json.dumps(p)):
            with self.assertRaises(r.RewardError): r.verify_settlement(escrow())

    def test_unconfirmed_payout(self):
        p=payout_rpc();p["confirmations"]=0
        with patch.object(r.lab,"btc",return_value=json.dumps(p)):
            with self.assertRaises(r.RewardError): r.verify_settlement(escrow())

    def test_unrelated_funding_script(self):
        f=funding_rpc();f["vout"][0]["scriptPubKey"]["hex"]="0020"+"ff"*32
        with patch.object(r.lab,"btc",side_effect=[json.dumps(payout_rpc()),json.dumps(f)]):
            with self.assertRaises(r.RewardError): r.verify_settlement(escrow())

    def test_changed_payout_amount(self):
        p=payout_rpc();p["vout"][0]["value"]=0.0009
        with patch.object(r.lab,"btc",side_effect=[json.dumps(p),json.dumps(funding_rpc())]):
            with self.assertRaises(r.RewardError): r.verify_settlement(escrow())

    def test_unknown_scenario_and_network_rejected(self):
        for updates in ({"scenario":"unknown"},{"network":"mainnet"},{"status":"NOT_CONFIRMED"}):
            e=escrow();e.update(updates)
            with self.assertRaises(r.RewardError): r.plan(e,jury(),result(),10000)

    def test_independent_fixture_cannot_authorize_payment(self):
        with self.assertRaises(r.RewardError): r.load_linked_jury(escrow(),jury(),False,lambda e:None)
        self.assertEqual(r.load_linked_jury(escrow(),jury(),True,lambda e:None),(jury(),False))
        p=r.plan(escrow(),jury(),result(),10000)
        with patch.object(r,"local_docker_guard",side_effect=AssertionError("must fail before Docker")):
            with self.assertRaises(r.RewardError): r.pay_regtest(escrow(),p,None,{})

    def test_linked_report_rejects_replaced_jury(self):
        e=escrow();e["linked_jury"]={"fixture_transcript":jury()}
        verify=lambda e:{"synthetic_jury_links":"PASS"}
        self.assertEqual(r.load_linked_jury(e,None,False,verify),(jury(),True))
        other=copy.deepcopy(jury());other["terms"]["order"]="other-contract"
        with self.assertRaises(r.RewardError): r.load_linked_jury(e,other,False,verify)

    def test_invoice_for_regtest_only(self):
        d={"destination":"receiver","num_satoshis":"1000","payment_hash":PAY}
        self.assertEqual(r.check_invoice("lnbcrt101",d,"receiver",1000),PAY)
        for invoice,receiver,amount in [("lnbc10","receiver",1000),("lnbcrt10","other",1000),("lnbcrt10","receiver",999)]:
            with self.assertRaises(r.RewardError): r.check_invoice(invoice,d,receiver,amount)

    def test_journal_no_duplicate_even_on_failed_run(self):
        with tempfile.TemporaryDirectory() as t:
            path=Path(t)
            p=r.reserve_once(path,PAY)
            self.assertTrue(p.is_dir())
            with self.assertRaises(r.RewardError): r.reserve_once(path,PAY)

    def test_remote_docker_refused(self):
        with patch.dict(r.os.environ,{"DOCKER_HOST":"tcp://example.invalid:2375"}):
            with patch.object(r.lab,"run",side_effect=AssertionError("should not run")):
                with self.assertRaises(r.RewardError): r.local_docker_guard()

    def test_successful_payment_requires_both_sides_and_two_hop(self):
        keys={"router":"router","seller":"seller"}
        payment={"payment_hash":PAY,"status":"SUCCEEDED","value_sat":"1000","fee_sat":"1","fee_msat":"1010","htlcs":[
            {"status":"SUCCEEDED","route":{"hops":[{"pub_key":"router"},{"pub_key":"seller"}]}}]}
        with patch.object(r.lab,"lnj",side_effect=[{"state":"SETTLED","amt_paid_sat":"1000"},{"payments":[payment]}]):
            proof=r.verify_payment(PAY,1000,keys)
            self.assertEqual(proof["payment_hash"],PAY)
            self.assertEqual(proof["fee_msat"],"1010")
        with patch.object(r.lab,"lnj",return_value={"state":"OPEN","amt_paid_sat":"0"}):
            with self.assertRaises(r.RewardError): r.verify_payment(PAY,1000,keys)
        for exact, rounded in ((None,"1"),("100001","100"),("1010","2"),("999","1")):
            altered=copy.deepcopy(payment)
            altered.update(fee_msat=exact,fee_sat=rounded)
            with patch.object(r.lab,"lnj",side_effect=[{"state":"SETTLED","amt_paid_sat":"1000"},{"payments":[altered]}]):
                with self.assertRaises(r.RewardError): r.verify_payment(PAY,1000,keys)
        altered=copy.deepcopy(payment);altered["htlcs"][0]["route"]["hops"]=[{"pub_key":"seller"}]
        with patch.object(r.lab,"lnj",side_effect=[{"state":"SETTLED","amt_paid_sat":"1000"},{"payments":[altered]}]):
            with self.assertRaises(r.RewardError): r.verify_payment(PAY,1000,keys)


if __name__=="__main__":
    unittest.main()
