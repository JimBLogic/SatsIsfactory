# N02-C – synthetic coordinator handoff policy

Standard-library-only offline model. Generate the lockfile with
`cargo generate-lockfile --offline` once; from this crate run
`cargo fmt --check`, `cargo test --locked --offline`,
`cargo clippy --locked --offline --all-targets -- -D warnings`,
and `cargo run --locked --offline`. Rust 1.100.1 is pinned.
The model uses logical fixture ticks, not externally authenticated time.
No network, files containing personal data, time service, real signatures,
custody, payments or actual access enforcement. Identity/consent/handoff
predicates are explicitly trusted fixture inputs, not proofs; the preselected
roster is not human availability or fair randomness. Acknowledgment records
receipt only. Separate availability gate and grant predicate before mediated
review. A missed or unavailable artifact is not guilt.

Coordinator replacement needs buyer and seller approval, exact current
case/round/epoch/revision; old epoch cannot mutate the model. The replacement
fixture preserves state and the last accepted state-changing fixture tick.
A planned bilateral replacement is also allowed. Read queries do not advance
a clock; new grants cannot backdate the last accepted state-changing tick.
The file demonstration separately writes, flushes and reconstructs a known
23-record synthetic journal. It does not authenticate journal records, prove
crash-consistent durable replication, cryptographic provenance, real recovery
or distributed consensus or fork prevention. Only modeled review
entitlements and directional recommendations; no financial authorization,
even at quorum. Exact duplicate submissions are no-op, conflicting entries
refuse. This is separate from the N01 transaction proof and N02-B local
cryptography. The acceptance field remains false in this fixture: no actual
acceptance workflow is implemented. No real files or identities used.


## Local journal demonstration

Use a fresh directory, e.g.:

```text
cargo +1.100.1 run --locked --offline -- --journal-demo n02c-journal-new
cargo +1.100.1 run --locked --offline -- --readback n02c-journal-new
```

The first invocation creates the directory, writes only synthetic typed
records and flushes the file; the second process reconstructs the known
fixture. Accepted state changes carry case, round, coordinator, epoch,
revision and the known fixture operation. No signatures, hash chain,
external attestation or actual access enforcement. An existing output
directory is refused. Obvious broken/missing/duplicate/reordered records
and stale context fail closed. A self-consistent replacement history can
still not be authenticated; this is not a trusted event store.

See the [roundtable and tested boundary](../../docs/satsisquorum-n02c-handoff.md).
