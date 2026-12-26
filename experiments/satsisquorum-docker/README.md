# Persistent Docker Regtest candidates for Windows 11

**Research-only infrastructure candidates. No real money.** These files prepare
persistent local Docker Desktop (Linux containers / WSL2 backend) projects.
They are **not** an automated Docker mining, channel-funding, Nostr or payment
runner. The 20- and 30-actor actual tests and 500-coinbase actual test were
completed using native Linux upstream executables and reproduced on Ubuntu
WSL2 on a Windows 11 host. On 26 December, the 20-actor Docker profile
passed empty-network identity continuity on Windows 11; 30 and mining500
Docker runtime remain **NOT TESTED**. Static Compose parsing is not equivalent
to starting a container, verifying a chain, or settling a payment.

## Fixed and independent projects

| Candidate | Compose project name | Services | Persistent named volumes |
|---|---|---:|---:|
| compose.20.yaml | satsisquorum-20-regtest | 1 Bitcoin Core + 1 router LND + 20 actor LND = 22 | 22 |
| compose.30.yaml | satsisquorum-30-regtest | 1 Bitcoin Core + 1 router LND + 30 actor LND = 32 | 32 |
| compose.mining500.yaml | satsisquorum-mining500-regtest | 1 Bitcoin Core only (no LND) | 1 |

All three declare a different Compose project and internal bridge. Every
service has exactly one local named, project-scoped persistent volume: the
Core chain/wallet directory, or the corresponding LND identity, channel and
wallet directory. No host bind mounts, external named volumes, public ports,
external links, privileged containers, shared network or automatic mining.
The 500-coinbase candidate is **one Core container**, not 500 wallets, 500 LND
nodes or a script that automatically creates 500 addresses. On initial start
the chain is empty Regtest genesis; a resumed chain comes from its own volume.

The pinned source image tags match the existing SatsIsfactory Compose lab:
bitcoin/bitcoin:32.1 (community image; Bitcoin Core project does not endorse
it) and lightninglabs/lnd:v0.21.8-beta. Tags are not immutable digests; these
Docker images have **not** been executed or independently tied byte-for-byte
to the checksum-verified native release archives. Do not silently substitute
tags or versions. Docker may need to obtain these exact images once; no paid
services or cloud Docker daemons are required for this local lab.

LND uses local container-scoped bitcoind RPC and ZMQ, whereas the native
experiments used loopback RPC polling. Docker has no host-published service
ports, but the Core RPC and ZMQ listeners are accessible to their own internal
network, by design. Only LND's container-local RPC is enabled; no REST listener.
The fixed RPC password and insecure automatic test-wallet creation are for
this disposable **Regtest-only** lab. Never use real wallet state or production
credentials. Neither topology pre-opens channels or transfers sats.

## Windows setup and safeguards

Use only a personal PC, Docker Desktop with the WSL2/Linux backend, and Python
3.12. Confirm that Docker Desktop's local context is selected; do not use a
remote Docker host or override the Compose project name. If Docker Desktop
licensing would require a paid subscription for your specific use, do not
proceed under a paid plan without review.

The scripts below are run from a Windows CMD window opened in this directory:

    cd /d "%USERPROFILE%\Desktop\SatsIsfactory-main\experiments\satsisquorum-docker"
    docker context show
    docker info --format "{{.OSType}}"
    py -3.12 --version

The OS type must be linux, with a local Docker Desktop endpoint. Clear any
manually set environment overrides from the **current CMD window**, if present:

    set DOCKER_HOST=
    set DOCKER_CONTEXT=
    set COMPOSE_PROJECT_NAME=
    set COMPOSE_FILE=
    set COMPOSE_PROFILES=
    set COMPOSE_ENV_FILES=
    set COMPOSE_PATH_SEPARATOR=
    set COMPOSE_COMPATIBILITY=

Do not add an .env file to this configuration directory or use local Compose
override files. No directory is shared between projects. Explicit project
names in every command are intentional: keep the exact same name, file and
local daemon on subsequent sessions.

### 1. Static checks — no daemon mutation

    py -3.12 verify_compose.py --profile all
    py -3.12 test_verify_compose.py -v

These validate the normalized configuration using the installed Compose
parser, not an approximation by regex. The verifier checks exact service
rosters, original image tags, commands and flags, local volume names,
internal network, security flags, resource ceilings and non-mutating health
checks. Unexpected host access, additional services, another project's
volume, externally managed volume, public network or mining command are
rejected. If a newer Compose version normalizes the model differently, stop
and inspect the exact mismatch rather than bypassing the verification.

