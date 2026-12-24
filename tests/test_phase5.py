import copy
import json
from pathlib import Path
import sys
import tempfile
import unittest
from unittest.mock import patch
from types import SimpleNamespace

sys.path.insert(0,str(Path(__file__).resolve().parents[1]/"scripts"))
import jury_v2 as jury
import phase5 as p
from coincurve import PrivateKey, PublicKeyXOnly


def context_and_signer():
    captured=[]
    report=jury.demo("seller",amount_sat=100000,reward_signer_sink=captured.append)
    verified=jury.verify_report(report)
    rows=[{"juror_pubkey":pk,"lnd_pubkey":PrivateKey().public_key.format().hex(),"payment_hash":format(i+1,"064x"),"amount_sat":10000} for i,pk in enumerate(sorted(verified['completed_jurors']))]
    context={"schema":"satsisfactory-reward-binding-v1","network":"OFFLINE_SYNTHETIC","session_id":"ab"*32,"funding_txid":"bc"*32,"funding_vout":0,"payout_txid":"cd"*32,"valid_from":100,"valid_until":200,"observed_at":150,"recipients":rows,"used_event_ids":[],"used_funding_outpoints":[],"used_payment_hashes":[],"used_payout_txids":[],"used_session_ids":[]}
    return context,captured[0]


