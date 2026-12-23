#!/usr/bin/env python3
"""CypherLab v2: offline, exact-arithmetic scenarios, denominated in sats.

Not a fraud predictor, custody service, price oracle or mainnet recommendation.
All rates are hypothetical, not measurements. No network, RPC or wallet access.
"""
from __future__ import annotations

import argparse
from dataclasses import dataclass, fields, replace
from decimal import Decimal, localcontext
from fractions import Fraction as F
import json
from itertools import product
from math import comb

AMOUNTS = (100_000, 500_000, 1_000_000, 5_000_000, 10_000_000,
           50_000_000, 100_000_000, 1_000_000_000)


def choose(n: int, k: int) -> int:
    return comb(n, k) if 0 <= k <= n else 0


def prob(x: F) -> F:
    x = F(x)
    if not 0 <= x <= 1:
        raise ValueError("probability must be in [0,1]")
    return x


def nonnegative(x: int, label: str) -> int:
    if isinstance(x, bool) or not isinstance(x, int) or x < 0:
        raise ValueError(f"{label} must be a nonnegative integer")
    return x


def ceil(x: F) -> int:
    x = F(x)
    return -(-x.numerator // x.denominator)


def binomial_pmf(n: int, k: int, p: F) -> F:
    p = prob(p)
    if n < 0:
        raise ValueError("negative count")
    return F(choose(n, k)) * p ** k * (1 - p) ** (n - k) if 0 <= k <= n else F(0)


def hypergeom_pmf(pool: int, bad: int, sample: int, k: int) -> F:
    if not 0 <= bad <= pool or not 0 <= sample <= pool:
        raise ValueError("invalid pool/sample")
    return F(choose(bad, k) * choose(pool - bad, sample - k), choose(pool, sample))


def capture_probability(pool: int, bad: int, n: int, quorum: int) -> F:
    if not 1 <= quorum <= n <= pool or not 0 <= bad <= pool:
        raise ValueError("invalid jury")
    return sum((hypergeom_pmf(pool, bad, n, k) for k in range(quorum, n + 1)), F(0))


def invitation_readiness(candidates: int, needed: int, turnout: F, common_outage: F = F(0)) -> F:
    """Pre-funding standbys only; cannot replace a key after funding."""
    if not 1 <= needed <= candidates:
        raise ValueError("invalid number of pre-funding candidates")
    p, c = prob(turnout), prob(common_outage)
    return (1 - c) * sum((binomial_pmf(candidates, k, p)
                           for k in range(needed, candidates + 1)), F(0))


def minimum_invitations(pool: int, needed: int, turnout: F, common_outage: F,
                        target: F) -> int | None:
    target = prob(target)
    return next((i for i in range(needed, pool + 1)
                 if invitation_readiness(i, needed, turnout, common_outage) >= target), None)


@dataclass(frozen=True)
class Jury:
    pool: int = 100
    bad: int = 10
    size: int = 7
    quorum: int = 5
    honest_turnout: F = F(9, 10)
    malicious_turnout: F = F(1)
    common_outage: F = F(1, 1000)
    # Conditional chance that all honest voters choose the wrong pre-agreed outcome.
    # This is a conservative correlated-evidence stress input, not a measured error.
    ambiguous_wrong: F = F(1, 100)
    independent_dissent: F = F(0)  # individual honest error on otherwise ordinary evidence

    def validate(self) -> None:
        for label in ("pool", "bad", "size", "quorum"):
            nonnegative(getattr(self, label), label)
        if not 1 <= self.quorum <= self.size <= self.pool or not 0 <= self.bad <= self.pool:
            raise ValueError("invalid pool/jury")
        if self.quorum * 2 <= self.size:
            raise ValueError("quorum must be > half of jury")
        for label in ("honest_turnout", "malicious_turnout", "common_outage", "ambiguous_wrong", "independent_dissent"):
            prob(getattr(self, label))


def jury_outcomes(j: Jury) -> dict[str, F]:
    """Exact conditional model after keys fixed.

    On ordinary evidence honest votes independently choose the correct outcome,
    or (with independent_dissent probability) either other outcome equally.
    Malicious voters coordinate on wrong outcome A. On misleading-evidence
    stress all honest also vote for the same wrong outcome A.
    Votes are mutually exclusive because quorum > half of selected keys. Common
    outage (all keys unable to participate) is a separate mixture component.
    No quorum != guilt; frozen funds/exit risk is accounted separately.
    """
    j.validate()
    correct = wrong = no_quorum = capture = F(0)
    expected_active = F(0)
    for k in range(j.size + 1):
        pk = hypergeom_pmf(j.pool, j.bad, j.size, k)
        if k >= j.quorum:
            capture += pk
        if not pk:
            continue
        for honest in range(j.size - k + 1):
            ph = binomial_pmf(j.size - k, honest, j.honest_turnout)
            for malicious in range(k + 1):
                pm = binomial_pmf(k, malicious, j.malicious_turnout)
                p = (1 - j.common_outage) * pk * ph * pm
                expected_active += p * (honest + malicious)
                # Wrong evidence is explicitly a separate common-mode event.
                base = p * (1 - j.ambiguous_wrong)
                # Three candidate outcomes: correct, wrong A, wrong B. A, B may
                # correspond to full refund, full release or agreed partial split;
                # no assumption which one is objectively correct in a real dispute.
                if j.independent_dissent == 0:
                    if honest >= j.quorum:
                        correct += base
                    elif malicious >= j.quorum:
                        wrong += base
                    else:
                        no_quorum += base
                else:
                    for votes_correct in range(honest+1):
                        pc = binomial_pmf(honest,votes_correct,1-j.independent_dissent)
                        for votes_wrong_a in range(honest-votes_correct+1):
                            pa = binomial_pmf(honest-votes_correct,votes_wrong_a,F(1,2))
                            votes_wrong_b = honest-votes_correct-votes_wrong_a
                            branch = base*pc*pa
                            if votes_correct >= j.quorum:
                                correct += branch
                            elif votes_wrong_a+malicious >= j.quorum or votes_wrong_b >= j.quorum:
                                wrong += branch
                            else:
                                no_quorum += branch
                stressed = p * j.ambiguous_wrong
                if honest + malicious >= j.quorum:
                    wrong += stressed
                else:
                    no_quorum += stressed
    no_quorum += j.common_outage
    assert correct + wrong + no_quorum == 1
    return {"correct": correct, "wrong": wrong, "no_quorum": no_quorum,
            "capture_selected_keys": capture, "expected_voters": expected_active}


def minimum_turnout_for_exit_target(j: Jury, target: F) -> F | None:
    """Find minimum honest turnout to get conditional no quorum <= target.

    Exact search on a 1 bp grid. Impossible when common outage or malevolent
    non-participation alone exceeds the threshold; no new keys after funding.
    """
    target = prob(target)
    if jury_outcomes(replace(j, honest_turnout=F(1)))["no_quorum"] > target:
        return None
    low, high = 0, 10_000
    while low < high:
        mid = (low + high) // 2
        if jury_outcomes(replace(j, honest_turnout=F(mid,10_000)))["no_quorum"] <= target:
            high = mid
        else:
            low = mid + 1
    return F(low,10_000)


def lottery(pool: int, seats: int, disputes: int, wage: int, review_minutes: int,
            availability_hours: int, target_reviews: F = F(2)) -> dict[str, F | int]:
    """Uniform lottery across eligible keys per dispute, independent draws per case.

    Does not assert unique humans, guarantee time slot overlap or actual payment.
    """
    for x, name in ((pool, "pool"), (seats, "seats"), (disputes, "disputes"),
                    (wage, "wage"), (review_minutes, "review minutes"),
                    (availability_hours, "availability hours")):
        nonnegative(x, name)
    if not 1 <= seats <= pool or review_minutes < 1:
        raise ValueError("invalid lottery")
    target_reviews = F(target_reviews)
    if target_reviews < 0:
        raise ValueError("negative target reviews")
    p = F(seats, pool)
    p0 = (1 - p) ** disputes
    p1 = binomial_pmf(disputes, 1, p)
    expected = disputes * p
    active_minutes = expected * review_minutes
    return {"expected_reviews": expected, "prob_zero_reviews": p0,
            "prob_at_least_two_reviews": 1 - p0 - p1,
            "expected_income_sat": expected * wage,
            "gross_sat_per_actual_review_hour": F(60 * wage, review_minutes),
            "expected_active_minutes": active_minutes,
            "gross_sat_per_availability_hour": expected * wage / availability_hours
            if availability_hours else F(0),
            "minimum_disputes_for_target": ceil(target_reviews * pool / seats)}


def minimum_monthly_trades(disputes: int, rate: F) -> int | None:
    nonnegative(disputes, "disputes")
    rate = prob(rate)
    return 0 if disputes == 0 else ceil(F(disputes) / rate) if rate else None


@dataclass(frozen=True)
class Costs:
    amount_sat: int = 50_000_000
    operator_bp: F = F(2)  # 2 basis points = 0.02%
    operator_floor_sat: int = 0
    cooperative_network_sat: int = 3000
    incremental_dispute_network_sat: int = 2000
    wage_per_juror_sat: int = 10_000
    ln_reward_fee_bp: F = F(10)
    dispute_rate: F = F(1, 100)
    buyer_cost_share: F = F(1, 2)
    buyer_bond_bp: F = F(100)
    seller_bond_bp: F = F(100)
    annual_capital_cost: F = F(5, 100)
    cooperative_lock_days: int = 3
    disputed_lock_days: int = 14
    exit_loss_fraction: F = F(0)  # extra irrevocable loss on no-quorum; separately amend
    wrong_loss_fraction: F = F(1)  # conditional principal at risk under wrong outcome
    buyer_wrong_share: F = F(1, 2)
    outside_buyer_cost_sat: int = 0
    outside_seller_cost_sat: int = 0
    outside_buyer_expected_loss_sat: int = 0
    outside_seller_expected_loss_sat: int = 0

    def validate(self) -> None:
        for f in fields(self):
            if f.name.endswith("_sat") or f.name.endswith("_days"):
                nonnegative(getattr(self, f.name), f.name)
        if self.amount_sat == 0:
            raise ValueError("principal must be positive")
        if self.disputed_lock_days < self.cooperative_lock_days:
            raise ValueError("disputed lock cannot be shorter")
        for label in ("dispute_rate", "buyer_cost_share", "annual_capital_cost",
                      "exit_loss_fraction", "wrong_loss_fraction", "buyer_wrong_share"):
            prob(getattr(self, label))
        for label in ("operator_bp", "ln_reward_fee_bp", "buyer_bond_bp", "seller_bond_bp"):
            if not 0 <= getattr(self, label) <= 10_000:
                raise ValueError(f"{label} outside 0..10000")


def cost_sat(amount: int, bp: F) -> int:
    return ceil(F(amount) * bp / 10_000)


def contract_costs(j: Jury, c: Costs) -> dict[str, F | int | bool]:
    c.validate()
    outcomes = jury_outcomes(j)
    d, share, amount = c.dispute_rate, c.buyer_cost_share, c.amount_sat
    operator_fee = max(c.operator_floor_sat, cost_sat(amount, c.operator_bp))
    jury_budget = j.size * c.wage_per_juror_sat
    # Reserve for all jurors, not only those who turn up.
    # Expected expenses may be lower; don't promise an unpaid quorum.
    ln_fee = cost_sat(jury_budget, c.ln_reward_fee_bp)
    cooperative_fee = operator_fee + c.cooperative_network_sat
    incremental_dispute_fee = jury_budget + ln_fee + c.incremental_dispute_network_sat
    expected_fee = F(cooperative_fee) + d * incremental_dispute_fee
    disputed_fee = cooperative_fee + incremental_dispute_fee
    days = (1 - d) * c.cooperative_lock_days + d * c.disputed_lock_days
    buyer_bond, seller_bond = cost_sat(amount, c.buyer_bond_bp), cost_sat(amount, c.seller_bond_bp)
    # Buyer principal plus refundable buyer bond; seller bond only. Inventory
    # capital or shipping may be entered separately in economic opportunity cost.
    buyer_liquidity = F(amount + buyer_bond) * c.annual_capital_cost * days / 365
    seller_liquidity = F(seller_bond) * c.annual_capital_cost * days / 365
    expected_loss = d * amount * (outcomes["wrong"] * c.wrong_loss_fraction
                                    + outcomes["no_quorum"] * c.exit_loss_fraction)
    buyer_burden = expected_fee * share + buyer_liquidity + expected_loss * c.buyer_wrong_share
    seller_burden = expected_fee * (1 - share) + seller_liquidity + expected_loss * (1-c.buyer_wrong_share)
    outside_b = c.outside_buyer_cost_sat + c.outside_buyer_expected_loss_sat
    outside_s = c.outside_seller_cost_sat + c.outside_seller_expected_loss_sat
    return {"operator_fee_sat": operator_fee, "cooperative_fee_sat": cooperative_fee,
            "jury_budget_sat": jury_budget, "ln_fee_budget_sat": ln_fee,
            "incremental_dispute_fee_sat": incremental_dispute_fee,
            "disputed_fee_sat": disputed_fee, "expected_fee_sat": expected_fee,
            "expected_fee_bp": expected_fee / amount * 10_000,
            "disputed_fee_bp": F(disputed_fee, amount) * 10_000,
            "buyer_bond_sat": buyer_bond, "seller_bond_sat": seller_bond,
            "expected_lock_days": days,
            "buyer_liquidity_cost_sat": buyer_liquidity,
            "seller_liquidity_cost_sat": seller_liquidity,
            "expected_wrong_principal_loss_sat": d * amount * outcomes["wrong"] * c.wrong_loss_fraction,
            "expected_no_quorum_exit_loss_sat": d * amount * outcomes["no_quorum"] * c.exit_loss_fraction,
            "buyer_expected_burden_sat": buyer_burden,
            "seller_expected_burden_sat": seller_burden,
            "both_parties_prefer_protection": buyer_burden < outside_b and seller_burden < outside_s,
            "buyer_break_even_outside_cost_sat": buyer_burden,
            "seller_break_even_outside_cost_sat": seller_burden}


def fraud_ev(gain_sat: int, bond_sat: int, detection: F, attack_cost_sat: int) -> dict[str, F | int | None]:
    """Successful fraud returns gain; detected fraud returns no gain and loses bond."""
    for x, label in ((gain_sat, "gain"), (bond_sat, "bond"), (attack_cost_sat, "cost")):
        nonnegative(x, label)
    p = prob(detection)
    ev = (1 - p) * gain_sat - p * bond_sat - attack_cost_sat
    # Strictly negative, not merely zero. No finite bond works for p=0 if EV>=0.
    minimum = max(0, ((1 - p) * gain_sat - attack_cost_sat) // p + 1) if p else (0 if ev < 0 else None)
    return {"ev_sat": ev, "minimum_strict_deterrent_bond_sat": minimum}


def sybil_ev(honest_pool: int, fake_keys: int, jury_size: int, cases: int, wage_sat: int,
             stake_per_key_sat: int, annual_capital_cost: F, days: int,
             effort_cost_per_assignment_sat: int, cost_per_key_sat: int,
             objectively_slashable_probability: F = F(0)) -> dict[str, F | int]:
    """Reward farming stress; no claim that one key == one person.

    Assumes admitted keys eligible equally and no other attackers; slashing risk
    is per key over horizon, only for objectively demonstrated rule violations.
    Not a mechanism to confiscate for dissent.
    """
    for x, label in ((honest_pool, "honest pool"), (fake_keys, "fake keys"),
                    (jury_size, "jury size"), (cases, "cases"), (wage_sat, "wage"),
                    (stake_per_key_sat, "stake per key"), (days, "days"),
                    (effort_cost_per_assignment_sat, "effort cost"), (cost_per_key_sat, "key cost")):
        nonnegative(x, label)
    if not 1 <= jury_size <= honest_pool + fake_keys:
        raise ValueError("invalid pool")
    picks = F(cases * jury_size * fake_keys, honest_pool + fake_keys)
    bonded = fake_keys * stake_per_key_sat
    capital = bonded * prob(annual_capital_cost) * days / 365
    slash = bonded * prob(objectively_slashable_probability)
    income = picks * wage_sat
    expense = capital + slash + fake_keys * cost_per_key_sat + picks * effort_cost_per_assignment_sat
    return {"expected_assignments": picks, "required_bond_liquidity_sat": bonded,
            "expected_reward_sat": income, "expected_cost_sat": expense,
            "ev_sat": income - expense}


def fee_farming_ev(jury_size: int, expected_controlled_keys: F, wage_sat: int,
                   attacker_fee_share: F, platform_sat: int, network_sat: int,
                   attack_effort_sat: int) -> F:
    """Does a party gain by manufacturing a dispute solely to recover reward shares?

    Uses a hypothetical expected number of controlled paid seats. If the attacker
    funds 100% of jury wages, receiving their own wages cannot create profit.
    No speculative theft or bribery benefit included.
    """
    for x, label in ((jury_size, "jury size"), (wage_sat, "wage"),
                    (platform_sat, "platform fee"), (network_sat, "network fee"),
                    (attack_effort_sat, "attack effort")):
        nonnegative(x, label)
    if not 0 <= expected_controlled_keys <= jury_size or jury_size < 1:
        raise ValueError("invalid controlled keys")
    return (expected_controlled_keys * wage_sat
            - prob(attacker_fee_share) * (jury_size * wage_sat + platform_sat + network_sat)
            - attack_effort_sat)


def decimal(x: F) -> str:
    """Presentation only; exact fraction retained independently."""
    with localcontext() as ctx:
        ctx.prec = 18
        return str(Decimal(x.numerator) / Decimal(x.denominator))


def encode(value):
    if isinstance(value, F):
        return {"exact": f"{value.numerator}/{value.denominator}", "decimal": decimal(value)}
    if hasattr(value, "__dataclass_fields__"):
        return {f.name: encode(getattr(value, f.name)) for f in fields(value)}
    if isinstance(value, dict):
        return {k: encode(v) for k, v in value.items()}
    if isinstance(value, (tuple, list)):
        return [encode(v) for v in value]
    return value


def scenario_matrix() -> list[dict]:
    profiles = {
        "ordinary_hypothesis": (10, F(9, 10), F(1, 1000), F(1, 100)),
        "correlated_outage": (10, F(9, 10), F(1, 20), F(1, 100)),
        "hostile_pool_and_evidence": (30, F(4, 5), F(1, 1000), F(1, 10)),
    }
    # Single arbiter is a research comparator, not a CypherLab option.
    rows = []
    for amount, (n,q), rate, (label, profile) in product(
            AMOUNTS, ((1,1),(7,5),(10,7)), (F(1, 1000), F(1,100), F(5,100)),
            profiles.items()):
        bad, turnout, outage, ambiguous = profile
        j = Jury(bad=bad,size=n,quorum=q,honest_turnout=turnout,
                 common_outage=outage,ambiguous_wrong=ambiguous)
        c = Costs(amount_sat=amount,dispute_rate=rate)
        outcome = jury_outcomes(j)
        costs = contract_costs(j,c)
        rows.append({"scenario":label,"jury":j,"cost_inputs":c,
                     "conditional_on_dispute":outcome,"costs":costs,
                     "prob_wrong_per_trade":rate*outcome["wrong"],
                     "prob_no_quorum_per_trade":rate*outcome["no_quorum"],
                     "readiness_with_five_standbys":invitation_readiness(n+5,n,turnout,outage),
                     "operational_design":n >= 7})
    return rows


def build_report(args) -> dict:
    j = Jury(pool=args.pool,bad=args.bad,size=args.jury,quorum=args.quorum,
             honest_turnout=args.turnout,malicious_turnout=args.malicious_turnout,
             common_outage=args.common_outage,ambiguous_wrong=args.ambiguous_wrong,independent_dissent=args.independent_dissent)
    c = Costs(amount_sat=args.amount_sat,operator_bp=args.operator_bp,
              wage_per_juror_sat=args.wage_sat,dispute_rate=args.dispute_rate,
              cooperative_network_sat=args.cooperative_network_sat,
              incremental_dispute_network_sat=args.dispute_network_sat,
              buyer_cost_share=args.buyer_share,buyer_wrong_share=args.buyer_wrong_share,
              wrong_loss_fraction=args.wrong_loss_fraction,exit_loss_fraction=args.exit_loss_fraction,
              annual_capital_cost=args.capital_cost,cooperative_lock_days=args.cooperative_lock_days,
              disputed_lock_days=args.disputed_lock_days,buyer_bond_bp=args.buyer_bond_bp,
              seller_bond_bp=args.seller_bond_bp,ln_reward_fee_bp=args.ln_reward_fee_bp,
              operator_floor_sat=args.operator_floor_sat,
              outside_buyer_cost_sat=args.outside_buyer_cost_sat,
              outside_seller_cost_sat=args.outside_seller_cost_sat,
              outside_buyer_expected_loss_sat=args.outside_buyer_loss_sat,
              outside_seller_expected_loss_sat=args.outside_seller_loss_sat)
    outcomes = jury_outcomes(j)
    costs = contract_costs(j,c)
    demand = lottery(j.pool,j.size,args.monthly_disputes,c.wage_per_juror_sat,
                     args.review_minutes,args.availability_hours,args.target_reviews)
    targets = [F(1,1000),F(5,1000),F(1,100),F(2,100),F(5,100)]
    operator_cost = args.operator_variable_sat
    fixed = args.operator_monthly_fixed_sat
    # Expected operator contribution excludes arbitration pass-through; assumed
    # revenue per successfully processed cooperative OR disputed trade.
    margin = costs["operator_fee_sat"] - operator_cost
    break_even = ceil(F(fixed,margin)) if margin > 0 else (0 if fixed == 0 and margin >= 0 else None)
    operators = []
    for bp in (F(1), F(2), F(3)):
        fee = max(c.operator_floor_sat,cost_sat(c.amount_sat,bp))
        contribution = fee-operator_cost
        operators.append({"operator_bp":bp,"fee_sat":fee,"contribution_sat":contribution,
                          "break_even_monthly_trades":ceil(F(fixed,contribution))
                          if contribution > 0 else (0 if fixed == 0 and contribution >= 0 else None)})
    for x, label in ((operator_cost,"operator_variable_sat"),(fixed,"operator_monthly_fixed_sat"),
                    (args.sybil_keys,"sybil_keys"),(args.stake_sat,"stake_sat")):
        nonnegative(x,label)
    report = {
        "label": "SYNTHETIC SCENARIOS ONLY; no empirical probabilities or real funds",
        "jury":j,"cost_inputs":c,
        "conditional_on_dispute":outcomes,"costs":costs,
        "prob_wrong_per_trade":c.dispute_rate*outcomes["wrong"],
        "prob_no_quorum_per_trade":c.dispute_rate*outcomes["no_quorum"],
        "minimum_honest_turnout_for_no_quorum_at_most_1pct":minimum_turnout_for_exit_target(j,F(1,100)),
        "dissent_sensitivity":[{"independent_dissent":p,**jury_outcomes(replace(j,independent_dissent=p))}
                               for p in (F(0),F(1,100),F(5,100),F(20,100))],
        "minimum_invitations_before_funding_for_99pct":minimum_invitations(
            j.pool,j.size,j.honest_turnout,j.common_outage,F(99,100)),
        "monthly_demand": demand,
        "monthly_trades_for_target_review_frequency":[
            {"assumed_dispute_rate":rate,
             "trades":minimum_monthly_trades(demand["minimum_disputes_for_target"],rate)}
             for rate in targets],
        "operator": {"variable_cost_sat":operator_cost,"monthly_fixed_sat":fixed,
                     "contribution_sat":margin,"break_even_monthly_trades":break_even,
                     "fee_comparison":operators},
        "fraud_sensitivity":[{"detection":p,**fraud_ev(c.amount_sat,args.stake_sat,p,500)}
                             for p in (F(1,2),F(4,5),F(19,20))],
        "sybil_reward_farming":sybil_ev(j.pool,args.sybil_keys,j.size,args.monthly_disputes,
                                      c.wage_per_juror_sat,args.stake_sat,F(5,100),30,100,100),
        "manufactured_dispute_ev_sat":fee_farming_ev(j.size,F(j.size*args.sybil_keys,j.pool+args.sybil_keys),
                                    c.wage_per_juror_sat,F(1,2),0,c.incremental_dispute_network_sat,500),
        "limits": [
            "Quorum keys != unique people.",
            "Lottery and evidence probabilities are assumptions, not estimated from market data.",
            "Individual honest dissent can be stressed among three outcomes; real correlations are unknown.",
            "No-quorum loss defaults to zero irreversible principal loss, not zero duration or inconvenience.",
            "Wrong-loss and buyer/seller allocation are sensitivity hypotheses.",
            "Pre-funding readiness is not dynamic replacement of funded escrow keys.",
            "Economics alone do not prove protocol security or participation.",
        ],
    }
    if args.matrix:
        report["matrix"] = scenario_matrix()
    return report


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--amount-sat",type=int,default=50_000_000)
    parser.add_argument("--pool",type=int,default=100)
    parser.add_argument("--bad",type=int,default=10)
    parser.add_argument("--jury",type=int,choices=(1,7,10),default=7)
    parser.add_argument("--quorum",type=int,choices=(1,5,7),default=None)
    parser.add_argument("--turnout",type=F,default=F(9,10))
    parser.add_argument("--malicious-turnout",type=F,default=F(1))
    parser.add_argument("--common-outage",type=F,default=F(1,1000))
    parser.add_argument("--ambiguous-wrong",type=F,default=F(1,100))
    parser.add_argument("--independent-dissent",type=F,default=F(0))
    parser.add_argument("--dispute-rate",type=F,default=F(1,100))
    parser.add_argument("--operator-bp",type=F,default=F(2))
    parser.add_argument("--wage-sat",type=int,default=10_000)
    parser.add_argument("--stake-sat",type=int,default=20_000)
    parser.add_argument("--cooperative-network-sat",type=int,default=3000)
    parser.add_argument("--dispute-network-sat",type=int,default=2000)
    parser.add_argument("--buyer-share",type=F,default=F(1,2))
    parser.add_argument("--buyer-wrong-share",type=F,default=F(1,2))
    parser.add_argument("--wrong-loss-fraction",type=F,default=F(1))
    parser.add_argument("--exit-loss-fraction",type=F,default=F(0))
    parser.add_argument("--capital-cost",type=F,default=F(5,100))
    parser.add_argument("--cooperative-lock-days",type=int,default=3)
    parser.add_argument("--disputed-lock-days",type=int,default=14)
    parser.add_argument("--buyer-bond-bp",type=F,default=F(100))
    parser.add_argument("--seller-bond-bp",type=F,default=F(100))
    parser.add_argument("--ln-reward-fee-bp",type=F,default=F(10))
    parser.add_argument("--operator-floor-sat",type=int,default=0)
    parser.add_argument("--outside-buyer-cost-sat",type=int,default=0)
    parser.add_argument("--outside-seller-cost-sat",type=int,default=0)
    parser.add_argument("--outside-buyer-loss-sat",type=int,default=0)
    parser.add_argument("--outside-seller-loss-sat",type=int,default=0)
    parser.add_argument("--operator-variable-sat",type=int,default=2000)
    parser.add_argument("--operator-monthly-fixed-sat",type=int,default=100_000)
    parser.add_argument("--monthly-disputes",type=int,default=29)
    parser.add_argument("--review-minutes",type=int,default=20)
    parser.add_argument("--availability-hours",type=int,default=20)
    parser.add_argument("--target-reviews",type=F,default=F(2))
    parser.add_argument("--sybil-keys",type=int,default=10)
    parser.add_argument("--matrix",action="store_true",help="216 comparative synthetic scenarios")
    args = parser.parse_args(argv)
    expected_quorum = {1:1,7:5,10:7}[args.jury]
    if args.quorum is not None and args.quorum != expected_quorum:
        parser.error("allowed pairs: 1/1 comparator, 5/7, 7/10")
    args.quorum = expected_quorum
    try:
        report = build_report(args)
    except ValueError as exc:
        parser.error(str(exc))
    print(json.dumps(encode(report),ensure_ascii=False,indent=2,sort_keys=True))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
