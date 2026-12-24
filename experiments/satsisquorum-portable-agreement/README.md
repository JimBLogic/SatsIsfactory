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
