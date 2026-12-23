#!/usr/bin/env python3
"""Offline, synthetic CypherLab economic sensitivity model. No Bitcoin RPC or funds."""
import argparse
import csv
import json
from fractions import Fraction as F
from itertools import product
from math import comb
from pathlib import Path

VERSION = "1.0"
AMOUNTS = (1000, 5000, 10000, 25000, 50000, 100000, 250000, 1000000)
JURIES = ((1, 1), (3, 2), (5, 4), (7, 5), (10, 7))
BOND_RATIOS = (F(5, 100), F(10, 100), F(25, 100), F(50, 100))
DETECTION = (F(1, 2), F(4, 5), F(19, 20))
RATES = (F(1, 20), F(1, 10), F(1, 4), F(1, 2))
FEES = (100, 500, 1000, 2000)  # synthetic sats per seat, not market prices
DAYS = (1, 3, 7, 30)
ANNUAL_RATES = (F(0), F(5, 100), F(15, 100))


def probability(p):
    p = F(p)
    if not 0 <= p <= 1:
        raise ValueError("Probability outside [0,1]")
    return p


def nonnegative(*values):
    if any(v < 0 for v in values):
        raise ValueError("Negative amount/cost")


def binomial_tail(n, q, p):
    p = probability(p)
    if n < 1 or not 1 <= q <= n:
        raise ValueError("Invalid jury/quorum")
    return sum((F(comb(n, k)) * p**k * (1-p)**(n-k)
                for k in range(q, n+1)), F(0))


def capture_without_replacement(pool, malicious, n, q):
    if not 1 <= q <= n <= pool or not 0 <= malicious <= pool:
        raise ValueError("Invalid pool")
    return F(sum(comb(malicious, k) * comb(pool-malicious, n-k)
                 for k in range(q, n+1) if k <= malicious and n-k <= pool-malicious),
             comb(pool, n))


def fraud_ev(gain, bond, cost, penalized_p):
    """Incremental EV vs honest baseline, two exclusive outcomes only."""
    nonnegative(gain, bond, cost)
    p = probability(penalized_p)
    return (1-p)*gain - p*bond - cost


def deterrent_bond(gain, cost, penalized_p):
    """Smallest whole-sat bond making modeled incremental EV strictly negative."""
    nonnegative(gain, cost)
    p = probability(penalized_p)
    if fraud_ev(gain, 0, cost, p) < 0:
        return 0
    if p == 0:
        return None
    threshold = ((1-p)*gain-cost)/p
    return threshold.numerator // threshold.denominator + 1


def capital_cost(sats, days, annual_rate):
    """Simple opportunity-cost proxy, not the bond principal or routing fee."""
    nonnegative(sats, days, annual_rate)
    return F(sats) * days * annual_rate / 365


def vote_outcomes(n, q, informed_accuracy):
    """Binary evidence fixture: all act independently. Not a real jury."""
    if 2*q <= n:
        raise ValueError("Conflicting majorities possible even with single votes")
    correct = binomial_tail(n, q, informed_accuracy)
    incorrect = binomial_tail(n, q, 1-probability(informed_accuracy))
    return correct, incorrect, 1-correct-incorrect


def split_trade(amount, buyer_pct):
    """Illustrative distribution of principal only; integer sats, no fees."""
    nonnegative(amount)
    p = probability(buyer_pct)
    buyer = int(amount*p)
    return buyer, amount-buyer


def fee_farm_net(n, controlled, fee, external_funding, friction):
    """One fabricated case where the attacker pays fees not funded externally."""
    if not 0 <= controlled <= n or n < 1:
        raise ValueError("Invalid controlled seats")
    nonnegative(fee, external_funding, friction)
    total = n*fee
    if external_funding > total:
        raise ValueError("External funding exceeds fee pool")
    return controlled*fee - (total-external_funding) - friction


