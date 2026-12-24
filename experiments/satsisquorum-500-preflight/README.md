# Fixed 500-participant actual-channel research target (not run)

Acceptance: 500 **distinct participant** Lightning node identities plus a router,
one private Regtest chain, 500 simultaneously active channel funding outpoints,
distinct verified endpoint keys and separate persisted channel state. A batch of
500 invoices or 500 channels between only a handful of identities is not this
target. Shared process memory is possible if independent participant keys and
protocol state remain demonstrable; shared process ownership is not a claim of
independent operator security.

## Resource gate and evidence

Run `rustc --edition 2024 -D warnings -O preflight.rs -o preflight` and then `./preflight` on Linux. Run its five offline unit tests with `rustc --edition 2024 -D warnings --test preflight.rs -o preflight-tests && ./preflight-tests`. It is read-only, std-only, and launches no lab processes. It reads Linux host counters and runs only the local standard `df` utility. It must reside on the intended lab filesystem.
On this host the actual exit was 2: projected incremental memory and disk
requirements failed. The gate uses the 30-actor actual run's approximately
111 MiB mean steady actor RSS and approximately 323 MiB individual startup peak.
It rounds to 128 MiB steady / 384 MiB startup, allows four overlapping starts,
adds assumed 4 GiB router and 2 GiB Core, keeps 30% host memory available, and
requires 10 GiB disk free. These are conservative **planning assumptions**,
not measurements of a 500-actor topology. The resulting incremental requirement
is 69.5 GiB. A 128 GiB machine can potentially accommodate it; a 32 GiB machine
cannot meet the same gate. Even on a larger machine, measure limits and do not
assume the router, graph, Core RPC throughput or disk growth scales linearly.

The present host has only 9.73 GiB total memory and about 1.56 GiB free disk in
the configured directory. It also fails the already tested 30-actor lab's
existing >2 GiB fresh-attempt disk preflight. Existing historical state
must not be deleted to obtain room on this host. There are zero new active
channels or participants from this preflight.

## Better Rust alternative

The official [LDK architecture](https://lightningdevkit.org/introduction/architecture)
describes an embedded Lightning implementation rather than a daemon.
[LDK Node](https://github.com/lightningdevkit/ldk-node/blob/main/README.md)
provides the Node abstraction; its [release history](https://github.com/lightningdevkit/ldk-node/releases)
describes runtime sharing. Lightspark describes hosting multiple instances in
one process with a shared Bitcoin observer in its [LDK engineering writeup](https://lightningdevkit.org/blog/how-we-built-our-sparknodes-using-ldk).

A new LDK experiment should first measure 2, 10, 30 and 100 node instances with
separate seeds and stores, unique verified keys, real local funding outputs,
and recorded per-node memory, CPU/time, persistence and connectivity before
attempting 500. Use protocol-level evidence from all instances, not synthetic
wallet balances. Include one cross-implementation Core/LND reference where
possible. Any shared process/observer is a modeled operational dependence,
not decentralization. Keep all endpoints private and use no real funds.
No LDK implementation has been integrated or tested here.
