# SatsIsquorum — private delivery and jury laboratory

**25 December update:** [Windows reproduction evidence](windows-verification-2026-12-25.md) covers this experiment's verified local scope, not production readiness.

**Research only. No real money, public bot swarm, external users or live
commercial dispute resolution.** This is a staged laboratory for the new
question: can signed delivery evidence, a private evidence channel and a
bounded jury deadline connect safely to the previously verified Bitcoin and
Lightning settlement mechanisms?

![Private SatsIsquorum coordination: actual loopback and receipt transition, remaining modeled case stages](../assets/diagrams/satsisquorum-coordination.svg)

## Why a private Nostr laboratory first?

Nostr profiles are public keys, not accounts issued by a central service. A
nickname such as `SatsIsquorum` is not globally unique. A future public
project identity would have one deliberately managed `npub` and, if desired,
a domain-backed NIP-05 identifier; the name by itself does not authenticate
an operator. The 200 test personas and the coordinator remain private fixtures.
Their posts, engagement and messages are not evidence of adoption and must
never be broadcast to public relays. A single transparent project account can
later share independently verifiable aggregate results.

## Proposed contract timeline

| Stage | Event | Required evidence or check | What it does **not** prove |
|---|---|---|---|
| Agreement | Buyer and seller sign terms | Principal, item/service, evidence expectations, panel size, max fee, deadlines and fallback committed before funding | That either party will perform |
| Delivery | Recipient acknowledges receipt | Contract-linked signed acknowledgement; seller submits original carrier proof and hash, preferably independently verifiable | Receipt does not mean product acceptance |
| Dossier | Buyer provides continuous opening video | Original byte hash and signed contract reference; record time and package/serial details where appropriate | A hash is not proof of authenticity, lack of edits before upload, or genuine product condition |
| Juror selection | SatsIsquorum opens case | Freeze eligible roster, exclude parties, preserve auditable selection evidence, request check-in, use standbys under pre-agreed rules | 200 public keys do not mean 200 independent humans |
| Decision | Complete dossier made available | 24-hour review window from complete, valid dossier; required 5/7 or 7/10 matching valid votes | Majority vote is not objective truth |
| Timeout | Receipt not acknowledged, evidence missing or quorum not met | Explicit deadline and agreed recovery/appeal; no automatic guilty verdict | A non-response alone does not determine liability |
| Settlement | Pre-agreed outcome verified | Existing Rust/Bitcoin mechanism enforces signed payout; Lightning remuneration subject to completed eligible seats and budget | The bot is never payment authority; layers are not atomic |

A pre-agreed delivery/receipt deadline is also needed before either review window. A refusal to acknowledge receipt or a missing package must reach referral or appeal, not indefinite waiting or an invented verdict. Evidence submission receives its own bounded window after receipt, so the
24-hour voting window cannot start prematurely or be held open indefinitely.
The laboratory uses a logical clock, not a 24-hour wall-clock wait. The exact
submission deadline and fallback must be signed by both parties before the
trade; the initial test hypothesis is a 24-hour submission window and a separate
24-hour jury window from complete evidence.

## Privacy and evidence quality

[![Seller receipt and buyer opening video feed a private evidence dossier; only necessary redacted evidence is proposed for review. Neither signature nor hash proves physical truth.](../assets/diagrams/learn-02-evidence-privacy.svg)](../assets/diagrams/learn-02-evidence-privacy.svg)

*Proposed privacy boundary. Actual human evidence handling is not verified. Select the diagram to zoom.*

- Prefer the original authenticated carrier receipt or signed digital record
  to a screenshot. A photo/PDF without a verifiable source is an assertion;
  it cannot become trustworthy merely by hashing it.
- Receiving the parcel and accepting the item are separate signed states.
  The buyer's continuous opening video should show package integrity and the
  item; even apparent continuity cannot prove a video was not staged or edited
  before registration. Missing or conflicting evidence must pause or escalate
  instead of manufacturing a verdict.
- Store encrypted original files outside public Nostr events. Keep canonical
  hashes, case references, access grants and audit records. Supply a redacted
  dossier only: strip shipping address, names, order metadata, unnecessary
  video frames and distinct identity linkages before juror review. Redaction
  itself is a separately committed derivative, not the original hash.
- Use NIP-17/NIP-59 gift-wrapped messages for private coordination; encrypt
  to each intended recipient and verify signatures. Outer envelopes still
  expose some metadata to relays, and the recipient can retain information.
  Do not make claims of perfect anonymity, deletion or proof of authenticity.
  The bot coordinates time slots and signed events; it does not hold user funds,
  escrow keys, courier credentials or unilateral control over the result.

## Scenarios and falsifiable hypotheses

1. Receipt with matching evidence: the case becomes ready, one review timer
   begins, and only the authorized jury can vote.
2. Signed receipt but missing buyer video: no complete dossier, no premature
   voting, no automatic seller victory; bounded timeout/appeal.
3. Invalid source or modified proof after commitment: reject the evidence
   before advancing, retain the attempt and require valid evidence.
