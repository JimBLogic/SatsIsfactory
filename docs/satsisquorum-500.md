# SatsIsquorum: 500 mined allocations and a peer economy

**Regtest research only. No real BTC, public accounts or external activity.**
This is the next scale experiment after the 200-identity Nostr coordination lab.
There are three independent layers of evidence: actual Core coinbases, local
Nostr signatures associated with a readback, and offline channel accounting.
They are not a single live 500-user Bitcoin/Lightning exchange.

![Actual 500 coinbases, 20/80 budget and two independent offline channel models](../assets/diagrams/satsisquorum-mined-economy.svg)

## Actual Core mining and maturity

A fresh isolated upstream Bitcoin Core 32.1 Regtest chain generated one block
for each of 500 distinct P2WPKH wallet addresses (heights 1–500). The addresses
belong to **one** controlled lab wallet, not 500 independent miners or private
wallet owners. Another 100 blocks (501–600) were mined to a separate test
address to mature the participants' coinbases. All 500 outputs were read back
from Core, had 101–600 confirmations, and maturity was checked. They were not
spent or transferred to Lightning. No external peers; Core was stopped.

The default Regtest subsidy halves every 150 blocks (not mainnet's 210,000).
At the standard 100-block coinbase maturity, the later maturation rewards are
separate and not included in the participant budget.

| Heights | Participants | Each reward (sats) | 20% initial wallet buffer per actor | 80% assigned liquidity budget per actor |
|---|---:|---:|---:|---:|
| 1–149 | 149 | 5,000,000,000 | 1,000,000,000 | 4,000,000,000 |
| 150–299 | 150 | 2,500,000,000 | 500,000,000 | 2,000,000,000 |
| 300–449 | 150 | 1,250,000,000 | 250,000,000 | 1,000,000,000 |
| 450–500 | 51 | 625,000,000 | 125,000,000 | 500,000,000 |
| **Total** | **500** | **1,339,375,000,000** | **267,875,000,000** | **1,071,500,000,000** |

Additional maturity-block rewards total 62,187,500,000 sats; this is a
**separate** category, not part of the 20% participant wallet buffers. Total
synthetic issuance at tip 600: 1,401,562,500,000 sats. The 20/80 split is exact
integer accounting of the mature coinbase amounts, not executed UTXO splits.
The 20% is an initial on-chain spendable wallet buffer in the model, not an
immutable minimum balance or separate custody guarantee.

## Signed Nostr allocation associations

500 fresh local Nostr keypairs signed metadata and their per-height allocation
commitments. The readback run associated each signature with a validated opaque
address/height commitment derived from the actual Core experiment, after mining.
500 signed commitments verified; 500 modified commitments rejected. No raw
addresses, transaction IDs or private keys are exported in the public evidence.
The Rust association module verifies the caller-supplied readback shape,
subsidy and allocation signatures, **not Core directly** or Bitcoin spend-key
ownership. Shared synthetic aliases such as Alice, Bob or Faketoshi identify
fixture positions, not independently operating people; alternative simulation
modules are fresh ledgers and use no real Nostr accounts.

## What the 80% liquidity budget can support

The participant liquidity budget is assigned, not magically opened as channels.
At the legacy non-large-channel cap of 16,777,215 sats, simply allocating the
entire nominal liquidity as channel capacity would require at least 63,867
channels by aggregate division, or 64,141 independently rounded participant
funding allocations. These are arithmetic scale bounds, not a practical channel
plan. Larger channels require compatible feature negotiation and policy; the
current research does not claim that. Two alternative bounded models keep the
remainder in the assigned liquidity treasury:

| Offline alternative | Actors | Modeled channels | Modeled capacity (sats) | Unallocated liquidity treasury (sats) |
|---|---:|---:|---:|---:|
| Single-router star | 500 (+1 router) | 500 | 5,000,000,000 | 1,066,500,000,000 |
| Sparse peer graph | 500 (no designated central router) | 1,500 | 15,000,000,000 | 1,056,500,000,000 |

The sparse graph uses a fixed degree-six ring-and-chords fixture; each actor
contributes 5,000,000 sats to each incident channel. Peers are modeled, not
socially acquainted people. The star and peer graph are **alternative**
experiments with fresh accounting ledgers, not cumulative channels or payouts.

Both models run 32 seeded synthetic buyer/seller trades (50m or 100m principal
and 0.1% maximum jury rewards). The on-chain wallet buffer and directional
channel balances are debited/credited separately, with bounded fees and exact
conservation. The 500-peer graph exercised 272 modeled reward routes of 1–12
channel hops (1,760 total hops), attributing 1,488 illustrative sats of forwarding
fees to participant balances. The star's distinct accounting and fees are in
its own report. Duplicate cases, inconsistent paths, disconnected or
insufficient-liquidity cases are rejected without mutating the model state.
The fixture transfers are not real Core/LND transactions, actual adjudicated
outcomes or economic incentives; clone-based preflight atomicity is not live
Lightning batch atomicity. No monetary issuer was added by forwarding fees.

## Real Lightning transport scaling (separate ledgers)

[![500 actual coinbases in one wallet and 500 fixture keys; separate 20 and 30 actual channels versus 500 and 1,500 modeled channels. 500 simultaneous actual channels remain untested.](../assets/diagrams/learn-03-scale-evidence.svg)](../assets/diagrams/learn-03-scale-evidence.svg)

*Evidence scopes and units are deliberately separate. Select the diagram to zoom.*

The native loopback transport has now independently verified 20 and 30 actors,
plus one router and Core. Every actor sent and received 10,000 fictional sats
through a two-hop route, with confirmed funding outpoints and distinct settled
hashes. It is not the 500-participant mined economy or a Nostr-key linkage.
The original Linux reference 30-actor run used over half the available
system RAM at peak; the subsequent Windows-hosted Ubuntu WSL2 run used
3.54 GiB peak owned RSS and 21.55% of the WSL system memory. Neither establishes
safe scaling to 50 or 500 concurrent actors. No actual 500 LND process claim.

## Reproduction and continuity

- [Private Nostr coordination, receipt and case-state work](satsisquorum-lab.md).
- [Native mining500 and readback instructions](../experiments/satsisquorum-native/mining500.md).
- [Native 20/30 actor transport](../experiments/satsisquorum-native/README.md).
- [Evidence and recorded aggregate results](evidence/satsisquorum-lab-aggregate.json).
- Windows 11 can run the Rust `Run-SatsIsquorum.cmd` offline/loopback modules;
  the native Core/LND/mining runners are Linux, reproducible from Windows via
  WSL2. Both 20/30 actor and mining500 profiles passed on Windows-hosted WSL2
  on 26 December. The 500 opaque commitments were then associated with 500
  synthetic Nostr keys in native Windows Rust; 1,000 verified events, 500
  altered allocations rejected. [Mining and association receipt](evidence/mining500-wsl2-nostr-windows-2026-12-26.json).
  Docker runtime is a separate candidate. See the Docker
  continuity candidate described in the coordination lab guide.

Primary references: [Core v32.1 chain parameters](https://github.com/bitcoin/bitcoin/blob/v32.1/src/kernel/chainparams.cpp),
[coinbase maturity constant](https://github.com/bitcoin/bitcoin/blob/v32.1/src/consensus/consensus.h),
[BOLT 2 channel opening and large-channel feature](https://github.com/lightning/bolts/blob/master/02-peer-protocol.md),
[NIP-01 signed events](https://github.com/nostr-protocol/nips/blob/master/01.md).

The [500-node resource gate and LDK staged plan](satsisquorum-policy-comparison.md#d-actual-500-participant-channel-target) keep the target explicit without claiming it was reached.
