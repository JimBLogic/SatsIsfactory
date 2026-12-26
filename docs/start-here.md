# Reproduce safely: choose your test

[Home](../README.md) · [Evidence](evidence-map.md) · [Complete queue](verification-queue.md)

**Start offline.** This laboratory is not a production wallet or service. Never connect real wallets, seed phrases, mainnet, testnet, signet, public relays or any remote node. Do not copy a prior wallet or overwrite an attempt journal. A failed or uncertain payment is a reason to stop, not retry.

## 1. First-time offline verification

Use [official Rust installation and pinned dependency cache instructions](../experiments/satsisquorum-offline-runner/README.md). On Windows, use a short checkout path to avoid linker path limits.

From the repo root, choose **one** terminal:

| Terminal | Prerequisite check | Guided runner |
|---|---|---|
| Windows PowerShell | `& .\Run-SatsIsquorum-AllOffline.cmd --check` | `& .\Run-SatsIsquorum-AllOffline.cmd --guided` |
| Windows CMD | `Run-SatsIsquorum-AllOffline.cmd --check` | `Run-SatsIsquorum-AllOffline.cmd --guided` |
| Linux / WSL2 Bash | `./Run-SatsIsquorum-AllOffline.sh --check` | `./Run-SatsIsquorum-AllOffline.sh --guided` |

The runner never installs software or silently fetches dependencies. If the cache is incomplete, follow the explicit locked fetch instructions, then run offline. No Python, Docker or WSL2 is required for the native Windows offline suite. Reference Windows 11 and Linux runs passed 42/42 steps; these are step outcomes, not a vulnerability score.

## 2. Select a bounded follow-up

| Scope | Platform/tooling | What it exercises |
|---|---|---|
| Local Nostr wire | Native Windows/Linux Rust | Private loopback only; [local lab](satsisquorum-lab.md) |
| Evidence privacy N02-A/B | Native Windows/Linux; optional ImageMagick, FFmpeg | Known synthetic media + local envelopes; [media gate](../experiments/satsisquorum-media-redaction/README.md) |
| Portable agreements A1–A3; economics B1–B5 | Native Rust | Signed fixtures, offline accounting and same-host reservations; [evidence map](evidence-map.md#portable-agreements-and-economic-models) |
| Native actor transport / mining500 | Linux x86_64 or Ubuntu WSL2; Python, pinned Core/LND | Separate isolated actual Regtest runs, [native guide](../experiments/satsisquorum-native/README.md) |
| Historical settled Core/LND profiles | Local Docker or native according to each guide | **Mutating, once-only.** Follow [queue](verification-queue.md) and original attempt journals; no replay. |
| Docker static/empty identity continuity | Local Docker Desktop; Python | No automatic funding, mining or payments; [continuity guide](../experiments/satsisquorum-docker/README.md) |

Previously completed profiles are references, not required tasks. Select only the checkpoint relevant to your contribution. If matching a historical report, use its recorded source revision and platform, not the current documentation-only commit. Existing results remain private until sanitized; never commit wallet databases, private keys, payment preimages, invoices or real evidence.

## 3. Record an interpretable result

For each new test, record the hypothesis, exact source revision and tool versions, platform, expected and observed behavior, evidence class, limits, and sanitized report hash. Link the original report when possible without exposing private state. A failed check is valuable evidence; do not convert it to PASS by lowering the gate.

[Current verification queue](verification-queue.md) · [Contribution requirements](../CONTRIBUTING.md) · [Next frontier](history/README.md#current-frontier).
