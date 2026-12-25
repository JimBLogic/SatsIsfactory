# B2 — Standby market sensitivity and bounded reoffers

**25 December update:** [Windows reproduction evidence](windows-verification-2026-12-25.md) covers this experiment's verified local scope, not production readiness.

**24 December 2026 | PASS for offline synthetic accounting; NOT TESTED for
human participation, live evidence, Bitcoin or Lightning integration.**

[![B2: how availability, panel size and time interact](../assets/diagrams/standby-b2-summary.svg)](../assets/diagrams/standby-b2-summary.svg)

## Question and method

Can a two-tier fixed sat offer (availability and inclusive full-review reward)
give both parties a predictable maximum budget while leaving volunteers
free to opt in? How do panel size, standby count and deadline change the
trade-off? B2 is a separate Rust experiment, not an upgrade to the spend path.

| Factor | Values |
|---|---|
| Reward profiles (minimum / maximum each) | 750/5,000; 500/5,500; 250/6,000; 100/6,500 sats |
| Additional sensitivity, not slider positions | 1,000/6,000; 3,000/6,000 sats |
| Primary panel and completion threshold | 7 (5); 10 (7) |
| Standbys | 0, 1, 2, 3 |
| Logical review window | 360 or 720 minutes, exclusive upper boundary |
| Candidate opt-in assumption | 2% or 5%; same draws for every reward profile |
| Common unavailability | absent / modeled 10% common-outage event |
| Sponsor shares | buyer 0%, 33.33%, 50%, 100%; seller remainder |

384 configurations × 250 shared seeded synthetic inputs = 96,000 case records,
not 96,000 independent observations. Each input contains 500 synthetic
candidate positions, uniform response delay 0–899 minutes, 3–30 minutes
review duration, 20% nominal disputes, 90% complete evidence, and 90% full /
5% partial / 5% no recorded review work. These are assumptions, not measured
rates. A common outage affects every selected position together.
The fixed input set contained 43 dispute cases out of 250.

The input order is a local random-fixture order with no persistent identity;
this is not a fair authenticated lottery. The model looks at a complete
batch of check-ins, prioritizes primaries and then standbys before freeze.
It is not a causal live scheduler. It requires all offered slots to opt in,
including standbys, before admission; this conservative requirement is a
choice, not a protocol law.

## What changed

- Availability is paid for qualified check-in, not merely registration.
  No dispute: there is no full-review credit.
- A valid completed review earns the promised maximum **including** the
  minimum. A partial credit in this model is max(minimum, 1,500), capped at
  the maximum; it is an unvalidated policy option, not an automatic penalty.
- Before freeze, substitute by ordered standby positions. After freeze, do
  not replace a signer. A completion threshold is **not** a ballot agreement,
  verdict or Bitcoin spend authorization. Incomplete evidence or insufficient
  reviews lead to modeled referral, not guilt or forced financial disposition.
- Never pay an unselected candidate; no automatic forfeiture.
  The experiment contains no principal release or payment code.

## Reward sensitivity

For 7 primaries + 2 standbys, assuming all check in and (if needed) seven
complete reviews:

| Min / max each (sats) | No dispute | Seven complete reviews | Conservative reserve |
|---|---:|---:|---:|
| 750 / 5,000 | 6,750 | 36,500 | 45,000 |
| 500 / 5,500 | 4,500 | 39,500 | 49,500 |
| 250 / 6,000 | 2,250 | 42,500 | 54,000 |
| 100 / 6,500 | 900 | 45,700 | 58,500 |
| 1,000 / 6,000 | 9,000 | 44,000 | 54,000 |
| 3,000 / 6,000 | 27,000 | 48,000 | 54,000 |

Reserve = (primaries + standbys) × max. Actual no-dispute cost = qualifying
check-ins × min. Full-panel case = n × max + standby check-ins × min.
The conservative reserve is a ceiling, not money spent.

For the 250/6,000 profile and a 2,070-sat illustrative network fee allowance
(not an actual fee measurement):

