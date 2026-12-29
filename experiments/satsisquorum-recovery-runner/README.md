# Recovery-only offline runner (B6 and F1)

This separate runner keeps the normal [AllOffline suite](../satsisquorum-offline-runner/README.md)
unchanged. It does **not** run historical payments, start Docker or a Bitcoin/Lightning
node, contact a relay, make network-dependent tests, install tools, or use real funds.
It calls only the two new standard-library Rust suites. Its prerequisites are
Rust **1.100.1**, Cargo, rustfmt, Clippy, and a working native linker.

## Run once per newly recorded candidate

From a trusted research checkout (Git or a complete revision-pinned ZIP), use
the scripts at the repository root. See the [ordered Windows queue](../../docs/windows-next-session-2026-12-29.md).
A new short path is recommended on Windows. The commands locate their own checkout
even if launched from another working directory.

| Terminal | Check only (optional) | Guided run |
|---|---|---|
| Windows CMD | `Run-SatsIsquorum-RecoveryOffline.cmd --check` | `Run-SatsIsquorum-RecoveryOffline.cmd --guided` |
| Windows PowerShell | `& .\Run-SatsIsquorum-RecoveryOffline.cmd --check` | `& .\Run-SatsIsquorum-RecoveryOffline.cmd --guided` |
| Linux/WSL Bash | `./Run-SatsIsquorum-RecoveryOffline.sh --check` | `./Run-SatsIsquorum-RecoveryOffline.sh --guided` |

The guided run checks the required tools, offers one manual recheck if needed,
then asks before running. Install missing components yourself from the
[official Rust installer](https://rustup.rs/). No automatic installation or
dependency fetch is attempted. With no flags the same runner starts immediately
after prerequisites pass. Linux can use a directly installed exact-version
toolchain if rustup is unavailable; the CMD launcher uses Rustup.

The fixed plan is four stages per crate, B6 first then F1:

1. `cargo fmt --check --manifest-path ...`
2. `cargo test --locked --offline --manifest-path ... -- --nocapture`
3. `cargo clippy --locked --offline --all-targets --manifest-path ... -- -D warnings`
4. `cargo test --release --locked --offline --manifest-path ... -- --nocapture`

There are eight **runner stages**, not eight individual Rust tests. Test counts
are reported by Cargo and may change with the candidate. Nested child output is
not an extra top-level test. This runner uses Cargo's offline controls and the
trusted candidate source; it is not an operating-system network sandbox.

## What to send back

Each run creates a fresh `results/recovery-offline-<timestamp>-<pid>/` directory,
with:

- `source.txt`: local Git HEAD and status when available (for ZIPs, record the
  downloaded revision separately); a dirty checkout is **not** proof that
  the committed revision was tested.
- `toolchain.txt`: actual Cargo, rustc, rustfmt and Clippy version output.
- `run.tsv`: append-only stage status, one `RUN` and `PASS`/failure record for
  executed stages. A successful process ends with
  `COMPLETE offline-b6-f1 all 8 stages passed` (tab-separated).
- Separate named `*.stdout.log` and `*.stderr.log` for each reached stage.

Share these logs, revision and any required diagnostics, not wallets or older
payment journals. A `FAIL`, `FAIL_START`, `STOPPED`, unfinished `RUN`, absent
`COMPLETE` or incomplete log means the complete suite has **not** passed.
Stop and preserve those files. In the case of interruption the runner never
claims success just from the presence of its report folder; it does not resume a
partial run. It does not assert child-process cleanup after externally terminating
the runner or durability after a power failure.

The runner does not replace the detailed [B6](../../docs/fair-queue-b6.md),
[B6b](../../docs/fair-queue-b6b.md), [B6c](../../docs/fair-queue-b6c.md), or
[F1](../../docs/payment-observation-f1.md) evidence. Running it only verifies
offline research fixtures. Windows runtime verification remains pending until
a native run is recorded.
