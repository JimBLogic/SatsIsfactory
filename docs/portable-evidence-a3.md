# A3 · Scoped encrypted evidence after local coordinator replacement

**25 December update:** [Windows reproduction evidence](windows-verification-2026-12-25.md) covers this experiment's verified local scope, not production readiness.

[![Minimal evidence granted to replacement B](../assets/diagrams/portable-evidence-a3.svg)](../assets/diagrams/portable-evidence-a3.svg)

## Question

Can the replacement coordinator receive a restricted evidence derivative
without changing the original agreement or automatically inheriting all
previous access? This extends [A2](portable-handoff-a2.md) with a fresh
owner-authorized evidence grant. It does not send real photos, video,
addresses, tracking numbers or actual commercial evidence.

## Verified local workflow

1. A and B generate distinct ephemeral keys in separate owned subprocesses.
   The controller retains the agreed export; A is terminated and its active
   directory retired. B verifies, imports and signs an awaiting-evidence state.
2. The fictional buyer/evidence owner constructs an exact allowlisted
   derivative (opaque reference, synthetic receipt/opening observations,
   explicit no physical-truth claim). The owner creates a **new** grant
   after the handoff for B. A's previous key/access is not transferred.
3. The grant binds the case, immutable listing, export, import ack,
   continuation, owner, B recipient/role, logical epoch, purpose, profile
   and validity window. The owner encrypts the small derivative using
   [NIP-44 v2](https://github.com/nostr-protocol/nips/blob/master/44.md) from
   the already pinned Rust Nostr 0.44.8 dependency and signs the entire
   grant as a [NIP-01 event](https://github.com/nostr-protocol/nips/blob/master/01.md).
   These application-specific records are not a new NIP or messaging standard.
4. B checks the existing agreement reservation and continuation, full grant
   signature and exact scope **before** decryption. B checks the decrypted
   fixture schema, reserves the grant, and signs a receipt, with no plaintext
   returned and no verdict/financial authorization.
5. After B exits, a separate read-only process verifies the signed grant,
   matching reservation, signed receipt and unchanged agreement. It cannot
   decrypt the payload or attest to the underlying observation.

For this small synthetic text fixture, NIP-44 is sufficient to exercise
key-scoped ciphertext. Actual large-file encrypted evidence and gift-wrap
transport are separate layers. [N02-B](satsisquorum-n02b-continuity.md)
demonstrated local encrypted media and NIP-17/NIP-59 envelopes separately;
it has not been integrated into A3.

## Results

Linux, Rust 1.100.1: 18 unit tests and two integration tests passed in both
debug and release (one new unit and one new integration test). Formatting,
strict Clippy and build passed. No dependency changes. The standalone
release run passed sixteen named expected stops: evidence before import or
review state, wrong encryption recipient, damaged/truncated ciphertext even
with a new valid owner signature, invalid grant signature, wrong export/case/
recipient/purpose/epoch/expiry/continuation scope, wrong owner, overbroad
decrypted schema, and duplicate receipt attempt. Before the positive grant,
the expected-stop cases created no evidence reservation/grant/receipt.

The synthetic seller could decrypt its own negative-control ciphertext but
not B's authorized ciphertext. The contract, import and continuation files
remain byte-identical across the evidence operation. A separate public-record
readback matched the run report, including A2's unchanged result. The
integration test refused three corrupted disposable copies (grant, receipt,
reservation) and reuse of a run directory. The known fictional private marker
and plaintext observation field names were absent from the checked files.

[Machine-readable aggregate and hashes](evidence/portable-evidence-a3-linux.json).
[Reproduction commands](../experiments/satsisquorum-portable-agreement/README.md#a3--scoped-encrypted-evidence).

## Limitations and risk decisions

- **Fresh authorization, not automatic inheritance.** The owner is available
  in this fixture to issue a fresh grant after A exits. Recovery without the
  owner, another explicitly pre-authorized reviewer, remote encrypted
  transport, and ongoing review continuity remain untested.
- **Minimize at the source.** The positive path's derivative is constructed
  from an allowlist. The deliberate overbroad negative fixture is decrypted
  into B's memory before schema rejection; its fictional marker is not
  persisted in the checked files. Receiver-side filtering cannot undo data
  that an authorized recipient has already decrypted.
- **Expiry is not erasure or key revocation.** The CLI uses logical tick 20.
  The unit test verifies policy at ticks 19/20/29/30 and demonstrates that a
  recipient retaining its key can still decrypt prior bytes after expiry.
  No real clock, key rotation, revocation protocol or remote deletion tested.
- Signed grant metadata remains visible to a holder of the fixture. NIP-44
  itself lacks forward secrecy and does not provide complete metadata privacy.
  No public posts, relay delivery, original media handling, general
  de-identification, OS-memory secrecy, or secure erasure is demonstrated.
- The controller, keys and processes share one host; no independent legal
  or operational custody established. Same-run create-new reservations
  fail closed, not a distributed replay or crash-recovery solution.
- A signed receipt proves the recipient key signed a receipt for the exact
  grant. It does not prove a real package was received, correctly opened,
  reviewed by a human, or found compliant. **No funds moved. No verdict.**
  Windows reproduction passed 25 December.
