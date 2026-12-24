# CypherLab v2 · Experimental escrow with Bitcoin Core

**Regtest only, 0 real sats.** This is neither production escrow nor a security audit. Do not connect to mainnet, testnet, signet, actual wallets or public services. Do not reuse keys. The script demonstrates primitives, not justice.

## Run on Windows

From the local checkout of the research branch:

~~~powershell
py -3.12 -m venv .venv
.\.venv\Scripts\python.exe -m pip install --only-binary=:all: -r requirements-commerce.txt
.\.venv\Scripts\python.exe -m unittest discover -s tests -v
.\.venv\Scripts\python.exe scripts/escrow_v2.py --mode offline --scenario partial --out escrow-offline-01
.\.venv\Scripts\python.exe scripts/escrow_v2.py --verify-file results/escrow-offline-01/report.json
~~~

Offline mode creates ephemeral keys and actual ECDSA signatures (coincurve/libsecp256k1). It does not call Docker, execute Bitcoin Script or create a UTXO. The optional OpenSSL cryptography backend allows independent offline tests if already installed; the recommended installation is the project's pinned coincurve dependency.

With the normal local lab in Docker Desktop/WSL2, with no exposed ports:

~~~powershell
.\.venv\Scripts\python.exe scripts/lab.py up
.\.venv\Scripts\python.exe scripts/lab.py setup
.\.venv\Scripts\python.exe scripts/escrow_v2.py --mode regtest --yes-regtest --scenario cooperative --out escrow-coop-01
.\.venv\Scripts\python.exe scripts/escrow_v2.py --mode regtest --yes-regtest --scenario partial --out escrow-partial-01
.\.venv\Scripts\python.exe scripts/escrow_v2.py --mode regtest --yes-regtest --scenario no-quorum --out escrow-recovery-01
~~~

Each command requires a new output name. The ledger is not erased between experiments. Each run creates distinct funding, preserves its evidence and mines Regtest blocks. Each scenario can run independently. Do not automatically call the command again if a broadcast has an uncertain result.

### Parameters and scenarios

| Parameter | Default | Laboratory limits |
|---|---:|---|
| --amount-sat | 100,000 | 10,000–1,000,000,000 fictional sats |
| --fee-sat | 2,000 | 1,000–100,000, maximum 20% of principal |
| --jury | 7 | 7 with 5 signatures; 10 with 7 signatures |
| --delay-blocks | 6 | 2–144 Regtest blocks |
| --mode | offline | offline or regtest (requires --yes-regtest) |
| --out | escrow-v2-01 | new name under results/ |

Funding contains the principal plus a fixed settlement fee. The funding fee is added separately and reported by Bitcoin Core. The chosen value is an example, **not** a fee recommendation. The settlement fee is fixed because both parties authorise exact outputs before funding; a real market would require a CPFP strategy or pre-signed alternatives for fee variation without invalidating the authorisations.

| --scenario | Settlement action |
|---|---|
| cooperative | Both parties sign after fictional acceptance; pays 100% to seller |
| seller-win | 5/7 or 7/10, pays seller 100% |
| buyer-win | 5/7 or 7/10, returns buyer 100% |
| partial | 5/7 or 7/10, seller 70% (integer round-down), buyer remainder |
| no-quorum | Rejection of insufficient quorum, wait until CSV, agreed recovery |
| receipt-only | Fictional receipt, no acceptance or complete cooperative signature; agreed recovery after CSV |
| timeout | Agreed recovery after CSV |

For recovery *in this demo*, the parties agree in advance to a 50/50 split. This is **not** a verdict, penalty or universally valid solution. Unfair recovery in an actual case is grounds not to use those terms. A block timeout does not cause the cooperative or dispute paths to expire; both can remain valid and compete with recovery for the same UTXO. No appeal is executed on-chain in this version.

## What this adds beyond the earlier 2/2

The three paths share one SegWit v0 P2WSH. There are six independent buyer/seller keys (two per purpose) and 7 or 10 juror keys fixed before funding.

~~~text
PUSH32(commitment) DROP
IF
    2 <coop B> <coop S> 2 CHECKMULTISIG
ELSE
    IF
        2 <template B> <template S> 2 CHECKMULTISIGVERIFY
        M <jury pubkeys...> N CHECKMULTISIG
    ELSE
        <delay> CHECKSEQUENCEVERIFY DROP
        2 <recovery B> <recovery S> 2 CHECKMULTISIG
    ENDIF
ENDIF
~~~

1. Construct terms and script, derive a bcrt1 P2WSH address.
2. Sign the local funding transaction (native witness inputs only, without malleable scriptSig), **without broadcasting yet**. Determine txid and output.
3. Both parties generate and verify ECDSA SIGHASH_ALL authorisations for 100/0, 0/100, 70/30 and recovery outcomes. Save the signed recovery and verify its decoding with Core **before funding**.
4. Fund, mine one confirmation and verify the UTXO. Only then represent fictional acceptance/receipt/dispute.
5. Demonstrate using testmempoolaccept (without broadcasting alternatives): one cooperative signature rejected; reuse of both template signatures in the cooperative branch rejected; a quorate jury attempting to divert funds to another address rejected; insufficient jury rejected; premature recovery rejected; all three preauthorised transactions accepted with a valid quorum.
6. Broadcast **one outcome only**. If it is recovery, wait and verify maturity. Mine and verify txid, original outpoint, witness script, outputs, amounts, fee, confirmations and spent UTXO.

