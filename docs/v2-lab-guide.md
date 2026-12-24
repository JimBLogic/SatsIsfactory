# SatsIsfactory · Lab guide

## What changes and what does NOT change

A single private, reproducible lab to investigate whether a commercial protection layer **denominated in satoshis** makes sense, not another exchange. The branch's entire history is preserved. No real accounts, external operators, public bots, relays, or tokens are created; GitHub Actions are not run, and no funds of real value are used.

The most complete **offline** experiment shares one contract: two test operators quote prices, Buyer and Seller sign the agreement with fresh Nostr keys, the jury is frozen, each Nostr juror is bound to their own ECDSA settlement key, and both contracting parties sign the escrow commitment and an exclusively fictional outpoint. Receipt and acceptance, a synthetic digital dossier, a decision, and the witness of the corresponding transaction are verified. Reward planning uses that same committee. The alternative operator can verify the case file without changing the contract or signing for funds.

Actual Regtest is a separate stage: genuine Bitcoin Core and LND in isolated Docker, with jury selection and preauthorized templates, but not yet a real service that receives votes after funding. Local execution must be confirmed before claiming success. In the Lightning experiment, all simulated recipients use separate invoices from a single lab LND node, not seven independent human-operated nodes.

## 1. Run from your Windows PC

Download the public repository ZIP, extract it, and open PowerShell or CMD in the folder containing `Run-CypherLab.cmd`. You do not need to initialize submodules: external material is referenced by links.

