# Rust migration · Phase 3 (actual Regtest settlement)

**Research only. Never use real funds.** No new mainnet capability, no public
nodes, no external relays, no real keys or payments. Bitcoin Core remains the
independent authority for Bitcoin consensus, and LND for Lightning.

## What is actually Rust?

- Rust 0.3.0 independently checks the full synthetic BIP340 jury transcript
  and now also verifies the separate ECDSA chain-key possession proofs, exact
  panel order, duplicate/reused keys, and the complete case binding.
- Upstream rust-bitcoin builds the fixed P2WSH witness script, version-2
  transaction, BIP143 SIGHASH_ALL digest, final witness and transaction ID.
  The Rust fixture signer uses libsecp256k1. Rust-generated output bytes and
  signatures are independently compared with the historical Python verifier;
  Bitcoin Core checks the actual transaction on its isolated chain.
- Cooperative 2/2, preauthorized 5/7 or 7/10 dispute templates and the
  separately pre-agreed CSV recovery are tested. Honest votes, invalid quorum,
  redirected payout, wrong branch and premature recovery are distinguished.
- Python still generates disposable keys, coordinates processes and Bitcoin
  Core wallet RPC, and drives the existing LND reward path. Rust has not yet
  replaced these parts. No application-level mainnet authorization is built.
  The command does not accept a user wallet or real private key; test-only
  secrets flow via stdin to the Rust child and are never emitted in reports.
  There is no claim of production-grade key isolation or zeroization.
- Lightning is a **separate** test after a confirmed Rust-built payout.
  The existing reward driver re-reads the exact payout, key binding, local
  BOLT11 invoice and two-hop sender/receiver evidence and refuses duplicates.
  The seven distinct invoices terminate on one lab seller LND, not seven
  independent juror nodes. Not atomic with Bitcoin settlement.

## Run on Windows 11

1. Download the updated repository. Rustup, MSVC Build Tools and Python 3.12
   should already be installed if phase 2 passed.
2. Open Docker Desktop; no containers need manual startup. Use a local Docker
   context (no DOCKER_HOST/DOCKER_CONTEXT override).
3. From CMD inside the repository root:

```cmd
Run-SatsIsfactory-Rust-Regtest.cmd --regtest --rewards
```

The launcher first runs the 1,623 labeled offline parity checks, then tests
14 Rust-backed signed cases and 70 mutations of the dual-key proof. Only if
they pass, it starts the original five-container internal Regtest network
(Bitcoin Core 32.1 and four LND v0.21.8-beta nodes). Existing Regtest volumes
are kept; the script never resets the chain or deletes previous channels.
The nine on-chain settlements run before Lightning channel setup, so a failed route cannot erase successful Bitcoin verification. They use the same seven 5/7 and two 7/10 scenarios
as the original lab. With `--rewards`, one 5/7 seller-win settlement triggers
seven 10,000-sat fictitious rewards after LND preflight and liquidity checks.
Use `--regtest` without `--rewards` to test only on-chain settlement.
Without either flag everything remains offline.

The logs are `results/rust-regtest-*/summary.json` and `report.md`, plus each
scenario's `report.json`. Summary includes actual Rust calls, source hashes and
confirmed transaction IDs. Inspect each case on failure; no automatic retry
or second payout. A local run lock is retained after an uncertain failure.
Only remove the lock after reviewing the preceding run and checking that no
test process remains. The updated launcher releases its own lock on failure
before the first attempted escrow settlement; once a settlement is attempted,
an uncertain outcome retains the lock. No real funds ever. Do not copy raw reports publicly;
share aggregate results instead.

## Verification so far (23 December 2026)

- Rust/Cargo 1.100.1, crate 0.3.0: 1,623/1,623 parity/build/test checks;
  13 native Rust tests in debug and release including all previous BIP340
  vectors, plus the new script/transaction/signature tests. Clippy with
  warnings denied and formatting passed. No dependency changes relative to
  the previously audited Rust 0.2.0 lock, except the local crate version.
- Offline Rust-backed escrow: all 14 cases pass, with 70 deliberately
  tampered dual-key proofs rejected. Original Python runner regression:
  295 PASS, 0 FAIL, 0 SKIP, 14 Regtest tests not invoked by that runner.
