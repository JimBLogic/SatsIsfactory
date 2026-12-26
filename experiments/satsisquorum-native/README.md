# Local native Regtest transport milestones — 20 and 30 actual actors

**Research only. Never connect this experiment to mainnet, testnet, signet, a
public relay, a real wallet or a remote node.** This is a fixed Linux x86-64
transport experiment with two fixed sizes, not the 200-identity simulation or a production service.
The Python program is orchestration; Bitcoin Core and LND implement the actual
protocols. No Nostr network, human identities, physical delivery, commercial
payment, or arbitration settlement is tested here.

## What this experiment does

- Starts one disposable Bitcoin Core 32.1 native Regtest chain, either twenty
  or thirty independent LND v0.21.8-beta actor processes and one router LND process.
- Configures every endpoint and peer connection on loopback; refuses unexpected
  chain, process roster, node identities, peer addresses, and non-loopback or
  wildcard TCP/UDP sockets at runtime verification checkpoints. Bitcoin P2P
  is disabled and LND bootstrapping is disabled.
- Funds each actor with 150,000 fictional sats (3,000,000 or 4,500,000 total); one 100,000-sat
  channel to the router for each actor, with a 50,000-sat initial push to provide
  two-way liquidity. Core independently verifies each exact P2WSH funding
  outpoint and its confirmed capacity. No real money is used.
- Each actor pays the next actor once through the router, including the last
  actor back to the first: 20 or 30 payments of 10,000 sats, respectively,
  200,000 or 300,000 sats of cumulative receipts. Each invoice must be unpaid, Regtest, match recipient and amount,
  and have a fresh payment hash. The actual sender/receiver state, two-hop
  route, unique hash and channel balance movement must reconcile.
- Allocates a new private data directory per process, monitors system memory
  availability and free disk at least twice per second during the trial, with
  extra checks before and after each RPC. Stops only its own child processes
  if available RAM drops below 30%, free disk drops below 30% or 1 GiB
  (whichever is higher), or either check cannot be proven. Go soft heap
  targets do not replace the system resource guard.
- Writes a private one-attempt journal before any funding, channel creation or
  payment. On ambiguity or failure, stops, preserving the original state.
  No automatic application-level resubmission, external node addresses, or prior-ledger resets. LND may perform route discovery/HTLC attempts inside one payment RPC.

## Preparation (Linux x86-64, Python 3.12 recommended)

Work only in a fresh, private directory outside the repository. Do not start
this experiment on a workstation holding real wallet secrets. In particular,
do not copy an existing wallet, .bitcoin directory or LND directory. Ensure
sufficient resource headroom. The measured twenty-actor case required about
2.54 GiB peak aggregate owned RSS on the reference run; the overall system
used at most 44.433% of 9.73 GiB. The thirty-actor case required about
3.45 GiB peak owned RSS and reached 56.412% system memory use. Resource use
differs across hosts. A fifty-actor run was not attempted because conservative
resource estimates exceeded the current headroom.

From the repository root:

    umask 077
    WORK=$(mktemp -d)
    cp experiments/satsisquorum-native/native20.py "$WORK/"
    cp experiments/satsisquorum-native/readback20.py "$WORK/"
    cp experiments/satsisquorum-native/native30.py "$WORK/"
    cp experiments/satsisquorum-native/readback30.py "$WORK/"
    cd "$WORK"

Obtain the official release archives and checksums from these release origins
and no other source. Downloading is a separate preparatory action; the test
program itself downloads nothing.

    curl -fL https://bitcoincore.org/bin/bitcoin-core-32.1/SHA256SUMS -o SHA256SUMS.core
    curl -fL https://bitcoincore.org/bin/bitcoin-core-32.1/bitcoin-32.1-x86_64-linux-gnu.tar.gz -o bitcoin-32.1-x86_64-linux-gnu.tar.gz
    curl -fL https://github.com/lightningnetwork/lnd/releases/download/v0.21.8-beta/manifest-v0.21.8-beta.txt -o manifest-lnd.txt
    curl -fL https://github.com/lightningnetwork/lnd/releases/download/v0.21.8-beta/lnd-linux-amd64-v0.21.8-beta.tar.gz -o lnd-linux-amd64-v0.21.8-beta.tar.gz

Compare the two archive SHA256 hashes to the exact values read from the
published release manifests for the reference run, then extract **only if**
both match. These pins establish equality with the measured release archives;
they are not an independent publisher signature verification. For a stronger
publisher authenticity check, follow the upstream signature-verification
instructions before running.

    printf '%s\n' \
    '61545c17c3120fb7412f896d248b11993af04ec8817aad3649c55b2afb044963  bitcoin-32.1-x86_64-linux-gnu.tar.gz' \
    '4910a14801e10164ca2ea67f5935e2486874331d56bbd0638a68c6158a8e82c9  lnd-linux-amd64-v0.21.8-beta.tar.gz' | sha256sum -c - &&
    tar xzf bitcoin-32.1-x86_64-linux-gnu.tar.gz &&
    tar xzf lnd-linux-amd64-v0.21.8-beta.tar.gz

Before execution, confirm the binaries are the ones extracted from those
archives. Exact measured binary SHA256 values:

    printf '%s\n' \
    '580ac61190154da31aac3f82d13c4254ef453d70e1bf2c39d338dac5129c92ac  bitcoin-32.1/bin/bitcoind' \
    '83dad233fb62b1b2931efd446f7c66fe02585055143e0f0087c742732c75b52d  bitcoin-32.1/bin/bitcoin-cli' \
    'daa1a6c0c1c83fd48cc6f283b39ce6882828ecb00205dd03ecd3c539545677e8  lnd-linux-amd64-v0.21.8-beta/lnd' \
    '5674a245ff3a3a0edca1483689222bdd3d013c09870c1cf08e875341808a7f2d  lnd-linux-amd64-v0.21.8-beta/lncli' | sha256sum -c -

