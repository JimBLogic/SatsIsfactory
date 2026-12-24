# CypherLab Gateway v2 — two operators, one portable contract

**Self-contained local experiment only.** It creates no bots, accounts, relays or transactions, and requests no keys or tokens. Amounts are expressed exclusively in satoshis. It reuses real BIP340 signatures from `scripts/commerce.py` (coincurve/libsecp256k1). Events belong to the local experimental project, not a registered NIP or operational Nostr/Telegram integration.

## 1. Quick test on Windows

From the repository root, using Python 3.12 or 3.13:

```powershell
py -3.12 -m venv .venv
.\.venv\Scripts\python.exe -m pip install --only-binary=:all: -r requirements-commerce.txt
.\.venv\Scripts\python.exe -m unittest discover -s tests -p test_gateway_v2.py -v

.\.venv\Scripts\python.exe scripts/gateway_v2.py demo --amount-sat 50000000 --scenario cooperative --out gateway-coop-01
.\.venv\Scripts\python.exe scripts/gateway_v2.py demo --amount-sat 50000000 --scenario dispute --operator a --out gateway-dispute-01
.\.venv\Scripts\python.exe scripts/gateway_v2.py demo --trade-kind btc-exchange --scenario received --interactive --out gateway-btc-01
```

On Linux/macOS, substitute `python3` from a virtual environment with the file's dependencies installed.

The demo prints the price, state and path to signed JSON, and displays the selected operator's hexadecimal public key and final checkpoint. The `--interactive` option only offers a choice of 1 or 2, without real identity input. Other arguments use synthetic data only. A new directory is created under `results/`, never overwritten.

Save the chosen operator key and checkpoint independently of the report. To verify later, even on another PC, substitute the placeholders with the values originally printed:

```powershell
.\.venv\Scripts\python.exe scripts/gateway_v2.py verify results/gateway-coop-01/report.json --trusted-operator HEX_PUBLIC_KEY --known-head HEX_CHECKPOINT
```

Do not treat a key or checkpoint from a file received from a stranger as a trust source. Archive verification still works after expiry, but new states cannot be appended outside the deadline.

## 2. What it demonstrates

| Fictional operator | Experimental rate | Fee on 50,000,000 sats |
|---|---:|---:|
| A | 2 bps (0.02%) | 10,000 sats |
| B | 1 bp (0.01%) | 5,000 sats |

The formula is `ceil(price_sats × bps / 10,000)`, without floats or conversion. For tiny amounts, rounding up to the nearest sat changes the effective rate. These are sample rates, not optimal or actually collected fees. Network fees and jury remuneration belong to separate modules.

The workflow:

1. Generate four distinct keys, two for the commercial transaction and two for operators. In the demo each transaction has fresh buyer and seller keys; in production commercial reputation could retain a persistent seller public key without reusing the buyer's key.
2. A and B sign synthetic profiles with alias, hypothetical bot alias, validity window and fee rate. Both declare the same experimental arbitrator pool. The demo **does not create or reserve arbitrators**.
3. Operators quote the same agreement, bound to deliverable commitment, amount, category, nonce and deadline. The buyer chooses (lowest fee by default) and both parties sign the selected quote.
4. The signed history chains previous state and position: AGREED → RECEIVED → ACCEPTED; or RECEIVED → REFUSED → DISPUTED. DISPUTED is also allowed directly from AGREED or RECEIVED. The seller may open a dispute; they cannot confirm receipt/acceptance on behalf of the buyer.
5. The complete package is serialised and the second operator can verify it without the first being online. It signs an attestation of the package hash and checkpoint. It does not change the agreed quote, reassign escrow or decide a dispute.
6. Verification reconstructs the state from signatures and hashes, rejects tampering and compares the previously saved checkpoint. It does not rely on the presentation summary.

| Case | Expected state | Settlement |
|---|---|---|
| `unconfirmed` | AGREED | NOT_RUN |
| `received` | RECEIVED | NOT_RUN |
| `cooperative` | ACCEPTED | NOT_RUN |
| `dispute` | DISPUTED | NOT_RUN |

Categories: BTC exchange, physical good, digital good and service. Categories are contract data; they do **not** verify bank payment, delivery or quality.

