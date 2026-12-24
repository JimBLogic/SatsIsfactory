# SatsisQuorum: inconclusive ledger (offline)

Independent standard-library Rust accounting experiment, synthetic sats only. No crypto, node, network, identity or real payment request. Principal and bonds are neutral and stay locked in every modeled state. Even a quorum classifies a result, never spends principal. A separate policy/Regtest proof must establish valid recovery; do not conclude this crate proves it.

```sh
cargo +1.100.1 test --locked --offline
cargo +1.100.1 fmt --check
cargo +1.100.1 clippy --locked --offline --all-targets -- -D warnings
cargo +1.100.1 run --locked --offline --example summary
```

Fixture follows N01: 50M principal, 50k review budget, seven 7,142-sat wages with 6-sat residual. Separately hypothetical 70-sat routing allocation and 2,000-sat network allowance, plus illustrative 100k each bond. Reserve 52,070 from two equal 26,035 contributions. Four legitimate completed reviews without quorum: 28,568 rewards +40 route+2k network; refund 10,731 each. All seven review but split 4/3 => 49,994 wages, 70 routing +2k network; refund 3 each, no forced principal verdict. Missing review has no wages; honest minority receives wages. No-show penalties and operator fees are deliberately outside scope. Coordinator disappearance blocks new modeled review records and open-case closure. Previously earned hypothetical confirmations can be reconciled in a closed case. This does not model actual delivery, authenticated payment receipts, disaster recovery or persistence of the financial ledger. Review adjudication is caller-triggered abstract classification: no real deadline, evidence authentication or resolved appeal. Evidence sufficiency is a separately supplied fixture predicate; an inconclusive quorum or insufficient evidence yields referral. One case-local numeric seat ID is not a real case-bound invoice or replay protection; the independent handoff model is not integrated with this ledger. Unique review entitlement is synthetic per-member ID, duplicate same data is no-op, conflicting repeat is rejected. No external payment request or claim that an actual system accepts a payment idempotently.

Invariant: initial=frozen principal+frozen bonds+remaining reserve+confirmed wages+actual route/network spends+refunded reserve. Owed amounts are liabilities within reserve, not additional minted balances. Refund only after all known earned wages and network expenses reconciled. The first contribution receives proportional integer floor; remainder to second (explicit fixture assumption, must be jointly agreed in any future system). No default adverse decision on no-quorum. Test names provide machine-readable acceptance cases.

The 50,000-sat budget and 0.1% ratio describe this fixed fixture, not a general enforced commission policy. Fees in this ledger are illustrative **integer sats**, not measured LND milllisatoshi fees. [Roundtable and exact example](../../docs/satsisquorum-n02c-handoff.md).
