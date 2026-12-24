# SatsIsfactory · Run tests and collect evidence (Windows)

This launcher is a research tool: no operation uses mainnet or real money. It does not open Telegram, publish to Nostr, run GitHub Actions, or request a wallet seed. The privacy, jury, operator, and mathematics modules are experiments, not a certified arbitration service.

## One command: tests without Docker

In PowerShell, inside the repository (historically the CypherLab branch):

    py -3.12 -m venv .venv
    .\.venv\Scripts\python.exe -m pip install --only-binary=:all: -r requirements-commerce.txt
    .\.venv\Scripts\python.exe scripts/run_suite_v2.py

Requires Python 3.12 or later. Installing public dependencies requires internet access; offline execution does not require network access. Do not automatically execute code from external submodules.

- Finds local tests/test_*.py files and runs each unittest module in a separate process.
- Tests must remain offline under the repository's contract. Future RPC/Docker tests must live under integration_*.py and be explicitly added to Regtest mode, not offline discovery.
- Maximum time per module: 180 s; configurable with --test-timeout 600.
- Each case is marked PASS, FAIL, SKIP, or NOT TESTED. An expected failure is recorded as SKIP, never as success.
- Records an additional privacy demonstration using artificial canaries and generates a matrix of 216 economic hypotheses, checking that the probabilities in each row sum to exactly one. This does not certify economic viability.
- Runs neither containers nor real arbitration obligations.

## Logs and report

Each run creates a new, independent results/suite/YYYYmmddTHHMMSSZ-id/ folder:

| File | Contents |
|---|---|
| summary.json | Identifier, UTC start/end, commit, tracked changes, OS/Python, mode, totals, and complete results. JSON intended for automated analysis. |
| report.md | Readable summary and a link to each piece of evidence. |
| tests/0001-pass.json, etc. | One file per case, containing expected/observed result, duration, status, version, and failure location when available. |
| regtest.pay log | Payment hash, amount, fee, two-hop route, and funding TXIDs/confirmations. Only explicitly allowed fields from local Regtest. |
| privacy.demo log | Seven checks and each canary's result by audience. |
| economics-matrix.json | 216 rows with assumptions and exact fractions. These are not empirical observations. |

Raw stdout/stderr, exception messages and values, subtest parameters, personal paths, seeds, macaroons, private keys, and environment variables **are not saved**. This prevents error logs from capturing unnecessary data. When a test fails, it reports the error type and the file/line within scripts/ or tests/ if available; arbitrary exception text is omitted. It is not a professional data-loss prevention system. Do not introduce real data into the lab.

To view the literal fictional privacy canaries, only in your own test:

    .\.venv\Scripts\python.exe scripts/run_suite_v2.py --include-synthetic-fixtures

The report includes only the known fictional values of this experiment, never data from other files or arbitrary inputs. Keep the report local; you can share it with Logic to review the results. A report without literal canaries can also be generated (default mode). Both routes compare the same eight artificial canaries; the option does not change the protocol guarantees.

Share **summary.json** or **report.md**, and the relevant JSON file if a test fails. There is no need to send Docker logs, LND databases, or wallet configurations.

Exit codes: 0 means no failures and no requested tests left unexecuted; 1 means failure; 2 means a requested test was not executed. SKIP is not PASS. NOT TESTED for unrequested Regtest and escrow sections does not fail offline mode.

## Optional: real Lightning test on local Regtest

Only on your personal PC, with Docker Desktop open and a local backend:

    .\.venv\Scripts\python.exe scripts/run_suite_v2.py --regtest

Never use a remote Docker context. The script checks that Docker points to a local Unix socket or Windows named pipe and that Compose meets the restrictions in scripts/lab.py. Only when the offline tests and that control pass will it run lab.py up + setup + pay once. It may need to download the versioned Bitcoin Core and LND images; it makes no purchases. It checks the Regtest chain, internal network, and containers according to the original script. The payment step must demonstrate a 10,000-fictional-sat amount, a multi-hop route, and confirmations of the outputs funding both channels; an exit code of 0 without evidence is not a PASS. An ambiguous operation is never retried automatically.

The network is preserved between runs. A new explicit --regtest run can generate a new fictional payment and consume outbound liquidity. It does not reset the ledger or automatically generate unlimited Lightning capacity. If a channel runs out of liquidity, record the failure and decide how to recover it. To stop without deleting volumes:

    .\.venv\Scripts\python.exe scripts/lab.py stop

Do not use docker compose down -v unless you deliberately want to destroy the lab.

## Optional: on-chain escrow matrix

Add the following command only when you want to run the escrow tests using fictional BTC. It may take longer than the Lightning test:

    .\.venv\Scripts\python.exe scripts/run_suite_v2.py --regtest --escrow-regtest

After the preliminary controls and Lightning pass, it runs seven 5/7 variants and two 7/10 variants (the second series uses 100,000,000 fictional sats): cooperative, seller wins, buyer wins, partial 70/30, no quorum, receipt without acceptance, and timeout. The recovery variant uses a 50/50 split explicitly agreed upon before funding in this simulation; it is neither a finding of guilt nor a universal rule.

Each case report retains relevant positive and negative checks, contract hash, TXIDs, outputs, fee, and confirmation. A case whose report fails to reconcile fails and stops subsequent attempts. The escrow script also saves its own synthetic report under results/suite-escrow-.../report.json.

Additional Lightning payments associated with arbitration will be an independent, explicit step: never pay an invoice again if its outcome is ambiguous. See the branch README for the specific command.

## Limitations

- Successful unit tests demonstrate their stated behavior under synthetic conditions; they do not by themselves validate the complete flow of funds.
- Do not confuse a valid signature with factual truth, delivery with acceptance, or arbitration payment with secure custody.
- Reports do not contain real participants' histories or calculate empirical probabilities of fraud.
- The first Docker/Bitcoin/Lightning test must actually be executed in an authorized environment. If it was not run, it is not reported as PASS.

## Extension integrated into the cypherlab branch

The runner also generates twelve complete case files (six scenarios × 5/7 and 7/10) with a shared contract across the gateway, evidence, jury, signed Bitcoin templates, and fee plan. A fictional outpoint is created but never broadcast. Fourteen separate jury-linked escrow cases and ten associated reward plans also produce reports. A second process re-verifies signatures in every case file; an exit code alone is insufficient.

The `--core-tx <official executable path>` option compares 26 candidate transactions with the offline `bitcoin-tx` 32.1 decoder. The `--regtest --escrow-regtest --rewards-regtest` option runs the optional actual reward-payment test using seven invoices on a single lab LND node, only if the confirmed escrow matrix passed. It does not guarantee seven independent recipients and does not repeat ambiguous payments.

The summary includes module SHA256 hashes and dependency versions, even when downloaded as a ZIP without Git history. See the [main guide](v2-lab-guide.md).

### Local progress and provenance (v2.1)

The console shows the actual start and end of each phase, module, and scenario, along with duration and verified counts. It does not show raw logs, order data, commands, or estimated percentages. Progress goes to stderr; final paths remain on stdout.

When `--regtest` has verified setup, the report adds a single provenance observation for the five containers: configured image, local `sha256` ID, `RepoDigests` of the expected repositories, and binary version observed through RPC. It does not download, start, or update images, repeat any payment, or change the safety gate. `PARTIAL` means a digest or version is missing or mismatched; `NOT TESTED` means it could not be observed. This metadata is separate from the test count and does not constitute an image signature or audit.
