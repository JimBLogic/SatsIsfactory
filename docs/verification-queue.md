# Cross-platform verification queue

Last updated: 2026-12-29.

**Next session:** [run the cumulative new Windows checkpoints in order](windows-next-session-2026-12-29.md). B6 through B6d and F1/F1b/F1c share the new narrow eight-stage runner; N02-D is a separate offline checkpoint. Do not repeat earlier successful payouts. Research only: isolated Regtest, synthetic identities
and sats, no production wallets, no public relays, no automatic retries.

**Workflow:** Linux and Windows verification results are recorded per scope.
Keep untested platforms marked pending instead of treating them as development blockers. Only insert a new Windows checkpoint if a meaningful
change needs it; do not make someone repeat an unchanged test for every commit.

For each checkpoint record the exact Git commit, tool versions, platform,
command, PASS / FAIL / NOT TESTED, summary and relevant log file. After a
failure, stop at that checkpoint; read the original report before progressing.
An uncertain payment is never a reason to run the same payout again.
Existing results, volumes, shared replay journals and run locks must be kept.

## 29 December recovery candidate

All experiments below are separate synthetic scopes. The draft candidate is
not merged into main, and past payments are not tasks to repeat.

| New checkpoint | Linux status | Windows plan |
|---|---|---|
| B6–B6d + F1–F1c | 39 + 22 tests per profile, 8/8 recovery-only launcher stages | One [guided offline run](windows-next-session-2026-12-29.md) |
| B6e actual OS write refusal | Four local EFBIG executions | Linux-only mechanism; separate Windows-specific failure is pending |
| N02-D signed referral | 10/10 per profile; one historical private test intentionally ignored | Single crate offline |
| F2 and F2b | Controlled stops, one original request each, no resend | Do not replay; preserve existing negative evidence |
| F2b strict recorded schema and F2c/F2d policy | New Python standard-library regression suite | Single offline report-reader run |
| F2c planned drain and sequential restarts | Actual Linux Regtest PASS, one distinct payment | Optional fresh WSL2-only case after offline checks |
| F2d quiescent abrupt sender process exit | Actual Linux Regtest PASS, another distinct payment | Optional separate fresh WSL2 case, never reuse F2c data |

[Roundtable findings](interruption-roundtable-2026-12-29.md) ·
[Evidence map](evidence-map.md).

## Completed and pending Windows checkpoints (through 26 December)

[Consolidated evidence](windows-verification-2026-12-25.md) · [sanitized receipt](evidence/windows-2026-12-25-aggregate.json).

**Do not rerun completed payments.**

| Checkpoint | Windows outcome |
|---|---|
| Common offline runner | PASS 42/42 |
| A1–A3 | PASS native tests and readbacks |
| B1–B5 | PASS 657,600 rows; seven matching hashes; 32 registry overlap races |
| N02-C | PASS policy, journal and accounting |
| Local Nostr wire | PASS, 200 synthetic participants |
| W4-01, W4-02 | PASS parity and dual-key fixtures |
| W4-05, W4-06, W4-07 | PASS plan, seven distinct LND payments and final read-only status; containers stopped |
| W5-01 through W5-05 | PASS focused tests, three plans and three runtime scenarios; all three projects stopped. |
| W5-06 | PASS: seven read-only saved-status outputs (38/38 payments; invalid proof zero); all seven projects stopped. Do not repeat payments. |
| W4-03, W4-04, W4-08 | Deferred: archive readback, original idle lab, dedicated fresh baseline |
| Percentage-budget profiles | PASS on Windows: all four reports, 27 distinct payments, identical reward and routing totals to Linux. No repeat. |
| N02-A | PASS: Windows and Linux, 48/48; explicit caption scan | 
| N02-B | PASS: 45/45 and independent signed readback, 26 December |
| WSL2 20/30 actors | PASS: both native ring profiles; 50 separate payments |
| WSL2 mining500 + native Windows Rust association | PASS: 500 mature coinbases, 1,000 events, 500 invalid allocations rejected |
| Docker 20 empty continuity | PASS: 21/21 identities unchanged, 22 volumes retained, same genesis tip; all stopped |
| N01 native Windows/Docker, Docker30/mining500 runtime and funded continuity | Pending separate reproduction |