class Phase5Tests(unittest.TestCase):
    def test_exact_jury_keys_authorize_actual_context(self):
        c,signer=context_and_signer();events=signer(c)
        self.assertEqual(len(events),7)
        for r,e in zip(c['recipients'],events):
            self.assertEqual(r['juror_pubkey'],e['pubkey']);self.assertEqual(jury.event_id(e),e['id'])
            self.assertTrue(PublicKeyXOnly(bytes.fromhex(e['pubkey'])).verify(bytes.fromhex(e['sig']),bytes.fromhex(e['id'])))
            self.assertEqual(json.loads(e['content'])['payment_hash'],r['payment_hash'])
            self.assertEqual(json.loads(e['content'])['funding_txid'],c['funding_txid'])
        with self.assertRaises(jury.JuryError):signer(c)

    def test_invalid_recipient_consumes_signer(self):
        for mutation in ('missing','amount','other_key','duplicate','wrong_chain'):
            with self.subTest(mutation=mutation):
                c,signer=context_and_signer();valid=copy.deepcopy(c)
                if mutation=='missing':c['recipients'].pop()
                if mutation=='amount':c['recipients'][0]['amount_sat']=9999
                if mutation=='other_key':c['recipients'][0]['juror_pubkey']='aa'*32
                if mutation=='duplicate':c['recipients'][1]=copy.deepcopy(c['recipients'][0])
                if mutation=='wrong_chain':c['network']='mainnet'
                with self.assertRaises(jury.JuryError):signer(c)
                with self.assertRaises(jury.JuryError):signer(valid)

    def test_default_plan_no_docker(self):
        with patch.object(sys,'argv',['phase5']),patch.object(p.lnlab,'preflight') as pre,patch.object(p.lnlab,'reserve_attempt') as reserve,patch('builtins.print'):
            self.assertEqual(p.main(),0);pre.assert_not_called();reserve.assert_not_called()

    def test_flags_required(self):
        with patch.object(sys,'argv',['phase5','--regtest']),patch.object(p.lnlab,'preflight') as pre,patch('sys.stderr'):
            with self.assertRaises(SystemExit) as exc:p.main()
            self.assertEqual(exc.exception.code,2);pre.assert_not_called()

    def test_fixed_project_and_restore(self):
        old=(p.lnlab.PROJECT,p.lnlab.COMPOSE,p.lnlab.WALLET,p.lnlab.journal_paths)
        with p.docker_scope():
            self.assertEqual(p.lnlab.PROJECT,p.PROJECT);self.assertIn(p.PROJECT,p.lnlab.COMPOSE)
            self.assertIn('phase5-linked-ledger',str(p.lnlab.journal_paths()[1]));self.assertIn('phase5-linked-v1',str(p.lnlab.journal_paths()[3]))
        self.assertEqual((p.lnlab.PROJECT,p.lnlab.COMPOSE,p.lnlab.WALLET,p.lnlab.journal_paths),old)

    def test_reject_same_invoice_if_settled_or_changed(self):
        key='02'+'11'*32;h='ab'*32;dec={'destination':key,'num_satoshis':'10000','payment_hash':h}
        with patch.object(p.lnlab,'lj',side_effect=[dec,{'state':'OPEN','amt_paid_sat':'0'}]):p.open_invoice('juror01','lnbcrt-fixture',h,key,10000)
        with patch.object(p.lnlab,'lj',side_effect=[dec,{'state':'SETTLED','amt_paid_sat':'10000'}]):
            with self.assertRaises(p.lnlab.JurorLabError):p.open_invoice('juror01','lnbcrt-fixture',h,key,10000)
        with patch.object(p.lnlab,'lj',return_value={**dec,'payment_hash':'cd'*32}):
            with self.assertRaises(p.lnlab.JurorLabError):p.open_invoice('juror01','lnbcrt-fixture',h,key,10000)

    def test_gate_requires_exact_rust_status_and_count(self):
        valid={'status':'PASS_SYNTHETIC_DUAL_KEY_BINDING','payment_authority':False,'funds_moved':False,'recipient_count':7,'total_reward_sat':70000,'nostr_signatures_verified':7,'lnd_key_signatures_verified':7}
        with patch.object(p.subprocess,'run',return_value=SimpleNamespace(returncode=0,stdout=json.dumps(valid).encode())):
            self.assertEqual(p.verify_bundle({},[],[]),valid)
            with self.assertRaises(p.lnlab.JurorLabError):p.verify_bundle({},[],[],accepted=False)
        with patch.object(p.subprocess,'run',return_value=SimpleNamespace(returncode=1,stdout=b'')):
            self.assertTrue(p.verify_bundle({},[],[],accepted=False))
            with self.assertRaises(p.lnlab.JurorLabError):p.verify_bundle({},[],[])
        with patch.object(p.subprocess,'run',return_value=SimpleNamespace(returncode=0,stdout=json.dumps({**valid,'recipient_count':6}).encode())):
            with self.assertRaises(p.lnlab.JurorLabError):p.verify_bundle({},[],[])

    def test_noquorum_only_completed_signers(self):
        captured=[];report=jury.demo("no-quorum",amount_sat=100000,reward_signer_sink=captured.append)
        result=jury.verify_report(report);self.assertIsNone(result["verdict"]);self.assertEqual(len(result["completed_jurors"]),4)
        c,_=context_and_signer();c["recipients"]=[{"juror_pubkey":pk,"lnd_pubkey":PrivateKey().public_key.format().hex(),"payment_hash":format(i+1,"064x"),"amount_sat":10000} for i,pk in enumerate(sorted(result["completed_jurors"]))]
        e=captured[0](c);self.assertEqual({x["pubkey"] for x in e},set(result["completed_jurors"]))

    def test_selected_balances_refuse_paying_absent_node(self):
        from test_independent_jurors import keys,graph,pays
        k=keys();before=graph(k);after=copy.deepcopy(before);selected=list(p.lnlab.JURORS[:4]);payments=pays(k)[:4]
        def delta(sender,receiver,amount):
            for row in after[sender]:
                if row["remote_pubkey"]==k[receiver]:row["local_balance"]=str(int(row["local_balance"])-amount);row["remote_balance"]=str(int(row["remote_balance"])+amount)
            for row in after[receiver]:
                if row["remote_pubkey"]==k[sender]:row["local_balance"]=str(int(row["local_balance"])+amount);row["remote_balance"]=str(int(row["remote_balance"])-amount)
        delta("buyer","router",40004)
        for n in selected:delta("router",n,10000)
        result=p.verify_selected_balances(k,before,after,payments,selected);self.assertEqual(result["unpaid_juror_count"],3);self.assertEqual(result["verified_recipient_delta_sat"],40000)
        delta("router",p.lnlab.JURORS[4],10000)
        with self.assertRaises(p.lnlab.JurorLabError):p.verify_selected_balances(k,before,after,payments,selected)

    def test_scenario_names_and_journals_separate(self):
        self.assertNotEqual(p.plan()["project"],p.plan("no-quorum")["project"])
        self.assertNotEqual(p.paths()[1],p.paths("no-quorum")[1])
        self.assertNotEqual(p.paths()[3],p.paths("no-quorum")[3])
        self.assertEqual(p.plan("no-quorum")["expected_reward_sat"],40000)

    def test_status_uses_saved_report_only(self):
        with tempfile.TemporaryDirectory() as d,patch.object(p,"ROOT",Path(d)),patch.object(Path,"home",return_value=Path(d)),patch.object(p.lnlab,"preflight") as pre,patch("builtins.print") as output:
            self.assertEqual(p.status("no-quorum"),0);self.assertEqual(json.loads(output.call_args.args[0])["status"],"NOT_TESTED")
            loc=p.paths("no-quorum")[1];loc.mkdir(parents=True)
            p.rewards.write_report(loc,{"schema":p.SCHEMA,"scenario":"no-quorum","status":"STOP_NO_RETRY","stage":"pay_juror01","payment_attempts":1,"payments":[]})
            self.assertEqual(p.status("no-quorum"),1);self.assertTrue(json.loads(output.call_args.args[0])["retry_forbidden"]);pre.assert_not_called()

    def test_fault_scenario_zero_payment_balance_gate(self):
        from test_independent_jurors import keys,graph
        k=keys();before=graph(k)
        z=p.verify_selected_balances(k,before,copy.deepcopy(before),[],{})
        self.assertEqual(z["verified_recipient_delta_sat"],0);self.assertEqual(z["unpaid_juror_count"],7)
        self.assertEqual(p.plan("invalid-proof")["expected_actual_payments"],0)
        self.assertNotEqual(p.paths("invalid-proof")[3],p.paths()[3])

if __name__=='__main__':unittest.main()
