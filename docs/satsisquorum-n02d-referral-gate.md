# N02-D — signed referral boundary (offline synthetic regression)

**Research only.** This gate extends the fixed 5-of-7 case-binding fixture,
not the native payment adapter. It follows [N01](satsisquorum-n01.md),
[N02-C](satsisquorum-n02c-handoff.md) and the [typed contract design](satsisquorum-contract-design-next.md).
No actual funds, native nodes, relay, credentials, delivery evidence, humans,
principal transfer or reward payments are involved.

## Why this test is necessary

A complete inconclusive case and an interrupted case are not equivalent.
N01's signed bundle expects all seven signed reviews and ballots and one
coordinator-signed closure. A missing review, ballot or closure does not
constitute a vote, establish that a deadline expired, or permit a default
seller/buyer result. A referral is a supported **complete synthetic** result;
partial-panel terminal closure still needs a separately agreed and authenticated
policy before it can enter this case-binding schema.

Review credit is a modeled obligation distinct from a network receipt. The
current native N01 adapter is deliberately fixed to a completed seller verdict
and a confirmed payout observation; it must not be re-used as authority for a
referral reward or release. The N02-C 4-review case has only been verified in
separate models and local-file readback, not in this authenticated N01 bundle.

## Test design

All 120 possible count combinations across seven seats and the four permitted
vote labels (`seller`, `buyer`, `inconclusive`, `split`) are represented. Each
case is generated with valid synthetic local signatures in a canonical seat
layout and its reversed layout: 240 executions, some layouts identical.
These are **alternative fixtures**, not successive votes in one case history.
The matrix is not exhaustive over the 4^7 possible ordered ballots, and does
not prove cross-session equivocation prevention. An independently computed
expectation based on five directional votes is compared with signed-bundle
readback. `split` is merely a label here, not a permitted financial allocation.

| Expected closed-case result | Vote count combinations | Fixture executions | Work credits | Directional principal proposal |
|---|---:|---:|---:|---|
| Seller ≥ 5 | 10 | 20 | 49,994 sats | Yes, offline unsigned proposal only |
| Buyer ≥ 5 | 10 | 20 | 49,994 sats | Yes, offline unsigned proposal only |
| Neither reaches 5 | 100 | 200 | 49,994 sats | No |
| Total | 120 | 240 | 49,994 sats each; 6 unused | Never payment authority |

Additional tests cover seven partial paired review/ballot counts (0 through 6),
missing dossier, missing closure, repeated complete-referral readback,
referral excluded from the fixed local-observation nominal reward path, and
CLI readback of a complete versus intentionally incomplete file. The file test
uses disposable copies; it is not an actual power-loss or disk-durability test.

## Operator decision table — proposed fail-closed defaults

| Observation | Evidence required before changing state | Recommended response |
|---|---|---|
| Seven complete reviews, verified signed closure, 5+ seller or buyer votes | Matching case, roster, funding reference, signed terms and all records | Display proposed result, distinguish from broadcast, receipt and payment authority. |
| Seven complete reviews, neither direction reaches five | Same signed closed case | Refer; retain modeled work credits separately, no automatic principal split. |
| Review or ballot missing; reviewer cannot connect | Authenticated terminal disposition or restored record under agreed policy | Show **Incomplete — hold, not a referral**. Do not infer a vote, punish absence automatically or create a synthetic closure. |
| All seven review/ballot records present and apparently no quorum, signed closure missing | Matching signed closure, or authenticated permitted handoff/recovery under the agreed policy | Still **Incomplete — hold, not a referral**. Display records as received, not a final outcome, and do not infer credit settlement or principal authority. |
| Required evidence missing/inaccessible or incomplete | Verified scoped availability and agreed evidence-sufficiency policy | Record a hold or evidence referral under the future policy. Do not equate packet delivery with acceptance. |
| Coordinator interruption before closure | Authenticated durable journal and valid handoff under the same case version/epoch | Preserve original records; no automatic recovery from an incomplete snapshot. |
| Confirmed principal and reward state observed but reply lost | Independently consistent readback of both sides, exact case and matching receipts | Reconcile existing attempt only; never infer a failed payment from missing acknowledgment. |
| Unknown chain/outpoint status, appeal pending, or recovery delay disputed | Verified live isolated chain state plus authorized case-specific recovery conditions | Stop and refer. No automatic release, retry, unlock or payment. |

The table is guidance, not a new executable policy. The signed bundle
reconstructs fixed assertions; it does not prove external time, evidence truth,
independent human judgement, chain observation, receipt settlement, or legally
valid authority. The schema's all-seats constraint means that even an honest
terminal four-review referral requires a future, explicitly versioned typed
closure mechanism and independent review. The previous historical actual
no-quorum experiment used a different agreement and cannot be reclassified as
this N02 case.

## Actual Linux result, 29 December 2026

Pinned Rust 1.100.1, x86-64 Linux, locked offline after explicit dependency
preparation: **10 passed, 0 failed, 1 intentionally ignored** in each debug
and release profile (9 unit tests, 1 CLI integration test). This is four new
default test functions above the six-test N01 baseline, with the matrix counted
as one unit test. Formatting, strict Clippy and `git diff --check` passed.
Each profile exercised 240 signed complete-fixture executions, plus the
interruption observations. The matrix also checked each seat's exact 7,142-sat
credit and binding to its signed review, and that only directional proposals
contain the expected agreed output script and 50m-sat amount, with no payment
authority. The CLI test independently reads the original complete fixture twice,
rejects an incomplete file, and confirms the original bytes were unchanged.

[Sanitized measurement](evidence/satsisquorum-n02d-referral-linux-2026-12-29.json).
Native Windows execution of these new tests is pending; historical Windows
results remain unchanged. No native financial operations were executed.

## Run the regression safely

From the repository root, prepare the pinned Rust toolchain and locked cache
using the [case-binding instructions](../experiments/satsisquorum-case-binding/README.md).
Windows or Rustup-managed Linux:

```text
cargo +1.100.1 fmt --check --manifest-path experiments/satsisquorum-case-binding/Cargo.toml
cargo +1.100.1 test --locked --offline --all-targets --manifest-path experiments/satsisquorum-case-binding/Cargo.toml
cargo +1.100.1 clippy --locked --offline --all-targets --manifest-path experiments/satsisquorum-case-binding/Cargo.toml -- -D warnings
cargo +1.100.1 test --release --locked --offline --all-targets --manifest-path experiments/satsisquorum-case-binding/Cargo.toml
```

On Linux with a directly installed verified 1.100.1 toolchain, omit `+1.100.1`.
The test executes the existing binary entrypoints with ephemeral fixture files;
no Python, Docker, real keys or previous test journals are required. The
optional original private N01-record test remains ignored by default.
