import importlib.util
import tempfile
import unittest
from fractions import Fraction as F
from pathlib import Path

spec = importlib.util.spec_from_file_location("economics", Path(__file__).parents[1]/"scripts"/"economics.py")
e = importlib.util.module_from_spec(spec)
spec.loader.exec_module(e)


class EconomicsTests(unittest.TestCase):
    def test_examples(self):
        self.assertEqual([e.fraud_ev(100000,5000,500,p) for p in e.DETECTION],
                         [47000,15500,-250])
        self.assertEqual(e.deterrent_bond(100000,500,F(4,5)),24376)
        self.assertEqual(e.fraud_ev(100000,24375,500,F(4,5)),0)
        self.assertLess(e.fraud_ev(100000,24376,500,F(4,5)),0)

    def test_deterrence_minimum(self):
        for gain in e.AMOUNTS:
            for p in e.DETECTION:
                d=e.deterrent_bond(gain,500,p)
                self.assertLess(e.fraud_ev(gain,d,500,p),0)
                if d:
                    self.assertGreaterEqual(e.fraud_ev(gain,d-1,500,p),0)
        self.assertIsNone(e.deterrent_bond(10000,500,0))
        self.assertEqual(e.deterrent_bond(10,500,0),0)
        self.assertEqual(e.deterrent_bond(10000,0,1),1)

    def test_quorum_probability(self):
        self.assertEqual(e.binomial_tail(7,5,F(1,10)),F(353,2000000))
        self.assertEqual(e.binomial_tail(5,2,F(1,10)),F(4073,50000))
        for n,q in e.JURIES:
            self.assertEqual(e.binomial_tail(n,q,0),0)
            self.assertEqual(e.binomial_tail(n,q,1),1)

    def test_selection(self):
        self.assertEqual(e.capture_without_replacement(10,2,3,3),0)
        self.assertEqual(e.capture_without_replacement(10,10,3,2),1)
        self.assertEqual(e.capture_without_replacement(10,2,2,2),F(1,45))

    def test_honest_vs_random_evidence(self):
        for n,q in e.JURIES:
            for p in (F(1,2),F(7,10),F(1)):
                good,bad,unresolved=e.vote_outcomes(n,q,p)
                self.assertEqual(good+bad+unresolved,1)
                self.assertGreaterEqual(good,bad)
                self.assertGreaterEqual(unresolved,0)

    def test_no_subsidy_farming_never_profitable(self):
        for n,_ in e.JURIES:
            for k in range(n+1):
                self.assertLess(e.fee_farm_net(n,k,1000,0,100),0)
        self.assertEqual(e.fee_farm_net(7,7,1000,7000,100),6900)

    def test_conservation(self):
        for row in dict(e.rows())["outcomes"]:
            self.assertEqual(row["buyer_principal_sat"]+row["seller_principal_sat"]+
                             row["pending_principal_sat"],row["trade_sat"])
        self.assertEqual(e.split_trade(100001,F(3,10)),(30000,70001))

    def test_capital_cost(self):
        self.assertEqual(e.capital_cost(100000,365,F(5,100)),5000)
        self.assertEqual(e.capital_cost(100000,0,F(5,100)),0)

    def test_reject_invalid(self):
        for call in (lambda:e.fraud_ev(1,1,1,-1),lambda:e.fraud_ev(-1,1,1,1),
                     lambda:e.capture_without_replacement(3,4,2,1),
                     lambda:e.fee_farm_net(3,3,100,301,0),
                     lambda:e.vote_outcomes(4,2,F(1,2))):
            with self.assertRaises(ValueError):
                call()

    def test_report_and_no_overwrite(self):
        with tempfile.TemporaryDirectory() as tmp:
            out=Path(tmp)/"run"
            result=e.render_report(out)
            self.assertEqual(result["mode"],"SYNTHETIC_OFFLINE_NOT_REGTEST_E2E")
            self.assertEqual(len(result["rows"]),9)
            self.assertTrue(all((out/(x+".csv")).is_file() for x in result["rows"]))
            self.assertEqual(result["rows"]["fraud"],576)
            with self.assertRaises(FileExistsError):
                e.render_report(out)

if __name__ == "__main__":
    unittest.main()
