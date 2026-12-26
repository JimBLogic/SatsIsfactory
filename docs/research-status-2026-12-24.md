# SatsIsfactory research status — 24 December 2026

> Dated snapshot retained unchanged in substance. Later verification is in the [current visual overview](visual-overview.md) and [chronological history](history/README.md).

**Research objective.** Explore whether two strangers can agree to lawful
goods or services in bitcoin with voluntarily selected protections,
verifiable terms, transparent costs and a credible recovery path without
depending on a single mandatory intermediary. No new token, no real funds.
This is experimental software, not an available trading service or an
insurance product.

This dated record covers the published evidence through
[`dc2cd39`](https://github.com/JimBLogic/SatsIsfactory/commit/dc2cd396a85887e99cf46ea2a9ba307effabc63f).
Historical results remain linked to their original reports. This record
does not combine independent experiments into a single production workflow.

## 1. How the proposed service fits together

[![From signed listing to independently readable agreement](../assets/diagrams/portable-agreement-flow.svg)](portable-agreement-a.md)

- **Discovery:** a seller can use a NIP-99 signed listing. A public key
  establishes key control, not a legally identified or trustworthy person.
- **Agreement:** the buyer and seller sign the exact immutable listing
  reference, integer sats, review conditions, capped expenses and bounded
  withdrawal/recovery rules. A coordinator cannot silently alter them.
- **Principal:** choose direct cooperative payment when protection adds
  insufficient value, or native Bitcoin escrow if both parties agree.
  Bitcoin enforces spending conditions, not physical delivery or quality.
- **Evidence:** receipt and product acceptance are distinct. A signed
  delivery assertion is not a verdict. Minimize data before transmission,
  separate a private original from the reviewer derivative, and scope grants
  to the case, recipient, purpose and duration.
- **Review:** 7 voting seats with 5 matching, or 10 with 7 matching, are
  research candidates. Review compensation is independent of vote direction.
  A non-quorum or inconclusive result is a referral, not automatic fault.
- **Reward:** separate optional availability reservations and fixed review
  rewards in sats, paid through Lightning only when a future actual
  settlement test demonstrates the corresponding entitlement and receipt.
- **Privacy:** discovery can be public, but payer, addresses, tracking and
  evidence are private and purpose-limited. Never publish buyer histories.
- **Recovery:** the whole service must remain bounded if a coordinator
  fails, supply is insufficient or a grant cannot be opened. Local
  artifact portability and actual Bitcoin spendability are separate gates.

Read the [open-commerce rationale](open-commerce-and-trust.md) and
[24-architecture comparison](bitcoin-payment-architecture-comparison.md).
BTCPay, RoboSats, Mostro, Bisq, Nostr commerce, ecash/federations, Ark and
native escrow have different trust, custody, settlement and availability
tradeoffs. The comparison is research, not a third-party runtime audit or
a first-of-its-kind claim.

## 2. Evidence ladder: what we actually ran

| Gate | Hypothesis | Observed evidence | Remaining limitation |
|---|---|---|---|
| Historical Rust/Regtest | Exact monetary behavior and native protocol transactions | Rust parity and local Core/LND cases, including historical Windows reproduction | Not production security or current integrated Windows proof |
| N01 | One case can link terms, principal and distinct reward receipts | One synthetic native Linux Regtest case: 50m principal, 49,994 sats rewards to seven LND recipients; direct measured cost 0.104662098% | No real parties, no updated 7/10 or inconclusive payment path |
| N02-A | Known identifying fields can be removed from a fictional derivative | Two image formats, 48/48 video frame masks, bounded metadata controls | Not general redaction or proof of authentic video |
| N02-B | Local integrity and recipient-specific encryption can be checked | 45 local assertions, encrypted file and seven NIP-17/NIP-59 envelopes | No real relay/storage, capture or human witness proof |
| N02-C | Referral and earned-review liability can remain separate | 41 policy assertions, 23-record journal, 11 ledger tests | Local synthetic accounting, no authenticated distributed recovery |
| A1 | A bilateral signed agreement is portable | 17 unit tests, five signed events/four roles, separate copied-bundle readback | Fixed fixture, local synthetic trust anchor, no payment |
| A2 | B can interpret a retained contract after A stops | Actual owned local processes, A terminated before B import, 17 unit +1 integration, ten expected stops | Same host/controller, retained export required |
| A3 | B can receive a new narrow private grant and sign receipt | NIP-44 v2, 18 unit +2 integration, sixteen expected stops, prior contract unchanged | Fictional text, owner available, no real media or remote transport |
| B1 | Standby and activated review rewards can be accounted for exactly | 8,000 seeded trajectories, 15 unit +1 integration per profile, 32 regimes, exact payer splits | No live participants, market demand or actual fund movement |

Evidence: [N01](satsisquorum-n01.md), [N02-A](satsisquorum-n02-redaction.md),
[N02-B](satsisquorum-n02b-continuity.md), [N02-C](satsisquorum-n02c-handoff.md),
[A1](portable-agreement-a.md), [A2](portable-handoff-a2.md),
[A3](portable-evidence-a3.md), [B1](standby-market-b1.md).
Counts overlap and have different units, so never add them into a security
score. The [full history](history/README.md) records each commit and gate.

[![Local coordinator interruption](../assets/diagrams/portable-handoff-a2.svg)](portable-handoff-a2.md)

[![Restricted evidence grant](../assets/diagrams/portable-evidence-a3.svg)](portable-evidence-a3.md)

The A3 positive fixture delivers an allowlisted derivative. Its intentional
overbroad negative fixture can reach B's memory before schema rejection:
recipient filtering cannot undo disclosure. NIP-44 logical expiry does
not erase previously available keys or plaintext. The public verifier
checks signed receipt consistency, not the physical truth or historical
decryption act.

## 3. Recent economic decisions and hypotheses

### Voluntary fixed-sat offers

Agree a fixed sats-per-review amount rather than paying a percentage of the
trade to a juror. The UI for contracting parties shows the maximum reserve,
estimated network/other costs, and the total fraction of principal. A
public board need only show the fixed reward, coarse task type, estimated
effort, time window and objective eligibility; avoid exposing principal,
payer identities, private evidence or delivery details.

A 7-seat / 5-matching panel is the minimum studied protection; 10-seat /
7-matching is a higher protection candidate, not an automatic rule based
solely on sale price. Do not silently downgrade an agreed quorum. Separate
the cost warning from observed availability. The reward-reserve-only
prototype colors ≤0.5% green, >0.5–1% amber, >1% red; an actual quote must
include every other cost and the parties' cap. No synthetic probabilities
are presented as actual market demand.

A voluntary fixed offer can be increased only within transparent,
bounded, jointly authorized terms. Reconfirm explicit reviewer acceptance
for any revised offer. If a call is underfilled, do not automatically
fund, pay, shrink the panel, punish either party, or restart indefinitely.
A justified retry cost is limited to pre-agreed, documented incremental
expenses; scarcity itself is no one's proven fault.

### Availability as an optional service

[![Availability and activated review accounting](../assets/diagrams/standby-market-b1.svg)](standby-market-b1.md)

- **Under demand:** seek a panel only on a dispute. Lower baseline expense,
  potentially longer delay/failed recruitment.
- **Reserved availability:** randomly select eligible willing primaries
  plus substitutes and agree a short, light availability duty. A qualifying
  check-in can earn a small fixed amount without a dispute. A valid
  completed, timely review earns the stated maximum including the minimum.
  No fee merely for signing up, no stake to buy a selection chance, no
  vote-dependent reward.
- **No dispute:** buyer acceptance in the fixture closes the separate
  review budget and earns only qualifying minimum credits. No automatic
  principal transfer follows from that message.
- **Dispute:** complete evidence first; activate consenting reviewers,
  allow grace and ranked substitutes before freezing the roster. After
  freeze, no silent replacement or double vote. A missing/wrong report
  refers, preserves valid earned credit and keeps principal neutral.
- **Partial work:** any lesser credit must be agreed in advance and tied
  to verified meaningful work. The B1 1,500 sats partial amount is a
  hypothetical fixture, not a recommended live tariff.
- **Accessibility and abuse:** no surveillance, forced continuous guard
  duty or assumption that CAPTCHA proves uniqueness or honesty. Keep
  check-ins minimal and consensual, limit incompatible commitments,
  use objective notice and grace. Do not forfeit automatically for
  ambiguous technical failures. The same reviewer pool can share outages.

Draft timing proposal, separate from the B1 fixed logical deadline:
buyer evidence within 12 hours from acknowledged certified receipt
(or mutually agreed alternative); 6 hours for review after complete
evidence and acceptance by the roster; optional bounded 12-hour fallback.
A live unboxing could use a prearranged short window instead. These are
hypotheses, not actual human response times or real contract timelocks.

### Bounded inverse slider

The parties can choose more guaranteed availability reward with a lower
maximum, or a smaller minimum with a higher activated reward. Four fixed
candidate presets avoid extreme offers and must be displayed with both
ends. All numbers are satoshis, inclusive totals:

| Min / max | 7+2 no dispute | 7 complete + two idle | Conservative 9×max | 10+2 no dispute | 10 complete + two idle | Conservative 12×max |
|---|---:|---:|---:|---:|---:|---:|
| 750 / 5,000 | 6,750 | 36,500 | 45,000 | 9,000 | 51,500 | 60,000 |
| 500 / 5,500 | 4,500 | 39,500 | 49,500 | 6,000 | 56,000 | 66,000 |
| 250 / 6,000 | 2,250 | 42,500 | 54,000 | 3,000 | 60,500 | 72,000 |
| 100 / 6,500 | 900 | 45,700 | 58,500 | 1,200 | 65,200 | 78,000 |

B1 verified the central 250/6,000 ledger profile; alternate values were
verified as quote arithmetic only. Reserve is a ceiling, not money paid.
The user-provided 2,075 sats/USD and US federal minimum wage were
used only as an illustrative effort comparison in discussion, not as the
protocol's economic unit, a legal classification or a proven market rate.
See [US Department of Labor](https://www.dol.gov/general/topic/wages/minimumwage).

### Sponsored protection

Buyer, seller or both may voluntarily contribute to the separate review
reserve. A seller can offer to cover review expense as a commercial
signal, never as proof of quality or a right to choose the decision.
The buyer's share in basis points is agreed beforehand; B1 tested 0,
3,333, 5,000 and 10,000. Floor the buyer's amount, assign the remainder to
seller, and refund unused amounts to the original contributors according
to the same explicit arithmetic. Selection and vote inputs do not depend
on the payer. Actual payments and contractual enforceability are pending.

## 4. What the next tests must establish

| Gate | Proposed test | Pass / stop rule |
|---|---|---|
| B2-a | Compare all four slider profiles with paired seeds and inputs | Exact accounting, cost warning and no fabricated reward-to-acceptance relationship |
| B2-b | 7/10 with 0–3 substitutes, scarcity and correlated absence | Never shrink quorum; no duplicate role; underfilled/referral remains safe |
| B2-c | 250/1,000/3,000 availability sensitivity and 6/12-hour logical windows | Separate availability and work; deadlines checked as model, not real clocks |
| B2-d | Reoffer 5,000→6,000→7,500 under signed cap/expiry and fresh consent | One offer version active, no unilateral increase, no charge for failed recruitment |
| B2-e | Buyer/seller sponsorship and unused reserve | Integer conservation, no effect on reviewer selection or verdict |
| A/B integration | Authenticated evidence scope and reviewer consent into a real isolated next case | No private data leakage, no principal disposition without authorized settlement, stale or ambiguous state stops |
| Bitcoin / Lightning | Pre-agreed substitute signing rights, recovery and unique reward receipts | Actual isolated Regtest proof only; no mainnet |
| Windows | Reproduce documented tests chronologically | Real Windows logs; never relabel Linux as Windows |
| Behavioral / legal | Consented human trials of workload, availability and reward acceptance; assess real legal obligations | Measured results, no assumption that a donation label grants exemption |

Only the B1 tests above are verified in this snapshot. Other tests may
be performed subsequently; the decision record will link the new reports.
No actual people, funds, public relays, independent operators or legal
classification proven. Keep [verification queue](verification-queue.md)
and [history](history/README.md) as the authoritative chronology.