The optional local metadata preflight below performs read-only calls to the
local Docker daemon. It requires a local Linux endpoint and never launches,
mines, opens channels or pays. It is not a wallet balance, chain, liquidity or
payment replay check and is not atomic with the separate manual startup.
A different person/process must not operate these projects concurrently.

### 2. First launch a 20-actor candidate, only if actually fresh

Check that the planned named volumes, project network and containers have
never been created on the selected daemon:

    py -3.12 verify_compose.py --profile 20 --state fresh

Only after a successful check start the fixed project:

    docker compose -p satsisquorum-20-regtest -f compose.20.yaml up -d
    docker compose -p satsisquorum-20-regtest -f compose.20.yaml ps
    docker compose -p satsisquorum-20-regtest -f compose.20.yaml exec -T bitcoin bitcoin-cli -regtest -rpcuser=cypherlab -rpcpassword=regtest-only-not-a-real-secret getblockchaininfo
    docker compose -p satsisquorum-20-regtest -f compose.20.yaml exec -T actor01 lncli --network=regtest getinfo

Verify the Core chain is regtest and the LND network is regtest. The previous
native measurements do not certify these Docker containers. Inspect readiness
before any further work. A partially created project is not a fresh project;
do not retry blindly or remove partial state. The candidate does not include
the Docker mining/funding/payment orchestration that would create the actual
20-node proof.

### 3. Stop and resume, keeping the exact same data

To stop a running candidate normally:

    docker compose -p satsisquorum-20-regtest -f compose.20.yaml stop

The project uses restart: no; it will not silently restart on daemon restart.
Docker named volumes remain. Before resuming on the same local daemon check
all expected data volumes are still present, labelled for the correct
project, and not also mounted by a foreign container:

    py -3.12 verify_compose.py --profile 20 --state resume
    docker compose -p satsisquorum-20-regtest -f compose.20.yaml up -d --no-recreate
    docker compose -p satsisquorum-20-regtest -f compose.20.yaml ps

Then recheck chain/network and original node identities and channel states.
A missing data volume is a stop condition, not permission to automatically
reinitialize a new wallet or chain. The metadata check refuses absent or
wrong-project volumes and unexpected runtime attachments. It is a point in
time check and does not guarantee physical disk durability, database integrity
or a complete backup. A normal stop allows graceful shutdown; unexpected power
loss or Docker Desktop reset can still cause interruption or data loss.

**Never run down -v, docker volume rm, or a Docker prune with volumes for
these projects to resume or solve a failed experiment.** Do not delete the
Docker Desktop WSL disk or factory-reset it. Do not force-recreate a container
if the associated wallet/chain state or previous attempt is uncertain.

Any future mutating Docker runner must keep a separate durable, private
per-project settlement/mining journal outside the repository and *outside*
disposable container filesystems. It must reserve before each action, check
original invoice/transaction hashes after interruption, refuse already
reserved/ambiguous attempts on restart, and never rely on named volumes alone
as payment idempotency. Until that runner exists, the commands here only
start, inspect and stop infrastructure. Do not run the existing smaller
SatsIsfactory runners against these new projects; their hard-coded topology,
project names and journals differ.

### 4. Separate 30 actor or 500-coinbase infrastructure, not an upgrade of 20

Stop the 20-actor project before starting another topology. On a *fresh*
30-actor candidate:

    py -3.12 verify_compose.py --profile 30 --state fresh
    docker compose -p satsisquorum-30-regtest -f compose.30.yaml up -d
    docker compose -p satsisquorum-30-regtest -f compose.30.yaml ps

Resume only the 30 profile with:

    py -3.12 verify_compose.py --profile 30 --state resume
    docker compose -p satsisquorum-30-regtest -f compose.30.yaml up -d --no-recreate

Stop only that profile with:

    docker compose -p satsisquorum-30-regtest -f compose.30.yaml stop

For the Core-only candidate, use its own exact project name and configuration:

    py -3.12 verify_compose.py --profile mining500 --state fresh
    docker compose -p satsisquorum-mining500-regtest -f compose.mining500.yaml up -d
    docker compose -p satsisquorum-mining500-regtest -f compose.mining500.yaml ps
    docker compose -p satsisquorum-mining500-regtest -f compose.mining500.yaml stop
    py -3.12 verify_compose.py --profile mining500 --state resume
    docker compose -p satsisquorum-mining500-regtest -f compose.mining500.yaml up -d --no-recreate

