# SatsIsfactory — Bitcoin-native commercial agreement research

![SatsIsfactory research banner](assets/branding/SatsIsfactory-banner.png)

**Fair trade. Verified in sats.**  
Open research laboratory for Bitcoin Core, Lightning and signed Nostr-style contracts, with competitive coordination and independently chosen arbitration.

> ⚠️ Experimental software. Bitcoin Regtest only. Synthetic identities and funds. Not an exchange, wallet, production escrow or financial service. No real money. No claim of production security.

## Research history and verification status

[Chronological milestone index](docs/history/README.md) tracks each published
increment, what changed, actual versus modeled results, failures, fixes and
the next verification gates. [23 December](docs/history/2026-12-23.md) ·
[24 December](docs/history/2026-12-24.md). This is an evidence index, not a
claim that every milestone is one integrated end-to-end result.

## Follow the sats: what we actually tested

Four actual Regtest experiments followed **50 million and 100 million sats**
through signed synthetic juror votes, confirmed Bitcoin escrow settlement, and
separate Lightning remuneration capped at 0.1% of the principal.

![50 million test sats, 5-of-7 verdict, 49,994 sats paid to seven distinct Lightning nodes under the 0.1% budget](assets/diagrams/budget-50m-seller-win.svg)

**[See all four visual experiments, including the 1 BTC 7-of-10 panel](docs/visual-walkthrough.md).**
Compare the full budget with the amount actually paid, and the two no-quorum
recoveries. [Five fee-rate scenarios](docs/percentage-rewards.md) ·
[Historical stress-test walkthrough](docs/visual-walkthrough-legacy.md) ·
[Diagram sources](assets/diagrams/README.md).

## What this explores

- Agreements priced in satoshis, with two participants retaining control.
- On-chain P2WSH escrow with cooperative settlement, jointly preauthorised 5-of-7 / 7-of-10 jury outcomes and timelocked recovery.
- Local BIP340-signed participant and operator events, linked to ECDSA witness keys.
- Modelled opt-in Lightning remuneration for jurors, independent of the vote.
- Minimized evidence dossiers and a deterministic analytical economic matrix (216 synthetic scenarios).

## Rust policy core — experimental

The Rust 0.4 core verifies signed synthetic jury reports and dual-key binding, builds P2WSH scripts and BIP143 transaction signatures, and serializes the final spend. Bitcoin Core independently validates and confirms the Regtest transactions. Rust now also includes a read-only local Core diagnostic, offline report consistency audit and combined synthetic Nostr + LND key proof verifier. Python remains the fixture generator, independent test reference and local mutating RPC driver. No real funds or production settlement authority. [Phase 4: local diagnostics and report verification](docs/rust-phase4.md) · [Phase 3: actual Regtest reproduction](docs/rust-phase3.md) · [Phase 2](docs/rust-phase2.md) · [Phase 1](docs/rust-migration.md).

## Reproduce the Rust-backed Regtest lab

Start Docker Desktop (no containers need to be started manually), then from
CMD in the repository root:

```cmd
Run-SatsIsfactory-Rust-Regtest.cmd --regtest --rewards
```

This runs the offline gate, starts the existing isolated Regtest containers,
checks nine escrow settlements, and optionally tests one seven-invoice LND
reward group. Never real funds. See the [phase 3 guide](docs/rust-phase3.md).

## Phase 5: linked escrow and beneficiary experiments

[Progressive verification ladder](docs/phase5-ladder.md) connects actual Rust-backed escrow, signed eligible jurors and distinct Lightning receiver nodes. Research only; verify one scenario at a time.

[Detailed milestone diagram](assets/diagrams/phase5-ladder.svg).

## SatsIsquorum — 200 / 500 participant laboratory

