#!/usr/bin/env python3
"""Separate, disposable Regtest-only Lightning reward topology experiment.

The standalone CLI is not a continuation of an already paid escrow. It uses
nine synthetic LND processes and its own Bitcoin chain, volumes and one-attempt
journal. The linked runner may select a separate fixed ten-recipient profile.
"""
from __future__ import annotations

import argparse
import json
import os
import re
import sys
import subprocess
import threading
from contextlib import contextmanager
from pathlib import Path

try:
    from . import lab, rewards_v2 as rewards
except ImportError:
    import lab
    import rewards_v2 as rewards

ROOT = Path(__file__).resolve().parents[1]
PROJECT = "satsisfactory-jurors-regtest"
COMPOSE_FILE = ROOT / "compose.jurors.yaml"
COMPOSE = ["docker", "compose", "-p", PROJECT, "-f", str(COMPOSE_FILE)]
JURORS = tuple(f"juror{i:02d}" for i in range(1, 8))
NODES = ("buyer", "router", *JURORS)
IMAGES = {"bitcoin": "bitcoin/bitcoin:32.1", **{n: "lightninglabs/lnd:v0.21.8-beta" for n in NODES}}
PAIRS = (("buyer", "router"), *(("router", j) for j in JURORS))
AMOUNT = 10_000
FEE_LIMIT = 100
CHANNELS = {p: (200_000 if p[0] == "buyer" else 50_000) for p in PAIRS}
TOTAL_FUNDING_SAT = 860_000
WALLET_FUNDING = (("buyer", "0.003", 1), ("router", "0.0008", 7))
_TOPOLOGY_SCOPE_LOCK = threading.Lock()
WALLET = "satsisfactory-jurors-miner"
PUBKEY = re.compile(r"0[23][a-f0-9]{64}")
TXID = re.compile(r"[a-f0-9]{64}")
RPC_AUTH = "-rpcauth=cypherlab:cypherlab20261222$a2411fbdefefa68fc9ca8fd7d753e1560345f92d1eb5ae99e700ae7a1dd5ef1f"
RPC_AUTH_ESCAPED = RPC_AUTH.replace("$", "$$")


class JurorLabError(RuntimeError):
    pass


def require(condition, reason):
    if not condition:
        raise JurorLabError(reason)


@contextmanager
def topology_scope(jury_size, amount_sat):
    """Select a fixed, bounded test topology without accepting arbitrary budgets.

    This is internal to the linked runner. Its caller owns the separately
    guarded project, Compose invocation, wallet, and attempt journal; it must
    use COMPOSE_FILE within the scope. It must not be used concurrently.
    No daemon call or funding is performed here. The standalone CLI remains
    the original seven-recipient 10,000-sat experiment.
    """
    global JURORS, NODES, IMAGES, PAIRS, AMOUNT, CHANNELS, TOTAL_FUNDING_SAT
    global WALLET_FUNDING, COMPOSE_FILE
    require(type(jury_size) is int and type(amount_sat) is int
            and (jury_size, amount_sat) in ((7, 10_000), (7, 7_142), (10, 10_000)),
            "Unsupported fixed Regtest reward topology")
    require(_TOPOLOGY_SCOPE_LOCK.acquire(blocking=False), "Nested or concurrent topology scope refused")
    old = (JURORS, NODES, IMAGES, PAIRS, AMOUNT, CHANNELS,
           TOTAL_FUNDING_SAT, WALLET_FUNDING, COMPOSE_FILE)
    try:
        JURORS = tuple(f"juror{i:02d}" for i in range(1, jury_size + 1))
        NODES = ("buyer", "router", *JURORS)
        IMAGES = {"bitcoin": "bitcoin/bitcoin:32.1",
                  **{n: "lightninglabs/lnd:v0.21.8-beta" for n in NODES}}
        PAIRS = (("buyer", "router"), *(("router", j) for j in JURORS))
        AMOUNT = amount_sat
        CHANNELS = {p: (200_000 if p[0] == "buyer" else 50_000) for p in PAIRS}
        # One buyer UTXO and one router UTXO for every dedicated channel.
        WALLET_FUNDING = (("buyer", "0.003", 1), ("router", "0.0008", jury_size))
        TOTAL_FUNDING_SAT = 300_000 + 80_000 * jury_size
        COMPOSE_FILE = ROOT / ("compose.jurors-10.yaml" if jury_size == 10 else "compose.jurors.yaml")
        yield
    finally:
        (JURORS, NODES, IMAGES, PAIRS, AMOUNT, CHANNELS,
         TOTAL_FUNDING_SAT, WALLET_FUNDING, COMPOSE_FILE) = old
        _TOPOLOGY_SCOPE_LOCK.release()


