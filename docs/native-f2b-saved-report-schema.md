# F2b saved-report reader: optional strict schema gate (29 December 2026)

**Offline recorded assertions only.** This is a separate validator and test
suite, not a change to the historical F2b native execution or its readback.
It does not query any node, initiate payments, establish external authenticity,
or grant retry authority. A digest identifies local bytes, not their origin.

## Finding and mitigation

The historical reader verifies outcome consistency and recorded fields but its
schema checks are deliberately limited. Some count comparisons use Python
numeric equality, and funding proof arrays are checked for length without
reconstructing all per-row assertions. That is a saved-report validation gap,
not evidence of an actual payment fault or unauthorized spending. Keep the
historical source unchanged for reproducibility. The optional
`readback_fault_b_strict.py` first checks the stable producer fields, exact
integer/boolean types, roster and distinct fingerprint shapes, positive
funding confirmations, fixed capacity, required funding and balance fields,
consistent sender history counts/amount/fee and bounded local JSON. It then
calls the existing reader. No independent chain or signature proof is claimed.
Top-level metadata is not exhaustively enumerated; this is a targeted strict
schema gate, not a full arbitrary-report format or signature standard.

## Verified behavior with invented fixture reports

| Condition | Reader result |
|---|---|
| Matching dual history but transport pending | Recorded STOP, exit 2, retry forbidden |
| Matching history + reconciled balance + ready transport | Recorded complete, exit 0, not live verification |
| Sender history unavailable; receiver still open | Recorded STOP, not a claim of failure or a reason to retry |
| Missing/truncated observations, contradictory status, wrong count or balance delta | Reject; no successful output |
| Missing funding field, non-integer count, inconsistent recorded history or missing roster | Optional strict reader rejects |
| Missing, duplicate-key or oversized local JSON | Optional strict CLI rejects; no node calls |

**21/21 unittest functions passed** on Linux against the exact historical
reader and optional stricter wrapper. Both CLI readers independently return
exit 2 for a well-formed stopped report, exit 0 for an internally consistent
complete fixture, and exit 1 for a truncated fixture. Original test bytes were
unchanged. The extra strict CLI tests cover three malformed file examples. The
fixtures use invented opaque hex placeholders, not actual node identities,
wallet artifacts, invoice strings or recorded financial state. They are not
new Regtest payment evidence. See [the sanitized test receipt](evidence/native-f2b-saved-report-schema-linux-2026-12-29.json).

## Reproduction

From the repository root, enter `experiments/satsisquorum-native` and run the
standard-library-only suite after preparing Python 3.12 if needed:

```text
python -m unittest -v test_readback_fault_b.py
```

On Linux, use the installed `python3` if `python` is unavailable. No Docker,
network, wallet state, external binaries or original private report needed.
The optional local reader may be used on an existing **synthetic F2b** report:

```text
python readback_fault_b_strict.py /path/to/existing-private-synthetic-report.json
```

Never re-execute an old payment to obtain a passing report. A STOP stays a
STOP, and neither reader provides retry/unlock/spend authority. The original local F2b stopped report was also read independently through
the strict wrapper on Linux: exit 2, matching dual history, transport pending,
no retry authority. Its SHA-256 remained
`20400cfa5fdb2bda54aaf9de2e6560584adb7e08dc65f67800a0be19ce8df9f6`.
No live daemons were queried. Native Windows tests remain pending.
