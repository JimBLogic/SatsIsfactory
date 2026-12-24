# CypherLab Lite — contract, receipt, evidence and arbitration

**Local research exercise, not a financial product.** This stage separates evidence, acceptance, Bitcoin settlement and Lightning routing. Only fictional Regtest funds and freshly generated Nostr keys, never real accounts. No relays or CAPTCHA services are connected. No GitHub Actions, cost or publication of data.

## 1. Test that can run without Docker

On your personal PC, use Python 3.12 or 3.13 (Coincurve 21.0.0 wheels do not cover every newer Python version). PowerShell, on the cypherlab branch:

~~~powershell
py -3.12 -m venv .venv
.\.venv\Scripts\python.exe -m pip install --only-binary=:all: -r requirements-commerce.txt
.\.venv\Scripts\python.exe -m unittest discover -s tests -v
.\.venv\Scripts\python.exe scripts/commerce.py --scenario received-only --out receipt-01
.\.venv\Scripts\python.exe scripts/commerce.py --scenario accepted --out accepted-01
.\.venv\Scripts\python.exe scripts/commerce.py --scenario refused --out refused-01
.\.venv\Scripts\python.exe scripts/commerce.py --scenario unconfirmed --carrier-claim --out unconfirmed-01
~~~

The default test price is 50,000,000 **modelled** sats; nothing is sent. To test the larger jury:

~~~powershell
.\.venv\Scripts\python.exe scripts/commerce.py --amount-sat 100000000 --scenario accepted --out jury-10-01
~~~

Each command creates a unique directory under results/ (ignored by Git):
- report.json with generated **public** keys, the contract signed by both parties, signed availability announcements and check-ins, ranking, reserves, evidence and outcome.
- challenge-1.svg is the receipt QR. challenge-2.svg appears if acceptance or refusal is also simulated. Open them in your browser without sending the data to other services.
- The QR codes contain a signed seller challenge, not private keys, a physical address or the goods' contents. Reading a QR code does not create a signature or authorise funds.

Human control: add --gate manual. A random local code is requested **before signing or funding**. Cancelling, failing or closing input stops the command. --gate auto-test only automates a synthetic offline test; it does not solve third-party CAPTCHAs or establish human identity. The manual gate is not production anti-bot protection either. A real system would require accessibility and anti-Sybil measures that do not depend on an identity custodian. Never enable auto-test in production.

## 2. What counts as evidence

| Event | What it establishes in the lab | What it does NOT establish |
|---|---|---|
| AGREED buyer + seller | Two specific keys sign exactly the same terms hash | That they belong to distinct people or have legal identities |
| Seller-signed challenge, QR | Binds order, contract hash, parcel, deliverable, buyer, one-use nonce, action and expiry | That a delivery driver delivered a parcel |
| Buyer-signed RECEIVED | That key claims to have received that parcel | Correct contents, condition, quality, acceptance or payment |
| Buyer-signed ACCEPTED | Separate acceptance, fresh nonce, reference to receipt, **policy** authorisation to cooperate | Neither a Bitcoin signature nor automatic settlement |
| Buyer-signed REFUSED | Explicit refusal retained as evidence | That fraud occurred; investigation is required |
| No receipt signature | State remains AGREED with UNCONFIRMED_NOT_NONDELIVERY | Absence does not prove non-delivery |
| Optional CARRIER_CLAIM | Seller signs the hash of an alleged document with a declared source | Carrier signature; issuer authentication not yet performed |
| EVIDENCE_MANIFEST | A participant signs labelled hashes of private evidence and the contract/deliverable hash | Truthfulness of contents, physical origin or absence of prior editing |

Do not accept screenshots as the sole criterion; a signature and hash prevent undetected byte changes **after** signing, but do not establish that the signed claim is true. Certified receipt is an additional signal.

### Valuable physical goods: proposed policy before funding

1. Both parties set manufacturer/model, identifier/serial number (its hash or private reference), inspection conditions and deadlines, amount, spending limit, split and no-quorum exit. If verifiable evidence cannot be agreed, limit exposure through milestones or decline the transaction.
2. Any carrier: verifiable dispatch/receipt proof, tracking reference, package seal/identifier and recipient signature/confirmation. Check provenance with the carrier's source; without an API, do not pretend authenticity. Do not bind the protocol to a national operator.
3. Seller: photos of contents, serial number and packing/seal before closing. Buyer: photos of condition on receipt and video from sealed package to contents/serial number, without cuts in the relevant segment. Delivery to a third party or receipt without inspection may occur.
4. Each party retains their original material and signs a manifest containing file hashes, contract/order, type, declared date and source. Third-party evidence should retain the original signature/provenance if available. The prototype hashes invented labels, not real files.
5. Encrypt assets privately and directly for the parties and authorised jurors; do not publish names, addresses, unprotected serial numbers, photos, videos, tracking identifiers or keys on public relays. Actual encrypted transfer is **pending**. The demo neither stores nor transmits media.
6. Sign RECEIVED first; after inspection, sign ACCEPTED, REFUSED or open a dispute. A receipt signature does not waive a later claim. Neither visual evidence nor carrier signatures guarantee perfect justice. For high-risk transactions, agree on expert assessment, expert and cost.

The demo verifies the format and BIP340 signature of NIP-01-style events using libsecp256k1, as well as contract context, nonce, action, expiry and anti-replay within one local session. The event ID and content hash are recalculated. Kind 20088 and its tags are **local experimental identifiers only**, not a registered NIP. There is no distributed nonce persistence yet, so do not use this demo as a multi-user backend.

### Asymmetric privacy (design, not yet implemented)