The mining500 project is independent, contains no LND service and does not
automatically mine. This candidate does not implement the native 500-coinbase
experiment. Its separate Windows/Docker execution remains a future test.

**Continuity is within one persistent project**, not across the three profiles.
Moving from 20 to 30 does not add actors to the original 20-node chain. Starting
30 uses a different chain, different wallets and different named volumes.
If we need expansion of one existing ledger instead, that requires a separately
reviewed migration/extension design and verified backups. Do not blindly copy
native wallets, chain directories, channels, macaroons, keys or Docker volumes
between profiles or network implementations.

## Resource limits and privacy

The config caps each container at 512 MiB memory, each LND at 1 CPU and Core
at 2 CPUs; LND also has fixed Go soft heap/CPU settings. Those are per-container
limits, not a global memory safety monitor or performance guarantee. Maximum
configured memory across all containers would be 11 GiB for 20 actors or
16 GiB for 30 actors; actual native measured usage was much lower. Docker/WSL2
has overhead and will not necessarily match native resource measurements.
Start at 20, monitor local memory and disk, and do not run the 20- and 30-actor
profiles simultaneously. Stop gracefully before exhausting host or WSL2
resources. The 50-actor native trial was not attempted and 200 actual LND nodes
remain deliberately untested.

    docker stats --no-stream

Named volumes, test wallet seeds/keys, payment logs and macaroons are private
synthetic lab data. Do not publish, archive publicly, or commit them. Never
import a real wallet or expose this network outside the local machine.

## Evidence and limits

The Compose candidates passed the official upstream Linux standalone Compose
v2.39.4 parser, downloaded separately and verified against its published
SHA256 (7af95166a730b87e172d4fc9aefea8725d3c6c7327d59149267b452114ddb7d4).
The normalized JSON for all three passed strict checks and the 55 expected
named volume identities were disjoint. The unit tests exercise dangerous
config changes and simulate continuity metadata responses without a daemon.

To re-check using that exact standalone parser, the verifier accepts its
absolute local path in --compose-bin, checks the binary against the pinned
SHA256, and performs static config parsing only (no --state mode). Native
Windows use can instead use the installed Docker Desktop Compose plugin.
Static parsing alone does not prove runtime readiness; the separate 20-actor
startup and empty-state resume below were checked.

For the actual native experiments, see the [20/30-actor Linux transport
instructions](../satsisquorum-native/README.md) and [500-coinbase Core-only
instructions](../satsisquorum-native/mining500.md). Native Linux reproduction passed in a personal Ubuntu WSL2 x86-64 distribution
on 26 December; future runs must use new private
native directories independent of Docker volumes. Do not copy native wallet
state into these projects. See the [SatsIsfactory local lab guide](../../docs/run-local.md)
for the older, separate Docker lab. Only the 20-profile empty Regtest startup/resume is verified on Docker;
funding, mining, and payment recovery remain separate.


## Windows Docker Desktop 20-actor continuity — 26 December

[Sanitized runtime receipt](../../docs/evidence/docker20-continuity-windows-2026-12-26.json). Local desktop-linux context and Compose 5.6.1 passed all three static profiles (55 disjoint volumes, zero host-published ports) and 6/6 unit tests. The 20 profile was fresh, started 22 containers, and read Core chain Regtest at height 0 and 21 distinct LND identities via container-local RPC. All 22 stopped; read-only resume metadata confirmed 22 original containers and volumes, and `up -d --no-recreate` resumed them. A second snapshot compared role, node identity, network, active/pending/inactive channel counts, and Core chain tip: **21/21 keys identical, zero differences, same genesis tip, zero channels**. All 22 containers were stopped and `docker ps` was empty.

This is evidence of graceful stop/resume of empty Regtest infrastructure, **not** funded-channel, nonzero-chain, crash recovery, payment idempotency, or actual Docker mining. Private snapshots remain local. The 30-profile configured upper memory bound is 16 GiB; the tested WSL VM exposes about 15.6 GiB total, so do not launch that larger profile until a global memory guard is installed and tested. Native WSL2 30 actor payments are independently verified and need not be replayed.

```mermaid
flowchart TD
    F["Fresh: 0 existing volumes"] --> A["Start 22 containers"]
    A --> B["RPC snapshot: 21 distinct identities, tip 0"]
    B --> C["Graceful stop: keep 22 volumes"]
    C --> D["Resume metadata: 22/22 volumes"]
    D --> E["Start with --no-recreate"]
    E --> G["Compare: 21/21 identical; same tip"]
    G --> H["Final stop: no running containers"]
```
