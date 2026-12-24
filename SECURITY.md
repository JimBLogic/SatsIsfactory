# Security policy

This project is an experimental **Regtest-only research lab**. It is not a
wallet, custodian, exchange, production escrow system, payment provider, or
audited financial application. Never connect it to mainnet, testnet, existing
wallets or public relays. User-operated test instances must use fictional
satoshis and evidence only.

Current boundaries: code validates cryptographic fixtures and real Bitcoin
Core/LND behavior in isolated Regtest. It does not establish independent
human jurors, authentic physical delivery, Sybil resistance, real-world
liquidity, or economic viability. Do not treat test results as assurances
that funds are secure. The new local SQLite/one-attempt journals reduce
accidental same-user replay, not distributed exactly-once execution. Never
delete a journal, lock, or volume to work around an uncertain payment.
The Rust beneficiary verifier proves a matching pair of key signatures
against a supplied trusted synthetic context; it is not authorization to pay.

Report security-relevant defects with a minimal local synthetic reproducer.
Prefer GitHub private vulnerability reporting if enabled or contact the
maintainer privately. Do not include real wallet seeds, keys, credentials,
payment preimages, addresses, confidential records, production data or
instructions targeting a third-party live system.

No real-funds bounty is promised. Follow the scope in CONTRIBUTING.md.
