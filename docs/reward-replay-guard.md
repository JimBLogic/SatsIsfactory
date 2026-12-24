# Regtest reward replay guard

Research laboratory only. No real funds, no mainnet, no public nodes.

## Why this change

Earlier ZIP copies used separate `results/rewards-ledger/<payout-txid>/`
folders, even though the same local Docker project and funded LND channels
could be reused by several copies. A duplicate attempt in another copy could
therefore create a new invoice for an already-rewarded settlement.

Phase 4's baseline reward driver commits a durable claim before creating
any invoice, using one SQLite database shared by this OS user across
checkouts:

`~/.satsisfactory/regtest-rewards-v2.sqlite3`

This contains synthetic claims and payment-hash status only, not payment
requests, preimages, wallet seeds or private keys. An internal run-owner
identifier stays private to the local database and process; it is not
exported in the run report.

- Actual validated Regtest genesis + funding TXID + output index is unique;
  the payout TXID is independently unique for that chain.
- The claim includes a digest of the exact reward plan. No claim is ever
  released automatically, including after a failure or an interrupted run.
- Each recipient and payment hash is reserved durably before `payinvoice`;
  a payment hash is unique across claims in the same DB. The recorded
  confirmation must match the original claim owner, recipient, hash and
  amount. An RPC error is not proof of failure; verification uses the
  original hash and never creates/retries a payment automatically.
- SQLite uses an immediate write transaction, DELETE rollback journal,
  EXTRA synchronization and integrity/reference checks; the checkout-local
  JSON journal remains an additional audit artifact. Missing, damaged or
  ambiguous initialized state, storage errors, schema mismatch or a competing
  claim stop the run. There is no fallback to another checkout's ledger.
- A pre-existing local legacy marker for an actually verified payout is
  preserved (not interpreted as successful payment) and also blocks a
  shared claim. Old generic LND invoice memos cannot reconstruct missing
  history across unrelated older ZIP copies; standalone Regtest payment
  from a historical escrow report is consequently refused altogether.
  The two full launchers below pass fresh eligibility internally, only
  after executing their own new successful escrow case. The Python suite
  additionally checks the exact current-run file digest and re-verifies
  saved signatures before calling the payment driver.
- Before any invoice the baseline requires one uniquely active channel on
  each outgoing hop, no pending/unsettled HTLC state, and sufficient
  reserve-adjusted liquidity for the whole plan plus the bounded fee allowance.
  The report records both the integer sat fee and exact millisatoshi fee;
  it verifies the sat value is the floor of the millisatoshi value and caps
  the exact fee at 100,000 msat per payment.

## Run (unchanged full-launcher commands)

Open local Docker Desktop, retain the existing volumes and use one fresh run:

```cmd
Run-SatsIsfactory-Rust-Regtest.cmd --regtest --rewards
```

The legacy Python reference runner also supports fresh suites:

```cmd
Run-CypherLab.cmd --include-synthetic-fixtures --regtest --escrow-regtest --rewards-regtest
```

Standalone `scripts/rewards_v2.py --escrow-report ...` remains available for
offline plan verification only; it no longer accepts historic Regtest
payments. Do not copy/decode old payout reports to initiate new payments.
Do not delete the shared SQLite DB, the checkout journal, or the run's lock
to retry an ambiguous operation. Keep the original result, journal and DB
locally for investigation. Share aggregate status, not the database.

## Verification and limits

Focused tests exercise actual cross-process SQLite contention (six processes,
one claimant), process exit immediately after reserving a payment, independent
checkout replays, same-outpoint/different-payout and same-payout/different-
outpoint conflicts, unique payment hashes, exact owner/amount confirmation,
corrupt state, ambiguous command returns, legacy marker preservation and
historical report refusal. Core/LND calls in those tests are mocked.
Additional orchestration tests check current-run eligibility against a changed
file, wrong source path, stale or mismatched signatures and missing cases.

Actual native Linux Regtest validation (24 December 2026): the fresh Rust-backed
and legacy Python reward flows each independently confirmed nine escrow
settlements, then seven 10,000-sat payments. Both disposable user-home databases
contained exactly one claim and seven confirmed reservations; an attempt to
reserve the same Rust-backed live payout again was rejected before invoice RPC,
and the legacy standalone historical payment CLI was refused. Exact fees were
7,070 msat per seven-payment group. Actual Core 32.1 and LND v0.21.8-beta
processes were local loopback; Docker/Windows is not covered by this proof.

This guard is not an exactly-once protocol across devices or unrelated OS
users. A malicious local process, older binaries that ignore this ledger,
manual deletion/rollback of local state or disk/OS failures outside SQLite's
durability guarantees are not covered. The fresh-fixture parameter is a
trusted internal caller contract, not a cryptographic authorization boundary.
Independent concurrent payouts may still contend for channel liquidity; a
later route failure stops that payout without automatic retry, potentially
after some recipients settled. True independent juror nodes, fully distributed
coordination, custody, and hard power-loss behavior are not established by
these tests. A fresh Windows Docker run of this Phase 4 patch is still required.
