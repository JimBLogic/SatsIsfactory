# SatsIsfactory · Actors v3 (no-money laboratory)

## What changes

In v2, the coordinator generated and managed all synthetic keys in a single process. Now each arbitrator candidate, buyer and seller starts **its own Python process** and owns its own BIP340 Schnorr key. It exchanges only bounded JSON messages over stdin/stdout: availability, check-in, agreement, evidence statement and vote. The coordinator receives no private keys and has no arbitrary signing RPC. The protocol is verified end to end using `jury_v2.py`.

**These are not seven people or seven independent nodes.** All are local processes on the same machine, user account, software and logical test clock. The machine operator could inspect memory, change code or replace processes. PIDs are observed during the test, not remotely attested. There are no relays, Telegram, UTXOs, invoices, automatic penalties, real funds or network access.

## Testing on Windows

After downloading this repository and activating the Python 3.12 environment:

```powershell
py -3.12 -m venv .venv
.\.venv\Scripts\python.exe -m pip install --only-binary=:all: -r requirements-commerce.txt
.\.venv\Scripts\python.exe -m unittest discover -s tests -p test_actors_v3.py -v

.\.venv\Scripts\python.exe scripts/actors_v3.py --scenario seller --out actors-seller-01
.\.venv\Scripts\python.exe scripts/actors_v3.py --scenario buyer --out actors-buyer-01
.\.venv\Scripts\python.exe scripts/actors_v3.py --scenario partial --out actors-partial-01
.\.venv\Scripts\python.exe scripts/actors_v3.py --scenario dissent --out actors-dissent-01
.\.venv\Scripts\python.exe scripts/actors_v3.py --scenario no-show --out actors-no-show-01
.\.venv\Scripts\python.exe scripts/actors_v3.py --scenario vote-absence --out actors-absence-01
.\.venv\Scripts\python.exe scripts/actors_v3.py --scenario equivocation --out actors-equivocation-01
.\.venv\Scripts\python.exe scripts/actors_v3.py --scenario insufficient-ready --out actors-insufficient-01
.\.venv\Scripts\python.exe scripts/actors_v3.py --scenario seller --amount-sat 100000000 --out actors-large-01

.\.venv\Scripts\python.exe scripts/actors_v3.py --verify results/actors-seller-01/report.json
```

On Linux/macOS, replace `.venv\Scripts\python.exe` with `.venv/bin/python`.
If `--out` is omitted, no files are written; the result is printed only. Use new names to preserve evidence. Verification allows the signed report to be evaluated again without the original processes or private keys.

## Architecture

| Role | Process | Exported data |
|---|---|---|
| Coordinator | Main | Policy, public key, freeze, seed, panel and snapshot |
| Buyer | Subprocess | Public key, agreement signature and observed synthetic hashes |
| Seller | Subprocess | Public key, agreement signature and expected synthetic hashes |
| Candidates | 12 or 16 subprocesses | Public key, availability, check-in, votes if selected |
| Verifier | Can run later | Validates only the synthetic public transcript |

For 5/7: 14 actors + coordinator = 15 distinct processes observed. For 7/10: 18 actors + coordinator = 19. The test pool contains exactly the 7+5 / 10+6 invited candidates; it does not yet simulate global demand, thousands of candidates or actual hourly availability.

Selection takes place after the signed offers, with a local seed. Behaviour modes are assigned **before selection**. Each buyer/seller validates the panel again before signing their agreement; each honest juror validates the policy, roster, their own check-in, final panel, agreements and evidence snapshot before voting. The operator does not dictate an outcome through the juror API: it supplies the signed dossier.

The transport protocol rejects unknown messages, unexpected fields, raw signatures and key export. Requests have bounded size and timeouts; subprocesses are closed and reaped on completion. Typical environment credentials (for example API keys or an RPC password) are not passed to the actors, although the basic environment required to launch Python is retained. There is no actual security sandbox against malicious Python code.

## What honest actors decide

Two test digital deliverables: expected and observed hashes are signed by the seller and buyer respectively. Each juror applies the same simplified policy:

- Both hashes match: 100% to the seller.
- One matches: 70% to the seller, 30% to the buyer (the agreed split for this example, not a calculated economic valuation).
- Neither matches: 100% to the buyer.

This is an objective rule for this known fixture. **It does not establish that bytes arrived over a network, that physical goods are authentic or that a buyer's statement is truthful.** Signatures establish authorship and integrity, not truth. A real case would require acceptance criteria signed before funding, verifiable evidence, censorship protection and objective third-party arbitration.

## Scenarios and expected outcomes

| Scenario | Behaviour injected before selection | What to observe |
|---|---|---|
| seller | All honest; both hashes match | VERDICT seller_100 |
| buyer | All honest; neither hash matches | VERDICT buyer_100 |
| partial | All honest; one hash matches | VERDICT seller_70 |
| dissent | Half the pool deliberately votes against the objective rule | Any possible majority or no quorum; all valid reviews receive modelled payment |
| no-show | Two candidates actually terminate their processes before returning check-in | Reserves enable selection of 7 or 10; their absence is not penalised |
| vote-absence | Many selected candidates actually terminate before returning a vote | At most q-1 valid votes; NO_QUORUM_TIMEOUT |
| equivocation | Several eligible candidates sign two contradictory outcomes | At least one selected; proof is retained, vote excluded and that review unpaid; no automatic slash |
| insufficient-ready | More candidates terminate before returning check-in than there are reserves | NO_FUNDS; no case, votes or settlement evidence |

Process failures do not establish human negligence and are not grounds for confiscation. In the dissent variant, the actual jury outcome may differ from the objective criterion: that is evidence of the risk of a malicious majority, not a cryptographic signature failure.

Example fee: 10,000 sats per valid review (capped at the test amount when it is lower), including minority votes. Nothing is collected; amounts are modelled. The v2 Lightning reward tests remain separate.

## Technical evidence

15 actors v3 regression tests ran with real coincurve 21.0.0 and actual Python processes in Linux. They cover three outcomes, 5/7 and 7/10, pre/post-selection absence, dissent, equivocation, impossible linking of separate contracts, tampered signatures, a process acting out of phase, prohibited export commands, exclusion of environment secrets and process cleanup. The eight smaller scenarios also ran individually: the three honest outcomes yielded 7 votes and 70,000 modelled sats; withdrawal of two candidates was recovered using reserves; insufficient readiness prevented case creation; vote absence yielded no quorum; dissent and equivocation depended on random selection.

In that read-only review environment, the harness loaded the exact sources in memory and launched Python subprocesses using that same source. The integrator also verified file-path execution, report writing and rereading in Linux, with all 15 tests passing. Windows execution of this extension has not yet been certified. Docker and the 7-payment Lightning test were not repeated because this change adds only the synthetic actor layer.

## Next experiment

1. Separate clocks and communication channels with controlled delays and losses, verifiable receipts and no conflation of absence with guilt.
2. Keep the panel fixed after funding and bind each Nostr public key to an independent Bitcoin key **managed in that process**, actually verifying the UTXO script and permitted outcome.
3. Test Regtest settlement on the same signed contract and connect rewards to distinct Lightning nodes, or clearly state which parts are fixtures.
4. Incorporate verifiable randomness, bonds and Sybil resistance only when they can be verified.