def rows():
    yield "fraud", [
        {"trade_sat": v, "party": party, "bond_ratio": ratio, "bond_sat": int(v*ratio),
         "penalized_probability": p, "attack_incremental_cost_sat": cost,
         "illicit_gain_if_not_penalized_sat": v,
         "attacker_ev_sat": fraud_ev(v, int(v*ratio), cost, p),
         "honest_counterparty_gross_loss_ev_sat": (1-p)*v,
         "minimum_deterrent_bond_sat": deterrent_bond(v, cost, p)}
        for v, party, ratio, p, cost in product(AMOUNTS, ("buyer", "seller"),
                                               BOND_RATIOS, DETECTION, (100, 500, 1000))]
    yield "jury", [
        {"jurors": n, "quorum": q, "individual_probability": p,
         "unilateral_capture_probability": binomial_tail(n, q, p),
         "no_quorum_if_independent_offline_probability": binomial_tail(n, n-q+1, p),
         "fully_correlated_capture_probability_stress": p,
         "fully_correlated_offline_no_quorum_probability_stress": p,
         "minimum_conflicting_certificate_intersection": 2*q-n,
         "absences_to_block": n-q+1}
        for (n, q), p in product(JURIES, RATES)]
    yield "selection", [
        {"jurors": n, "quorum": q, "malicious_share_assumption": p, "eligible_slots": 100,
         "stake_weighted_with_replacement_capture_probability": binomial_tail(n, q, p),
         "one_slot_without_replacement_capture_probability": capture_without_replacement(100, int(100*p), n, q),
         "mutually_approved_pool_residual_malicious_share_assumption": F(int(100*p/2), 100),
         "approved_pool_capture_probability": capture_without_replacement(100, int(100*p/2), n, q)}
        for (n, q), p in product(JURIES, (F(1,10), F(1,4), F(1,2)))]
    yield "fees", [
        {"trade_sat": v, "jurors": n, "quorum": q, "fee_per_juror_sat": fee,
         "fee_total_sat": n*fee, "fee_fraction_of_trade": F(n*fee, v),
         "fee_alone_exceeds_trade": n*fee > v,
         "work_minutes": minutes, "effort_cost_sat_per_hour": wage,
         "juror_net_before_other_cost_sat": fee-F(minutes*wage, 60),
         "no_show_reward_sat":0}
        for v, (n,q), fee, minutes, wage in product(AMOUNTS, JURIES, FEES, (5,10,30), (1000,5000,10000))]
    yield "collusion", [
        {"trade_sat": v, "jurors": n, "quorum": q, "already_controlled_seats": controlled,
         "additional_seats_needed_for_quorum": max(0,q-controlled),
         "hypothetical_cost_per_additional_seat_sat": price,
         "coalition_cost_sat": max(0,q-controlled)*price,
         "net_if_capture_succeeds_before_other_costs_sat": v-max(0,q-controlled)*price}
        for v, (n,q), price in product(AMOUNTS,JURIES,FEES)
        for controlled in range(n+1)]
    yield "fee_farming", [
        {"jurors": n, "controlled_seats": controlled, "fee_per_juror_sat": fee,
         "fee_pool_sat": n*fee, "external_fee_fraction": subsidy,
         "friction_sat": 100,
         "attacker_net_sat": fee_farm_net(n,controlled,fee,n*fee*subsidy,100)}
        for (n,_), fee, subsidy in product(JURIES,FEES,(F(0),F(1,2),F(1)))
        for controlled in range(n+1)]
    yield "liquidity", [
        {"trade_sat": v, "collateral_ratio_per_party": ratio, "locked_per_party_sat": int(v*ratio),
         "locked_principal_plus_bilateral_bonds_sat": v+2*int(v*ratio),
         "lock_days": days, "synthetic_annual_opportunity_rate": rate,
         "cost_per_party_bond_sat": capital_cost(int(v*ratio),days,rate),
         "total_opportunity_cost_sat": capital_cost(v+2*int(v*ratio),days,rate)}
        for v,ratio,days,rate in product(AMOUNTS,BOND_RATIOS,DAYS,ANNUAL_RATES)]
    evidence_rows = []
    for (n,q), accuracy in product(JURIES,(F(1,2),F(7,10),F(9,10))):
        good,bad,undecided = vote_outcomes(n,q,accuracy)
        evidence_rows.append({"jurors": n,"quorum": q,"individual_signal_accuracy": accuracy,
                              "correct_probability": good,"false_verdict_probability": bad,
                              "no_quorum_probability": undecided,
                              "fully_correlated_signal_correct_probability_stress":accuracy,
                              "fully_correlated_signal_false_probability_stress":1-accuracy})
    yield "evidence", evidence_rows
    settlement_rows = []
    for v,(n,q) in product(AMOUNTS,JURIES):
        for case, fraction in (("seller_wins",F(0)),("buyer_wins",F(1)),("partial_70_seller_30_buyer",F(3,10))):
            b,s = split_trade(v,fraction)
            settlement_rows.append({"trade_sat":v,"jurors":n,"quorum":q,"scenario":case,
                                    "buyer_principal_sat":b,"seller_principal_sat":s,"pending_principal_sat":0,
                                    "status":"EXPECTED_ONLY_NOT_SIGNED"})
        settlement_rows.append({"trade_sat":v,"jurors":n,"quorum":q,"scenario":"no_quorum",
                                "buyer_principal_sat":0,"seller_principal_sat":0,"pending_principal_sat":v,
                                "status":"EXPECTED_APPEAL_OR_PREAGREED_EXIT_NOT_SIGNED"})
    yield "outcomes", settlement_rows


