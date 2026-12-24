# SatsIsquorum native Lightning scale prototype — implementation plan

**Status: NOT BUILT / NOT RUN.** The current host has 1.6 GiB free under `/tmp`, 2.6 GiB free on the workspace volume, ~5.5 GiB available memory and no swap. `bitcoind` and Docker are not on PATH and LDK/BDK dependencies are not cached under the experiment's Cargo home. Starting a clean Rust Lightning build or downloading a new Bitcoin Core stack risks exhausting shared workspace headroom while other experiments are active. No downloads, build, network peers, state changes or real funds were attempted. The API assessment below is based on upstream **LDK Node 0.7.0** documentation; this is a candidate release, not a verified security/dependency pin for our build.

## Architecture

One native Rust executable, one shared multithreaded Tokio runtime, and one isolated disposable Bitcoin Core Regtest chain. Each LDK instance has its own persistent node key entropy, unique storage directory, independent on-chain wallet, channel monitor, local listening port and peer list. Use upstream `Builder::set_runtime(Handle)` to share execution threads. Do NOT share channel or wallet state/entropy. Same process/runtime is not independent OS isolation, distinct humans or independent operators.

Before building nodes, positively assert the Core chain is `regtest`; bind RPC and peer sockets exclusively to loopback. Use private state directory with operator-only permissions, enforce no external network peers with an isolated network environment, and fail closed if loopback isolation cannot be verified. No remote chain or liquidity providers; avoid the default public Esplora chain source. Explicitly select `Network::Regtest`, `set_chain_source_bitcoind_rpc` using local RPC, `set_gossip_source_p2p`, `set_listening_addresses` with local endpoints only and `set_storage_dir_path` for each instance. Use `set_entropy_seed_path` or per-node default storage seed; never print entropy. `build` or `build_with_fs_store` is an explicit choice after measuring storage and confirming feature flags in the pinned release. No announced public channels. No general network or public identity automation.

## Stage 1: exactly two synthetic LDK nodes, one actual channel

1. Pin dependency graph and audit advisories, including Bitcoin Core binary provenance. Check build footprint on a separate environment with sufficient free disk; use bounded build jobs and disabled debug info.
2. Start a newly created private Core Regtest instance; validate chain and isolation. Create two LDK instances with disjoint storage directories, entropy and listening addresses. Start with shared multithread Tokio runtime. Assert different node IDs and on-chain addresses; capture only aggregate evidence and synthetic identifiers as allowed.
3. Fund A's fresh Regtest address from the private chain's mining wallet; wait for coinbase maturity and wallet synchronization. Fund sufficient reserve/fee buffer; never use real BTC or assume fixed routing/chain fee estimates.
4. Open A→B with `Node::open_channel`, bounded synthetic capacity and no public announcement. Confirm funding transaction against local Core's mined blocks; retain txid in private test log. Require matching channel identity and `ChannelReady`/`list_channels` state on both parties; merely opening returns a pending user-channel id and is not proof of confirmed/usable liquidity.
5. B creates a BOLT11 invoice for a fixed test amount, A pays it via BOLT11 APIs, and both event consumers verify terminal payment success/receipt, invoice hash correlation, and before/after balances. `event_handled` only after durable test log record. Test one return payment from B after A→B establishes direction-specific liquidity. Distinguish routing fees, commitment/channel reserve and Bitcoin on-chain fees. Do not retry an uncertain payment blindly.
6. Stop both nodes gracefully, reconnect using original storage and keys; verify node identities, channel state, completed payment ledger and a second fresh invoice. No restart replay of previously settled invoice; compare payment IDs and ledger. Close cooperatively only after all tests and verify confirmed closing tx. A test failure retains isolated logs/stops; do not jump to larger scale.

## Scaling gates (N is TOTAL LDK nodes including router)

| N | Minimal star channels | Gate |
|---:|---:|---|
| 2 | 1 | Separate wallets + one direct actual channel, both-direction BOLT11, restart/close verified. |
| 10 | 9 | One local router + nine spokes; verify distinct per-spoke balances and direction-specific liquidity. Prove an actual routed payer→router→recipient transfer; private route discovery may require additional explicit local route hints. If unsupported, stop and report rather than claim success. |
| 30 | 29 | Batched opens with bounded concurrency, payment and restart, receiver diversity and resource/timing telemetry. |
| 100 | 99 | Proceed only after prior measured headroom; one payment per distinct recipient, monotonic ledger checks, router outage test, no false success. |
| 500 | 499 | Optional larger dedicated machine; enforce benchmark resource ceiling. No linear extrapolation presented as actual test. |

For 500 participants **plus** a distinct router, N=501 and channels=500. A full mesh is unnecessary (N*(N-1)/2 links) for this benchmark. Star has single-router common-mode failure; independent redundant routers must be a separate benchmark with higher channel and liquidity requirements. Synthetic channel capacity is not spendable in every direction; record local/remote outbound and inbound availability individually. Private unannounced channels and route hints need actual prototype proof; don't infer multi-hop success from a direct two-node channel.

For each gate record peak RSS/available memory, thread and file-descriptor counts, per-instance storage, chain RPC request rate, funding transaction count/vbytes/fee, confirmed usable channels, completed payment count/fee distribution, elapsed time, stop reason, and environmental limits. Use bounded task and payment concurrency, fresh case/unique invoices, immutable stage IDs, separate seed-backed local state and measured readiness. A shared chain and runtime make this a protocol-load benchmark, not distributed resilience proof. Delete no user state; retain candidate on failure.

## Official sources

- LDK Node [Builder 0.7.0](https://docs.rs/ldk-node/0.7.0/ldk_node/struct.Builder.html): runtime, storage, chain source, seed and socket methods; confirms defaults need overriding for offline Regtest.
- LDK Node [Node 0.7.0](https://docs.rs/ldk-node/0.7.0/ldk_node/struct.Node.html): start/stop, open_channel, wallet, list_channels/list_payments, async event handling. The implementation documents multithreaded outer runtimes and acknowledgment semantics.
- LDK Node [BOLT11 0.7.0](https://docs.rs/ldk-node/0.7.0/ldk_node/payment/struct.Bolt11Payment.html): `receive` creates an invoice in millisatoshis, `send` returns a payment ID; support for manual hold claim/fail is distinct and would be a later experiment.
- Upstream [LDK Node repository README](https://github.com/lightningdevkit/ldk-node): Rust API examples, explicit storage and chain source choices, upstream test requirements. [Upstream changelog](https://docs.rs/crate/ldk-node/0.7.0/source/CHANGELOG.md) distinguishes `open_channel` and `open_announced_channel`.

No existing result proves LDK Node performance at 500 nodes or independent real users. The Windows/LND Regtest results previously obtained are a separate implementation and cannot be relabeled as this LDK test.
