# N02-B continuity and private-envelope laboratory

**Fixed synthetic data only.** This is an offline Rust fixture, not a public
streaming, custody, identity, file-sharing or access-control service.

Prepare the same Rust 1.100.1 toolchain and locked packages explicitly using
`cargo +1.100.1 fetch --locked --manifest-path experiments/satsisquorum-evidence-continuity/Cargo.toml`.
Also prepare FFmpeg as described in the [media gate](../satsisquorum-media-redaction/README.md).
First run N02-A once into a fresh output directory and retain it. The inputs
to this test are exactly that synthetic output, not arbitrary video.
Linux native and Windows 11 passed (26 December 2026); macOS/mobile remain NOT TESTED.

From the repo root, after dependency preparation:

```text
cargo +1.100.1 fmt --check --manifest-path experiments/satsisquorum-evidence-continuity/Cargo.toml
cargo +1.100.1 test --locked --offline --manifest-path experiments/satsisquorum-evidence-continuity/Cargo.toml
cargo +1.100.1 clippy --locked --offline --all-targets --manifest-path experiments/satsisquorum-evidence-continuity/Cargo.toml -- -D warnings
cargo +1.100.1 run --locked --offline --manifest-path experiments/satsisquorum-evidence-continuity/Cargo.toml -- --synthetic-only results-media-new results-continuity-new
cargo +1.100.1 run --locked --offline --manifest-path experiments/satsisquorum-evidence-continuity/Cargo.toml -- --readback results-media-new results-continuity-new
```

Each execution generates fresh local fixture keys. No real wallet, relays,
public post, keys, remote client, uploads or real payment. The report
records only aggregate checks and hashes. The separately saved
`signed-assertions.json` contains generated synthetic public keys and
signed local statements, not private keys, gift-wrap plaintext, actual
ciphertext keys or any real PII. The readback validates those assertions
against the original generated media and its recorded hashes in a second
process; it cannot independently authenticate provenance if an attacker
replaces all trust anchors or replay ephemeral encryption.

An existing output directory is refused, and a mismatched source file stops
before output creation. The run exercises the Nostr library's NIP-17/NIP-59
private-message envelope in process, carrying a deliberately local,
laboratory-specific file descriptor. It is not a NIP-17 kind-15 file format,
interop test, or a proposed production cryptographic protocol.

[Roundtable and test results](../../docs/satsisquorum-n02b-continuity.md)
· [Recorded result](../../docs/evidence/satsisquorum-n02b-continuity-linux.json).

[Windows reproduction receipt](../../docs/evidence/n02b-windows-2026-12-26.json): 45/45, 7 selected decryptions, 7 unselected rejections, signed readback passed.