Install Python 3.12 if you do not have it (https://www.python.org/downloads/windows/). No GitHub Actions, Nostr account/API/key, or Docker is required for the first step. Do not initialize submodules: they are references, not dependencies.

From the root:

```powershell
.\Run-CypherLab.cmd --include-synthetic-fixtures
```

The launcher creates a local virtual environment if missing and installs pinned versions of coincurve and qrcode if unavailable. To install manually instead:

```powershell
py -3.12 -m venv .venv
.\.venv\Scripts\python.exe -m pip install --only-binary=:all: -r requirements-commerce.txt
.\.venv\Scripts\python.exe scripts/run_suite_v2.py --include-synthetic-fixtures
```

Check that there are no FAIL results. Actual network tests report NOT TESTED in offline mode. There are no real-money tests.

## 2. Test Bitcoin and Lightning Regtest

On your **personal PC**, open [Docker Desktop](https://docs.docker.com/desktop/setup/install/windows-install/) with WSL2. Verify `docker version`. Do not use a remote daemon or the `DOCKER_HOST`/`DOCKER_CONTEXT` variables. The Compose configuration creates one Bitcoin Core and four LND nodes on an internal network without exposed ports; funds exist only on Regtest. The first startup may download images. Do not use Docker Desktop if your licensing conditions require a paid plan.

Reference payment only, two hops:

```powershell
.\Run-CypherLab.cmd --include-synthetic-fixtures --regtest
```

Next, in a new run, the matrix of nine actual escrow cases (including 5/7 and 7/10, all with Nostr/ECDSA binding):

```powershell
.\Run-CypherLab.cmd --include-synthetic-fixtures --regtest --escrow-regtest
```

To also attempt rewards for seven fictional jurors, **only after all escrow tests pass**:

```powershell
.\Run-CypherLab.cmd --include-synthetic-fixtures --regtest --escrow-regtest --rewards-regtest
```

It is not necessary to run all three sequences: if Docker is ready, start directly with the last one. The earlier stages run in order, and the next stage does not start if any fail. Fictional liquidity is mined and used. Each run creates new candidates and retains the Docker databases and previous transactions. Nothing is deleted, and ambiguous operations are never automatically retried. The reward test uses seven 10,000-sat invoices on one common recipient node, distinguishes seven identifiers, checks both sender and recipient, verifies a two-hop route, and checks the maximum budget. Actual payment of rewards is conditional on a confirmed payout report and verification of the outpoint spend, template, and witness with Core.

At the time of this guide, Logic's Docker environment was unavailable; native daemon tests were blocked by the local RPC permissions of the environment. The script is prepared, but this historical stage does not claim that operations were confirmed. If it fails on your PC, share **the log of that run** before repeating it. To stop the network while retaining all volumes:

```powershell
.\.venv\Scripts\python.exe scripts/lab.py stop
```

### Optional offline Bitcoin Core verifier

If you already have the official local Bitcoin Core 32.1 executable (verify its official signature/checksum; do not download unknown binaries), you can check the format of all candidate transactions without a daemon or RPC:

```powershell
.\Run-CypherLab.cmd --core-tx "C:\Program Files\Bitcoin\daemon\bitcoin-tx.exe" --include-synthetic-fixtures
```

Adjust the example path to your installation. Logic used the official Linux distribution, verified the SHA256, and checked two valid builder signatures (Ava Chow and Michael Ford). Decoding does not verify consensus, CSV maturity, or UTXO existence.

## 3. What to share for result analysis

`results/suite/<date>-<id>/`:

- `summary.json`: machine-readable summary, versions, SHA256 hashes of each module, and Git status when available.
- `report.md`: readable table; PASS/FAIL/SKIP/NOT TESTED, expected/observed, seconds.
- `tests/*.json`: one record per test and experiment (includes parameters, results, and a link to the original report when applicable).
- `economics-matrix.json`: 216 exact mathematical scenarios, not statistical observations.
- Signed case files are at `results/integrated-<id>-.../report.json`, `escrow-fixture.json`, `linked-<id>-.../report.json`, and `reward-plan-<id>-.../report.json`; Regtest candidates are at `results/suite-escrow-.../report.json`. If a reward is uncertain, preserve `results/rewards-ledger/<txid>/report.json` and the same user's SQLite database `~/.satsisfactory/regtest-rewards-v2.sqlite3`; do not delete the journal or retry the payment. [Replay guard and limitations](reward-replay-guard.md).

Attach the consolidated JSON and Markdown first. Only the specific originals needed for further review will be requested. Reports contain test data (including clearly fictional canaries with the flag); never copy private keys, seeds, or real people's data to this repository. Results directories are ignored by Git. On Windows, select files manually or compress **only the requested reports**, not the virtual environment or Docker volumes.

## 4. Covered cases and acceptance rules

| Scenario | Expected | Risk being tested |
|---|---|---|
| Cooperative | Acceptance, 2/2; zero jury rewards | Avoid forced arbitration |
| Receipt without acceptance | Signed receipt, no automatic authorization to collect payment | Delivery does not equal contents/quality |
| Seller | 100% to Seller with 5/7 or 7/10 | Preauthorized output only |
| Buyer | 100% to Buyer with quorum | False deliverable/agreed conditions |
| Partial | 70% to Seller, 30% to Buyer | Agreed split, exact sum |
| No quorum | No verdict; pre-agreed recovery | Blocking, absences, dissent |
| Timeout (escrow-specific) | CSV recovery only after maturity | Premature payment rejected |
| Test attacks | Modified signature, inadequate quorum, changed outputs, incorrect witness, and replay rejected | Do not trust a TXID or HTTP status |
| Competition | 2 bp vs 1 bp; a second key verifies the same case file | Do not grant custody to an operator |
| Privacy | Synthetic canaries in local view, not in public dossier/export | Risk of correlating buyers |

The 50/50 recovery split is a pre-agreed condition **only in the demo**, not a universally fair rule: it might be unacceptable to someone who has already delivered an expensive item. Dispute and cooperative paths may compete with recovery for the same UTXO; CSV permits the new spend once its delay has elapsed, but does not disable earlier paths. Simulated timings and voters prove neither independent arbitration nor the truth of a delivery.

## 5. What differentiates this approach from alternatives

- [Gateway and competition](gateway-v2.md): operator as a service; optional Telegram notification interface without keys or private evidence. No public API or bot yet.
- [Jury](jury-v2.md): signed roster, 5/7 and 7/10, three outcomes and no quorum, evidence of equivocation without automatically penalizing the minority.
- [Escrow](escrow-v2.md): three Bitcoin P2WSH paths; both parties preauthorize all destinations; jurors cannot arbitrarily redirect funds.
- [Privacy](privacy-v2.md): minimized dossier, salted commitments, and per-case aliases. No real-video redaction or absolute anonymity.
- [Economics](economics-v2.md): costs, availability, collusion, and bilateral profitability.
- [Runner](run-suite-v2.md): log details.
- [Independent review](v2-review.md): falsification, risks, and next steps.

A bot with an npub does not automatically make arbitrators independent. Real shipping data, network traffic, and on-chain BTC can reveal relationships. From a survivability standpoint, the alternate interface is not optional: the contract must be able to exit without any operator acting as custodian.

## 6. Next milestone after reviewing your results

1. Confirm actual Regtest cases and balances with Core, including outputs and negative failures; review any NOT TESTED results.
2. Split the ceremony into a genuine pre-funding phase and a separate post-delivery phase: the current fixture generates the entire history in one process. Ensure both parties exchange and securely store recovery packages.
3. Separate Lightning reward nodes/identities: payment of seven invoices to a single recipient proves protocol settlement, not a plurality of people. Test liquidity, outages, reorganizations, and duplicate invoices.
4. Capture digital evidence against a contract and verifiable quality criterion. Remain in the lab until that flow actually reduces risk and cost for both parties; physical goods and external fiat require additional authenticity and minimal-disclosure checks.

Do not switch to mainnet, move real funds, or deploy externally.