def dc(*args, timeout=90):
    return lab.run([*COMPOSE, *map(str, args)], timeout=timeout)


def btc(*args):
    return dc("exec", "-T", "bitcoin", *lab.RPC_ARGS, *args)


def bj(*args):
    return lab.data(btc(*args))


def ln(node, *args):
    require(node in NODES, "Unexpected local node")
    return dc("exec", "-T", node, "lncli", "--network=regtest", *args)


def lj(node, *args):
    return lab.data(ln(node, *args))


def verify_config(config):
    require(config.get("name") == PROJECT, "Wrong Compose project")
    require(set(config["services"]) == set(IMAGES), "Unexpected services")
    nets = config.get("networks", {})
    require(set(nets) == {"labnet"} and nets["labnet"].get("internal") is True
            and nets["labnet"].get("name") == PROJECT + "_labnet"
            and nets["labnet"].get("driver") == "bridge" and not nets["labnet"].get("external")
            and not nets["labnet"].get("driver_opts"),
            "Network must be project-scoped and internal")
    volumes = config.get("volumes", {})
    require(set(volumes) == {n + "-data" for n in IMAGES}, "Unexpected volumes")
    for n, svc in config["services"].items():
        require(svc.get("image") == IMAGES[n], "Unexpected image")
        require(not any(svc.get(k) for k in ("ports", "privileged", "network_mode", "devices", "build",
                                             "cap_add", "extra_hosts", "external_links", "container_name",
                                             "pid", "ipc", "userns_mode", "volumes_from", "links",
                                             "dns", "secrets", "configs", "sysctls")),
                "Host/public access is refused")
        require(set(svc.get("networks", {})) == {"labnet"}, "Unexpected node network")
        require(not svc.get("entrypoint") and not svc.get("env_file")
                and not svc.get("environment"), "Unexpected runtime override")
        mounts = svc.get("volumes", [])
        target = "/home/bitcoin/.bitcoin" if n == "bitcoin" else "/root/.lnd"
        require(len(mounts) == 1 and isinstance(mounts[0], dict)
                and mounts[0].get("type") == "volume"
                and mounts[0].get("source") == n + "-data"
                and mounts[0].get("target") == target
                and volumes[n + "-data"].get("name") == PROJECT + "_" + n + "-data"
                and not volumes[n + "-data"].get("external")
                and volumes[n + "-data"].get("driver","local") == "local"
                and not volumes[n + "-data"].get("driver_opts"), "Unexpected or shared data volume")
        args = svc.get("command", [])
        require(isinstance(args, list) and all(isinstance(a, str) for a in args), "Expected argument list")
        if n == "bitcoin":
            expected = {"bitcoind", "-regtest", "-server=1", "-listen=0", "-connect=0", "-dnsseed=0",
                        "-discover=0", "-rpcbind=0.0.0.0:18443", "-rpcallowip=0.0.0.0/0",
                        "-fallbackfee=0.0002", "-txindex=1", "-zmqpubrawblock=tcp://0.0.0.0:28332",
                        "-zmqpubrawtx=tcp://0.0.0.0:28333"}
            normal = [a for a in args if not a.startswith("-rpcauth=")]
            auth = [a for a in args if a.startswith("-rpcauth=")]
            require(set(normal) == expected and len(normal) == len(expected) and len(auth) == 1
                    and auth[0] in (RPC_AUTH, RPC_AUTH_ESCAPED),
                    "Unexpected Bitcoin flags")
        else:
            expected = {"--bitcoin.active", "--bitcoin.regtest", "--bitcoin.node=bitcoind",
                        "--bitcoind.rpchost=bitcoin:18443", "--bitcoind.rpcuser=cypherlab",
                        "--bitcoind.rpcpass=regtest-only-not-a-real-secret",
                        "--bitcoind.zmqpubrawblock=tcp://bitcoin:28332", "--bitcoind.zmqpubrawtx=tcp://bitcoin:28333",
                        "--listen=0.0.0.0:9735", "--rpclisten=127.0.0.1:10009",
                        "--restlisten=127.0.0.1:8080", "--nobootstrap", "--noseedbackup", "--debuglevel=info"}
            require(set(args) == expected and len(args) == len(expected), "Unexpected LND flags")
            require(svc.get("hostname") == n, "Unexpected local hostname")