Stop if any check fails. The published scripts' --verify-only mode also
checks the archive hashes against the supplied upstream manifest files **and
embedded pins**, and checks all four extracted executable hashes against
embedded pins before reporting a fixed plan, without starting daemons.

    python3 native20.py --verify-only
    python3 native30.py --verify-only

Only after reviewing the plan and machine resources, explicitly opt in to a
single isolated Regtest run:

    python3 native20.py --yes-regtest

The separate thirty-actor profile requires more than 5 GiB MemAvailable and
2 GiB free disk at startup. It uses its own new actual30 directory. Only run
it after reviewing the twenty-actor result and current resources:

    python3 native30.py --yes-regtest

Each program refuses its existing actual20 or actual30 directory. Do not remove it to
bypass a failure. A stopped/funded execution may be ambiguous. Inspect the
original report and preserve the original data. No automatic retry is
implemented.

The original source digests for the two actual native runs were:

| Fixed profile | Exact executed source SHA256 | Published hardened source SHA256 |
| --- | --- | --- |
| 20 | 5a42c45fb20e23d6c2c3daab9f5e6efc5cd552ef1c956a255c510f237a0f15ba | 23b74c103455c23bddf9de77ace18a5ac9995243e4cbb38c14ce200c86c09ea2 |
| 30 | 6a71264bb4a7165f584811569a0b67f30fabc2fbb31bbc496611ee9f565dc982 | c3a6ccae18d70ae6795aec332a4ab9b4f8fbe07eea439323f27be6a901713d01 |

The portable published source has since been hardened only in the release
checksum preflight (embedded archive and extracted-binary pins); it passed
syntax, verify-only and negative tamper checks. The four binaries used in the
actual runs were measured and matched those pins. The post-run pin-hardening
revision did not repeat the live settlement trials.

The programs use Linux /proc, Bitcoin RPC polling rather than ZMQ, and a loopback-only
TLS certificate with autofill disabled. LND local gossip timers are shortened
for the isolated lab; no protocol or consensus rules are changed. This does
not constitute a native Windows, Docker, 50-node or 200-node test. The subsequent
Ubuntu WSL2 reproduction on a Windows 11 host is recorded below.

## Review evidence safely

The private directory actual20/ or actual30/ includes the journal report.json, shutdown
state, node logs and the synthetic wallets, TLS keys and macaroons. Treat even
synthetic wallet state as private to the experiment; **do not publish or
commit this directory, logs, private keys or invoice strings**. The report
stores public identity/funding/payment fingerprints rather than secrets.

The readback utility validates consistency of a completed report, and prints
only a sanitized aggregate. It does not execute a network request or prove
that a third party's report is genuine.

    python3 readback20.py actual20/report.json
    python3 readback30.py actual30/report.json

A successful run has 21 or 31 unique native LND identities, 20 or 30 confirmed
funding points, the same count of settled two-hop payments, every actor sending
and receiving once,
reconciled channel balances, and all owned processes stopped. Actual fee
measurements are test-network fees, not a fee quote or economic validation.

## Offline regression for release pin enforcement

From the repository root, this checks the two fixed profiles and positive and
negative release-pin cases using tiny fictional files. It does not launch a
node, reach the network or inspect a real wallet:

    python3 experiments/satsisquorum-native/test_pins.py -v

## Ubuntu WSL2 reproduction — 26 December 2026

Both fixed profiles executed once in fresh isolated chains on the Windows host, using pinned Core 32.1 and LND 0.21.8-beta binaries. The separate readbacks confirmed all payments, capacity, distinct keys and funding outputs; all owned processes stopped. [Sanitized receipt](../../docs/evidence/native-wsl2-rings-2026-12-26.json).

| Metric | 20 actors | 30 actors |
|---|---:|---:|
| LND identities incl. router | 21 | 31 |
| Confirmed channels / verified payments | 20 / 20 | 30 / 30 |
| Total capacity (test sats) | 2,000,000 | 3,000,000 |
| Receipts (test sats) | 200,000 | 300,000 |
| Routing (msat) | 20,200 | 30,300 |
| Simultaneous process peak RSS (GiB) | 2.52 | 3.54 |
| WSL system peak used | 20.26% | 21.55% |
| Elapsed | 131.379 s | 197.588 s |

```mermaid
flowchart LR
    Core["Bitcoin Core: one private Regtest chain"] --> R["Router LND"]
    A["Actor 01"] <-->|"100k-sat channel"| R
    B["Actor 02"] <-->|"100k-sat channel"| R
    C["Actor 03 ... N"] <-->|"one channel each"| R
    A -. "10k payment via router" .-> B
    B -. "next payment via router" .-> C
    C -. "last actor pays first via router" .-> A
```

Each profile has one router and N actor channels; the circular payment order is not a direct channel ring. The totals (50 settlements, 500,000 test sats, 50,500 msat routing) span two separate sequential networks, not 50 concurrent actors. WSL2 is Linux running under Windows, not native Windows LND or Docker continuity. No real funds, human arbitration, or public network tested. Virtual filesystem free capacity is distinct from physical Windows disk availability. Keep private node state and journals untouched.
