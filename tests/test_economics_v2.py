"""Offline exact-math regression and property tests for economics_v2."""
import argparse
from dataclasses import replace
from fractions import Fraction as F
import itertools
from math import comb
import unittest

from scripts import economics_v2 as m


class TestEconomicsV2(unittest.TestCase):
    def test_hypergeom_sums(self):
        for pool in range(1,8):
            for bad in range(pool+1):
                for n in range(pool+1):
                    self.assertEqual(sum(m.hypergeom_pmf(pool,bad,n,k) for k in range(n+1)),1)

    def test_capture_by_exhaustive_enumeration(self):
        for bad in range(8):
            samples = list(itertools.combinations(range(7),5))
            expected = F(sum(sum(i<bad for i in s)>=3 for s in samples),len(samples))
            self.assertEqual(m.capture_probability(7,bad,5,3),expected)

    def test_capture_known_probability(self):
        expected = sum(F(comb(10,k)*comb(90,7-k),comb(100,7)) for k in range(5,8))
        self.assertEqual(m.capture_probability(100,10,7,5),expected)
        self.assertLess(m.capture_probability(100,10,10,7),expected)

    def test_binomial_probability(self):
        self.assertEqual(m.binomial_pmf(7,7,F(9,10)),F(4782969,10_000_000))
        self.assertEqual(sum(m.binomial_pmf(10,k,F(9,10)) for k in range(11)),1)
        self.assertEqual(m.binomial_pmf(0,0,F(0)),1)
        self.assertEqual(m.binomial_pmf(3,4,F(1)),0)

    def test_invite_no_replacement_after_funding(self):
        self.assertEqual(m.invitation_readiness(7,7,F(9,10)),F(9,10)**7)
        self.assertGreater(m.invitation_readiness(12,7,F(9,10)),F(999,1000))
        self.assertEqual(m.minimum_invitations(100,7,F(9,10),F(1,20),F(99,100)),None)
        self.assertEqual(m.minimum_invitations(100,7,F(1),F(0),F(99,100)),7)

    def test_turnout_threshold(self):
        for j in (m.Jury(),replace(m.Jury(),common_outage=F(1,20)),
                  replace(m.Jury(),bad=0,common_outage=F(0))):
            threshold=m.minimum_turnout_for_exit_target(j,F(1,100))
            if threshold is None:
                self.assertGreater(m.jury_outcomes(replace(j,honest_turnout=F(1)))["no_quorum"],F(1,100))
            else:
                self.assertLessEqual(m.jury_outcomes(replace(j,honest_turnout=threshold))["no_quorum"],F(1,100))
                if threshold:
                    self.assertGreater(m.jury_outcomes(replace(j,honest_turnout=threshold-F(1,10000)))["no_quorum"],F(1,100))

    def test_jury_all_honest(self):
        j=m.Jury(bad=0,honest_turnout=F(1),common_outage=F(0),ambiguous_wrong=F(0))
        self.assertEqual(m.jury_outcomes(j),
                         dict(correct=1,wrong=0,no_quorum=0,capture_selected_keys=0,expected_voters=7))

    def test_jury_all_malicious(self):
        j=m.Jury(bad=100,malicious_turnout=F(1),common_outage=F(0),ambiguous_wrong=F(0))
        self.assertEqual(m.jury_outcomes(j)["wrong"],1)

    def test_three_outcomes_dissent(self):
        j=m.Jury(pool=7,bad=0,honest_turnout=F(1),common_outage=F(0),
                 ambiguous_wrong=F(0),independent_dissent=F(1,2))
        x=m.jury_outcomes(j)
        # Exact counting of independent votes: correct has weight 2, others weight 1.
        weights=(2,1,1)
        tally=[0,0,0]
        for s in itertools.product(range(3),repeat=7):
            w=1
            for v in s:
                w*=weights[v]
            target=0 if s.count(0)>=5 else 1 if s.count(1)>=5 or s.count(2)>=5 else 2
            tally[target]+=w
        self.assertEqual([x[k] for k in ("correct","wrong","no_quorum")],
                         [F(w,4**7) for w in tally])

    def test_jury_no_show(self):
        j=m.Jury(honest_turnout=F(0),malicious_turnout=F(0))
        self.assertEqual(m.jury_outcomes(j)["no_quorum"],1)

    def test_outage_and_wrong_evidence_are_common_mode(self):
        j=m.Jury(bad=0,honest_turnout=F(1),common_outage=F(1,20),ambiguous_wrong=F(1,10))
        x=m.jury_outcomes(j)
        self.assertEqual(x["wrong"],F(19,200))
        self.assertEqual(x["correct"],F(171,200))
        self.assertEqual(x["no_quorum"],F(1,20))
        self.assertEqual(x["expected_voters"],F(133,20))

    def test_no_quorum_is_not_wrong(self):
        j=m.Jury(pool=7,bad=3,honest_turnout=F(1),malicious_turnout=F(1),
                 common_outage=F(0),ambiguous_wrong=F(0))
        self.assertEqual(m.jury_outcomes(j)["no_quorum"],1)
        self.assertEqual(m.jury_outcomes(j)["wrong"],0)

    def test_malicious_blocking(self):
        j=m.Jury(pool=7,bad=3,honest_turnout=F(1),malicious_turnout=F(0),
                 common_outage=F(0),ambiguous_wrong=F(0))
        self.assertEqual(m.jury_outcomes(j)["no_quorum"],1)
        self.assertEqual(m.jury_outcomes(j)["expected_voters"],4)

    def test_jury_partition_exhaustive_grid(self):
        for bad,n,p,outage,ambiguous in itertools.product((0,3,7,10),(7,10),
                        (F(0),F(1,2),F(1)),(F(0),F(1,2)),(F(0),F(1,2),F(1))):
            j=m.Jury(pool=10,bad=bad,size=n,quorum=5 if n==7 else 7,
                     honest_turnout=p,common_outage=outage,ambiguous_wrong=ambiguous)
            x=m.jury_outcomes(j)
            self.assertEqual(sum(x[k] for k in ("correct","wrong","no_quorum")),1)
            self.assertTrue(all(0<=x[k]<=1 for k in ("correct","wrong","no_quorum")))
            self.assertTrue(0<=x["expected_voters"]<=n)

    def test_monthly_demand(self):
        d=m.lottery(100,7,29,10000,20,20)
        self.assertEqual(d["minimum_disputes_for_target"],29)
        self.assertEqual(d["expected_reviews"],F(203,100))
        self.assertEqual(d["prob_zero_reviews"],F(93,100)**29)
        self.assertEqual(d["gross_sat_per_actual_review_hour"],30000)
        self.assertEqual(d["gross_sat_per_availability_hour"],1015)
        self.assertEqual(m.minimum_monthly_trades(29,F(1,100)),2900)
        self.assertIsNone(m.minimum_monthly_trades(29,F(0)))
        self.assertEqual(m.minimum_monthly_trades(0,F(0)),0)

    def test_lottery_extremes(self):
        self.assertEqual(m.lottery(7,7,2,10000,20,1)["prob_at_least_two_reviews"],1)
        self.assertEqual(m.lottery(7,7,0,10000,20,1)["prob_zero_reviews"],1)

    def test_fee_arithmetic(self):
        j=m.Jury()
        c=m.Costs()
        x=m.contract_costs(j,c)
        self.assertEqual(x["operator_fee_sat"],10_000)
        self.assertEqual(x["jury_budget_sat"],70_000)
        self.assertEqual(x["ln_fee_budget_sat"],70)
        self.assertEqual(x["cooperative_fee_sat"],13_000)
        self.assertEqual(x["incremental_dispute_fee_sat"],72_070)
        self.assertEqual(x["expected_fee_sat"],F(137207,10))
        self.assertEqual(x["disputed_fee_sat"],85_070)
        self.assertEqual(x["expected_lock_days"],F(311,100))

    def test_no_dispute_expense(self):
        x=m.contract_costs(m.Jury(),replace(m.Costs(),dispute_rate=F(0)))
        self.assertEqual(x["expected_fee_sat"],x["cooperative_fee_sat"])
        self.assertEqual(x["expected_wrong_principal_loss_sat"],0)

    def test_bilateral_cost_never_one_party_only(self):
        j=m.Jury()
        c=m.Costs(outside_buyer_expected_loss_sat=10_000_000,
                  outside_seller_expected_loss_sat=0)
        self.assertFalse(m.contract_costs(j,c)["both_parties_prefer_protection"])
        c=replace(c,outside_seller_expected_loss_sat=10_000_000)
        self.assertTrue(m.contract_costs(j,c)["both_parties_prefer_protection"])

    def test_fee_rounds_up(self):
        self.assertEqual(m.cost_sat(1,F(1)),1)
        self.assertEqual(m.cost_sat(1,F(0)),0)
        self.assertEqual(m.cost_sat(50_000_000,F(1,2)),2500)

    def test_fraud_deterrence(self):
        x=m.fraud_ev(100_000,5_000,F(4,5),500)
        self.assertEqual(x["ev_sat"],15_500)
        self.assertEqual(x["minimum_strict_deterrent_bond_sat"],24_376)
        self.assertEqual(m.fraud_ev(100_000,24_375,F(4,5),500)["ev_sat"],0)
        self.assertLess(m.fraud_ev(100_000,24_376,F(4,5),500)["ev_sat"],0)
        self.assertIsNone(m.fraud_ev(100_000,1000,F(0),500)["minimum_strict_deterrent_bond_sat"])

    def test_reward_farming_cost_bond_is_not_expense(self):
        x=m.sybil_ev(100,10,7,29,10_000,20_000,F(0),30,0,0)
        self.assertEqual(x["required_bond_liquidity_sat"],200_000)
        self.assertEqual(x["expected_assignments"],F(203,11))
        self.assertEqual(x["expected_cost_sat"],0)
        self.assertGreater(x["ev_sat"],0)

    def test_manufactured_dispute(self):
        self.assertEqual(m.fee_farming_ev(7,F(7),10000,F(1),0,1000,0),-1000)
        self.assertGreater(m.fee_farming_ev(7,F(7),10000,F(1,2),0,1000,0),0)

    def test_invalid_inputs(self):
        for call in (lambda:m.prob(F(-1)),lambda:m.hypergeom_pmf(5,6,2,0),
                     lambda:m.jury_outcomes(m.Jury(size=7,quorum=3)),
                     lambda:m.lottery(0,7,29,10000,20,20),
                     lambda:m.contract_costs(m.Jury(),m.Costs(amount_sat=0)),
                     lambda:m.contract_costs(m.Jury(),m.Costs(disputed_lock_days=1)),
                     lambda:m.fraud_ev(-1,500,F(1,2),0)):
            with self.assertRaises(ValueError):
                call()

    def test_matrix_count_and_hypotheses(self):
        rows=m.scenario_matrix()
        self.assertEqual(len(rows),216)
        self.assertEqual(len({(r["scenario"],r["jury"].size,r["cost_inputs"].amount_sat,
                               r["cost_inputs"].dispute_rate) for r in rows}),216)
        self.assertEqual(sum(r["operational_design"] for r in rows),144)
        self.assertTrue(all(r["costs"]["expected_fee_sat"]<=r["costs"]["disputed_fee_sat"] for r in rows))

    def test_encode_exact(self):
        self.assertEqual(m.encode(F(1,3))["exact"],"1/3")
        self.assertEqual(m.encode(5),5)


if __name__ == "__main__":
    unittest.main()