def encode(value):
    # Fractions stay exact internally; decimal precision is for readable CSV.
    if isinstance(value, F):
        return value.numerator if value.denominator == 1 else format(float(value), ".12g")
    return value


def render_report(out):
    out.mkdir(parents=True, exist_ok=True)
    names = [name for name, _ in rows()]
    destinations = [out / (name+".csv") for name in names] + [out/"summary.json"]
    if any(p.exists() for p in destinations):
        raise FileExistsError("Output already exists; choose a fresh directory")
    counts = {}
    for name, data in rows():
        with (out / (name+".csv")).open("x", encoding="utf-8", newline="") as f:
            writer = csv.DictWriter(f, fieldnames=list(data[0]))
            writer.writeheader()
            writer.writerows({k:encode(v) for k,v in row.items()} for row in data)
        counts[name] = len(data)
    summary = {"model_version":VERSION, "mode":"SYNTHETIC_OFFLINE_NOT_REGTEST_E2E",
               "trade_amounts_sat":AMOUNTS,"jury_size_quorum":JURIES,
               "assumptions":["Two exclusive fraud outcomes. p covers detection AND successful penalty.",
                              "Independent probabilities are illustrative; full-correlation columns are extreme stress cases.",
                              "Counterparty gross loss assumes transferred illicit gain; no bond reimbursement credited.",
                              "Selection comparison holds pool size fixed; halved malicious share is hypothetical, not benefit proved.",
                              "No autonomous slashing, funds, signatures, invoices or real transactions.",
                              "Fees, effort and capital rates are synthetic; opportunity cost excludes chain/routing fees.",
                              "Settlement principal only; no signed payout or adjudication."],
               "rows":counts,
               "example":{"gain_sat":100000,"bond_sat":5000,"cost_sat":500,
                          "ev_sat_at_50_80_95_percent":[encode(fraud_ev(100000,5000,500,p)) for p in DETECTION],
                          "strict_deterrent_bond_at_80_percent_sat":deterrent_bond(100000,500,F(4,5))}}
    with (out/"summary.json").open("x",encoding="utf-8") as f:
        json.dump(summary,f,indent=2)
        f.write("\n")
    return summary


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out",type=Path,required=True,help="Fresh local directory for CSVs and summary.json")
    args = parser.parse_args()
    try:
        summary = render_report(args.out)
    except (OSError,ValueError) as e:
        parser.exit(1,f"STOP: {e}\n")
    print(json.dumps(summary,indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
