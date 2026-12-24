# Rust migration · Phase 4 (local verification and independent transport)

**Research only. Bitcoin Regtest, synthetic identities and funds. Never use
real funds.** Phase 3 remains the working baseline; no public relay, external
wallet, mainnet transaction, or production escrow capability is introduced.

## 1. Read-only Bitcoin Core diagnostic in Rust

After the existing Rust launcher has built the release binary, with the original
five-container lab already running:

```cmd
rust-core\target\release\satsisfactory-core.exe rpc-doctor
```

This does not start Docker, change a channel, open a wallet, mine, sign, or pay.
The diagnostic inspects the active local Docker context and pins the validated
Unix socket or local Windows named pipe for all remaining calls. It checks the
expected internal network, exactly five service identities, image tags, no
published ports, volume-only mounts and Regtest flags. It uses exactly three
read-only Bitcoin Core RPC queries from inside the pinned Bitcoin container:
`getblockchaininfo`, `getblockhash 0`, `getnetworkinfo`. The canonical Regtest
genesis and zero P2P connections at the time of inspection are required.

This is an inspection of the current runtime, **not** a proof of permanent
isolation, supply-chain provenance or image digest, full synchronization, LND
routes, settlement or the truth of real-world evidence. The Docker executable
and local OS/daemon must already be trusted. Rejected or malformed responses
are not printed verbatim. Byte and command-time limits apply; duplicated JSON
members are rejected instead of silently choosing one value. A Docker-less
machine returns a safe failure, not a fictional pass.

## 2. Verify saved Phase 3 reports offline in Rust

For an already finished full Phase 3 run (including rewards), replace the
example directory with the actual run directory printed by the launcher:

```cmd
rust-core\target\release\satsisfactory-core.exe verify-regtest-report "results\rust-regtest-EXAMPLE\summary.json" "results\rust-regtest-EXAMPLE\rewards\report.json"
```

The new verifier reads two bounded regular JSON files; no Docker, wallet,
network, or write operations. It checks the exact 24-entry Phase 3 case roster,
14 offline cases, 70 negative key-link checks, 9 distinct funding/payout IDs,
45 expected negative and 41 expected positive mempool checks, settlement-to-
scenario correspondence, CSV maturity consistency, and no duplicate case or
payment hash. It matches the reward receipt to the 5/7 seller-win settlement,
checks seven distinct recipients, 70,000 sats, sender/receiver state, the two-hop
route and reciprocal channel state. New receipts include exact millisatoshi
fees; the payer balance can differ by one sat of aggregate rounding. Legacy
receipts with only truncated `fee_sat` are checked against bounded rounding,
not treated as exact millisatoshi evidence.

Successful output is `CONSISTENT_REPORTS_ONLY`, **not** independent verification
of transaction confirmations, source hashes against a known checkout, custody,
provenance or the truth of the report. The output is aggregate only. Missing,
partial, malformed, tampered, different-schema or ambiguous reports are refused;
that refusal is not authorization to repeat a payment.

The two new Rust paths share a strict duplicate-aware JSON parser. `serde_core`
is now an explicit dependency at its **already locked** version 1.0.230; the
lockfile adds the direct dependency relationship and local crate version 0.4.0,
not another registry package. The existing pinned rust-bitcoin dependency
enables its upstream `secp-recovery` feature for the LND message proof.

## 3. Seven independent Lightning receiver processes

![Phase 4 independent LND transport topology](../assets/diagrams/phase4-transport.svg)

The new [standalone independent-juror experiment](independent-jurors.md)
creates a separate local Regtest project rather than changing the Phase 3
ledger. It opens 8 channels across 9 LND processes, validates seven distinct
receivers and payment routes, and retains a one-attempt journal. Native Linux
execution verified all seven actual Regtest payments; Docker/Windows remains
not tested. This experiment is intentionally not linked to the earlier escrow
or to a signed Nostr-to-LND beneficiary assignment.

## 4. Durable payout/reward journal

The new [replay guard](reward-replay-guard.md) uses one per-OS-user SQLite
database plus the existing per-run report, unique claim per Regtest funding
outpoint and payout, a per-run owner, unique payment-hash reservations before
paying and exact verified confirmation. Historical standalone Regtest payment
requests are refused: older per-ZIP journals and generic invoice memos do not
prove whether a prior payment happened. The full fresh Rust and legacy Python
launchers retain their commands and proof gates. The standalone independent
juror experiment also reserves one attempt per OS user before modifying its
separate fixed Docker project. Do not remove any lock or journal to retry.

## 5. Synthetic Nostr-to-Lightning beneficiary signature

The offline Rust verifier checks a complete batch of NIP01-shaped BIP340
synthetic authorizations against a **separately obtained and trusted** local
context: expected juror x-only key, distinct compressed LND destination key,
exact invoice hash and sats, one session, funding TXID and output index,
payout TXID, and time window. Its supplied prior session, event, payment,
payout, and funding-outpoint histories must be complete; it rejects a
newly re-signed session/invoice for an already-used settlement. It does not
persist that history or make an invoice payment. Test kind 20090 is a local
fixture domain, not a standardized NIP or public relay service.

Try the deterministic public synthetic examples after the Rust launcher:

```cmd
rust-core\target\release\satsisfactory-core.exe verify-reward-bindings rust-core\tests\fixtures\reward-binding-context.json < rust-core\tests\fixtures\reward-binding-events.json
```