4. Receipt and video conflict: hold the disagreement for the jury, rather than
   converting one source into a verdict. Physical truth is not automated.
5. Seven or ten eligible pseudonyms, enough matching votes within the review
   window: model the agreed verdict, but do not move funds in this experiment.
6. Insufficient votes, late votes, duplicate votes or excluded party voting:
   reject invalid votes and use explicitly pre-agreed no-quorum exit or appeal.
7. Candidate pool is not independently human: all 200 fixture identities are
   generated in the same laboratory. Model collisions and absence; a future
   public system needs Sybil-resistant participation and an auditable,
   non-manipulable randomness source. Fixed fixture randomness is not that.

## Scale in stages

| Stage | What is actually being tested |
|---|---|
| A | 200 synthetic public-key participants plus a local coordination identity, signed events, encrypted messages and state transitions offline |
| B | Actual loopback-only Nostr wire protocol with a private test relay; bounded event storage/readback and encrypted-envelope delivery |
| C | A 200-participant Lightning topology and exact capacity / payment accounting model; not real channels |
| D | Native Regtest transport at increasing independent LND process counts: 20 → 50 → 200 only after measuring actual RAM, CPU, disk, channel setup and route availability |
| E | Integrated receipt/dossier, actual selection, Bitcoin escrow and Lightning compensation, including failures; do not infer integration from isolated tests |

A routed star is the initial **test transport**, not a required centralized
production topology. Connecting 200 participants through an additional router
requires 201 LND processes and 200 funded channels instead of 19,900 channels
for a full mesh of 200 actors. The router is an availability/liquidity bottleneck. A comparison at 300,000 sats per modeled channel:

| Topology | LND nodes | Channels | Nominal test channel capacity | Single-router failure |
|---|---:|---:|---:|---|
| One router, all actors attached | 201 | 200 | 60,000,000 sats | All participants lose that path |
| Two routers, 100 actors each, one router-router link | 202 | 201 | 60,300,000 sats | Half the actors remain singly attached |
| Two independent routers, every actor dual-homed | 202 | 400 | 120,000,000 sats | Alternate attachment may work if direction/liquidity and infrastructure are independent |

A cross-router route uses another hop and may charge another forwarding fee.
Double capacity is nominal, not guaranteed spendable directional liquidity;
shared host, software, power, payer channel and operator can still fail together.
These are arithmetic alternatives, not verified failover. We will measure
multiple routers and actual recovery before making claims about decentralization. The earlier real transport evidence had
9 and 12 distinct LND identities; capacity and memory at 200 are not established.
The separate 0.1% reward scenarios remain the financial test baseline; no fiat.

## Actual results in this research block

- **Offline Rust:** 53 tests PASS (46 baseline + 7 lottery checks), zero failures, fmt and strict Clippy PASS.
  200 synthetic participants + one coordinator, 201 signed profiles, 74
  private messages / 148 sender-recipient encrypted gift wraps; wrong-key
  and modified proof rejection. The synthetic jury states include missing
  acknowledgement, receipt distinct from acceptance, two 24-hour logical
  windows, frozen dossier commitment, stale/late/duplicate ballots and explicit
  referral rather than automatic guilt. A seven-day delivery deadline is a
  test assumption, not a shipping standard. The bot never authorizes payment.
- **Actual loopback WebSocket:** 3 tests PASS, fmt and strict Clippy PASS.
  201 metadata and 198 availability records read back, 17 invitations + 17
  acknowledgements + one receipt (35 messages, 70 encrypted envelopes), 20
  sequential authenticated connections. Receipt readback genuinely transitions
  to `COLLECTING_EVIDENCE`; no review clock, buyer acceptance or funds inferred.
  Nonrecipient query/decryption, wrong buyer/receiver and out-of-fixture writes
  refused. This is a fixed fixture server, not a production or independent
  relay interoperability/security proof. No public accounts, relays or follows.
- **200-channel model:** 200 actors + router, 60m sats nominal capacity across
  200 channels. Four separate reward-accounting ledgers reconcile. Sequential
  cases with the same payer fail safely on insufficient directional liquidity
  in the fourth modeled case (21,416,823 msat left); this is not live LND batch
  atomicity or global network exhaustion.
- **Availability capacity:** 198 eligible candidate labels. A 24-hour slot with
  7+5 standbys consumes 12 distinct reservations; 10+6 uses 16. At deterministic
  availability counts 49 / 99 / 148 / 198, the maximum small cases are
  4 / 8 / 12 / 16 and large cases 3 / 6 / 9 / 12. Mixed allocation refuses
  overbooking or silent shrinking. These are arithmetic bounds, not human
  attendance estimates or proof of a fair lottery.
- **Actual Core/LND native transport:** 20/20 and 30/30 two-hop ring payments
  passed on separate fresh ledgers, with 20 and 30 individually confirmed
  funded channels. Durations 77.3s and 109.3s; peak system memory 44.43% and
  56.41% on the measured host. Each actor sent and received 10,000 sats once.
  Routing totals 20.2 and 30.3 sats respectively; no public peers or real funds.
  Do not extrapolate linearly to a claim of 200 or 500 actual nodes.

