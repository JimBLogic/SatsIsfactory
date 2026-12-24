# Jury v2: selection, signatures and remuneration in sats

**Local protocol prototype — no funds, relays or real identities.**
The objective is to check vote tallying and cryptographic integrity before connecting it to Regtest escrow. It does not establish human independence, physical truth, Lightning liquidity or on-chain finality.

## Quick start

From the laboratory branch root (Python 3.12 recommended):

```powershell
py -3.12 -m venv .venv
.\.venv\Scripts\python.exe -m pip install --only-binary=:all: -r requirements-commerce.txt
.\.venv\Scripts\python.exe -m unittest discover -s tests -p test_jury_v2.py -v
.\.venv\Scripts\python.exe scripts/jury_v2.py --scenario seller --out jury-v2-seller-01
.\.venv\Scripts\python.exe scripts/jury_v2.py --scenario partial --out jury-v2-partial-01
.\.venv\Scripts\python.exe scripts/jury_v2.py --scenario no-quorum --out jury-v2-timeout-01
.\.venv\Scripts\python.exe scripts/jury_v2.py --scenario equivocation --out jury-v2-equivocation-01
.\.venv\Scripts\python.exe scripts/jury_v2.py --amount-sat 100000000 --scenario buyer --out jury-v2-large-01
.\.venv\Scripts\python.exe scripts/jury_v2.py --verify results/jury-v2-seller-01/report.json
```

On Linux/macOS, substitute the PowerShell executable with `.venv/bin/python`. If `--out` is omitted, the outcome is printed only and no report is written. The `results/` directory must contain a new name per run (a report is never overwritten). `--verify` recalculates the outcome from signatures and events; private keys are not required.

## Experimental parameters

| Parameter | Default value | Interpretation |
|---|---:|---|
| Test amount | 50,000,000 sats | Not locked or transferred |
| Minimum jury | 5 of 7 | 5 matching signatures/votes |
| Large transaction | 7 of 10 | Provisional 100,000,000-sat threshold, not accepted as final |
| Invited reserves | 5 / 6 | Replacement only before fixing keys and funding |
| Fee per completed review | 10,000 sats | Modelled, including minority votes and when quorum is not reached |
| Availability bond | 20,000 sats | Modelled; silence is not grounds for confiscation |
| Partial outcome | 70% seller / 30% buyer | Integer sat rounding; exact sum to principal |

`--fee-sat` and `--bond-sat` allow varying incentives without changing code. Fees are **separate from principal**; advance funding, actual Lightning payment and availability cost mechanisms remain to be designed and tested. The proposed fees are not assumed to justify jurors' time, bond or effort.

## Sequence and limits

1. Policy fixes amount, times, participants, quorum, fees and distribution options.
2. Candidates sign availability and a horizon through the voting date; party and coordinator keys are excluded. A signature does not establish that the person or bond is real.
3. The coordinator signs the ordered list of IDs of all offers. A local seed is then generated. Ranking is reproducible by third parties using SHA-256 over domain, freeze ID, seed and candidate key; it does not depend on input order.
4. The first 12 or 16 candidates are invited. Signed check-ins are recorded before the deadline. The first 7/10 available candidates are selected according to ranking. If too few are available, cancel before funding (`NO_FUNDS`).
5. Buyer and seller sign the hash of funding terms: panel keys, permitted distribution, principal and policy. Later evidence **does not require another bilateral signature**, so an adverse party cannot veto the dispute. The jury does not change after this phase.
6. Opening a dispute freezes a hash of the synthetic dossier. The local snapshot is signed; **this does not establish that the dossier is complete, truthful or that there was a fair opportunity to supply evidence**. A real evolution must validate signed manifests, symmetrical access to minimised evidence and independent reception witnesses; a coordinator should not be able to suppress evidence or arbitrarily choose multiple snapshots.
7. Actual BIP340 votes with coincurve/libsecp256k1 over an NIP-01-style structured event, with its own domain, key, contract ID, dossier hash, option and deadline. Verify signature, context, participant, signed date and locally observed receipt.
8. Wait for all votes until closing time; do not anticipate the outcome. A single option reaches 5/7 or 7/10. All completed valid votes receive *modelled payment*, not just the winning side. Two contradictory, validly signed votes by the same key exclude that vote and create evidence of equivocation. No code confiscates funds.
9. If quorum is absent, do not assume guilt or distribute principal. Resolution requires negotiation or a previously agreed expiry/recovery path. **This module does not execute that path**, know any UTXO or sign any transaction.
10. The report reconstructs selection, panel, agreement, snapshot, votes, tally, fees and equivocation proof. Included reception times are local claims; verification of event signatures does not certify those times. Nor does it detect suppression/replay across multiple instances without verifiable shared storage.