def preflight():
    lab.guard_local_docker()
    dc("version")
    config = lab.data(dc("config", "--format", "json"))
    verify_config(config)
    return config


def runtime_command(args):
    # Compose config JSON re-escapes literal dollars for round-trip YAML/JSON;
    # the actual daemon must receive the single-dollar Bitcoin rpcauth value.
    return [RPC_AUTH if a == RPC_AUTH_ESCAPED else a for a in args]


def verify_runtime(config):
    ids = lab.run(["docker", "network", "ls", "--filter", f"label=com.docker.compose.project={PROJECT}",
                   "--filter", "label=com.docker.compose.network=labnet", "--format", "{{.ID}}"]).splitlines()
    require(len(ids) == 1, "Expected exactly one isolated runtime network")
    net = lab.data(lab.run(["docker", "network", "inspect", ids[0]]))[0]
    require(net.get("Internal") is True and net.get("Name") == PROJECT + "_labnet"
            and net.get("Driver") == "bridge", "Runtime network mismatch")
    ids = dc("ps", "-q").splitlines()
    require(len(ids) == len(IMAGES) and len(set(ids)) == len(IMAGES), "Wrong running container count")
    rows = lab.data(lab.run(["docker", "inspect", *ids]))
    seen = set()
    for c in rows:
        cfg, host = c["Config"], c["HostConfig"]
        labels = cfg.get("Labels") or {}
        n = labels.get("com.docker.compose.service")
        require(n in IMAGES and n not in seen and labels.get("com.docker.compose.project") == PROJECT,
                "Unexpected runtime service")
        seen.add(n)
        require(cfg.get("Image") == IMAGES[n] and cfg.get("Cmd") == runtime_command(config["services"][n]["command"]),
                "Runtime command/image mismatch")
        require(not any(host.get(k) for k in ("Privileged", "PublishAllPorts", "PortBindings", "CapAdd", "Devices")),
                "Runtime host access refused")
        require(set(c["NetworkSettings"]["Networks"]) == {net["Name"]}, "Additional network refused")
        mounts = c.get("Mounts", [])
        target = "/home/bitcoin/.bitcoin" if n == "bitcoin" else "/root/.lnd"
        require(len(mounts) == 1 and mounts[0].get("Type") == "volume"
                and mounts[0].get("Name") == PROJECT + "_" + n + "-data"
                and mounts[0].get("Destination") == target, "Unexpected runtime mount")
    require(seen == set(IMAGES) and set(net.get("Containers", {})) == {c["Id"] for c in rows},
            "Unexpected attached container")
    volume_names = {PROJECT + "_" + n + "-data" for n in IMAGES}
    volumes = lab.data(lab.run(["docker", "volume", "inspect", *sorted(volume_names)]))
    require({v.get("Name") for v in volumes} == volume_names and len(volumes) == len(volume_names),
            "Unexpected runtime volume roster")
    for vol in volumes:
        require(vol.get("Driver") == "local" and not vol.get("Options")
                and (vol.get("Labels") or {}).get("com.docker.compose.project") == PROJECT,
                "Runtime volume is not plain project-scoped local storage")
    return net


