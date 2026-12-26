# 500 participant coinbases — isolated Regtest

This exercise creates **one Bitcoin Core wallet**, 500 distinct synthetic
P2WPKH addresses, and one actual coinbase to each address on a fresh isolated
Regtest chain. It does not create 500 independently controlled wallets, Nostr
identities, Lightning channels, or actual reserved and allocated outputs.
The 20% reserve and 80% liquidity figures are accounting allocations, not
transactions. No mainnet funds or public network endpoints are used.

## Reproduce

On Linux x86_64, use the same pinned Bitcoin Core 32.1 archive and executable
described in the native experiment README. Start with a new directory that
does not exist. The script refuses to run on a pre-existing output directory.

```sh
# Default: verify pins and plan only, no wallet or chain mutation
python3 mining500.py --core-dir /path/to/extracted/core-and-archive --output /tmp/mining500-new

# Explicit opt-in: create a fresh synthetic chain and stop owned Core at end
python3 mining500.py --core-dir /path/to/extracted/core-and-archive --output /tmp/mining500-new --run-regtest
```

The script verifies Core executable and release archive SHA-256, applies
memory and disk guards, disables P2P, restricts RPC to loopback, and checks
for a fresh Regtest chain, empty mempool and zero peers. Each observed coinbase
must have exactly the expected subsidy at its height. An additional 100
blocks are mined to a separate private address to mature all 500 participant
outputs. These 100 rewards are excluded from participant budgets.
No retries occur within a run. Inspect the sanitized report on any failure;
do not retry an ambiguous mining operation.

## Measured result (Linux, 2026-12-24)

| Height range | Count | Subsidy per block (sats) |
|---|---:|---:|
| 1–149 | 149 | 5,000,000,000 |
| 150–299 | 150 | 2,500,000,000 |
| 300–449 | 150 | 1,250,000,000 |
| 450–500 | 51 | 625,000,000 |

The actual independent Core run verified 500 mature spendable coinbases
with 101–600 confirmations, chain tip 600, and zero peers. The latest height
500 coinbase was confirmed but excluded from the spendable wallet list
before the extra maturity blocks.

| Aggregate | Sats |
|---|---:|
| Participant subsidies, actual | 1,339,375,000,000 |
| Retained 20% (accounting) | 267,875,000,000 |
| Liquidity budget 80% (accounting) | 1,071,500,000,000 |
| Extra maturity block rewards (excluded) | 62,187,500,000 |

Actual report SHA-256:
`ce44d29fe21b8b1a0fb88a226c9fe86eb526d2350f3eca38c1dc3ba1a46a1b1c`

Observed participant coinbase commitment:
`262b084a0105adc87dc928b67bc0e5033a50646f45831c20bb9dceb6e7c309b0`

The hash commits to original in-memory observations; it is not publicly
auditable independent evidence of a private chain. Reproduce the exercise
to verify equivalent facts. The previous startup attempt with an obsolete
Core option stopped before any chain or wallet was created; a separate
fresh corrected run passed. No mining retry occurred after a chain mutation.

Never publish the private address mapping, wallet, full daemon logs,
credentials, or private transaction details. Only the sanitized aggregate
report is suitable for sharing.

## Link synthetic Nostr identities without exporting addresses

After the completed PASS, the read-only utility validates the private report
and address mapping and converts them to exactly 500 rows of
`{height, reward_sats, output_digest}`. This is the schema accepted by
the Rust `mined_identities::run_with_readback` function.

```sh
python3 mining500_readback.py --input-dir /tmp/mining500-new --output /tmp/mining500-opaque-readback.json
```

The output contains opaque address-binding SHA-256 commitments only; no
addresses, keys, transaction IDs or network calls. It binds the mapped
address and height to the aggregate observation commitment from the validated
report. Regtest Core verified each coinbase in the preceding run. The utility
checks artifact consistency, not the live chain. A subsequent Rust run can
verify fresh synthetic Nostr signatures attached to these commitments, but
does not independently verify the blockchain or demonstrate independent
wallet control. Keep the output private until aggregate reporting is complete.

## WSL2 / Windows 11 reproduction — 26 December 2026

The published native runner and pinned Core binary ran on Ubuntu WSL2 in a fresh private directory. PASS: 600 blocks, 500 distinct mature coinbases (101–600 confirmations), one wallet, zero peers, Core stopped, and exact 20/80 totals matching the Linux reference. Runtime 28.268 seconds. The readback exported 500 bounded opaque commitments; Windows-native Rust `mined-readback` verified 500 metadata events and 500 allocation commitments, rejected all 500 altered allocations, and reproduced the exact sat totals. [Sanitized receipt](../../docs/evidence/mining500-wsl2-nostr-windows-2026-12-26.json). No real funds, separate ownership, external relays or channels were demonstrated.
