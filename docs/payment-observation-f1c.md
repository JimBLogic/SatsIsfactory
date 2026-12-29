# F1c — Bounded replay of a complete synthetic observation history

**Offline Rust model, Linux verified; Windows pending.** Extends
[F1b's immutable plan](payment-observation-f1b.md) by rebuilding a new
in-memory snapshot from a caller-supplied plan and the recorded observation
rounds. This does not claim that a real process restarted, that anything was
written to disk, or that the history is authenticated.

```mermaid
flowchart TD
 A["Complete plan and independently supplied expected round counts"] --> B["Recorded chronological rounds"]
 B --> C{"Exact number, order and entry counts? Bounds respected?"}
 C -- No --> X["Stop: no partial snapshot or authorization"]
 C -- Yes --> D["Re-fold every observation against the original plan"]
 D --> E{"Every update valid?"}
 E -- No --> X
 E -- Yes --> F["Rebuilt snapshot matches uninterrupted synthetic fold"]
 F --> G["Prior confirmations and sticky discrepancies retained; no retry"]
```

The envelope is deliberately bounded to 512 synthetic seats, 1,024 rounds
and 65,536 readbacks. An empty round is explicit (count zero); a missing
round is different. An erroneous later observation does not return a
partially reconstructed snapshot. These are fixture limits, not production
capacity.

| Five-round example, 50,000-sat synthetic plan | Rebuilt result |
|---|---:|
| Confirmed observations | 14,284 sats |
| Unresolved allocations | 35,710 sats |
| Remainder | 6 sats |
| Observed routing fee (separate) | 2,014 msat |
| Prior discrepancy still requires review | Yes |

Six new tests cover exact replay equality, empty rounds, missing or
truncated rounds, count mismatches, permutation/duplicate checks, malformed
entries and bounds. All six possible permutations of three chronological
rounds were checked: only the correct order was accepted.
22/22 total tests per debug and release profile (eight F1, eight F1b,
six F1c); strict Clippy and format passed on Linux Rust 1.100.1.

The expected-count envelope is trusted fixture input and cannot authenticate
contents or detect both history and envelope being replaced or relabelled.
A recovered value must never be treated as a fresh authority to retry,
unlock, pay or spend. Actual durable and authenticated sequence ownership,
disk persistence, distributed recovery and a real process restart remain
separate experiments.

[Sanitized result](evidence/payment-observation-f1c-linux-2026-12-29.json) ·
[Crate](../experiments/satsisquorum-payment-observation/) ·
[Windows queue](windows-next-session-2026-12-29.md).
