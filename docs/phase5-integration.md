# Phase 5 — integrate the actual escrow and independent beneficiaries

Research handoff. **Regtest-only, no real funds, no public relays, no production
claims.** The first three Phase 5 levels have now been verified in native Linux: [progressive ladder and actual evidence](phase5-ladder.md). Windows Docker reproduction remains pending. Larger 7/10, transport interruption, and economics are subsequent levels. Do not equate proofs with a production arbitration protocol.

## Objective

On one fresh isolated Core/LND laboratory, execute a Rust-built P2WSH
5-of-7 (and subsequently 7-of-10) escrow using the existing signed jury
transcript and key-binding proof. Pay only the completed, eligible synthetic
jurors, each to its own independently running LND node, after the exact
confirmed payout and the complete Nostr + LND beneficiary proof batch.

The two current experiments already establish constituent capabilities:
- [Phase 3](rust-phase3.md): actual Bitcoin Core checks and confirmed Rust-built escrow.
- [Phase 4](rust-phase4.md): actual seven distinct LND receivers, durable local
  replay guard, and independently verified synthetic dual-key beneficiary proofs.

The first linked synthetic payment ceremony and no-quorum fallback are now verified. It still models one lab operator and synthetic jury timing; no production protocol is proven.

## Sequence (one integrator, independent reviewer)

1. Begin in a fresh named local isolated project, not the existing user's
   funded channels or a previous failed journal. Confirm official Regtest
   genesis, exact runtime topology, no external endpoints.
2. Keep the existing contract/panel policy and real Core acceptance checks.
   Generate ephemeral synthetic identities; retain only the necessary
   test-session signing capability until the beneficiary proof is complete.
   Private keys never go into stdout, receipts, DB exports or Git.
3. Derive the reward plan from the verified signed jury result and actual
   funding outpoint / confirmed payout. No voluntary recipient invention.
   Keep the threshold/fee rules in integer sats; do not convert to fiat.
4. Decode each distinct, OPEN, local Regtest BOLT11 invoice independently.
   Bind actual destination, invoice hash, exact sats, expected juror and
   settlement to a canonical Nostr event. Require the exact matching LND
   identity signature over that event ID. The trusted context comes from
   validated chain/roster/invoice data, never from untrusted event content.
5. Verify the complete batch using the Rust combined verifier. Require
   live Core confirmation and independent route/reserve/budget checks.
   Reserve the exact plan digest, funding outpoint and payout in the
   durable local guard **before** any payment. Record each invoice hash
   once before attempting it. Do not silently substitute another invoice or
   recipient after reservation.
6. Verify each unique payment from sender and its particular recipient
   node; reconcile each receiver, route and integer balance with the exact
   millisatoshi fees. No automatic retry if RPC returns an uncertain result.
   Record the original hash and preserve all evidence. A valid vote is not
   the same thing as a valid delivery, and no quorum is not guilt.

## Launch gate

| Scenario | Required evidence |
|---|---|
| Honest 5/7 dispute | Confirmed escrow, seven distinct node keys if every juror completes, exact proved rewards |
| Honest 7/10 dispute | Same proof with ten distinct eligible nodes if all complete; amount policy remains intact |
| Missing / invalid beneficiary proof | No payment attempts for an incomplete plan |
| Different invoice, key, amount, session or outpoint | Rust and live invoice guard reject before payment |
| Previously claimed payout or outpoint | Durable unique claim rejects before invoice/payment; repeat read-only verification allowed |
| Insufficient liquidity, unavailable route or pending HTLC | Refuse before any payment where detectable |
| Transport failure after one attempted payment | Inspect original sender/receiver hash; STOP with durable journal if uncertain, never repay blindly |
| No quorum / absent jurors | Pre-agreed recovery remains valid; no unsupported claim of guilt or invented rewards |
| Negative Core witness/redirect/replay/timelock scenarios | Prior rejection matrix still passes, valid settlement remains confirmed |
| Privacy | No real user data, seeds, macaroons, credentials, invoices or preimages committed/exported |

First prove one small fresh 5/7 scenario with actual local processes, then
the full matrix. Rust formatting, Clippy, debug/release tests, existing parity
and reference suite must still pass. Publish only verified increments; report
native versus Docker/Windows separately. Future Rust mutating RPC migration
must preserve the independently tested Bitcoin Core/LND behavior. Do not
remove the Python reference or historical evidence to improve language ratios.

## Remaining research (not solved by cryptography alone)

Nostr keys and distinct LND nodes do not establish independent human operators,
unbiased random selection, economic incentives, authentic physical delivery,
privacy against jurors, or distributed exactly-once execution. Measure those
as separate hypotheses. No mainnet use without externally reviewed design,
custody/recovery model, threat analysis and appropriately scoped independent
audit.