Private local Nostr transport, receipt-to-evidence state transition, 24-hour
logical jury model, actual 20- and 30-actor Lightning transport, and an isolated
500-coinbase Regtest economy. [Coordination experiments](docs/satsisquorum-lab.md)
· [500 mined allocations / peer model](docs/satsisquorum-500.md) ·
[250-case lottery and stake analysis](docs/satsisquorum-lottery250.md) ·
[Independent roundtable](docs/satsisquorum-roundtable.md) ·
[Fairness, finite balances and 500-node scale decision](docs/satsisquorum-policy-comparison.md) ·
[Review gates, signed receipts and outage comparison](docs/satsisquorum-review-gates.md) ·
[Signed case and finite accounting integration boundary](docs/satsisquorum-case-integration.md) ·
[Windows/Docker continuity and limits](docs/satsisquorum-lab.md#windows-11-reproduction-queue).
No public accounts, artificial followers, live 500-node network or real funds.

## Percentage-based reward budget — four actual Regtest cases

[50 million and 100 million sats research profiles](docs/percentage-rewards.md) use a maximum total budget of 0.1% rather than the historical fixed test rewards. The 1 BTC profile preserves the signed 7-of-10 rule. All four native Linux scenarios passed, including no-quorum recovery with unpaid absent seats. [See the measured costs and five fee-rate scenarios](docs/percentage-rewards.md).

## Independent Lightning receiver experiment

Seven actual distinct receiver processes were verified in a separate native
Regtest run; the new isolated Docker topology is available for local
reproduction, not yet Windows-tested. It is not linked to a prior escrow.
[Read the experiment and limits](docs/independent-jurors.md).

## Reproduce the original Python lab

From the repository root on Windows with Python 3.12:

```powershell
.\Run-CypherLab.cmd --include-synthetic-fixtures
```

With **local** Docker Desktop running (no real funds, no published RPC ports):

```powershell
.\Run-CypherLab.cmd --include-synthetic-fixtures --regtest --escrow-regtest --rewards-regtest
```

The runner only proceeds after its guards and offline checks. The first run may
install pinned Python packages and pull the fixed Regtest test images.
To stop without removing data, use Docker Desktop Stop or `scripts/lab.py stop`.
Do not rerun an ambiguous payment. Each run produces a Markdown report and
structured JSON under the ignored `results/` directory.

The next lab increment adds separate local Python actor processes, with independent ephemeral keys, signed evidence review and deliberate no-shows/disputes. See [process-level actors](docs/actors-v3.md). They remain local, synthetic, and not independent humans or network nodes.

[Complete lab guide](docs/v2-lab-guide.md) · [Threat model](docs/v2-review.md) · [Validation](docs/v2-validation.md)

## Verified and unproven

**24 December 2026:** Real local Core/LND Regtest tests on native Linux
confirmed the nine-escrow + seven-reward flows through the new durable guard
in both Rust-backed and reference paths, and an independent 9-LND topology
paid seven distinct receiver nodes. The Phase 3 Windows Docker run had
already passed on 23 December. Phase 4 Windows/Docker execution has not yet
been verified. [Phase 4 evidence and limits](docs/rust-phase4.md).

The first Windows Regtest experiment finished with **288 PASS**, zero
failures, skips or untested cases in the selected suite. It included nine
confirmed escrow payouts, five negative checks per escrow, and eight
Lightning payments of 10,000 fictional sats. The seven juror reward invoices
used one test receiving node. A separate offline run independently decoded 26
candidates using official Bitcoin Core tools. The tests do not establish
independent human jurors, real economic viability, authentic external evidence,
or mainnet safety. Nostr-style synthetic signed transcripts are not a live
federated relay service. Keys and actors are test fixtures and not commercial
participants.

## Design documentation

Earlier research notes retain their original dates and status. CypherLab is the historical name of this laboratory; some reproducibility commands and protocol identifiers intentionally retain it.

[Economics](docs/economics-v2.md) · [Gateway and portable state](docs/gateway-v2.md) ·
[Jury](docs/jury-v2.md) · [Escrow](docs/escrow-v2.md) · [Privacy](docs/privacy-v2.md) ·
[Run suite and reports](docs/run-suite-v2.md) · [Research references](docs/upstreams.md).

The internal lab command, schema and Compose names retain their original
`cypherlab` identifier for reproducibility. This is not a fork of the Bitcoin
or Lightning protocols.

## Contributions and license

[Contributing](CONTRIBUTING.md) · [Security](SECURITY.md) ·
[Third-party notices](THIRD_PARTY_NOTICES.md) · [MIT](LICENSE).
Open research, skeptical review and verifiable negative results are welcome.
