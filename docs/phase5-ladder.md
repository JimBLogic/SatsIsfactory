# Phase 5 — progressive linked Regtest experiments

**Experimental, isolated Regtest only. Never use real funds.** No new public
relay, external wallet, exchange, production assurance, or token. We increase
one property at a time; a failed prerequisite stops that run, retains its
journal and must not be resolved by a repeated payment or network reset.

Each scenario runs in its own named, isolated 10-container topology (one
Bitcoin Core 32.1 and nine LND v0.21.8-beta) with a new one-attempt journal.
The original Phase 3 and Phase 4 projects are not reused or modified. Native
Linux proof uses official checksum-matched Core/LND executables, explicit
loopback endpoints and Bitcoin RPC polling; it is not Docker/ZMQ evidence.
The final Docker Compose model is validated separately; Windows execution
will be queued until the user can test it.

**New to the experiment?** [Historical participant-and-node diagrams](visual-walkthrough-legacy.md). The [technical milestone diagram](../assets/diagrams/phase5-ladder.svg) is a compact summary.

## Progressive hypotheses and evidence

| Level | Scenario | Required outcome |
|---|---|---|
| 1 | `seller-win` — 5/7 verdict, all seven valid votes | Actual confirmed Rust-built escrow linked to the signed jury, seven distinct unpaid BOLT11 invoices, seven Nostr+LND proofs and seven settled payments |
| 2 | `no-quorum` — four valid votes, three absent | Recovery rejected before six-block delay, confirmed after it; only four completed jurors receive payment; three absent nodes' recipient balances do not change |
| 3 | `invalid-proof` — deliberate swapped LND signature after escrow | Confirmed escrow remains; the entire beneficiary plan is rejected, all seven invoices stay OPEN, no shared payout claim, zero Lightning attempts/payments |

Tests 1–2 use the **same actual** contract and signed juror key links that
select the payable recipients. The runner retains a one-use, in-memory
synthetic Nostr signing capability restricted to the completed jurors and
their modelled compensation; private keys do not appear in reports. Each
actual decoded BOLT11 destination, payment hash, sats, funding outpoint and
confirmed payout is placed in the signed context. Each real LND recipient
signs its own event challenge. Rust independently verifies the complete dual
signature batch. The guarded local Core payout and every invoice are
rechecked before payment. The durable per-user SQLite claim uses the exact
plan hash; each juror/hash is reserved before its payment, then reconciled
against the exact sender/receiver state. No silent replacement or retry.

For valid cases, the 12 proof mutations (changed hash/amount/outpoint/payout,
replayed settlement, expired context, missing/forged/duplicate or swapped
signatures) are verified to be rejected before paying the original valid
batch. The live invoice guard rejects an intentionally wrong hash, receiver
or amount without sending a payment. These are negative checks, not 12
separate attempted Lightning transactions. The duplicate payout reservation
is refused before the original batch pays.

## Actual Linux results — 24 December 2026

| Level | Actual result | On-chain | Lightning |
|---|---|---|---|
| 1 | PASS | Confirmed 100,000-sat seller payout; 5 forbidden candidate spends rejected | Seven matched Nostr+LND signatures and unique settled invoices; 70,000 sats, 7,070 msat fees |
| 2 | PASS | No verdict; preauthorised 50,000 + 50,000 recovery after six blocks; early recovery rejected | Four matched signatures and settled invoices, 40,000 sats, 4,040 msat fees; all three absent receivers unchanged |
| 3 | PASS: expected stop | Seller payout remains independently confirmed | Swapped actual beneficiary signature rejected by Rust, all seven invoices OPEN/unpaid, no shared payout claim and zero attempted or settled payments |

Each level was run on a fresh isolated actual upstream Core/LND network.
For levels 1 and 2, the shared SQLite DB was read back independently (one
payout claim, respectively seven and four confirmed reward reservations).
The first level's saved evidence was reverified with the subsequent common
selected-balance and dual-key verifier; level 2 also exercised three live
read-only invoice mismatch checks. Level 3's actual broken proof was fed
back through the ordinary verification gate and refused. The frozen payout
cannot be undone merely because remuneration was rejected. This is a real
liveness/atomicity design boundary: one invalid beneficiary proof can stop
all seven rewards even though the escrow settled, including honest jurors.
We must investigate pre-verifying proofs before settlement, and safely
handling eligible but temporarily unreachable recipients, rather than blindly
relaxing the all-participant gate or overwriting invoices.

[Sanitized machine-readable evidence](evidence/phase5-native-aggregate.json).
Existing regression: 1,623/1,623 Rust parity, 373 Python offline checks PASS
(including 12 new focused tests), 0 FAIL, 0 SKIP; 14 optional network checks
NOT TESTED in that offline invocation. Actual native runs above are separate.
Pinned Rust dependencies unchanged. The final three Compose project models
passed strict configuration checks using official checksum-verified Compose
v2.39.4. Windows Docker reproduced all three scenarios on 25 December: seven payments, four payments, and zero-payment expected stop respectively. [Cross-platform report](windows-verification-2026-12-25.md).

![Fail-closed beneficiary payment gate and confirmed settlement boundary](../assets/diagrams/payment-gate.svg)

## Run (only after explicitly choosing the scenario)

Use the existing Rust launcher/build and its Python 3.12 environment. The
following commands were reproduced on Windows on 25 December 2026; never repeat a completed or uncertain run. Run the default plan
first; the status is a read-only saved report, not a live payment proof.

```cmd
.venv\Scripts\python.exe scripts\phase5.py --scenario seller-win
.venv\Scripts\python.exe scripts\phase5.py --scenario seller-win --status
```

When the user is ready, run the levels in order, each **once**. Stop on
unexpected failure and inspect that scenario's existing report. Use the same
command shape for `no-quorum`, then `invalid-proof`:

```cmd
.venv\Scripts\python.exe scripts\phase5.py --scenario seller-win --regtest --yes-regtest
.venv\Scripts\python.exe scripts\phase5.py --scenario no-quorum --regtest --yes-regtest
.venv\Scripts\python.exe scripts\phase5.py --scenario invalid-proof --regtest --yes-regtest
```

Reports are `results/phase5-linked-ledger/report.json`,
`results/phase5-noquorum-ledger/report.json`, and
`results/phase5-invalid-proof-ledger/report.json`, respectively. The private
synthetic result directory also records the exact escrow, context, events,
and proof hashes/signatures. No private key, invoice string or preimage is
exported. Retain the shared markers in the same user's `.satsisfactory`
directory and the SQLite reward DB. Do not copy raw reports publicly. Use
`--status` for a specific scenario without any Docker operation. A completed
or uncertain scenario cannot automatically be repeated. Previously funded
Phase 3/4 volumes remain untouched.

## What the proof does not establish

The 100,000-sat principal and 10,000 sats per eligible juror are deliberately
fixed test fixture amounts, **not an economically viable fee proposal**.
The local signed jury vote sequence remains synthetic and is produced before
funding. Local identities are controlled by one operator; not evidence of
human independence, unbiased selection, real delivery, reliable privacy,
collusion resistance, or real-world economics. Payout and remuneration use
separate layers: the third scenario deliberately tests that failure after
on-chain confirmation does not make the reward batch atomic. A future
liveness/recovery design must address an unpaid valid beneficiary without
blindly repeating payments. Further experiments should scale to 7/10, then
vary availability, route capacity, evidence disagreement and interruption
at the payment boundary, one property at a time.
