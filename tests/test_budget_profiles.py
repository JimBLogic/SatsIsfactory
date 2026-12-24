"""Fixed percentage budget, signed policy and no-redistribution checks."""
import argparse
import copy
import sys
import unittest
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0,str(Path(__file__).resolve().parents[1]/'scripts'))
import phase5 as p
import jury_v2 as jury
import escrow_v2 as escrow
import rewards_v2 as rewards
import rust_regtest as rust

CASES = {
    '50m-seller-win': (50_000_000,7,5,50_000,7142,7,49_994),
    '50m-no-quorum': (50_000_000,7,5,50_000,7142,4,28_568),
    '1btc-seller-win': (100_000_000,10,7,100_000,10000,10,100_000),
    '1btc-no-quorum': (100_000_000,10,7,100_000,10000,6,60_000),
}

class BudgetProfileTests(unittest.TestCase):
    def test_exact_profiles_and_unique_journals(self):
        projects,markers,dirs=set(),set(),set()
        for name,(principal,n,q,budget,seat,completed,expected) in CASES.items():
            with self.subTest(name=name):
                plan=p.plan(name)
                self.assertEqual(p.profile(name),(principal,n,q,budget,seat,10))
                self.assertEqual(plan['expected_reward_sat'],expected)
                self.assertEqual(plan['expected_unspent_budget_sat'],budget-expected)
                self.assertLessEqual(seat*n,budget)
                self.assertEqual(plan['rounding_residue_sat'],budget-seat*n)
                self.assertEqual(plan['receiver_count'],completed)
                projects.add(plan['project']);dirs.add(p.paths(name)[1]);markers.add(p.paths(name)[3])
                with p.docker_scope(name):
                    self.assertEqual(len(p.lnlab.JURORS),n)
                    self.assertEqual(p.lnlab.AMOUNT,seat)
                    self.assertEqual(p.lnlab.COMPOSE_FILE.name,'compose.jurors-10.yaml' if n==10 else 'compose.jurors.yaml')
        self.assertEqual(len(projects),4);self.assertEqual(len(markers),4);self.assertEqual(len(dirs),4)
        self.assertEqual(len(p.lnlab.JURORS),7);self.assertEqual(p.lnlab.AMOUNT,10000)
    def test_signed_policy_and_escrow_bind_each_profile(self):
        for name,(principal,n,q,budget,seat,completed,expected) in CASES.items():
            with self.subTest(name=name):
                config=p.SCENARIOS[name];signers=[]
                args=argparse.Namespace(amount_sat=principal,fee_sat=2000,jury=n,delay_blocks=6,link_jury=True,
                    juror_fee_sat=seat,scenario=config['escrow_scenario'],reward_signer_sink=signers.append)
                er={'schema':'cypherlab-escrow-v2','network':'offline','amount_sat':principal,'fee_sat':2000,'jury_size':n,'quorum':q,'delay_blocks':6,'synthetic_only':True,'crypto_backend':'coincurve'}
                escrow.offline(args,er)
                check=escrow.verify_saved_report(er)
                transcript,bound=rewards.load_linked_jury(er,None,False,lambda _:check)
                self.assertTrue(bound);self.assertEqual(len(signers),1)
                self.assertEqual(transcript['policy']['fee_per_completed_sat_modelled'],seat)
                verdict=jury.verify_report(transcript)
                reward=rewards.plan(er,transcript,verdict,budget,binding_verified=bound)
                self.assertEqual(reward['total_reward_sat'],expected)
                self.assertEqual(len(reward['recipients']),completed)
                self.assertTrue(all(x['amount_sat']==seat for x in reward['recipients']))
                self.assertEqual(sum(v==0 for v in verdict['compensation_sat_modelled'].values()),n-completed)
                with self.assertRaises(rewards.RewardError): rewards.plan(er,transcript,verdict,expected-1,binding_verified=bound)
                tampered=copy.deepcopy(transcript);tampered['policy']['fee_per_completed_sat_modelled']+=1
                with self.assertRaises(jury.JuryError):jury.verify_report(tampered)
    @unittest.skipUnless(rust.BINARY.is_file(), "Build the Rust release binary first for the signed-template gate")
    def test_rust_signed_templates_match_budget_profiles(self):
        for name,(principal,n,q,budget,seat,completed,expected) in CASES.items():
            with self.subTest(name=name):
                cfg=p.SCENARIOS[name]
                args=argparse.Namespace(amount_sat=principal,fee_sat=2000,jury=n,delay_blocks=6,link_jury=True,
                    juror_fee_sat=seat,scenario=cfg['escrow_scenario'])
                er={'schema':'cypherlab-escrow-v2','network':'offline','amount_sat':principal,'fee_sat':2000,
                    'jury_size':n,'quorum':q,'delay_blocks':6,'synthetic_only':True,
                    'crypto_backend':'rust-bitcoin/libsecp256k1','settlement_engine':'RUST_BITCOIN_FIXTURE','production_ready':False}
                rust.CALLS.clear();rust.RustSpend.txid_hex.cache_clear();rust.RustSpend.digest.cache_clear()
                escrow.offline(args,er,contract_factory=rust.RustContract)
                check=escrow.verify_saved_report(er)
                transcript,bound=rewards.load_linked_jury(er,None,False,lambda _:check)
                verdict=jury.verify_report(transcript)
                reward=rewards.plan(er,transcript,verdict,budget,binding_verified=bound)
                self.assertTrue(bound)
                self.assertEqual(er['status'],'OFFLINE_SIGNATURES_ONLY')
                self.assertEqual(reward['total_reward_sat'],expected)
                self.assertTrue(all(rust.CALLS[k]>0 for k in ('script','sign','verify-synthetic-links')))

    def test_threshold_cannot_be_overridden_and_cap_rejected(self):
        cfg=p.SCENARIOS['1btc-seller-win']
        with patch.dict(cfg, {'jury_size':7,'quorum':5}):
            with self.assertRaises(p.lnlab.JurorLabError):p.profile('1btc-seller-win')
        with patch.dict(cfg, {'reward_basis_points':11}):
            with self.assertRaises(p.lnlab.JurorLabError):p.profile('1btc-seller-win')
    def test_no_docker_in_offline_budget_plans(self):
        for name in CASES:
            with patch.object(sys,'argv',['phase5','--scenario',name]),patch.object(p.lnlab,'preflight') as pre,patch.object(p.lnlab,'reserve_attempt') as reserve,patch('builtins.print'):
                self.assertEqual(p.main(),0);pre.assert_not_called();reserve.assert_not_called()

if __name__=='__main__':unittest.main()
