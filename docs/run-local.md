# Historical five-container SatsIsfactory lab on Windows

> This guide describes the original isolated Docker lab, not the current general quickstart. Start with the [offline-first guide](start-here.md) and [verification queue](verification-queue.md). Preserve original state, never repeat a completed or uncertain payment, and do not use this runner for the separate 20/30-actor profiles.

**Real Regtest, not a protocol simulation.** The Bitcoin Core daemon validates and mines local blocks; LND creates channels, signs funding transactions, and uses HTLCs, onion routing, and BOLT11 invoices. The keys, addresses, and funds belong to a separate, fictional chain. Do not connect to mainnet or change flags to turn this configuration into a production environment.

## Versions and provenance (reviewed 2026-12-22)

- Bitcoin Core **32.1** ([official release](https://github.com/bitcoin/bitcoin/releases/tag/v32.1)). **Community-built** test image `bitcoin/bitcoin:32.1` ([Docker Hub](https://hub.docker.com/r/bitcoin/bitcoin), [build recipe](https://github.com/willcl-ark/bitcoin-core-docker/blob/master/32.1/Dockerfile)). This is not an official Bitcoin Core project image. It is used only in this lab.
- LND **v0.21.8-beta** ([release](https://github.com/lightningnetwork/lnd/releases/tag/v0.21.8-beta), [Lightning Labs image](https://hub.docker.com/r/lightninglabs/lnd/tags)). This is a regular distribution release, not an RC: it was published on November 11. v0.22.0-beta was released on December 18, so we retained the previous maintained release line during the seven-day precautionary window. Review release notes and advisories before updating. Tags are pinned by version, not digest; the first run must record the actual digests. The first Windows Regtest reproduction passed; see v2-validation.md and its limitations.
- [LND Docker guide](https://github.com/lightningnetwork/lnd/blob/v0.21.8-beta/docker/README.md) and [LND configuration](https://github.com/lightningnetwork/lnd/blob/v0.21.8-beta/sample-lnd.conf).
- [Lightning BOLT specifications](https://github.com/lightning/bolts): references for the actual protocol exercised, not a dependency that needs to be compiled.

## 1. Prepare your computer

On your **personal PC**: Docker Desktop with WSL2 running and Python 3 (check `py -3 --version`; if your installation uses `python`, substitute `python` for `py -3`). You do not need Polar, GitHub Actions, or a real Bitcoin wallet. Do not use a work computer.

Open PowerShell in the folder where you extracted or cloned the lab files. No submodules are required.

```powershell
docker version
docker compose version
py -3 --version
docker compose config --quiet
```

## Optional: test the economics before using Docker

```powershell
py -3 scripts/economics.py --out results/economics-01
```

[Simulator guide](economics.md). This does not touch the ledger and requires neither Docker nor network access.

## 2. Start the lab and test one mission at a time

```powershell
py -3 scripts/lab.py up
py -3 scripts/lab.py setup
py -3 scripts/lab.py status
py -3 scripts/lab.py pay
```

- `up`: checks Compose, starts Bitcoin Core and four LND nodes, and verifies the internal network and Regtest.
- `setup`: mines blocks to mature rewards, credits Buyer and Router with up to 500,000 fictional sats if they need funds, opens two 200,000-sat channels, and waits for a route. It does not pay invoices.
- `status`: displays the actual Docker subnet, chain, LND versions, balances, and channels.
- `pay`: creates a **Regtest BOLT11 invoice** for Seller for 10,000 sats, validates destination, amount, and network, makes one attempt with a maximum fee of 100 fictional sats, and requires the recipient to be settled, the sender to report SUCCEEDED, and a two-hop route. It verifies the on-chain funding outputs and returns evidence. It does not accept external invoices or automatically retry.
- `stop`: stops containers without deleting volumes.

Each execution of `pay` creates a new test invoice. Do not repeat an ambiguous error without reviewing its payment hash. All commands use the `cypherlab-regtest` Docker project and the local file, not other nodes.

To verify that the images in use match the images you downloaded:

```powershell
docker compose images
docker image inspect bitcoin/bitcoin:32.1 --format '{{json .RepoDigests}}'
docker image inspect lightninglabs/lnd:v0.21.8-beta --format '{{json .RepoDigests}}'
docker compose ps
```

## 3. Evidence of operation

When `pay` completes, the objective is to see JSON containing:

- The `regtest` chain, Bitcoin version, and four LND versions.
- Payment identifier, amount, fee, and Buyer → Router → Seller route.
- Two funding TXIDs, block, confirmations, output index, script type, and amount.
- Channel balances before and after the payment, including public node fingerprints.
- Final `SETTLED_TWO_HOP` status. This appears only if the parties verify the conditions above.

To manually verify a funding identifier shown in the report:

```powershell
docker compose exec -T bitcoin bitcoin-cli -regtest -rpcuser=cypherlab -rpcpassword=regtest-only-not-a-real-secret getrawtransaction <TXID_REGTEST> true
```

Replace the placeholder with your actual test TXID. You will see inputs, witness data where applicable, and outputs. No private-key export is required.

A payment validated by Core and LND would demonstrate the specific cryptographic rules used in Regtest. It does not demonstrate that a `bcrt1...` address works on mainnet: mainnet would use its own addresses, UTXOs, network parameters, and liquidity, with the corresponding valid signatures. The tests do not yet measure public-network latency, operational fund security, real fees, hostile peer behavior, or every script and channel activation or variant. Do not change flags and assume that this project is suitable for real capital.

## 4. Stop without losing progress

```powershell
py -3 scripts/lab.py stop
```

When returning, execute `up` and then `status`. `setup` detects active or pending baseline channels and does not fund them again; it may mine more fictional blocks. The script does not invoke `down -v`, delete wallets, or publish ports. The Adversary node has no channels in the first mission.

## 5. Completed and pending validation

- Python: compilation, CLI help, and eight safety-barrier unit tests; PASS in managed Linux on 2026-12-22.
- YAML: parsing, names of five isolated services and volumes, no ports, Regtest parameters, and the sample credential hash were statically verified.
- Docker E2E Regtest: first Windows trial confirmed; this is an isolated lab, not a production guarantee. See v2-validation.md.
- Local checks before the mission: `py -3 -m unittest discover -s tests -v` and `docker compose config --quiet`.

If something fails: `docker compose ps`, `docker compose logs --tail 100 bitcoin buyer router seller adversary`. Share only non-sensitive excerpts. Never share macaroons, seeds, keys, or complete dumps.