- Actual official Bitcoin Core 32.1 isolated native process, Regtest,
  Bitcoin P2P disabled, zero external peers. Release archive matched its
  published SHA256 list (not an independent signature audit).
  Nine funding transactions and nine Rust-built settlement transactions
  confirmed; 45 invalid mempool candidates rejected, 41 valid alternatives
  accepted; exactly one payout confirmed per funding outpoint. Witness,
  satoshi allocation, actual fee and spent UTXO checks matched.
- Repeated the actual nine-settlement Core test alongside four isolated native
  LND v0.21.8-beta processes, official release archive checksum matched GitHub
  release metadata. Two 200,000-sat channels opened and confirmed, and **seven
  separate 10,000-sat Regtest invoices (70,000 sats total) were settled and
  verified end-to-end over buyer→router→seller** after the Rust-built seller
  payout. Distinct payment hashes and sender/receiver evidence were checked.
  The native sandbox required RPC polling instead of ZMQ and explicitly
  loopback-only TLS certificates; this is a native transport adapter, not
  execution of the Docker launcher. Earlier environment-specific startup
  attempts stopped before payments.
- **Windows 11 + Docker Desktop: PASS (23 December 2026).** The patched
  runner completed the 14 signed offline scenarios and 70 negative key-link
  checks, nine confirmed Regtest settlements (nine distinct funding and
  payout transaction IDs), 45 rejected and 41 accepted mempool checks,
  and seven settled Lightning payments. The Markdown summary, JSON summary
  and detailed reward report agree. The reward report confirms seven distinct
  payment hashes, sender SUCCEEDED and receiver SETTLED, all over
  buyer→router→seller. Channel IDs were preserved; the buyer's local balance
  fell by 70,007 sats and the seller's rose by 70,000 sats. The linked escrow
  payout had 39 confirmations when rewards began. The reported aggregate
  fee was 7 sats. The run lock was released and no real funds were used.
  The two patched source hashes and the previously recorded Windows Rust
  binary hash match. This supplements, but does not replace, the independent
  native Linux evidence above. All seven invoices still terminate at one
  lab receiver, not seven independently operated juror nodes.

The code deliberately exercises a test-only signer and preauthorized templates.
The no-quorum 50/50 fallback is a lab agreement, not a proof of justice.
Network isolation in the laboratory does not make the protocol trustless;
meaningful disputes, independent jurors, timestamping, evidence privacy,
retries, key custody and availability require separate verification.

## Windows diagnostic hotfix

The first Windows phase 3 attempt reproduced the 1,623 offline passes,
14 signed scenarios and 70 negative key-link checks, but stopped with
`LabError` before the first escrow transaction. The original report did not
identify the failing setup operation. The subsequent read-only status showed both existing channels inactive after Docker restart, with adequate local balances and all four nodes present. The old setup skipped existing channels without reconnecting them. **Windows Regtest and Lightning were not tested in that run.** The updated setup reconnects only the two expected local peers by Compose service name, never closes or reopens funded channels, and avoids extra mining when both already exist. The updated runner records the active stage and a
redacted diagnostic instead of only the exception class. It separates
Bitcoin settlement from the subsequent Lightning setup and reward tests.

Existing containers, volumes and the proven Rust core are unchanged.
Read-only local diagnostic from the repository root (requires existing
Python environment; does not launch Docker, create wallets or pay invoices):

```cmd
.venv\Scripts\python.exe scripts\rust_regtest.py --doctor
```

Ten mocked orchestration tests pass: safe local peer reconnection, active-channel idempotence, refusal of unexpected peers, no new funding/mining for existing channels, read-only diagnosis, redaction,
preflight lock release, confirmed Bitcoin preserved when Lightning setup
fails, on-chain-only success, and uncertain settlement lock retention.
Full Python offline regression after the reconnect fix: 305 PASS, 0 FAIL, 0 SKIP, 14 Regtest NOT TESTED. These are control-flow tests, distinct from the subsequent successful Windows Docker run documented above.

## Next steps

Move the RPC driver, full contract lifecycle and key generation into Rust;
lift independent actor and relay integration only on an isolated local
network. Migrate Lightning reward orchestration and verify crash/recovery and
no duplicate payments. Preserve the Python reference until equivalence is
proven. No production or real-funds use without independent security review.
