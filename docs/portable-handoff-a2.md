# A2 · Local interruption and signed continuation

**25 December update:** [Windows reproduction evidence](windows-verification-2026-12-25.md) covers this experiment's verified local scope, not production readiness.

[![A stops; B verifies retained agreement and continues](../assets/diagrams/portable-handoff-a2.svg)](../assets/diagrams/portable-handoff-a2.svg)

## Question and result

The [A1 fixture](portable-agreement-a.md) established portable signed
agreements, but both coordinator keys were created in one process. A2 starts
two real local subprocesses, each generating its own ephemeral key. The
synthetic setup/controller signs the listing and the bilateral agreement
and supplies B with the expected terms before A exports. Neither worker
receives the other worker's secret key; no private key is serialized by
the program. All actors still share a host and controller.

A signs and verifies a five-field export, writes a new file and calls file
sync. The controller retains an unchanged copy, terminates the owned A
process, waits for exit, and renames its directory out of the active path.
Only then does B receive the export. B verifies the exact previously pinned
terms and signatures, creates a reservation before signing, records the
import acknowledgement, verifies the reservation again, and signs a new
non-financial state: **AWAITING_SYNTHETIC_EVIDENCE**. B then exits. A separate
read-only process verifies the retained original, signed import and signed
continuation, preserving all five original fields. The original A directory
is not required for readback.

| Observation | Result on Linux |
|---|---|
| A actually terminated before B imported | PASS |
| Retained export identical; original A path retired | PASS |
| Four distinct role keys; B signs its own ack and continuation | PASS |
| Separate readback agrees with the controller's recorded result | PASS |
| A interrupted before export; B creates no import/continuation | PASS |
| Existing reservation without an ack; B refuses another import | PASS (synthetic reservation-only fixture) |
| Repeat import / continuation; recorded bytes unchanged | PASS |
| Corrupted disposable copy and existing run directory | Both refused |

[Sanitized measured report](evidence/portable-handoff-a2-linux.json).
The standalone release CLI reported ten expected protocol stops. The new
integration test invokes real subprocesses and readback, exercises a path
with spaces, moves retired A's directory outside the case before readback,
and refuses a truncated copy and an existing run. It and all 17 prior
unit tests passed in both debug and release. Strict Clippy, formatting,
build, the original A1 export/verify CLI and 13 previous N02-C unit tests
passed. Windows tests and readback passed 25 December. No new dependencies, Docker,
Bitcoin or Lightning operations.

## What this does not prove

- B and A are separate local processes, not independent hosts, owners, or
  security principals. The parent provides the trusted synthetic anchor and
  retained export; losing both would prevent this recovery.
- File sync and create-new reservations are local safeguards. No
  directory/power-loss durability, restart key recovery, cross-directory
  or cross-host replay prevention, external clock or distributed consensus
  is established. The reservation-only scenario is injected, not a
  measured mid-write crash. A missing or ambiguous record is refused.
- The verifier authenticates signed records and their consistency, not the
  historical PID/termination facts observed by the parent. There is no
  authenticated remote transport or confidential evidence in this fixture.
- Awaiting evidence is not acceptance, a verdict, a financial instruction,
  insurance or an authorization to spend. The A1 fixed 50m-sat policy and
  logical tick remain unchanged. No actual payments, public relays, human
  identities, products or production assurance.

The next gate is to bind authenticated and privacy-preserving evidence
receipt to this retained case and its explicit review state, keeping an
independent trust anchor and testing lost or conflicting evidence before
any Regtest settlement integration.

[Windows/Linux reproduction](../experiments/satsisquorum-portable-agreement/README.md#a2--separate-local-coordinator-processes)

**Follow-up:** [A3 scoped encrypted evidence](portable-evidence-a3.md) binds a fresh owner grant to the imported case and its signed review state. Actual remote media delivery remains pending.