| Principal (sats) | 7+2 no dispute / completed / reserve incl. allowance | 10+2 no dispute / completed / reserve incl. allowance |
|---|---|---|
| 10,000,000 | 0.0432% / 0.4457% / 0.5607% | 0.0507% / 0.6257% / 0.7407% |
| 50,000,000 | 0.00864% / 0.08914% / 0.11214% | 0.01014% / 0.12514% / 0.14814% |
| 100,000,000 | 0.00432% / 0.04457% / 0.05607% | 0.00507% / 0.06257% / 0.07407% |

Do not confuse a fee cap with actual payout. For a strict 0.1% total cap,
7+2 at 50m fails initial admission under 250/6,000 and the modeled fee
allowance even though completed-review cost could be below the cap.
A negotiated lower quote, larger explicit cap, or no trade is required.

## Observed synthetic trade-off

At 2% opt-in, 12h, no common outage, 250/6,000 profile:

| Panel | Standbys | Unfilled / 250 | Disputes admitted | Completion threshold / admitted disputes |
|---|---:|---:|---:|---:|
| 7 | 0 | 37 | 38 | 6/38 |
| 7 | 1 | 57 | 34 | 14/34 |
| 7 | 2 | 83 | 27 | 16/27 |
| 7 | 3 | 110 | 25 | 15/25 |
| 10 | 0 | 110 | 25 | 3/25 |
| 10 | 1 | 143 | 17 | 5/17 |
| 10 | 2 | 173 | 14 | 5/14 |
| 10 | 3 | 193 | 12 | 6/12 |

At 5% opt-in, two standbys, all 250 offers filled in this fixture.
Of 43 disputed cases, the 6h window produced 0 completion thresholds for
both panel sizes; the 12h window produced 20/43 (7) and 15/43 (10).
With the common outage assumption this fell to 19/43 and 14/43.
This **does not** establish a 12h service standard: the uniform 15-hour
response-delay distribution was deliberately severe. Start with a flexible
12h logical fallback while calibrating actual check-ins; do not promise
timely human reviews. No observed price elasticity: reward profiles use
identical opt-in draws, so changing rewards changes only accounting.

## Reoffers and sponsor consent

24 cap/panel/standby combinations evaluate 5,000 → 6,000 → 7,500 sats
maximum, same 250 minimum and same locked cap. Both parties must consent
to the exact new version, with fresh opt-ins and before freeze/deadline.
The model stops on refusal, stale consent, cap overflow, exhausted attempts
or insufficient remaining budget, including prior credits. It never silently
reduces quorum or enlarges cap. These are modeled consent flags, not signed
agreements. No penalty for an unfilled offer.

Example: 7+2 costs 47,070 sats at the first quote, 56,070 on the second,
69,570 on the third (includes illustrative 2,070 buffer). A 50,000 cap admits
the first but blocks the second; 90,000 fits all three. For initial admission
the same cap calculation applies before making any offer.

The four sponsor splits conserve sats with integer rounding. Example 54,000
reserve, 33.33% buyer: 17,998 buyer / 36,002 seller. With 2,250 earned,
749/1,501 paid and 17,249/34,501 unused respectively. These are accounting
allocations, not Lightning transfers. Funding policy has no influence on
the simulated selection outcome.

## Verification and next gate

- Linux Rust 1.100.1, locked offline deps, fmt and Clippy PASS; 15/15 focused
  tests in debug and release. Cases: cutoff, incomplete evidence, substitution,
  outage, shortage, partial, caps, fresh consent, revision limit and splits.
- 96,000 unique case keys, 384 aggregate rows, 384,000 sponsor conservation
  checks independently read back. Two runs produced byte-identical aggregate
  and case-log files. [Receipt](evidence/standby-b2-receipt.json) ·
  [Aggregate](evidence/standby-b2-aggregate.json) ·
  [Rust reproduction instructions](../experiments/satsisquorum-standby-sensitivity/README.md).
- No network, human data, actual signatures, Bitcoin settlement or Lightning
  payments in B2. The case log is generated locally rather than checked in.
  Principal safety is not tested by a model without a principal transaction.
- Next: independently verify dynamic enrollment and real-time pre-freeze
  scheduling, then measure consented human check-ins and time with a
  pilot. A separate Regtest integration must bind the actual final signer set,
  pre-agreed recovery, and independently confirmed Lightning credits. Never
  assume an offchain substitute can replace an onchain key.