Expected: `PASS_SYNTHETIC_REWARD_BINDINGS`, 2 recipients, 20,000 synthetic
sats, `payment_authority=false`, `funds_moved=false`. Canonical UTF-8 JSON files
are intentionally byte-exact, with no trailing newline. A signed event is not
proof of a confirmed escrow or payment, real human identity or an independent
operator. The caller must independently verify the expected context and
chain; a fabricated trusted context cannot authenticate itself.

## 6. Matching LND identity-key possession proof

The second signature must be made by the expected LND identity key over the
verified synthetic Nostr event ID, using the exact domain-bound `SignMessage`
challenge. The Rust verifier accepts only the LND compact recoverable ECDSA
format and rejects a different message domain, hash mode, event ID, node key,
malformed zbase32 or noncanonical high-S signature. It uses pinned upstream
libsecp256k1, not a bespoke curve implementation. See upstream
[LND v0.21.8-beta RPC](https://github.com/lightningnetwork/lnd/blob/v0.21.8-beta/rpcserver.go),
[compact signer](https://github.com/lightningnetwork/lnd/blob/v0.21.8-beta/keychain/btcwallet.go)
and [bLIP-50](https://github.com/lightning/blips/blob/master/blip-0050.md).

The combined offline gate requires one matching LND proof for every validated
Nostr event, without duplicates or missing/extra signers. Try the entire
synthetic batch in one command:

```cmd
rust-core\target\release\satsisfactory-core.exe verify-beneficiary-proofs rust-core\tests\fixtures\reward-binding-context.json rust-core\tests\fixtures\reward-binding-events.json rust-core\tests\fixtures\reward-binding-lnd-proofs.json
```

Expected: `PASS_SYNTHETIC_DUAL_KEY_BINDING`, two Nostr signatures and two
matching LND-format key signatures, 20,000 proposed sats and **no payment**.
The example keys and identifiers are deterministic synthetic fixtures, never
real wallets. The verifier alone does not query LND, invoice or chain state.

**Actual native proof:** two fresh local LND v0.21.8-beta processes each
created a distinct real Regtest BOLT11 invoice for 10,000 test sats. The
private harness decoded each invoice's expected destination, payment hash
and amount, generated a synthetic Nostr authorization and requested that
same LND node's actual `SignMessage` over its event ID. The final Rust
combined CLI independently verified both BIP340 and LND recoverable
signatures. Six swapped-event/wrong-key/tampered-signature tests, changed
invoice hash, and a swapped signature in the combined batch were rejected.
Both original invoices remained OPEN with zero received; no payment was
attempted. The synthetic funding/payout IDs were **not** real confirmed
escrow transactions. The first disconnected genesis-only invoice attempt
was stopped on timeout; a fresh isolated chain with 105 mined test blocks
and synced nodes was used for the successful proof. This does not yet link
the earlier seven-receiver payment run to a complete signed escrow ceremony.


## Verification

[Machine-readable sanitized evidence](evidence/phase4-native-aggregate.json) records
counts, per-scenario results and SHA256 commitments to the retained native
reports; these hashes are not independent public-chain proofs.

- Rust 1.100.1, crate 0.4.0: **1,623/1,623** labeled parity checks, **50/50**
  native Rust tests in debug and release (13 previous + 37 new), formatting,
  Clippy with warnings denied and release build all PASS. The Python offline
  suite passed **361** checks, 0 FAIL, 0 SKIP; 14 optional actual-network checks
  NOT TESTED by that offline invocation. Actual native network proofs are
  separately described below. Dependency resolution/pip consistency passed.
- 28/28 locked registry package version/source/checksum tuples unchanged.
  A manual version-range comparison against the official RustSec advisory
  database snapshot `b935532369496f94343cd356147c9516516e0f42` found no matching
  affected advisories in those packages as of 24 December 2026. This was not
  a `cargo audit` run or a complete supply-chain/security certification.
- Actual previous Windows 11 Phase 3 report and detailed Lightning receipt
  passed the new Rust consistency verifier: 9 confirmed settlements reported,
  45 rejects, 41 accepts, 7 distinct payments, 70,000 sats, 7 sats in reported
  fees. The verifier did not re-query the chain; original raw reports were
  not committed. Separately, all 14 reported source SHA256 fingerprints matched
  the exact previous Git commit `dd9e0c0`; the offline verifier itself does
  not authenticate source or provenance.
- Actual native Linux Phase 3-compatible full-run regression with the Phase 4
  SQLite guard: 14 offline signed cases, 70 key-link rejections, 9 confirmed
  Rust-built Core settlements, 45 rejected and 41 accepted mempool checks,
  7 actual LND payments (70,000 sats; exact 7,070 msat fees). In a temporary
  user-home DB, independently read back one payout claim and seven confirmed
  reservations, then verified that another claim for the **same live payout**
  fails before any invoice RPC. Rust report consistency audit also passed.
- Repeated the actual nine-case legacy Python reference suite in a separate
  native Core/LND laboratory with its full current-run evidence gate; all
  nine cases and seven rewards passed, one claim and seven confirmations
  persisted, and a standalone historical-payment CLI request was refused.
  The private harnesses used native loopback RPC polling, not Docker/ZMQ.
- The Rust doctor CLI was exercised with a deterministic fake Docker
  transport, not a live Docker daemon. Its safe failure was also exercised on
  the Docker-less Linux computer. The Windows/live Docker diagnostic awaits
  its own test.

## Remaining boundaries

Rust policy, transcript, settlement and read-only diagnosis are native. Python
still orchestrates test process creation, wallet funding, RPC and Lightning.
Independent local LND processes are not independent human jurors; Nostr-shaped
fixture identity is not proof of human uniqueness, honest physical delivery,
privacy or incentive viability. No live-funds use or security certification.