## 3. Trust boundaries

- The experiment reuses the NIP-01 signature and digest from the commerce demo. An event proves possession of a key when signing, not real identity, juror independence, truth of a document or honesty.
- The `@synthetic_…bot` alias is merely data signed by the operator. It does not establish control over Telegram. Nostr keys use the hexadecimal NIP-01 event format; clients can display them as npub according to NIP-19.
- Quotes require the client-pinned operator identity, temporal validity of profile/quote, exact terms, correct price and fee. Event times are signed claims, not independently timestamped.
- Report verification requires the selected operator's known key. A and B are distinct keys controlled by **the same lab process**: this does not prove human independence or unforgeable observer-operator identity.
- Replayed steps within a contract, reordering, incompatible branches or rollback against a known checkpoint are detectable. Without a prior checkpoint, a valid but old copy could go unnoticed; there is no distributed consensus or shared log persistence. Concurrency, anti-equivocation and availability need to be resolved before production.
- Only fictional data is published/exported. The deliverable commitment includes fresh randomness; there is no physical address, phone, real user, token, seed, nsec or private key.
- The private lab report does contain amount and public keys; **it would not be an appropriate public event for real contracts**. Do not publish buyer profiles, amounts, dossiers, relationships or delivery data on relays.
- There is no transfer code in the gateway. ACCEPTED is a signed statement, not a sat release. There is no operator spending key in this demo. Cryptographic proof of non-custody/restrictions must be provided by the Regtest escrow module.

## 4. Future Telegram/Nostr adapter (no lock-in)

```text
Optional Telegram ───► notification / opaque locator (no keys or PII)
                              │
User client with local signing
                              ├─► Operator registry (public Nostr: profiles/rates)
                              ├─► Agreements / private state (encrypted, verified by parties)
                              ├─► On-chain escrow independent of operator
                              └─► Lightning settlement for service/jury
```

A web or Nostr client could provide the same functionality. Never hand the nsec to the bot or sign contracts from its backend. The bot must only notify and deliver opaque one-use references; open signed/encrypted exports from the client, not the chat. Telegram can correlate the metadata of users of its interface; do not promise anonymity from Telegram or the provider. If strong anonymity is required, provide a non-Telegram route.

To verify control of two identities: the client generates a random short-lived nonce; the operator signs the challenge with its Nostr key, and the bot responds to the same challenge over the authenticated Telegram channel. The client compares the bot's stable numeric ID and pinned public key; the @ alias is a mutable locator only. Revocation/rotation and channel authentication must be defined. This would establish simultaneous control at that moment, not reputation, human identity, custody or honesty. It is not implemented or run against Telegram in this version.

The second operator must be able to read, verify and (in another phase) transport the dossier with the parties' consent, but not change agreed fees or choose contract outcomes. If the first operator disappears, the parties must retain their own package, and the on-chain protocol must enforce the agreed recovery mechanisms **without relying on this gateway**.

Official technical references: [NIP-01](https://github.com/nostr-protocol/nips/blob/master/01.md), [NIP-19](https://github.com/nostr-protocol/nips/blob/master/19.md), [Telegram Bot API](https://core.telegram.org/bots/api), [RoboSats federation](https://github.com/RoboSats/robosats/blob/main/federation.md), [TapTrade](https://github.com/RoboSats/taptrade-core). Actual compatibility/independence, traffic privacy, anti-Sybil and service failures remain hypotheses to test.

## 5. Tests and next steps

32 unit tests, including 16 combinations of four categories and four states: rates, signatures, expired offer (also during interactive wait), double agreement, unauthorised signatures, anti-replay traceability, rollback/fork, observer signature, no PII, portability, historical verification and CLI.

The integrator verified all 32 with real coincurve 21.0.0 in Python 3.12 and a writable filesystem. The shared `integration_v2.py` experiment adds a bilateral commitment linking the gateway agreement to the jury and synthetic escrow. No actual Telegram or relay integration exists yet.

Do not enable Telegram APIs, real relays, mainnet, payments or GitHub automation. This gateway needs integration with escrow, incentives and an actual message-distribution protocol. It is not a production commerce platform.
