# Independent juror-node transport experiment

**Research only. Never use real funds.** Opt-in exercise, independent from the
existing Phase 3 escrow and reward runner. The existing `compose.yaml`,
five-container laboratory, channel balances, and results are unaffected.

![Seven separate Lightning receivers, each credited 10,000 test sats](../assets/diagrams/experiment-transport.svg)

[Detailed network topology](../assets/diagrams/phase4-transport.svg).

## Demonstration target

Seven distinct synthetic recipient LND identities, not seven invoices on one
seller node. A buyer-funded channel to one router, then one router-funded
channel to each of seven recipients. Bitcoin Core validates channel funding on
a new local Regtest chain, LND verifies BOLT11 invoice destination, payment
hash, settled inbound invoice and successful outgoing two-hop route. Each
recipient must gain exactly 10,000 test sats. The payer's total balance
decrease must reconcile with the seven payments and exact msat fees (allowing
one sat of integer channel-balance rounding).

- One Bitcoin Core 32.1 container and nine LND v0.21.8-beta containers.
- One Compose-scoped internal bridge, no published ports, external peers,
  privileged containers, shared volumes or host bind mounts.
- Fixed wallet funding cap: 860,000 test sats. Eight channels with total
  capacity 550,000 test sats. Seven payments total 70,000 test sats. Each
  routing fee capped at 100 test sats.
- A separate, durable one-attempt journal plus an atomic per-OS-user marker
  for the fixed Compose project; copying or extracting the repository again
  does not create another attempt. No automatic retries or ledger reset.
  If payment RPC fails after submission, query the original hash exactly once
  for sender/receiver evidence and stop if not proven. It never submits a
  second payment for that hash or silently replaces a failed recipient.
- Reports explicitly say `STANDALONE_LND_TRANSPORT_ONLY_NOT_LINKED_TO_ESCROW_OR_NOSTR`.
  No signed Nostr-key-to-LND-node assignment or link to a previous escrow,
  and no economic compensation, bond, or human-independent jury assurance is
  implied. The later [original Phase 5 experiments](visual-walkthrough-legacy.md) test the
  actual signed jury-to-escrow-to-invoice link separately.

## Running on Windows 11

Python 3.12 and Docker Desktop (local daemon) are sufficient. This separate
test uses the existing standard-library Python RPC glue while Rust migration
continues. Rust phase 3's existing commands remain unchanged.

### Keep one working checkout on Windows

If you previously used ZIP downloads, the public repository can instead be cloned once (Git for Windows installed). This does not require authenticating to clone, does not overwrite your old folders, and does not migrate or delete any previous result:

```cmd
cd /d "%USERPROFILE%\Desktop"
git clone https://github.com/JimBLogic/SatsIsfactory.git SatsIsfactory-git
cd /d "%USERPROFILE%\Desktop\SatsIsfactory-git"
```

For subsequent updates, enter that same checkout and use `git pull --ff-only`. If there are conflicting local edits or history, stop rather than force the update. Keep old results and any shared local replay guard intact. Docker volumes are scoped to their named Compose projects, not the new folder.

For the first Phase 4 Windows transport reproduction, use the *separate* independent-juror experiment below. It does not depend on remaining liquidity in the existing Phase 3 buyer/router channels. Do not retry an earlier funded payout or reset old volumes to create balance. If the original five-container lab is idle, it can be stopped in Docker Desktop without deleting it to conserve RAM before starting the ten-container experiment.

From the repository folder in CMD:

```cmd
Run-SatsIsfactory-Independent-Jurors.cmd
```

This prints the fixed plan offline and makes no Docker calls. To execute the
new, disposable network, explicitly ask for synthetic Regtest:

```cmd
Run-SatsIsfactory-Independent-Jurors.cmd --regtest --yes-regtest
```

