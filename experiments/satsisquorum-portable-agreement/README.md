# Portable signed agreement — synthetic fixture A

A seller's signed [NIP-99 listing](https://github.com/nostr-protocol/nips/blob/master/99.md)
(kind 30402) is discovery, not a bilateral contract. This lab uses
[NIP-01 event verification](https://github.com/nostr-protocol/nips/blob/master/01.md)
with the pinned Rust Nostr library. SAT is our restricted fixture profile,
not a claim that every NIP-99 client understands that price unit. NIP-99 itself
is a draft optional specification.

The fixture has four ephemeral test keys: seller, buyer, exporter and importer.
The terms bind the exact signed listing ID, both parties, both coordinators,
50,000,000 integral synthetic sats, 50,000 for review, a separate 3,000 fee cap,
100,000 per-party bonds, 5/7 review policy, evidence and referral rules.
Both parties sign the same canonical terms. The exporter signs a commitment
to their approvals; the importer signs an acknowledgment after verification.
Neither signature grants spend authority. A logical fixture tick is not a
real clock or Bitcoin locktime. No Nostr relay or wallet is accessed.

## Reproduce locally (Windows CMD or Linux)

Install Rust using [rustup](https://rustup.rs/) and the crate's pinned toolchain;
first fetch the locked dependencies from the original registry if absent.
These commands are identical on both platforms except the directory separators.
Run from the repository root:

```text
cd experiments/satsisquorum-portable-agreement
cargo fetch --locked
cargo fmt --check
cargo test --locked --offline
cargo clippy --locked --offline --all-targets -- -D warnings
cargo run --locked --offline -- export portable-example
cargo run --locked --offline -- verify portable-example/anchor.json portable-example/bundle.json
```

Choose a **new** output directory; an existing directory is refused. The
first command exports only synthetic public event records, no private keys.
The second command independently recalculates the result without private keys.
The provided anchor is a locally generated expectation, not an independently
authenticated production trust root. Supply the actual trusted context
separately in future deployments. The exported fixture is plaintext and
must not be used for real parties or confidential data.

For a second coordinator simulation, copy the bundle to a new directory and
verify it with the original independently retained anchor. A verification
result is not a financial approval, an instruction to fund, a live consensus
protocol or proof of human or physical evidence. Export/import statements here
are created using distinct keys in one local process; the copied bundle is
read by a separate verifier process, not another host. Repeated read-only
verification is safe; it is not replay protection for state mutations.

See [measured result and limitations](../../docs/portable-agreement-a.md).

## A2 — Separate local coordinator processes

Run from the same crate after locked dependency setup. No Docker or services
required. Identical commands on Windows CMD and Linux:

```text
cargo test --locked --offline
cargo test --release --locked --offline
cargo run --release --locked --offline -- handoff "a2 example"
cargo run --release --locked --offline -- verify-handoff "a2 example"
```

The first handoff command creates a new run directory; do not reuse it.
It records the controller report as `report.json`, with synthetic public
records, retained export and both completed and expected-stop scenarios.
The verifier returns `VERIFIED_SYNTHETIC_HANDOFF` and
`AWAITING_SYNTHETIC_EVIDENCE`; it checks public records only. Readback is
read-only and can be repeated without reissuing an import or a continuation.
Do not use the internal worker entry point for real data.

The controller owns and terminates only the subprocesses it created. Keys
are ephemeral in their respective processes. This is not a networked
service or independently authenticated external anchor. The fixture
does not recover a lost secret key, reconcile real concurrent operators or
authorize payments. Windows tests and readback passed 25 December 2026. See [A2 evidence](../../docs/portable-handoff-a2.md).

## A3 — Scoped encrypted evidence

After A2, reproduce the new local fictional evidence fixture using the
same pinned dependency set:

```text
cargo test --locked --offline
cargo test --release --locked --offline
cargo run --release --locked --offline -- handoff-evidence "a3 example"
cargo run --release --locked --offline -- verify-evidence "a3 example"
cargo run --release --locked --offline -- verify-handoff "a3 example"
```

Choose a **fresh** output folder. The first handoff-evidence run records
`report.json`, the retained signed agreement, ciphertext grant, reservation
and signed receipt. The two verify commands are read-only and can be
repeated. Expect `VERIFIED_SYNTHETIC_EVIDENCE_RECEIPT` and the unchanged
`VERIFIED_SYNTHETIC_HANDOFF` respectively. The public verifier cannot decrypt
the evidence; no private key is exported. Grant expiry is a local policy,
not erasure. No real media or PII, no network/relay and no funds.

[Measured results and boundaries](../../docs/portable-evidence-a3.md).
Windows tests and readback passed 25 December 2026.

**Windows reproduction (25 December 2026): PASS** in the recorded scope. [Evidence and remaining limitations](../../docs/windows-verification-2026-12-25.md).