def peer_endpoint(node):
    require(node in NODES, "Unexpected local peer")
    return f"{node}:9735"


def chain():
    info = bj("getblockchaininfo")
    require(info.get("chain") == "regtest", "Non-Regtest Bitcoin refused")
    return info


def node_info(n):
    info = lj(n, "getinfo")
    chains = info.get("chains", [])
    require(len(chains) == 1 and chains[0].get("network") == "regtest", "Non-Regtest LND refused")
    require(isinstance(info.get("identity_pubkey"), str) and PUBKEY.fullmatch(info["identity_pubkey"]),
            "Unexpected LND identity")
    return info


def keys_from_infos(infos):
    require(set(infos) == set(NODES), "Node roster mismatch")
    keys = {n: infos[n]["identity_pubkey"] for n in NODES}
    require(all(isinstance(k, str) and PUBKEY.fullmatch(k) for k in keys.values())
            and len(set(keys.values())) == len(NODES), "Require distinct local LND identities")
    return keys


def channels(n):
    return lj(n, "listchannels").get("channels", [])


def channel_map(keys, rows):
    """Match exactly the allowed graph, reject extra/duplicate/inactive links."""
    require(set(rows) == set(NODES), "Wrong channel roster")
    result = {}
    for n, entries in rows.items():
        neighbors = {keys[b if a == n else a] for a, b in PAIRS if n in (a, b)}
        require(len(entries) == len(neighbors)
                and {c["remote_pubkey"] for c in entries} == neighbors,
                "Unexpected, missing or duplicate channel")
        for c in entries:
            require(c.get("active") is True and c.get("pending_htlcs") == []
                    and rewards.rpc_uint(c.get("unsettled_balance"), "unsettled") == 0,
                    "Inactive or unsettled channel")
    for a, b in PAIRS:
        forward = next(c for c in rows[a] if c["remote_pubkey"] == keys[b])
        reverse = next(c for c in rows[b] if c["remote_pubkey"] == keys[a])
        require(forward["channel_point"] == reverse["channel_point"], "Funding point differs between peers")
        require(rewards.rpc_uint(forward["capacity"], "capacity") == CHANNELS[(a,b)]
                and rewards.rpc_uint(reverse["capacity"], "capacity") == CHANNELS[(a,b)],
                "Unexpected channel capacity")
        local = rewards.rpc_uint(forward["local_balance"], "local balance")
        remote = rewards.rpc_uint(forward["remote_balance"], "remote balance")
        require(local == rewards.rpc_uint(reverse["remote_balance"], "peer remote balance")
                and remote == rewards.rpc_uint(reverse["local_balance"], "peer local balance")
                and local + remote <= CHANNELS[(a,b)], "Reciprocal channel balances differ")
        result[(a,b)] = (forward, reverse)
    require(len({c[0]["channel_point"] for c in result.values()}) == len(PAIRS), "Duplicate funding point")
    return result


def snapshot():
    return {n: channels(n) for n in NODES}


def liquidity(mapping):
    for (a,b), (outgoing, _) in mapping.items():
        needed = (len(JURORS) if a == "buyer" else 1) * (AMOUNT + FEE_LIMIT)
        balance = rewards.rpc_uint(outgoing.get("local_balance"), "local balance")
        reserve = rewards.rpc_uint(outgoing.get("local_chan_reserve_sat"), "local reserve")
        require(balance - reserve >= needed, "Insufficient preflight liquidity; never pay partial plan")


def plan():
    return {
        "schema": "satsisfactory-independent-jurors-v1",
        "synthetic_only": True, "production_ready": False,
        "binding": "STANDALONE_LND_TRANSPORT_ONLY_NOT_LINKED_TO_ESCROW_OR_NOSTR",
        "network": "regtest", "project": PROJECT, "nodes": list(NODES),
        "recipients": [{"node": j, "amount_sat": AMOUNT} for j in JURORS],
        "total_payment_sat": AMOUNT * len(JURORS), "total_funding_sat": TOTAL_FUNDING_SAT,
        "max_fee_per_payment_sat": FEE_LIMIT,
        "channels": [{"from": a, "to": b, "capacity_sat": CHANNELS[(a,b)]} for a,b in PAIRS],
    }