Docker must be running. Pulling the already-pinned public test images may
take time. The network has ten containers: allow sufficient local CPU/RAM.
The runner creates a new named project `satsisfactory-jurors-regtest`, not
`cypherlab-regtest`. It requires a fresh chain and empty node wallets and
refuses previous state instead of resetting it.

Inspect the result without touching Docker or the ledger:

```cmd
Run-SatsIsfactory-Independent-Jurors.cmd --status
```

Report: `results/independent-jurors-ledger/report.json`. Before any Docker
mutation, the runner atomically creates the per-user marker
`~/.satsisfactory/independent-jurors-v1` after its successful read-only Docker
preflight. The marker is distinct from the original Phase 3 reward ledger,
never removed automatically, and retained if checkout-local journal creation
fails. Links/junctions for the journal directories or shared marker are
refused. The marker path is not copied into reports; a second checkout shows
`SHARED_ATTEMPT_RESERVED_NO_LOCAL_REPORT` and cannot mutate this fixed project.
It is a local same-account run guard, not a cross-user/distributed lock or a
power-loss durability guarantee. The offline plan and `--status` make no
state writes. The report records the
stage before every wallet funding batch, channel open, route and payment;
the distinct public node keys; verified funding transaction outpoints and
confirmations; original payment hashes; sender and receiver evidence;
before/after balances. It does not record BOLT11 payment requests, private
keys or credentials in its results.

After inspecting the report, stop only this opt-in experiment (from the repo
root, local Docker context):

```cmd
docker compose -p satsisfactory-jurors-regtest -f compose.jurors.yaml stop
```

Never use `down -v` or remove the journal to work around an uncertain payment.
If anything fails, preserve the journal and volumes and inspect them first.
Even a successful payment run cannot be silently repeated, including from
another ZIP copy. A deliberately new experiment must use a new reviewed
project/name, distinct volumes and a separately scoped marker rather than
removing the existing reservation.

## Evidence and limits

- Offline plan, configuration controls and mocked adversarial tests are
  separately reported; they do not prove an actual network payment.
- Docker Compose v2.39.4 (official release SHA256 matched release checksum)
  parsed the candidate and the strict model check passed. The Compose parser
  requires normalizing the single known escaped literal dollar in Bitcoin RPC
  auth when checking actual container commands.
- **Actual native Linux Regtest proof (24 December 2026): PASS.** Official
  Core 32.1 and nine LND v0.21.8-beta loopback processes were launched in
  fresh disposable directories. Release archives matched their published
  SHA256 checksums. The native adapter used LND's Bitcoin RPC polling rather
  than Docker ZMQ; Bitcoin had no external peers. All 9 node keys and 8
  confirmed funding outpoints were distinct (at least 10 confirmations),
  with 550,000 sats total channel capacity and 860,000 test sats in wallet
  funding. Seven unique receiver nodes and seven unique payment hashes
  recorded successfully settled invoices totaling 70,000 sats, with 1,010
  msat per route (7,070 msat aggregate, 7 truncated individually reported
  fee sats). Payer balance decreased 70,008 sats after integer channel-balance
  rounding; the seven receiver balances increased exactly 70,000. The final
  verifier independently reconciled saved before/after channels, roster and
  all payment receipts. The first startup probe stopped before funding due to
  a native CLI profile option; the fresh run had no retry of a payment.
- **Actual Docker/Windows execution: PASS on 25 December 2026.** Seven distinct receiver nodes and eight funded channels; 70,000 test sats delivered and 7,070 msat routing. Final status and stopped containers verified. [Cross-platform report](windows-verification-2026-12-25.md). Native transport evidence remains separate.
- Nine separate laboratory processes are not nine independent human
  operators. All control remains with the lab owner. Identity binding,
  confirmed escrow integration, adversarial recipient behaviour and
  independent operator protocols were outside this Phase 4 experiment.
  [Phase 5](phase5-ladder.md) subsequently tested synthetic identity binding
  and escrow integration; independent operators and other real-world
  adversarial behaviour remain unproven.