### Optional Nostr ↔ Bitcoin public key linking

The `demo(..., link_callback=mi_callback)` function invokes a trusted local function during the selection ceremony, with `policy, panel, sign_link`. The callback can generate independent ECDSA keys in memory and request `event = sign_link(nostr_pubkey, bitcoin_pubkey_hex)`, with a unique mapping per selected arbitrator. The Bitcoin key then signs `bytes.fromhex(event["id"])` using DER ECDSA (coincurve, `hasher=None`). A record `{"event": event, "onchain_pub": bitcoin_pubkey_hex, "ecdsa_sig_hex": proof.hex()}` is returned. `verify_key_links(policy, panel, links)` verifies possession of both keys, completeness, uniqueness and the cryptographic context of the panel. This does not establish human independence or that the actual UTXO uses those keys; the latter step requires reading the funding script and transaction. It returns no private keys, does not permit signing after the ceremony has ended and is not an isolation boundary against malicious Python code. Key association is sensitive; these local events will not be published to relays.

### Outcomes of verified cases

| Scenario | 5/7 | Modelled fees (5/7) |
|---|---|---:|
| seller | VERDICT: seller 100% | 70,000 |
| buyer | VERDICT: buyer 100% | 70,000 |
| partial | VERDICT: seller 70% | 70,000 |
| no-quorum | NO_QUORUM_TIMEOUT (4 votes) | 40,000 |
| split | NO_QUORUM_TIMEOUT (7 split votes) | 70,000 |
| equivocation | NO_QUORUM_TIMEOUT (1 excluded vote) | 60,000 |

In 7/10, the three quorate outcomes and the split without quorum remunerate 10 reviews (100,000 sats); insufficient reviews (6) imply 60,000 sats and equivocation at the threshold implies 90,000 sats. Bond confiscation is never triggered. The modelled bond is also returned to non-selected and absent participants because there is no objective proof of breach; imposing penalties would require a separate protocol proving summons receipt, window, breach and appeal, with recovery mechanisms.

## Open risks (not hidden)

- **Selection:** a coordinator can exclude offers, choose another seed or publish different freezes. Reproducible hashes are not equivalent to unbiased randomness. Evolution: public roster commitment and a future round of an auditable randomness system, inclusion/consistency proofs and independent verification before signing.
- **Sybil / collusion:** each key is distinct, but not necessarily each person. Neither a bond nor CAPTCHA guarantees independence. Study admission, incentives, reputation and concentration without requiring actual buyer data.
- **Absence:** there is no universal cryptographic proof that a juror stayed silent. Operator downtime could hide votes. Only objective proof of two valid incompatible votes on the same case is retained; penalisation is not implemented.
- **Privacy:** this report is synthetic and contains no PII, private keys or media. In production, do not reuse this full publication on public relays; event selection and hashes may still leak patterns. Use salted commitments and redacted evidence outside the coordinator's view, with access controls.
- **Escrow:** quorum is a local tally, not a Bitcoin signature. To prevent arbitrary draining by a malicious panel and guarantee recovery, transactions/policies must be designed and bound in advance to the only authorised distributions and a lock/no-quorum exit.
- **Fee farming:** formal review work is rewarded, not truth; two coordinated operators can create fake cases. The cost of opening disputes, exposure and abuse prevention must be measured without penalising honest claims. Modelled remuneration does not establish human effort.
- **Finality:** Lightning does not allow an invoice to be assumed to settle automatically when an on-chain transaction confirms. Integration must verify evidence and prevent repeated payments, and remain on Regtest until demonstrated.

## Technical evidence

26 regression tests ran with real coincurve 21.0.0 on Python 3.12; the CLI was also executed without export for all six scenarios in 5/7 and 7/10 (12 cases). The module does not require Docker for signed voting. CLI report writing, a Nostr relay, UTXOs, Lightning invoices and a distributed beacon were not tested in this phase. Run the quick-start commands on your PC to verify writing/reading and then Regtest integration.

The source of serialisation and signing is the [NIP-01](https://github.com/nostr-protocol/nips/blob/master/01.md) specification. Kind 20089 is used **locally only** and is not presented as an assigned Nostr standard. The code does not copy third-party code.
