# N01 case binding: one fixed synthetic seller verdict

**Research laboratory, Regtest only. Never use real keys, funds, public relays or
production payment systems.** The Rust case state and verification code is new;
the Python native adapter is local test orchestration reusing the pinned native
harness (no Python production logic or generic external payment API).

## Linux or Windows: offline first

From the repository root, prepare the pinned Rust 1.100.1 toolchain and locked
packages using the [common guided runner](../satsisquorum-offline-runner/README.md).
The common Windows/Linux entrypoint now includes this crate. To run it alone:

```text
cargo +1.100.1 fetch --locked --manifest-path experiments/satsisquorum-case-binding/Cargo.toml
cargo +1.100.1 test --locked --offline --all-targets --manifest-path experiments/satsisquorum-case-binding/Cargo.toml
cargo +1.100.1 clippy --locked --offline --all-targets --manifest-path experiments/satsisquorum-case-binding/Cargo.toml -- -D warnings
```

Dependency preparation is explicitly online; test, lint and reproduction are
locked offline. No real network or funds involved. The default tests cover
nominal/referral, case bundle consistency, private local observation assertion,
fixed synthetic domain validation, all four permitted vote labels, incomplete
closure and file readback. See the [N02-D matrix and operational boundary](../../docs/satsisquorum-n02d-referral-gate.md).
The separate ignored test requires the
original private synthetic record (see below); the ordinary suite does not
read it or attempt native nodes.

Generate a fresh offline synthetic JSON fixture and independently read it
back with `satsisquorum-case-binding --fixture` and `--verify FILE`. A
`--referral-fixture` has 4 seller votes, 3 buyer votes, seven review credits
and no directional principal proposal. The associated outpoint is explicitly
**not a broadcast transaction**. The Linux native run below has its own
funding observation reference; neither offline verifier proves live network
truth or carries payment authority.

## Native isolated Linux x86-64 / WSL2 research

Use the [official release archive and executable pins](../satsisquorum-native/README.md#preparation-linux-x86-64-python-312-recommended).
Use a fresh private directory and no real wallet state. The original N01
test ran Core 32.1 and LND 0.21.8-beta as loopback-only upstream processes.
It used one miner, one payer, one router and seven distinct recipient nodes.
Current Windows Docker reproduction is NOT TESTED. Before any new execution,
verify the scope and original report; never retry a funded or ambiguous case.

Build the trusted local Rust executable from the reviewed checkout; e.g., in
a Linux Bash terminal:

```bash
cargo +1.100.1 build --locked --offline --manifest-path experiments/satsisquorum-case-binding/Cargo.toml --bins
```

The Python adapter is orchestration for the existing local test harness.
Provide the directory of the pinned archives and extracted binaries, the
local compiled case-binding binary and a new private work path. The path
must not exist. First run the read-only plan (replace the paths):

```bash
python3 experiments/satsisquorum-case-binding/native_run.py \
  --binaries /path/to/verified-binaries \
  --rust-bin /path/to/satsisquorum-case-binding \
  --work /path/to/fresh-private-n01-run --verify-only
```

If and only if the pins match, prerequisites are prepared, the lab has >2GiB
free disk and 30% host headroom, and it is an entirely new isolated test
case, use the same command with `--yes-regtest` instead of `--verify-only`.
The adapter refuses an existing path, makes only a fixed synthetic case,
journals before every financial operation, and does not retry on uncertain
outcome. The monitored local setup shuts down owned children on completion
or failure. A stopped/funded attempt must retain its original state and
journal. Never reset to obtain a passing result.

## Evidence after a run

The private work directory holds the original report, signed synthetic case
and key-binding artifacts, wallet/node files and private diagnostics. Do not
commit wallet state, keys, invoice strings, payment hashes, node credentials,
raw transactions or logs. For a private recorded run, `n01-readback` takes the
original report JSON, original reward-evidence JSON, and the trusted local
absolute case-binding binary path. It independently verifies signatures and
associations, reconciles the recorded transaction fingerprints and receipt
totals and prints a small sanitized summary, without network/RPC access.
It labels recorded observations as such; it does not prove a third party's
record is genuine. A different verifier executable hash is reported separately.

For optional local mutation regression, set `N01_PRIVATE_REPORT` and
`N01_PRIVATE_REWARD_EVIDENCE` to the original private synthetic files, then
run the ignored integration test explicitly:

```text
cargo +1.100.1 test --locked --offline --manifest-path experiments/satsisquorum-case-binding/Cargo.toml --test recorded_evidence -- --ignored
```

This checks seventeen changes to disposable copies, never the originals or
real nodes. The original private evidence should be preserved outside
the repository. [N01 measured result and limitations](../../docs/satsisquorum-n01.md)
and [sanitized aggregate](../../docs/evidence/satsisquorum-n01-native-aggregate.json).