def miner(*args):
    return btc(f"-rpcwallet={WALLET}", *args)


def mine(count):
    chain()
    address = miner("getnewaddress")
    require(address.startswith("bcrt1"), "Unexpected miner address")
    hashes = bj("generatetoaddress", count, address)
    require(len(hashes) == count and all(TXID.fullmatch(x) for x in hashes), "Unexpected mined block count")


def setup_fresh(config, report, persist):
    report["stage"] = "start_network"
    persist()
    dc("up", "-d", timeout=600)
    lab.wait_for("Regtest Core", chain)
    net = lab.wait_for("isolated juror network", lambda: verify_runtime(config))
    require(chain().get("blocks") == 0, "Dedicated network must start from genesis; no auto-reset")
    require(bj("getnetworkinfo").get("connections") == 0, "Bitcoin P2P peers refused")
    infos = {n: lab.wait_for(n, lambda n=n: node_info(n)) for n in NODES}
    keys = keys_from_infos(infos)
    for n in NODES:
        require(not lj(n, "listpeers").get("peers", []), "Unexpected preexisting Lightning peers")
        require(not channels(n) and not lj(n, "pendingchannels").get("pending_open_channels", []),
                "Fresh node required; no existing or pending channels")
        wallet = lj(n, "walletbalance")
        require(rewards.rpc_uint(wallet["total_balance"], "wallet balance") == 0, "Fresh test wallet required")
    report.update({"stage": "fund_and_open", "node_identities": keys,
                   "internal_network": net["Internal"], "bitcoin_version": bj("getnetworkinfo")["subversion"],
                   "lnd_versions": {n: infos[n].get("version") for n in NODES}})
    persist()
    btc("createwallet", WALLET)
    mine(105)
    for n in NODES:
        lab.wait_for(f"{n} chain sync", lambda n=n: node_info(n).get("synced_to_chain"))
    # Fixed topology cap; one router UTXO per recipient avoids relying on pending change.
    funding = []
    for n, amount, count in WALLET_FUNDING:
        report["stage"] = f"fund_{n}"
        persist()
        for _ in range(count):
            address = lj(n, "newaddress", "p2wkh")["address"]
            require(address.startswith("bcrt1"), "Unexpected local funding address")
            txid = miner("sendtoaddress", address, amount)
            require(TXID.fullmatch(txid), "Unexpected funding result")
            funding.append({"node":n,"txid":txid,"sat":rewards.btc_sats(amount)})
            report["wallet_funding"] = funding
            persist()
    require(sum(f["sat"] for f in funding) == TOTAL_FUNDING_SAT, "Funding cap mismatch")
    mine(6)
    for a,b in PAIRS:
        report["stage"] = f"open_{a}_{b}"
        persist()
        lab.wait_for(f"{a} confirmed balance", lambda a=a,b=b:
                     rewards.rpc_uint(lj(a,"walletbalance")["confirmed_balance"], "confirmed") >= CHANNELS[(a,b)] + 5_000)
        opened = lj(a, "openchannel", f"--node_key={keys[b]}", f"--connect={peer_endpoint(b)}",
                    f"--local_amt={CHANNELS[(a,b)]}", "--sat_per_vbyte=2")
        report.setdefault("channel_open_calls", []).append({"from":a,"to":b,"result":opened})
        persist()
        mine(10)
        lab.wait_for(f"{a}->{b} active", lambda a=a,b=b:
                     any(c.get("remote_pubkey")==keys[b] and c.get("active") is True for c in channels(a)))
    verify_runtime(config)
    before = snapshot()
    mapping = channel_map(keys, before)
    liquidity(mapping)
    proofs = []
    for (a,b), (c,_) in mapping.items():
        txid,index = c["channel_point"].rsplit(":",1)
        require(TXID.fullmatch(txid) and index.isdigit(), "Invalid channel funding point")
        tx = bj("getrawtransaction",txid,"true")
        output = [v for v in tx["vout"] if v["n"] == int(index)]
        require(tx["txid"]==txid and tx.get("confirmations",0)>0 and len(output)==1
                and rewards.btc_sats(output[0]["value"])==CHANNELS[(a,b)]
                and output[0]["scriptPubKey"]["type"]=="witness_v0_scripthash",
                "Funding output not independently confirmed")
        proofs.append({"from":a,"to":b,"funding_txid":txid,"vout":int(index),
                       "confirmations":tx["confirmations"],"capacity_sat":CHANNELS[(a,b)]})
    for j in JURORS:
        report["stage"] = f"route_{j}"
        persist()
        lab.wait_for(f"route to {j}", lambda j=j:
                     lj("buyer","queryroutes",keys[j],AMOUNT).get("routes"))
    report.update({"stage":"ready","before_channels":before,"funding_proofs":proofs})
    persist()
    return keys