- Seller: persistent commercial npub to build verifiable reputation; legal identity need not be publicly exposed. Buyer: fresh Nostr key per contract, with no mandatory public link to other purchases.
- Physical goods: supply indispensable data only to the authorised seller/carrier. Do not promise anonymity from whoever actually delivers the parcel. For digital services, do not request unnecessary information.
- Jury evidence: redacted by default, with encrypted and limited access to original data only when needed to resolve the case. No address, name, tracking number, photo or video in public events; avoid payment-key reuse and network metadata that can correlate transactions.
- Commitments to low-entropy data (for example, addresses or tracking numbers): do not publish direct hashes; if a commitment is indispensable, use independent secret randomness, keep it private and disclose only when necessary. Document retention, deletion and who accesses each evidence item. This demo generates fictional identities per run, without media transfer or seller persistence: these controls are future requirements, not established guarantees.

## 3. Jurors, reserves and bonds

- 24 candidates are fictional entities, each with a fresh key. This does not certify 24 humans or Sybil resistance.
- Availability statements are signed, the list is frozen, a local random seed is generated and keys are ranked by reproducible hash. Signed check-ins are verified only within the invited set and primary jurors are selected by ranking.
- 5/7 with five reserves; 7/10 with six reserves starting at the **experimental threshold of 100,000,000 sats**, not a final rule. Two synthetic absences activate reserves before fixing and signing the jury; abort if a full jury is unavailable. Post-funding replacement is not implemented.
- Selection uses a seed generated by one process, **not decentralised selection**. Results can be checked but the coordinator's independence cannot. Next step: bilateral agreement on the roster and a verifiable, unpredictable randomness source chosen before its output is known.
- A 20,000-sat bond and 5,000-sat fee per juror are modelled figures that participants may reject. Payment or confiscation is not implemented, and there is no reward pot. Separate pre-acceptance absence from failure to fulfil an accepted commitment, and do not penalise an honest minority.
- The possible outcomes of 100% to the seller, 100% to the buyer and 70/30 are committed to in the terms but not yet applied to an arbitrated transaction. No quorum never implies guilt. An exit guarantee, Lightning payments for work, collusion defence and a contract with threshold signatures remain pending.

## 4. Actual Bitcoin and Lightning test (Regtest, never mainnet)

First read the [existing startup guide](run-local.md). Only use Docker Desktop on your personal PC:

~~~powershell
.\.venv\Scripts\python.exe scripts/lab.py up
.\.venv\Scripts\python.exe scripts/lab.py setup
.\.venv\Scripts\python.exe scripts/lab.py status
.\.venv\Scripts\python.exe scripts/commerce_regtest.py --scenario received-only --gate auto-test --out chain-no-fund-01
.\.venv\Scripts\python.exe scripts/commerce_regtest.py --scenario accepted --gate manual --out chain-coop-01
.\.venv\Scripts\python.exe scripts/lab.py pay
.\.venv\Scripts\python.exe scripts/lab.py stop
~~~

The first commerce_regtest command for RECEIVED writes only a report, without Docker/RPC. The second, **if you accept the manual challenge**, tests the cooperative primitive: accepted fictional evidence is generated, the entire local network is verified as Regtest and Compose as the existing internal network, two new Bitcoin keys independent of Nostr are created, and an 11,000-fake-sat P2WSH 2-of-2 is funded. Core must reject one signature; two allow 10,000 sats to be sent to the Seller node (1,000-sat explicit test fee, not including funding). Funding and payout TXIDs, confirmations, size, one-signature rejection and two-signature check results are saved. No new key is saved. If failure occurs after funding, fake sats may be unrecoverable because keys are ephemeral; evidence is saved and there is no automatic retry.

**This is a separate demonstration of signatures and cooperative settlement**, not escrow funded before delivery or a contract where Bitcoin Script executes the Nostr receipt. The jury cannot settle yet. The existing lab.py pay command independently demonstrates a real local BOLT11 invoice for 10,000 fictional sats, Buyer→Router→Seller; it is not payment to jurors. For comparison, measure the costs of this route and a future route using individual payments; do not confuse them with the demo price. The ledger is not erased.

## 5. Verification and limits (2026-12-23)

- **PASS:** 26 specific tests with Python 3.12 and real Coincurve 21.0.0; NIP-01 BIP340 signatures, contract, reserves, check-in, manifests, replay, expiry, tampering, incorrect key, incorrect order/action, insufficient jury and manual gate. Tests without Coincurve installed are marked SKIP and do not break the base lab.
- **PASS:** all four evidence CLI paths, generated QR SVGs and readable XML; RECEIVED rejected before RPC. Reading with a mobile camera was not tested.
- **NOT TESTED:** Docker environment, on-chain funding/mempool/confirmation, Lightning, payment guarantees, decentralised selection, custody, actual Sybil resistance, validity of documents/logistics. The test computer did not have Docker. Do not claim the full flow is operational.
- No third-party code from compared projects was executed. Only pinned Python dependencies and public protocol references were used.

Technical sources: [NIP-01](https://github.com/nostr-protocol/nips/blob/master/01.md), [Coincurve API](https://ofek.dev/coincurve/api/), [qrcode 8.2](https://pypi.org/project/qrcode/8.2/), [createmultisig Core 32](https://bitcoincore.org/en/doc/32.0.0/rpc/util/createmultisig/), [signrawtransactionwithkey Core 32](https://bitcoincore.org/en/doc/32.0.0/rpc/rawtransactions/signrawtransactionwithkey/), [multi-oracle DLC contracts](https://github.com/discreetlogcontracts/dlcspecs/blob/master/MultiOracle.md), [drand verifiable randomness](https://docs.drand.love/).