[Sanitized evidence and separate report digests](evidence/satsisquorum-lab-aggregate.json).

Dependency gate: initial `nostr 0.44.2` was yanked; use pinned non-yanked
`0.44.8`. An initial real loopback relay-builder candidate passed the wire
fixture but was rejected because `lru 0.16.4` carries RUSTSEC-2026-0253
(unsound) and `nostr-relay-builder 0.44.1` is unmaintained (RUSTSEC-2026-0237).
The replacement fixed local WebSocket server removes both dependencies and
passed again. A version-aware screen of the final lock files against the
[official RustSec snapshot](https://github.com/RustSec/advisory-db/commit/b935532369496f94343cd356147c9516516e0f42)
found no known active vulnerability/unsound matches; `instant 0.1.13` has a
WASM-only maintenance advisory and is excluded from native Linux builds.
No WASM support claim. Registry checksum and yanking snapshot checks passed.
This is not a formal dependency or runtime security audit.

## 250-case lottery and stake hypothesis

[250 per-case lottery traces, two-failure eligibility rule, temporary cooldown and separate penalty-pool accounting](satsisquorum-lottery250.md). This is an offline probability fixture, not real CAPTCHA efficacy or actual LN stake settlement. The observed false-reject loss and redistribution incentives require further tests.

## Larger monetary population

[500 participant coinbases, a 20% on-chain wallet buffer and 80% liquidity budget](satsisquorum-500.md) is a separate actual Core/readback plus accounting experiment. It does not imply 500 independent wallets, Nostr users or live Lightning nodes.

## Primary specifications

- [NIP-01 — signed events and relay protocol](https://github.com/nostr-protocol/nips/blob/master/01.md)
- [NIP-05 — DNS-backed public-key identifiers](https://github.com/nostr-protocol/nips/blob/master/05.md)
- [NIP-17 — private direct messages](https://github.com/nostr-protocol/nips/blob/master/17.md)
- [NIP-59 — gift wrap](https://github.com/nostr-protocol/nips/blob/master/59.md)
- [NIP-44 — encrypted payloads](https://github.com/nostr-protocol/nips/blob/master/44.md)
- [Previously verified percentage reward budget and Core/LND evidence](percentage-rewards.md)

These specifications establish format and cryptographic behavior, not the truth
of evidence, safety of a financial service or real juror participation.

## Docker continuity (candidate)

[Fixed 20/30 actor and Core-only mining500 Compose profiles](../experiments/satsisquorum-docker/README.md) passed official Compose configuration parsing and strict static guards. Each named project has its own persistent volumes and internal network; stopping/restarting does not intentionally delete its state. The metadata fresh/resume check refuses incompatible volumes. Do not copy native test wallets into another ledger, reset attempt markers or delete volumes. The 20-profile actual Docker startup and empty-network identity resume passed on Windows 11 on 26 December ([receipt](evidence/docker20-continuity-windows-2026-12-26.json)); 30 and mining500 runtime, funded-channel recovery and automated mining/payment execution remain NOT TESTED; the current wire relay and crypto fixtures intentionally use ephemeral keys and memory, not a durable bot inbox.

## Windows 11 reproduction queue

The new Rust modules are separate from the existing escrow crate. Start once
Rust and Microsoft C++ build tools are installed using official sources. The
first fetch uses the locked registry dependencies (no public Nostr API or
payment endpoint); following tests use Cargo offline. On Windows CMD from the
repository root:

```cmd
Run-SatsIsquorum.cmd
Run-SatsIsquorum.cmd --wire
```

The first command runs formatting, tests, Clippy and aggregate report for the
pure offline Rust laboratory. The second additionally starts the bounded
IPv4-localhost WebSocket fixture, runs/readbacks the fixed synthetic messages,
and shuts it down. No public accounts are created. Each successful or failed
run writes separate logs/JSON under `results/satsisquorum-<timestamp>`.
Windows local wire runtime passed on 25 December; the common offline runner separately passed 42/42 steps. The combined legacy launcher was not rerun.

For actual large Core/LND and mining trials, use an existing **WSL2 Linux**
installation from Windows 11. The native harnesses inspect Linux `/proc`
process ownership and socket addresses plus memory/disk guards; do not pretend
those checks are portable to Win32. From the repository root in WSL2, follow
[the isolated native runner instructions](../experiments/satsisquorum-native/README.md).
Run the 20-actor transport, then 30-actor transport, then the separate mining
experiment only when ready; preserve each original attempt directory. Do not
reset any existing Docker or native ledger. Native WSL2 execution on the user's
PC passed 26 December: 20/30 rings and mining500, followed by native Windows Rust signed associations. [Mining/association receipt](evidence/mining500-wsl2-nostr-windows-2026-12-26.json). Actual 50/200/500 LND node transport is not yet a claim. A mined-readback file must be a local regular file, not a remote share or URL; the application performs no network or Core RPC calls for that association.
