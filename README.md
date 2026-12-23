# SatsIsfactory — Bitcoin-native commercial agreement research

![SatsIsfactory research banner](assets/branding/SatsIsfactory-banner.png)

**Fair trade. Verified in sats.**  
Open research laboratory for Bitcoin Core, Lightning and signed Nostr-style contracts, with competitive coordination and independently chosen arbitration.

> ⚠️ Experimental software. Bitcoin Regtest only. Synthetic identities and funds. Not an exchange, wallet, production escrow or financial service. No real money. No claim of production security.

## What this explores

- Agreements priced in satoshis, with two participants retaining control.
- On-chain P2WSH escrow with cooperative settlement, jointly preauthorised 5-of-7 / 7-of-10 jury outcomes and timelocked recovery.
- Local BIP340-signed participant and operator events, linked to ECDSA witness keys.
- Modelled opt-in Lightning remuneration for jurors, independent of the vote.
- Minimized evidence dossiers and a deterministic analytical economic matrix (216 synthetic scenarios).

## Rust policy core — experimental

The Rust core verifies signed synthetic jury reports and dual-key binding, builds P2WSH scripts and BIP143 transaction signatures, and serializes the final spend. Bitcoin Core independently validates and confirms the Regtest transactions. Python remains the fixture generator, independent test reference and local RPC driver. No real funds or production settlement authority. [Phase 3: actual Regtest reproduction](docs/rust-phase3.md) · [Phase 2](docs/rust-phase2.md) · [Phase 1](docs/rust-migration.md).

## Reproduce the Rust-backed Regtest lab

Start Docker Desktop (no containers need to be started manually), then from
CMD in the repository root:

```cmd
Run-SatsIsfactory-Rust-Regtest.cmd --regtest --rewards
```

This runs the offline gate, starts the existing isolated Regtest containers,
checks nine escrow settlements, and optionally tests one seven-invoice LND
reward group. Never real funds. See the [phase 3 guide](docs/rust-phase3.md).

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

[Complete lab guide (ES)](docs/v2-lab-guide.md) · [Threat model](docs/v2-review.md) · [Validation](docs/v2-validation.md)

## Verified and unproven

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
