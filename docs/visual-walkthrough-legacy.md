# Historical Phase 5 stress-test walkthrough (100,000-sat principal)

**Historical evidence only.** The deliberately oversized 70,000-sat jury reward was never an economic fee proposal. For the later 0.1% budget and larger amounts, see [the current visual walkthrough](visual-walkthrough.md). These pictures reconstruct the three recorded Phase 5 tests of
24 December 2026. They are diagrams, not screenshots or evidence of real
commercial activity. The identities, votes, evidence and balances are synthetic;
real Bitcoin Core and LND software executed the Regtest transactions. No real
shipment, money, live Nostr relay or independent human judges were involved.

## Read the pictures

- Person = a test participant identified by a public key. Seven pseudonymous
  juror identities were selected; those who voted signed their votes. The buyer
  and seller use synthetic keys too.
- Server = a running Lightning Network Daemon (LND) node. Each juror has a
  distinct receiver node in these experiments. The labels J1–J7 are explanatory,
  grouped by vote/participation, not the original public keys or actual node IDs.
- Orange arrows = principal paid by Bitcoin Core on the private Regtest chain.
  The escrow is funded by the local test wallet, not a real buyer's money.
  The amount shown excludes the separate on-chain fee.
- Green arrows = real Regtest Lightning payments via the buyer node and the router.
  Dashed gray lines represent channels with no reward sent in that case.
- The Lightning reward is separate from the escrow principal. The lab uses
  10,000 test sats per eligible juror, whether they voted for buyer or seller.
  That amount is intentionally a test fixture, **not a viable fee proposal**.

## 1. Can five matching signed votes release the principal and pay the jurors?

![Seven synthetic jurors vote; seller gets 100,000 sats on-chain; all seven receiver nodes get 10,000 sats each via Lightning](../assets/diagrams/experiment-1.svg)

**Question:** Can we connect the very same signed jury and confirmed escrow to
seven different Lightning beneficiaries, rather than pay seven invoices on one
node?

**What happened:** Five jurors voted for the seller, two for the buyer. Bitcoin
Core confirmed the seller's 100,000-sat payout. The software linked each of seven
juror keys to a distinct LND node key and invoice, verified both signatures,
and paid seven distinct invoices for 70,000 sats in total. The routing fee was
7,070 millisatoshis (7.07 sats). The payer's integer channel-balance decrease
was 70,008 sats. Five forbidden Bitcoin spend candidates and twelve modified
proofs were rejected; a duplicate payout reservation was also refused.

**What we learned:** A real Regtest principal payout and separate Lightning
remuneration can be bound to the same synthetic agreement and selected juror
identities. The two dissenting but eligible voters were paid too. This is not
proof of independent or honest human arbitration.

## 2. What happens when three jurors do not turn up?

![Four votes and three missing jurors, pre-agreed delayed recovery splits 100,000 sats equally, four Lightning receiver nodes paid and three unpaid](../assets/diagrams/experiment-2.svg)

**Question:** If the panel requires five matching votes but only four vote,
can the agreement avoid an immediate unauthorized payout or indefinite lock?

**What happened:** The four votes for the seller did not reach quorum. Bitcoin
Core rejected recovery before the six-block relative delay. After the delay,
the pre-agreed recovery distributed 50,000 sats to each participant. Only the
four eligible juror keys were linked to paid invoices, 40,000 test sats total
plus 4,040 millisatoshis routing fees (4.04 sats). The three absent receivers'
balances stayed unchanged.

**What we learned:** Absence prevented a verdict, not the agreed delayed exit.
The 50/50 outcome is the specific recovery template, not a finding of fairness
or an automatic general rule. No real collateral or slashing was demonstrated.

## 3. What happens if a beneficiary proof is incorrect?

![Seller payout remains confirmed; swapped LND signature stops all seven Lightning payments; all invoices remain open and unpaid](../assets/diagrams/experiment-3.svg)

**Question:** Can a mismatched node signature divert the jurors' payment after
Bitcoin Core has already confirmed the escrow payout?

**What happened:** The seller's 100,000-sat payout was confirmed. The test
replaced a beneficiary's LND signature with another beneficiary's signature.
Rust rejected the entire batch before a reward reservation or payment. All
seven invoices remained OPEN and unpaid and no Lightning payment was attempted.
The confirmed Bitcoin transaction stayed confirmed.

**What we learned:** The wrong proof did not divert funds. However, the
mechanism is not atomic across Bitcoin and Lightning: one bad proof can prevent
other eligible jurors from getting paid after the trade is already settled.
This is the failure mode to investigate next, not a production security claim.

## Previous milestone: did seven separate Lightning nodes work at all?

![Nine separate LND processes, eight funded channels and seven distinct receiving nodes each credited 10,000 sats](../assets/diagrams/experiment-transport.svg)

Phase 4 independently tested transport before tying the invoices to a jury or
escrow. One payer, one router and seven separate recipient nodes were started
on a fresh local chain. Seven payment hashes settled, with each receiver gaining
10,000 sats. Phase 5 added the link to the actual signed agreement and payout.

## Evidence, not promises

- [Phase 5 recorded result counts and report digests](evidence/phase5-native-aggregate.json)
- [Phase 5 detailed test procedure and boundaries](phase5-ladder.md)
- [Phase 4 evidence](evidence/phase4-native-aggregate.json) and [procedure](independent-jurors.md)
- [Diagram provenance and upstream protocol references](../assets/diagrams/README.md)
- [Windows/Docker verification queue](verification-queue.md): Phase 4 and 5
  actual native Linux runs passed; Windows/Docker execution remains untested.

Not yet demonstrated: meaningful delivery evidence, independently operated
human jurors, real economic incentives, availability under real attacks,
production custody safety or mainnet readiness. The visual illustrations do
not change the code, measurements or underlying evidence.