Both parties' signatures commit to all outputs and the prevout using [BIP143](https://github.com/bitcoin/bips/blob/master/bip-0143.mediawiki). Jurors alone cannot fabricate other distributions. A corrupt jury that reaches the threshold **can** choose one of the preauthorised outcomes even if unfair. Template and recovery keys must differ from the cooperative ones: SIGHASH_ALL does not authenticate the witness branch selector, and reusing keys would allow bypassing the juror condition. Two willingly cooperating parties retain the power to dispose of their funds. The script does not prove physical-world facts.

Recovery uses [BIP68](https://github.com/bitcoin/bips/blob/master/bip-0068.mediawiki) and [BIP112](https://github.com/bitcoin/bips/blob/master/bip-0112.mediawiki). The insufficient-signature test and CSV clock depend on the actual node, not an invented Python interpreter.

## Optional: link Nostr and on-chain keys

Once scripts/jury_v2.py and escrow_v2.py are integrated on the same branch:

~~~powershell
.\.venv\Scripts\python.exe scripts/escrow_v2.py --mode offline --link-jury --scenario partial --out escrow-linked-7-01
.\.venv\Scripts\python.exe scripts/escrow_v2.py --mode offline --link-jury --jury 10 --amount-sat 100000000 --scenario seller-win --out escrow-linked-10-01
.\.venv\Scripts\python.exe scripts/escrow_v2.py --mode regtest --yes-regtest --link-jury --scenario partial --out escrow-linked-chain-01
~~~

This flag requests the same provisional selection policy (under 100,000,000 sats → 5/7, otherwise → 7/10). The threshold is experimental, not proven optimal. Each selected Nostr BIP340 key signs a linking event to a distinct compressed ECDSA key; the second key in turn proves possession by ECDSA-signing the event ID. The hash of the policy, panel, prior terms and links goes into the manifest committed by the P2WSH script. The verifier reconstructs the commitment and checks both signature types and exact ordering. Test votes are verified and the selected dispute path uses the indices of selected voters who signed that fictional outcome. No secrets appear in the JSON.

**Important limit:** jury_v2.demo creates the selection exercise and synthetic signed votes in one invocation, before funding. This integration therefore demonstrates key membership and transaction/threshold consistency, not a real, chronologically valid ceremony. Pre-selection, dispatch/receipt, encrypted dossier and subsequent voting must be separated before actual use. Checks of authorised alternatives are hypothetical tests, not multiple verdicts by the same set of people.

## Evidence and rereading

The results/<out>/report.json file contains the fictional public manifest, hash, script, public keys, template signature pairs, signed recovery, candidate txids, status and checks. Linked mode includes jury transcript and links. Private keys are never exported.

- OFFLINE_SIGNATURES_ONLY: signatures, serialisation and commitments. Does not imply consensus, UTXO or payment.
- PRE_FUNDING_READY: policy/recovery prepared, before broadcast.
- FUNDING_ATTEMPT / FUNDED_CONFIRMED / PAYOUT_ATTEMPT: intermediate stages; do not duplicate.
- CONFIRMED: intended to be emitted **only** after verifying settlement against the actual Bitcoin node. Does not prove Lightning payment.
- FAILED_OR_UNCERTAIN_DO_NOT_RETRY: inspect original txids, do not initiate another payment.

The --verify-file verifier only reevaluates report commitments and signatures; it does not confirm that funding or payment exists on-chain. To revalidate the UTXO and transaction, query Core in the same local lab using lab.btc/getrawtransaction and gettxout. If funding remains pending/confirmed without settlement, the recovery raw transaction is in the JSON, available for the agreed path after the delay. Do not broadcast before verifying prevout, script, outputs and maturity. Do not erase the ledger or blindly restart the experiment after an interruption.

## Verification status

- 19 integrated unit tests PASS with coincurve 21.0.0, including 5/7 and 7/10, verification of Nostr/ECDSA links, report integrity, mutation of outputs/fees/outpoints, key purpose, witness threshold testing and missing authorisation for Regtest mode.
- The initial 15 ECDSA-layer tests also passed with cryptography 50.0.0 (alternative backend); linking tests require coincurve.
- **Bitcoin Core / Docker / LND E2E: NOT TESTED in the creation environment.** No binaries or Docker daemon were available. Run the above commands on the user's computer to obtain actual Regtest confirmations, or retain the exact rejection if they fail.
- All actors and wallets are fictional and keys are controlled in one local process; this does not establish independence of seven/ten humans or security against Sybil/collusion. There are no confiscatable bonds, LN payment, legal proof of delivery, actual carrier, appeals, real Nostr network, autonomous client interface, distributed PSBT recovery or production security. LN balance and fee verification belongs to another experiment.


## Subsequent integrator audit

Offline verification also checks the witness of the selected payout (structure, CompactSize, branch signatures and ECDSA signatures of linked Nostr jurors). If only the witness changes, the txid may remain unchanged; the negative test detects that case. Offline reports contain `payout_candidate_txid` and `payout_raw_tx` that are not broadcast or confirmed transactions. The integrated test delivery in `integration_v2.py` shares a contract signed by both actors with the gateway dossier, jury, digital evidence and fee plan. In the fixture all votes/actors are generated in one local process; this is not a real decentralised ceremony.

The team verified 22 escrow-module tests (including 5/7 and 7/10 cases, with and without jury links, and tampered witnesses). Candidates were also cross-checked with the official bitcoin-tx 32.1 executable, without RPC. Consensus/mempool acceptance and on-chain balances still require execution against actual Bitcoin Core in local Docker.
