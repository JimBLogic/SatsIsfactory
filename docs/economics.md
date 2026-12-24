# CypherLab — economic map and reproducible experiments

**100% synthetic and offline mode.** The simulator quantifies assumptions; it does not execute transactions or verify that people tell the truth. The full architecture, hold payments, signatures, slashing, Nostr and real selection remain untested. It does not connect to Bitcoin or Lightning, use accounts or require library installation.

## Mind map

```mermaid
flowchart TD
    G["BTC + Lightning: when does honesty pay?"]
    G --> R["Proposed layers"]
    R --> BTC["BTC Regtest · principal escrow · durable bonds"]
    R --> LN["Lightning · prefunded liquidity · fees · short hold invoices"]
    R --> N["Nostr · signed events · reputation · PoW"]
    G --> M["Offline matrix"]
    M --> V["1k–1M sats · 8 amounts"]
    M --> Q["1 arbitrator control · 3/5/7/10 · quorums 2/4/5/7"]
    M --> I["Bond · fee · detection · effort · availability · capital"]
    G --> T["Threats"]
    T --> F["Buyer/seller fraud"]
    T --> S["Sybil · collusion · bribery"]
    T --> P["Fabricated disputes · voting without investigation"]
    G --> O["Expected outcomes"]
    O --> O1["Seller 100%"]
    O --> O2["Buyer 100%"]
    O --> O3["Partial 70/30"]
    O --> O4["No quorum · appeal/agreed exit"]
    G --> E["Evidence"]
    E --> K["Attacker profit · loss · effort · fees · liquidity · errors"]
    E --> PR["Later: TXID · signature · balances · LN payment · rejection"]
```

## Run from the repository folder (Windows)

```powershell
py -3 scripts/economics.py --out results/economics-01
py -3 -m unittest discover -s tests -v
```

Linux: replace `py -3` with `python3`. The specified folder may already exist, but the script refuses to overwrite a report from the same set. Choose a different path for repeat runs. Tables are UTF-8 CSV files and can be opened in Excel using comma-separated import. No credentials or market exchange rate are required.

| CSV | What it calculates | What it does NOT demonstrate |
|---|---|---|
| fraud | Incremental EV, expected gross counterparty loss (without bond restitution) and minimum deterrent bond | Actual detection probability |
| jury | Independent capture and blocking vs extreme common correlation, certificate intersection | Implemented BFT or truthful verdict |
| selection | Capital-weighted lottery with replacement vs unique seats vs hypothetical approved pool | One vote per human; the approved-pool improvement is introduced as an assumption |
| fees | Relative fee cost and juror income per effort | Actual prices or quality |
| collusion | Hypothetical cost of obtaining additional signatures | Actual bribe prices or that a signature can be purchased |
| fee_farming | Self-recovery of fees, external sponsorship, cost of creating a fabricated case | Actual fraud, verifiable claims or duels |
| liquidity | Simple opportunity cost in sat/days for principal and bonds | Outbound liquidity, HTLC, actual fees |
| evidence | Independent binary vote vs everyone sharing a signal, hypothetical accuracy | Collusion, three options with calibrated probabilities or real evidence |
| outcomes | Principal splits and accounting conservation (including pending funds due to no quorum) | Signed transactions or actual distribution |

Bonds and fees are variables, not production recommendations. Locked collateral is not spent money; its economic opportunity cost is different. We do not count a legitimate transfer as a principal loss. The buyer/seller rows use the same assumed illicit gain to compare sensitivity; differences in costs, goods delivery, real fees, false positives and non-extreme correlation require later calibration.

## Example and success criterion

Under two mutually exclusive outcomes, with G=100,000 sats of incremental illicit gain if not penalized, D=5,000 bond, C=500 incremental cost and p=joint probability of detection and enforcement:

    EV = (1-p)*G - p*D - C

| p | EV |
|--:|--:|
| 50% | +47,000 sats |
| 80% | +15,500 sats |
| 95% | −250 sats |

At p=80%, 24,375 sats give EV=0; 24,376 are needed for strictly negative EV. This assumption does not hold if the attacker retains the proceeds even when penalized. The script calculates using exact fractions and exports readable decimals. If p=0, no bond deters the behavior unless cost already exceeds the gain. Do not use these numbers for real deposits.

A model without external subsidy leaves no profit from fabricating a purely self-funded dispute and paying all its fees, unless there is external income or other unmodeled effects. This is an accounting result, not immunity against fraud targeting third parties. Paying solely for votes can incentivize minimal work even when a bond is required. Pseudonymous identity does not demonstrate independence. Decisions require defined evidence, criteria and appeal mechanisms.

## What was verified

On Linux with Python 3.12.16: full offline execution, compilation and 18 unit tests (10 economic, 8 original runner). All nine CSV files are generated locally. The baseline summary is in [economics-baseline.json](economics-baseline.json); repeating with the same parameters returns the same rows. Cases with honest entities, objective evidence and integer splits are fixtures, not market data. The model neither sends votes nor controls nodes.

## Next phase (Regtest, not mainnet)

1. Verify the isolated environment with `scripts/lab.py up/setup/status/pay` and check TXID, actual lab route and balances.
2. Test 2-of-3 escrow as a reference; create and execute PSBTs with independent test keys and compare with 2/3, 4/5, 5/7, 7/10 juries.
3. Test prefunded LN and short hold invoices. Record cancellation, settlement and expiry. Do not use LN balances as a guarantee of automatic confiscation.
4. Bind the agreed verdict to destinations/amounts and deadlines; evaluate incompatible signature attempts and appeal before settlement. Do not confuse signing a claim with truth or impose false automatic penalties.
5. Compare economic results with synthetic fraud evidence, actual Regtest execution cost and, later, external cost assumptions. For longitudinal comparison, preserve network state; for comparative experiments, use fresh isolated networks.

## External research (references, not executed dependencies)

- [Outsourcing Adjudication to Strategic Jurors](https://ijcai.org/proceedings/2023/283), simulations with effort and compensation; their assumptions exclude direct coordination among jurors.
- [Kleros juror selection research](https://blog.kleros.io/research-topics-in-kleros-juror-selection-blockchain-identity-soulbound-tokens-and-models-of-attack-resistance/): selection with/without replacement and concentration; do not copy its token.
- [Kleros x402 PoC](https://github.com/kleros/kleros-x402) documents two testnet disputes decided by a single AI juror occupying three seats. This is a motivating example, not evidence of mainnet fraud.
- [Mostro bond](https://mostro.network/protocol/pay_bond_invoice.html) and [RoboSats bond](https://learn.robosats.org/docs/bonds/): bonds using hold invoices, not universal native slashing.
- [Arbitration and threat design](arbitration-research.md).
