# CypherLab v2 Privacy — local synthetic extractor

**Status: isolated prototype, not a production privacy system.**
Uses fictional data only. It does not connect to Nostr, Telegram, a carrier or Bitcoin. It requires no additional dependencies beyond Python 3.12+.

## Run on Windows from the laboratory branch root

```powershell
py -3.12 scripts/privacy_v2.py
py -3.12 scripts/privacy_v2.py --show-synthetic-private
py -3.12 -m unittest discover -s tests -p test_privacy_v2.py -v
```

The second command displays **only** the invented data in the script, to compare local, jury and public views. Never provide actual evidence to this module.
Default output does not print these values.
The exit code is 0 only when all scenario checks are true.

## Who needs to know what

| Data | Buyer / seller / carrier, as needed | Appointed jury | Public Nostr / Telegram |
|---|---|---|---|
| Address, contact, buyer name | Only when needed for delivery, never announce | Excluded by default | No |
| Tracking and original certificate | Necessary party/carrier, local | Only authorised exceptional verification when indispensable | No |
| Original photo/video, EXIF, voice, location | Private local | No by default; possibly reviewed and redacted media under user control | No |
| Observation selected from menu (seal, serial number, etc.) | Yes | Yes, as an unverified claim | No |
| Salted cryptographic commitment | Yes | Yes, if appointed | No by default |
| Fresh case identifier and unique buyer alias | Yes | Yes, case-specific | No |
| Seller's commercial reputation | Provided via their own stable Nostr identity | Only if necessary | Eventually yes, without linked buyers |
| Metrics | Yes | Only necessary metrics | Aggregate total; suppressed in this demo if there are fewer than 5 cases |

The `audience` labels are not technical permissions: the recipient must be verified and data encrypted outside this demo.
The counterparty whose address is known cannot necessarily remain anonymous to the seller/carrier.
Exclude amounts, Bitcoin addresses, wallet amounts and exact timestamps from the dossier by default; when needed for a dispute, allow limited access within the authenticated contract only. The Bitcoin chain is public, and transaction linkage and metadata are separate risks.

## Implemented algorithm and workflow

1. Create an independent case identifier and buyer alias using the system cryptographic generator, each 256 bits. Never derive them from email, phone number, address, commercial npub or Telegram ID.
2. Keep the original in a local in-memory object. Never serialise the whole object or use `dataclasses.asdict` on it.
3. Choose evidence type and observation using closed enumerations. No free-text fields, file names, files, URLs or metadata are accepted. No image/video is processed or redacted.
4. Generate an independent random secret 32-byte salt for each item, plus a random item identifier. Calculate:

```text
C = SHA256(
    DOMAIN || salt32 ||
    len(context)[4 bytes big-endian] || context ||
    len(original)[8 bytes big-endian] || original
)
context = JSON_canonical([schema, case_ref, evidence_ref, role, kind])
DOMAIN = b"CypherLab/commitment/privacy-v2\x00"
```

5. Export **only** the allowed descriptor: ref, role, type, observation and commitment. The salt and original remain in the object; a direct hash of data such as a tracking number would allow dictionary attacks. The secret salt prevents testing a candidate without knowing the salt. Revealing the salt for a low-entropy secret would allow searching for it; avoid disclosure unless justified by necessity and explicitly authorised.
6. Revalidate exact dossier shape, types, 32-byte hex IDs, bounded lists, enumerated observations, duplicates and zero authority. Use known canaries as a separate check **only in the experiment**.
7. Receipt and inspection remain separate: `claimed_received` does not mean `claimed_accepted`. No claim, even acceptance, confers settlement authority (`settlement_authority: false`). The authenticated contract-signature and Bitcoin mechanism must verify separate acceptance and all relevant authorisations.
8. Local opening verification proves that the provided original matches the commitment, includes context/role/type/case and has not changed since that commitment. **It does not prove that the original is truthful or existed at a particular time, or establish the origin or quality of the goods.**

The jury alias is distinct from the Nostr identifier. A future integration must generate a **fresh real Nostr key per contract** using the existing signed commerce module. Do not reuse the buyer's persistent key; the seller may use their commercial reputation key. A local alias does not prove identity or human uniqueness. The private key-to-alias relationship is not implemented.

## Fictional canaries and verifiable outcome

With the explicit demo flag, the `local_synthetic_fixture_only` section displays eight invented values. Examples: `CYLAB-CANARY-ALICE-TEST`, `CYLAB-CANARY-TEST AVENUE 987`, `CYLAB-CANARY-TRACK-0000123`, `cylab-canary@example.com`, `CYLAB-CANARY-GPS-00.1234`. Jurors should see only evidence type/coarse status and commitment. The public view should display `suppressed_under_5` because this is a single transaction.

The demo deliberately attempts to inject the private object into the dossier: both schema validation and canary checking must independently reject it. It does not print the adversarial object. Tests also cover case, normalised Unicode, nested metadata, duplicates, incorrect type, manipulation of original, salt and context, state separation, and the fact that even declared acceptance does not confer settlement authority.

**Verification of this delivery:** the exact sources were executed in memory with Python 3.12.16 in a read-only environment (no files written). All 25/25 unit tests, code compilation and the CLI with the demo flag passed. All seven Boolean fields in `checks` were true. Local repository execution and integration with the other modules require independent verification.

## Risks and remaining work

- This is not a DLP engine. Validation does not detect unknown personal data, data that is encoded or fragmented, or data deliberately embedded in a formally valid field (a 64-character hex field can conceal data). Accept only output from the **trusted local constructor**, not arbitrary external JSON. Descriptors are not yet authenticated. An actor can lie when choosing a menu option.
- There is no role-based authorisation, encrypted access, distribution, secure persistence, verifiable deletion, memory protection or resistance to timing/network analysis. Repeated counts and metrics may be correlated even when small samples are suppressed. Do not publish by default. The jury view will not be sent to public Telegram/Nostr.
- Do not upload photos/videos with metadata, labels, surroundings, faces, reflections or voice without a real, reviewed local process. Apparent video continuity does not rule out manipulation/AI; a receipt QR does not prove contents; a parcel-app screenshot does not authenticate the carrier.
- A commitment does not allow the jury to verify an original it has not received. A hash of a redacted version does not establish that the version accurately derives from the original either. Selectively disclosable evidence issued by a verifiable source or exceptional independent verification is needed. If sufficient evidence cannot be obtained without disproportionate disclosure, the jury must declare the case inconclusive and use the previously agreed non-accusatory exit.
- Do not store real secrets in code, tests, logs or results. In production, use client-side encryption for specific recipients and review access necessity; no private key is handed to the operator. A juror who sees data can copy it: the primary defence is not to provide it.
- This module establishes neither absolute anonymity, non-Sybil properties nor validated reputation. Bonds do not authorise disclosure of data. There is no fund resolution, actual signature, node connection or delivery-carrier verification.
- Technical references to consult during integration: [NIP-01](https://github.com/nostr-protocol/nips/blob/master/01.md), [NIP-17](https://github.com/nostr-protocol/nips/blob/master/17.md), [NIP-44](https://github.com/nostr-protocol/nips/blob/master/44.md) and [W3C VC Data Model](https://www.w3.org/TR/vc-data-model/). Implementations must be verified before promising interoperability.