## Read-only checks and genuinely pending work

For previously completed tests, inspect the existing report; do not run the payment entry point again. W4-03 archived report verification and W4-04 original idle lab read-only doctor remain separate. B6 read-only crash observation passed on Linux; explicit reconciliation remains proposed, N01 Windows adapter and new N02/N03 integrated cases are pending, and Docker30 requires a global resource guard. [Current frontier](history/README.md#current-frontier).

## Evidence already achieved

| Phase | Linux native | Windows 11 / Docker |
|---|---|---|
| 1–2: Rust policy and signed transcript parity | PASS | PASS (historic 1,540 then 1,623 labeled checks) |
| 3: Rust-built settlement and Lightning reference | PASS: 9 confirmed settlements, 45 rejects, 41 accepts, 7 payments | PASS, 2026-12-23; exact reports reviewed |
| 4: Rust 0.4.0, local replay guard and receiver topology | PASS: 1,623 parity, 50 Rust tests per profile (including Unix-only smoke), 361 Python offline checks, original fresh Rust/reference Core/LND flows; two separate seven-recipient native runs; two actual LND key proofs with Nostr | PASS parity, dual-key fixture and standalone seven-receiver Regtest; archive/doctor/full fresh baseline deferred |

Phase 4 code commit: `0bf6a9adb53ec2b90dc70916916da09a4eaf1359` (merged
[PR 5](https://github.com/JimBLogic/SatsIsfactory/pull/5)). Later documentation
commits do not change that tested implementation. See [Phase 4 evidence](rust-phase4.md)
and [aggregates](evidence/phase4-native-aggregate.json).

## Historical Windows checkpoints (completed or deferred as marked above)

Use a single Git checkout of the public repository (see the [Windows guide](independent-jurors.md)).
Do not delete the old ZIP folders, results, chain or channels. If later changes
land, choose the recorded compatible revision and proceed in order, not
indiscriminately rerunning old payment experiments.

| ID | Type | Verification | Success |
|---|---|---|---|
| W4-01 | Offline, no Docker | `Run-SatsIsfactory-Rust.cmd` | 1,623 labeled PASS, 0 FAIL; native Rust debug/release and Clippy pass on Windows. The Unix-only fake-Docker smoke is not represented as a Windows run. |
| W4-02 | Offline | Run the combined beneficiary proof command below against the checked-in fixtures. | Two Nostr + two LND-format key signatures verified, proposed 20,000 synthetic sats, funds_moved=false. |
| W4-03 | Offline | Audit the saved successful Phase 3 Windows summary and its own rewards report with `verify-regtest-report`. | CONSISTENT_REPORTS_ONLY; 9 confirmed cases reported and 7 payments totaling 70,000 test sats. Never pair reports from different runs. |
| W4-04 | Read-only Docker | If the original five-container lab is running, run `rpc-doctor`. If idle, mark this deferred. | PASS_READ_ONLY, Regtest, canonical genesis, expected isolated network; no wallet mutation. |
| W4-05 | Offline | `Run-SatsIsfactory-Independent-Jurors.cmd` then `Run-SatsIsfactory-Independent-Jurors.cmd --status`. | Fixed 9-node plan, 70,000 proposed sats; no state writes. If a reservation already exists, inspect it instead of executing a new attempt. |
| W4-06 | Mutating, isolated Regtest | **Once only**: `Run-SatsIsfactory-Independent-Jurors.cmd --regtest --yes-regtest`. | Separate 10-container project, 8 confirmed channel outpoints, 7 genuinely distinct receiver keys, 7 distinct settled hashes, 70,000 test sats and exact fee reconciliation. |
| W4-07 | Read-only | Same independent-juror `--status` after W4-06. | 7 confirmed payments, shared attempt reserved, retry forbidden. Preserve the report and send it for review. Never deliberately repeat the payment command. |
| W4-08 | Mutating, deferred until a separate fresh baseline is arranged | Reproduce Phase 4's full Rust settlement/reward guard on a dedicated clean test network. Do not use the depleted existing Phase 3 channels or repeat a historical payout. | 9/45/41/7, same-account shared guard and exact msat evidence. |

W4-03 example (substitute paths to the previous successful run):

```cmd
rust-core\target\release\satsisfactory-core.exe verify-regtest-report "PATH\summary.json" "PATH\rewards\report.json"
```

W4-02:

```cmd
rust-core\target\release\satsisfactory-core.exe verify-beneficiary-proofs rust-core\tests\fixtures\reward-binding-context.json rust-core\tests\fixtures\reward-binding-events.json rust-core\tests\fixtures\reward-binding-lnd-proofs.json
```

W4-04:

```cmd
rust-core\target\release\satsisfactory-core.exe rpc-doctor
```

W4-06 report is `results/independent-jurors-ledger/report.json`. Share the
report privately for analysis; do not post raw logs or the local replay DB.

## Future Linux-first increments

Phase 5 levels 1–3 are now Linux native PASS; see [progressive proof ladder](phase5-ladder.md).
The following were initially queued; the 25 December Windows session reproduced all three scenarios. Do not rerun W4
payments solely because code advanced; the Rust binary is unchanged. Before
executing a Phase 5 live scenario, verify its offline plan/status and ensure
its own unique project and journal have not been reserved.

| ID | Type | Verification | Success |
|---|---|---|---|
| W5-01 | Offline | `.venv\Scripts\python.exe -m unittest discover -s tests -p test_phase5.py` | 12 new focused checks PASS; use the existing pinned environment |
| W5-02 | Offline/read-only | `.venv\Scripts\python.exe scripts\phase5.py --scenario seller-win` and respective `--status` for all three scenarios | Fixed Regtest plan and read-only status; no state writes |
| W5-03 | Mutating, isolated once | `.venv\Scripts\python.exe scripts\phase5.py --scenario seller-win --regtest --yes-regtest` | Confirmed seller payout and seven dual-key signed verified rewards; 70,000 sats |
| W5-04 | Mutating, isolated once | Same command with `--scenario no-quorum` | Four valid votes, 50/50 timelocked recovery after six blocks, four paid / three unpaid |
| W5-05 | Mutating, isolated once | Same command with `--scenario invalid-proof` | Expected stop: actual escrow preserved, seven invoices open, zero payments |
| W5-06 | Read-only | Each scenario's `--status`; keep and privately share its original report | Expected PASS or PASS_STOPPED_INVALID_PROOF, no repeated payment |

Historical phase 5 acceptance gates are documented in [integration and acceptance gates](phase5-integration.md); the subsequent native percentage-budget M09 cases verified 5/7 and 7/10 under their own historical contract policy. The newer M14 signed-case integration advanced with N01 on native Linux; Windows/Docker remains pending. See the [chronological history and current frontier](history/README.md#current-frontier).
For each Linux-verified increment append corresponding Windows checkpoints
with their recorded commit, command, expected result and report location.
Keep unimplemented or untested behavior clearly labeled. No new automation
or GitHub Actions is necessary for this queue.

## Percentage-budget follow-up (50 million / 100 million sats)

For a separately authorized fresh reproduction, the historical guides describe the four fixed [percentage-budget profiles](percentage-rewards.md) one at a time: `50m-seller-win`, `1btc-seller-win`, `50m-no-quorum`, `1btc-no-quorum`. First inspect each offline plan and use `--regtest --yes-regtest` only when explicitly ready. Each profile has a distinct project and marker. The recorded Windows/Docker executions passed all four profiles on 25 December; **do not repeat any of those payouts.** The original reports and shared attempt guards must remain intact. Do not retry an uncertain payment or reset an existing ledger.

## SatsIsquorum local laboratory — Windows follow-up

Historical reproduction references: [Windows queue](satsisquorum-lab.md#windows-11-reproduction-queue), local wire launcher, and the isolated [native Linux/WSL2 experiments](../experiments/satsisquorum-native/README.md) and [mining500](../experiments/satsisquorum-native/mining500.md). The 20/30 profiles passed in Ubuntu WSL2 on 26 December; [receipt](evidence/native-wsl2-rings-2026-12-26.json). Mining500 and native Windows Nostr association passed separately; [receipt](evidence/mining500-wsl2-nostr-windows-2026-12-26.json). Preserve earlier results. The [Docker continuity profiles](../experiments/satsisquorum-docker/README.md) passed static checks for all three profiles and actual 20-profile empty-network start/resume on Windows 11. [Receipt](evidence/docker20-continuity-windows-2026-12-26.json). Other profile runtimes, funded-state recovery and payment/mining adapters remain pending. No new public Nostr activity, actual 500 LND or real funds.

## Common current offline runner (Windows/Linux)

Use the [guided, locked offline runner](../experiments/satsisquorum-offline-runner/README.md) before new local verification. The eight current SatsIsquorum suites passed on Linux (42/42 steps, 106 suite tests and 3 runner tests); the Windows CMD entry point subsequently passed 42/42 steps on 25 December. The runner reports optional Python, pip, WSL and Docker prerequisites without requiring them for offline tests. Execute Regtest separately with explicit scope and original attempt journals.

## Latest expert roundtable (24 December)

For new checkouts only, follow the current common offline runner with `--check` then `--guided`; completed checkpoints are not tasks to repeat. The [roundtable and next gates](satsisfactory-roundtable-2026-12-24.md)
record seven clean Linux launcher preflight checks and independent arithmetic
readback. This was not a Windows or new Regtest result at that time. [N01 subsequently passed one synthetic case](satsisquorum-n01.md) on native Linux.

## N01 cross-platform follow-up

Native Windows/Docker: NOT TESTED. First reproduce the eight-suite offline launcher from the N01 revision, including the nominal and referral case fixtures. Preserve distinct logs and do not replay payments from earlier attempts. The N01 native runner is Linux-only at present; a Windows/Docker adapter is still pending. Original recorded private evidence may be checked separately, without making payments. [N01 scope and readback](satsisquorum-n01.md).

## N02-A media test (optional Windows/Linux check)

The [independent synthetic media gate](../experiments/satsisquorum-media-redaction/README.md) passed on Linux and Windows with 48/48 frames and separate image/metadata controls. Windows compatibility fix and both caption scan modes are [recorded](evidence/n02a-caption-compatibility-2026-12-26.json). Native mobile applications remain NOT TESTED. Prepare official ImageMagick, FFmpeg and font dependencies explicitly; use a fresh directory. This does not start Docker or make payments.

## N02-B continuity and private envelope (optional)

After the fixed N02-A synthetic gate, [run the continuity fixture](../experiments/satsisquorum-evidence-continuity/README.md) once in a new directory and then its readback. 45/45 local assertions, distinct signed synthetic statements and a second process readback passed on native Linux and Windows 11. [Windows receipt](evidence/n02b-windows-2026-12-26.json). Actual relays, file servers, live streams and settlement are separate pending gates.

## N02-C independent policy and ledger models

[Handoff policy and local journal](../experiments/satsisquorum-handoff-policy/README.md) and [inconclusive accounting](../experiments/satsisquorum-inconclusive-ledger/README.md) use Rust 1.100.1, standard library only. Linux: 41 assertions, two unit tests, 23-record local journal and readback, and separate 11 ledger tests. Windows N02-C passed 25 December. Actual authenticated transport or Regtest recovery remains a separate gate; no funds or verified payment authority.


## A — Portable agreement (new offline checkpoint)

[Reproduction commands](../experiments/satsisquorum-portable-agreement/README.md).
Linux: 17 unit tests, strict Clippy, formatting, build and copied-bundle
readback PASS. Run from a fresh directory on Windows after locked dependency
setup. Expect `VERIFIED_SYNTHETIC_AGREEMENT` from both export and verify.
Preserve artifacts and share the synthetic aggregate separately. No Docker,
funds, or public relays required. Windows native tests and readback passed 25 December.


## A2 — Local coordinator interruption (offline)

[Run A2 after A1](../experiments/satsisquorum-portable-agreement/README.md#a2--separate-local-coordinator-processes).
Linux debug/release: 17 existing unit tests plus one new integration test per
profile; ten expected protocol stops; original A1 CLI verified. The
`handoff` command requires a fresh directory, records `report.json`, and
terminates only owned local synthetic subprocesses. Run `verify-handoff`
afterward; expect `VERIFIED_SYNTHETIC_HANDOFF`. Preserve the directory.
Windows native tests and readback passed 25 December; no Docker, real payments or public relays.


## A3 — Scoped encrypted evidence (offline)

[Run A3 after A2](../experiments/satsisquorum-portable-agreement/README.md#a3--scoped-encrypted-evidence).
Linux debug/release: 18 unit tests plus two integration tests per profile,
16 expected protocol stops. The `handoff-evidence` command requires a fresh
directory and records `report.json`; `verify-evidence` checks signed public
records, not decryption. Also run `verify-handoff` to confirm A2 unchanged.
Windows native tests and readback passed 25 December. No Docker, real media, public relays,
funds or payment authority.


## B1 — Standby market (offline)

[Run B1 after the signed-agreement and evidence fixtures](../experiments/satsisquorum-standby-market/README.md).
Linux debug/release: 15 unit tests, one integration test, and separate
8,000-case seeded ledger readback. Run in a new directory, preserve
`cases.jsonl` (~12 MB) and `report.json`, then repeat read-only `verify`.
Expected `VERIFIED_SYNTHETIC_STANDBY_LEDGER: 8000 cases`. Windows PASS 25 December. No Docker or actual funds.


### B2 offline Windows checkpoint (PASS 25 December)

From `experiments/satsisquorum-standby-sensitivity`, follow the
[standalone instructions](../experiments/satsisquorum-standby-sensitivity/README.md).
Expect 15/15 tests per build profile, clean fmt/Clippy and 96,000 synthetic
records; compare both hashes to the [Linux receipt](evidence/standby-b2-receipt.json).
No Docker or payment execution is involved.


### B3 offline Windows checkpoint (PASS 25 December)

From `experiments/satsisquorum-dynamic-standby` follow the
[standalone Rust runner instructions](../experiments/satsisquorum-dynamic-standby/README.md).
Expect 15/15 tests per build profile, clean fmt/Clippy and 64,000 synthetic
records; compare both hashes to the [Linux receipt](evidence/dynamic-standby-b3-receipt.json).
No Docker or payment execution is involved.


### B4 offline Windows checkpoint (PASS 25 December)

From `experiments/satsisquorum-availability-slots` follow the
[standalone Rust runner instructions](../experiments/satsisquorum-availability-slots/README.md).
Expect 16/16 tests per build profile, clean fmt/Clippy and 244,800 synthetic
records; compare both hashes to the [Linux receipt](evidence/availability-slots-b4-receipt.json).
No Docker or payment execution is involved.

### B5 offline Windows checkpoint (PASS 25 December)

Follow the [standalone Rust runner](../experiments/satsisquorum-fair-queue/README.md); preserve CSV and subprocess test output. Compare the CSV SHA-256 to the [Linux receipt](evidence/fair-queue-b5-receipt.json). Race winners may differ but exactly one commit must hold. No Docker or funds.

## B6 — Windows follow-up (new)

[Read-only interruption tests](fair-queue-b6.md) passed Linux 25/25 debug and release, fmt and strict Clippy. Windows pending. Use a fresh checkout of the B6 candidate and its offline crate commands; no old journals, Docker or payments. Expected: four controlled interruption observations with lock and bytes preserved. Do not retry or remove locks.

## B6b — detached copy (new)

[Linux evidence](fair-queue-b6b.md): 30/30 debug and release, explicit test-only detached copy after stopped writer. Windows pending, included in the same newest crate run as B6. No authentic handoff or automatic unlock.

## B6c and F1 — interruption and observation faults (new)

[B6c](fair-queue-b6c.md): Linux 34/34 per profile including earlier B6/B6b. [F1](payment-observation-f1.md): separate standard-library crate, Linux 8/8 per profile. Both are in the [ordered next Windows session](windows-next-session-2026-12-29.md); actual Regtest fault injection and authenticated authority remain pending.