def payment_evidence(j, h, keys):
    receiver = lj(j, "lookupinvoice", h)
    require(receiver.get("state") == "SETTLED"
            and rewards.rpc_uint(receiver["amt_paid_sat"], "received") == AMOUNT,
            "Receiver not confirmed; no retry")
    payments = lj("buyer", "listpayments").get("payments", [])
    matches = [p for p in payments if p.get("payment_hash") == h and p.get("status") == "SUCCEEDED"]
    require(len(matches)==1, "Sender evidence missing/ambiguous; no retry")
    payment = matches[0]
    fee = rewards.rpc_uint(payment["fee_sat"], "fee")
    fee_msat = rewards.rpc_uint(payment["fee_msat"], "fee msat")
    require(rewards.rpc_uint(payment["value_sat"], "sent") == AMOUNT
            and fee_msat <= FEE_LIMIT * 1000 and fee == fee_msat // 1000, "Wrong amount/fee")
    routes = [[hop.get("pub_key") for hop in a.get("route",{}).get("hops",[])]
              for a in payment.get("htlcs",[]) if a.get("status")=="SUCCEEDED"]
    require(routes and all(r==[keys["router"],keys[j]] for r in routes), "Incorrect verified route")
    return {"node":j,"recipient_pubkey":keys[j],"payment_hash":h,"amount_sat":AMOUNT,"fee_sat":fee,"fee_msat":fee_msat,
            "receiver_state":"SETTLED","sender_state":"SUCCEEDED","routes":routes,"verified_at":rewards.now()}


def verify_balances(keys, before, after, payments):
    require([p["node"] for p in payments] == list(JURORS)
            and len({p["payment_hash"] for p in payments})==len(JURORS)
            and len({p["recipient_pubkey"] for p in payments})==len(JURORS)
            and all(p["recipient_pubkey"]==keys[p["node"]] and TXID.fullmatch(p["payment_hash"])
                    and p["sender_state"]=="SUCCEEDED" and p["receiver_state"]=="SETTLED"
                    and p["amount_sat"]==AMOUNT and 0 <= p["fee_msat"] <= FEE_LIMIT * 1000
                    and p["fee_sat"]==p["fee_msat"]//1000 for p in payments),
            "Wrong distinct juror/payment roster")
    a,b = channel_map(keys,before),channel_map(keys,after)
    require(all(a[p][0]["channel_point"] == b[p][0]["channel_point"] for p in PAIRS),
            "Channel replaced during payment experiment")
    def bal(c): return rewards.rpc_uint(c["local_balance"],"balance")
    for j in JURORS:
        prior,post=a[("router",j)][1],b[("router",j)][1]
        require(bal(post)-bal(prior)==AMOUNT,"Recipient balance delta differs")
    fees_msat = sum(p["fee_msat"] for p in payments)
    amount = AMOUNT*len(JURORS)
    observed = bal(a[("buyer","router")][0])-bal(b[("buyer","router")][0])
    # Channel balance RPC exposes integral sats, while routing fees are msats.
    # The observed delta may differ by at most one sat due to truncation.
    require(amount + fees_msat//1000 <= observed <= amount + (fees_msat+999)//1000,
            "Payer balance delta differs beyond allowed rounding")
    return {"verified_recipient_delta_sat": amount, "verified_payer_delta_sat": observed,
            "reported_fee_sat_sum":sum(p["fee_sat"] for p in payments), "total_fee_msat":fees_msat}


def execute(config, report, persist):
    keys = setup_fresh(config,report,persist)
    report["stage"]="payments"
    report["payments"]=[]
    persist()
    for j in JURORS:
        report["stage"] = f"reward_{j}"
        entry={"node":j,"recipient_pubkey":keys[j],"amount_sat":AMOUNT,
               "status":"INVOICE_PENDING","attempted_at":rewards.now()}
        report["payments"].append(entry)
        persist()
        invoice=lj(j,"addinvoice",f"--amt={AMOUNT}",f"--memo=SatsIsfactory-{j}-transport-only")["payment_request"]
        decoded=lj("buyer","decodepayreq",invoice)
        h=rewards.check_invoice(invoice,decoded,keys[j],AMOUNT)
        require(not any(p.get("payment_hash")==h for p in report["payments"][:-1]), "Reused invoice")
        entry.update({"status":"PAYMENT_ATTEMPT_RESERVED","payment_hash":h})
        persist()
        try:
            ln("buyer","payinvoice","--force",f"--fee_limit={FEE_LIMIT}","--timeout=45s","--json",invoice)
        except Exception:
            # The RPC may have succeeded. Check original, never retry.
            entry["command_returned_exception"]=True
            persist()
        entry.update(payment_evidence(j,h,keys))
        entry["status"]="PASS"
        persist()
    report["after_channels"]=snapshot()
    report.update(verify_balances(keys,report["before_channels"],report["after_channels"],report["payments"]))
    report.update({"status":"PASS_REGTEST_SEVEN_DISTINCT_LND_NODES","stage":"complete","finished_at":rewards.now()})
    persist()


def is_link(path):
    # Windows directory junctions can behave like symlinks for writes.
    return path.is_symlink() or getattr(path, "is_junction", lambda: False)()


def plain_directory(path):
    require(not is_link(path), "Refusing linked journal directory")
    if path.exists():
        require(path.is_dir(), "Journal path is not a directory")
        return True
    return False


def journal_paths():
    results=ROOT/"results"
    journal=results/"independent-jurors-ledger"
    shared=Path.home().resolve()/".satsisfactory"
    marker=shared/"independent-jurors-v1"
    # Check parents first; never follow a linked results/shared parent.
    for directory in (results, shared, journal, marker):
        plain_directory(directory)
    return results, journal, shared, marker


def sync_directory(path):
    # Atomic mkdir protects across concurrent processes on the same account.
    # Persist directory entries on POSIX; Windows has no equivalent portable
    # stdlib directory fsync. This is not a guarantee against storage failure.
    if os.name == "posix":
        fd=os.open(path, os.O_RDONLY | getattr(os,"O_DIRECTORY",0) | getattr(os,"O_NOFOLLOW",0))
        try:
            os.fsync(fd)
        finally:
            os.close(fd)


def reserve_attempt():
    """Reserve the fixed Compose project's only attempt across ZIP copies.

    No Docker operation here. Never release the marker automatically; even if
    journal creation fails, another checkout must not start this project.
    """
    results, journal, shared, marker=journal_paths()
    require(not marker.exists() and not journal.exists(),
            "Existing checkout or per-user attempt. Inspect original report; no retry")
    shared.mkdir(mode=0o700,exist_ok=True)
    plain_directory(shared)
    sync_directory(shared.parent)
    marker.mkdir(mode=0o700)  # Atomic cross-checkout winner; never removed.
    plain_directory(marker)
    sync_directory(shared)
    results.mkdir(exist_ok=True)
    plain_directory(results)
    journal.mkdir(mode=0o700)
    plain_directory(journal)
    sync_directory(results)
    return journal


def report_status():
    journal=ROOT/"results"/"independent-jurors-ledger"
    path=journal/"report.json"
    try:
        _,journal,_,marker=journal_paths()
        if not journal.exists():
            status="SHARED_ATTEMPT_RESERVED_NO_LOCAL_REPORT" if marker.exists() else "NOT_TESTED"
            out={"status":status,"report_path":str(path)}
            if marker.exists():
                out["retry_forbidden"]=True
            print(json.dumps(out,indent=2))
            return 0 if status=="NOT_TESTED" else 1
        require(not is_link(path) and path.is_file(), "Linked or missing report refused")
        report=rewards.read_json(path)
        require(isinstance(report,dict),"Malformed journal")
        payments=report.get("payments",[])
        out={key:report[key] for key in ("status","stage","error_class","error","finished_at",
                                        "verified_recipient_delta_sat","verified_payer_delta_sat","total_fee_msat") if key in report}
        out.update({"payments_confirmed":sum(p.get("status")=="PASS" for p in payments),
                    "payment_attempts_recorded":sum(bool(p.get("payment_hash")) for p in payments),
                    "report_path":str(path), "retry_forbidden":True,
                    "shared_attempt_reserved":marker.exists()})
    except (OSError,ValueError,TypeError,KeyError,AttributeError,rewards.RewardError,JurorLabError):
        out={"status":"JOURNAL_UNREADABLE_NO_RETRY","report_path":str(path),"retry_forbidden":True}
    print(json.dumps(out,indent=2))
    return 0 if out.get("status")=="PASS_REGTEST_SEVEN_DISTINCT_LND_NODES" else 1

def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--status",action="store_true",help="Read existing journal only; no Docker or RPC")
    parser.add_argument("--regtest",action="store_true",help="Actually start the separate Docker experiment")
    parser.add_argument("--yes-regtest",action="store_true",help="Explicit synthetic-funds-only acknowledgement")
    args=parser.parse_args()
    if args.regtest != args.yes_regtest:
        parser.error("--regtest and --yes-regtest must be supplied together")
    if args.status:
        if args.regtest:
            parser.error("--status must not be combined with a Regtest run")
        return report_status()
    if not args.regtest:
        print(json.dumps({**plan(),"network":"offline","target_network":"regtest","status":"OFFLINE_PLAN_ONLY"},indent=2))
        return 0
    report={**plan(),"status":"NOT_TESTED","stage":"preflight","started_at":rewards.now()}
    try:
        # Read-only first; don't reserve an attempt if Docker is unavailable.
        config=preflight()
    except Exception as exc:
        print(f"STOP: {type(exc).__name__}. Preflight failed; no network modifications.",file=sys.stderr)
        return 1
    try:
        journal=reserve_attempt()
    except FileExistsError:
        print("STOP: existing independent-juror local/shared reservation. Inspect; no retry.",file=sys.stderr)
        return 1
    except JurorLabError as exc:
        print(f"STOP: {exc}. No network modifications.",file=sys.stderr)
        return 1
    except Exception as exc:
        print(f"STOP: {type(exc).__name__}. Journal reservation failed; no network modifications.",file=sys.stderr)
        return 1
    report["shared_attempt_reserved"]=True
    def persist(): rewards.write_report(journal,report)
    try:
        persist()
        execute(config,report,persist)
    except BaseException as exc:
        report.update({"status":"STOP_NO_RETRY","error_class":type(exc).__name__,"finished_at":rewards.now()})
        if isinstance(exc, JurorLabError):
            report["error"] = str(exc)
        persist()
        print(f"STOP at {report['stage']}: {type(exc).__name__}. Inspect report; no retry.",file=sys.stderr)
        return 1
    print(f"{report['status']}: {journal / 'report.json'}")
    return 0


if __name__=="__main__":
    sys.exit(main())
