#!/usr/bin/env python3
"""CypherLab — local Regtest only. Never pass real payment requests."""
import argparse
import json
import os
import re
import subprocess
import sys
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
COMPOSE = ["docker", "compose", "-p", "cypherlab-regtest", "-f", str(ROOT / "compose.yaml")]
NODES = ("buyer", "router", "seller", "adversary")
EXPECTED_IMAGES = {"bitcoin": "bitcoin/bitcoin:32.1",
                   **{n: "lightninglabs/lnd:v0.21.8-beta" for n in NODES}}
RPC_ARGS = ["bitcoin-cli", "-regtest", "-rpcuser=cypherlab",
            "-rpcpassword=regtest-only-not-a-real-secret"]
WALLET = "cypherlab-miner"
AMOUNT = 10_000
CAPACITY = 200_000
RUN_TIMEOUT = 90


class LabError(RuntimeError):
    pass


def run(args, timeout=RUN_TIMEOUT):
    result = subprocess.run(args, cwd=ROOT, capture_output=True, text=True,
                            timeout=timeout, check=False)
    if result.returncode:
        # Never echo command arguments (even though the keys here are test-only).
        msg = result.stderr.strip() or result.stdout.strip()
        raise LabError(f"Command failed ({result.returncode}): {msg[-1500:]}")
    return result.stdout.strip()


def dc(*args, timeout=RUN_TIMEOUT):
    return run([*COMPOSE, *args], timeout=timeout)


def data(text):
    return json.loads(text)


def btc(*args):
    return dc("exec", "-T", "bitcoin", *RPC_ARGS, *map(str, args))


def ln(node, *args):
    if node not in NODES:
        raise LabError("Unknown local node")
    return dc("exec", "-T", node, "lncli", "--network=regtest", *map(str, args))


def lnj(node, *args):
    return data(ln(node, *args))


def require_regtest(chain):
    if chain != "regtest":
        raise LabError(f"Refusing non-regtest chain: {chain!r}")


def verify_config(config):
    if set(config["services"]) != set(EXPECTED_IMAGES):
        raise LabError("Unexpected services")
    nets = config.get("networks", {})
    if set(nets) != {"labnet"} or nets["labnet"].get("internal") is not True:
        raise LabError("Require one internal Docker network")
    for name, service in config["services"].items():
        if service.get("image") != EXPECTED_IMAGES[name]:
            raise LabError(f"Unexpected image for {name}")
        if service.get("ports") or service.get("privileged") or service.get("network_mode"):
            raise LabError(f"Published port, privileged or custom network mode: {name}")
        if set(service.get("networks", {})) != {"labnet"}:
            raise LabError(f"Unexpected network on {name}")
        if any(isinstance(v, dict) and v.get("type") == "bind"
               for v in service.get("volumes", [])):
            raise LabError(f"Unexpected host bind mount: {name}")
        command = service.get("command", [])
        flag = "-regtest" if name == "bitcoin" else "--bitcoin.regtest"
        if flag not in command:
            raise LabError(f"Missing regtest flag: {name}")
        if any("mainnet" in arg or "testnet" in arg or "signet" in arg for arg in command):
            raise LabError(f"Unexpected public chain flag: {name}")


def verify_runtime_network():
    # The network ID is derived from Compose's own label, not a guessed subnet.
    ids = run(["docker", "network", "ls", "--filter",
               "label=com.docker.compose.project=cypherlab-regtest",
               "--filter", "label=com.docker.compose.network=labnet",
               "--format", "{{.ID}}"]).splitlines()
    if len(ids) != 1:
        raise LabError("Could not uniquely resolve the lab network")
    net = data(run(["docker", "network", "inspect", ids[0]]))[0]
    if net.get("Internal") is not True:
        raise LabError("Runtime network is not internal")
    ids = dc("ps", "-q").splitlines()
    if len(ids) != len(EXPECTED_IMAGES):
        raise LabError("Expected five running lab containers; check docker compose ps")
    inspected = data(run(["docker", "inspect", *ids]))
    seen = set()
    for c in inspected:
        name = c["Config"]["Labels"].get("com.docker.compose.service")
        if name not in EXPECTED_IMAGES or name in seen:
            raise LabError("Unexpected running container")
        seen.add(name)
        host = c["HostConfig"]
        if host.get("Privileged") or host.get("PublishAllPorts") or host.get("PortBindings"):
            raise LabError(f"Unexpected container privileges or published ports on {name}")
        if set(c["NetworkSettings"]["Networks"]) != {net["Name"]}:
            raise LabError(f"Unexpected runtime network on {name}")
        if any(m.get("Type") == "bind" for m in c.get("Mounts", [])):
            raise LabError(f"Unexpected runtime host mount on {name}")
    if set(net.get("Containers", {})) != {c["Id"] for c in inspected}:
        raise LabError("Extra or missing network member")
    return net


def guard_local_docker():
    if os.environ.get("DOCKER_CONTEXT") or os.environ.get("DOCKER_HOST"):
        raise LabError("Unset DOCKER_CONTEXT and DOCKER_HOST before testing local Regtest")
    try:
        endpoint = data(run(["docker", "context", "inspect", "--format", "{{json .Endpoints.docker.Host}}"]))
    except (ValueError, KeyError) as exc:
        raise LabError("Unable to verify Docker endpoint") from exc
    if not isinstance(endpoint, str) or not (
            endpoint.startswith("unix:///") or endpoint.lower().startswith("npipe:////./pipe/")):
        raise LabError("Remote Docker context refused; native local socket required")


def preflight():
    guard_local_docker()
    dc("version")
    verify_config(data(dc("config", "--format", "json")))


def wait_for(label, fn, timeout=180):
    end = time.monotonic() + timeout
    last = None
    while time.monotonic() < end:
        try:
            result = fn()
            if result:
                return result
        except (LabError, ValueError, subprocess.TimeoutExpired) as exc:
            last = exc
        time.sleep(2)
    raise LabError(f"Timeout waiting for {label}. Last error: {last}")


def chain_info():
    info = data(btc("getblockchaininfo"))
    require_regtest(info.get("chain"))
    return info


def node_info(node):
    info = lnj(node, "getinfo")
    chains = info.get("chains", [])
    if len(chains) != 1 or chains[0].get("chain", "bitcoin") not in ("", "bitcoin"):
        raise LabError(f"Unexpected chain for {node}")
    require_regtest(chains[0].get("network"))
    return info


def ready_nodes():
    # Check every node before creating addresses, channels or payment requests.
    for node in NODES:
        wait_for(node, lambda n=node: node_info(n))
    for node in NODES:
        node_info(node)


def miner_wallet():
    loaded = data(btc("listwallets"))
    if WALLET not in loaded:
        available = data(btc("listwalletdir"))["wallets"]
        if any(w.get("name") == WALLET for w in available):
            btc("loadwallet", WALLET)
        else:
            btc("createwallet", WALLET)


def miner(*args):
    return btc(f"-rpcwallet={WALLET}", *args)


def mine(blocks):
    chain_info()
    address = miner("getnewaddress")
    if not address.startswith("bcrt1"):
        raise LabError("Refusing non-regtest miner address")
    hashes = data(btc("generatetoaddress", blocks, address))
    print(f"Mined {len(hashes)} regtest blocks; tip {hashes[-1] if hashes else 'none'}")


def channels(node):
    return lnj(node, "listchannels").get("channels", [])


def pending(node, peer):
    p = lnj(node, "pendingchannels")
    return any(c.get("channel", {}).get("remote_node_pub") == peer
               for c in p.get("pending_open_channels", []))


def linked(node, peer):
    return any(c.get("remote_pubkey") == peer for c in channels(node))


def active(node, peer):
    return any(c.get("remote_pubkey") == peer and c.get("active")
               for c in channels(node))


def peer_connected(node, peer):
    return any(p.get("pub_key") == peer for p in lnj(node, "listpeers").get("peers", []))


def reconnect_existing(sender, receiver, keys):
    """Reconnect only the known local topology by Compose DNS after restart.
    No new channels, remote endpoints, forced close, or automatic payment.
    """
    if (sender, receiver) not in (("buyer", "router"), ("router", "seller")):
        raise LabError("Unexpected peer pair")
    peer = keys[receiver]
    if not re.fullmatch(r"0[23][a-f0-9]{64}", peer):
        raise LabError("Invalid local LND identity")
    if active(sender, peer) or peer_connected(sender, peer):
        return
    try:
        # Docker may assign a different container IP after restart. Resolve
        # the same trusted local service name, never a cached or public IP.
        ln(sender, "connect", "--perm", "--timeout=15s", f"{peer}@{receiver}:9735")
    except LabError:
        # A concurrent LND reconnect can race the RPC; accept only if observed.
        if not peer_connected(sender, peer):
            raise
    wait_for(f"{sender} -> {receiver} peer", lambda: peer_connected(sender, peer), timeout=30)
    print(f"Reconnected existing {sender} -> {receiver} peer.", flush=True)


def topology():
    keys = {n: node_info(n)["identity_pubkey"] for n in NODES}
    # Refuse alternate routes in the baseline experiment.
    allowed = {"buyer": {keys["router"]},
               "router": {keys["buyer"], keys["seller"]},
               "seller": {keys["router"]}, "adversary": set()}
    for n in NODES:
        if not {c["remote_pubkey"] for c in channels(n)} <= allowed[n]:
            raise LabError(f"Unexpected channel on {n}; baseline requires two hops")
    return keys


def up():
    preflight()
    print(dc("up", "-d", timeout=600))
    wait_for("Bitcoin Core", chain_info)
    wait_for("isolated five-container network", verify_runtime_network, timeout=90)
    print("Internal network verified. Bitcoin chain: regtest.")


def setup():
    preflight()
    verify_runtime_network()
    info = chain_info()
    miner_wallet()
    if info["blocks"] < 105:
        mine(105 - info["blocks"])
    ready_nodes()
    for node in NODES:
        wait_for(f"{node} chain sync", lambda n=node: node_info(n).get("synced_to_chain"))
    keys = topology()
    pairs = [("buyer", "router"), ("router", "seller")]
    # Existing funded channels persist across Docker stop/start, but their
    # peer links may be inactive. Reconnect before any funding or mining.
    all_linked = all(linked(sender, keys[receiver]) for sender, receiver in pairs)
    for sender, receiver in pairs:
        peer = keys[receiver]
        if linked(sender, peer) or pending(sender, peer):
            reconnect_existing(sender, receiver, keys)
    if all_linked:
        for sender, receiver in pairs:
            wait_for(f"{sender} -> {receiver} active existing channel",
                     lambda s=sender, r=receiver: active(s, keys[r]))
        topology()
        wait_for("two-hop route", lambda: lnj("buyer", "queryroutes", keys["seller"], AMOUNT).get("routes"))
        print("LN-01 existing channels restored. No new funding or payment.", flush=True)
        return
    for sender, receiver in pairs:
        peer = keys[receiver]
        if linked(sender, peer) or pending(sender, peer):
            continue
        balance = int(lnj(sender, "walletbalance")["confirmed_balance"])
        if balance < 250_000:
            address = lnj(sender, "newaddress", "p2wkh")["address"]
            if not address.startswith("bcrt1"):
                raise LabError("Refusing non-regtest destination")
            txid = miner("sendtoaddress", address, "0.005")
            print(f"{sender} funding txid: {txid}")
    mine(6)
    for sender, receiver in pairs:
        peer = keys[receiver]
        if linked(sender, peer) or pending(sender, peer):
            continue
        wait_for(f"{sender} confirmed funds",
                 lambda n=sender: int(lnj(n, "walletbalance")["confirmed_balance"]) >= 250_000)
        opened = lnj(sender, "openchannel", f"--node_key={peer}",
                     f"--connect={receiver}:9735", f"--local_amt={CAPACITY}", "--sat_per_vbyte=2")
        print(f"{sender} -> {receiver}: {opened}")
    # Public graph announcements require confirmations; allow time for gossip.
    mine(10)
    for sender, receiver in pairs:
        wait_for(f"{sender} -> {receiver}",
                 lambda s=sender, r=receiver: active(s, keys[r]))
    topology()
    wait_for("two-hop route", lambda: lnj("buyer", "queryroutes", keys["seller"], AMOUNT).get("routes"))
    print("LN-01 topology ready. No payment has been made by setup.")


def status():
    preflight()
    network = verify_runtime_network()
    print(json.dumps({"chain": chain_info()["chain"], "network": network["Name"],
                      "subnets": network.get("IPAM", {}).get("Config", []),
                      "internal": network["Internal"]}, indent=2))
    for node in NODES:
        info = node_info(node)
        print(json.dumps({"node": node, "version": info.get("version"),
                          "onchain": lnj(node, "walletbalance"),
                          "channels": channels(node)}, indent=2))


def verify_invoice(invoice, decoded, seller):
    if not invoice.lower().startswith("lnbcrt"):
        raise LabError("Refusing a non-regtest Lightning invoice")
    if decoded.get("destination") != seller or int(decoded.get("num_satoshis", -1)) != AMOUNT:
        raise LabError("Invoice amount or destination does not match test")
    if not re.fullmatch(r"[a-fA-F0-9]{64}", decoded.get("payment_hash", "")):
        raise LabError("Unexpected payment hash format")


def channel_proof(sender, peer):
    channel = next(c for c in channels(sender) if c["remote_pubkey"] == peer)
    txid, index = channel["channel_point"].rsplit(":", 1)
    if not re.fullmatch(r"[a-fA-F0-9]{64}", txid):
        raise LabError("Unexpected funding txid")
    tx = data(btc("getrawtransaction", txid, "true"))
    if tx.get("confirmations", 0) < 1:
        raise LabError("Channel financing is not on-chain confirmed")
    output = next(v for v in tx["vout"] if v["n"] == int(index))
    return {"channel_point": channel["channel_point"], "capacity_sat": channel["capacity"],
            "funding_txid": txid, "funding_block": tx.get("blockhash"),
            "confirmations": tx["confirmations"], "output_btc": output["value"],
            "script_type": output["scriptPubKey"]["type"],
            "inputs_with_witness": sum(bool(v.get("txinwitness")) for v in tx["vin"])}


def pay():
    preflight()
    verify_runtime_network()
    chain_info()
    keys = topology()
    for sender, receiver in (("buyer", "router"), ("router", "seller")):
        if not active(sender, keys[receiver]):
            raise LabError("Run setup first")
    before = {n: channels(n) for n in NODES}
    invoice = lnj("seller", "addinvoice", f"--amt={AMOUNT}", "--memo=CypherLab-LN01")["payment_request"]
    decoded = lnj("buyer", "decodepayreq", invoice)
    verify_invoice(invoice, decoded, keys["seller"])
    payment_hash = decoded["payment_hash"]
    print(f"Regtest BOLT11 payment hash: {payment_hash}")
    # Do not retry on an ambiguous or failed completion. Check the original invoice.
    try:
        ln("buyer", "payinvoice", "--force", "--fee_limit=100", "--timeout=45s", "--json", invoice)
    except (LabError, subprocess.TimeoutExpired) as exc:
        print(f"Payment attempt did not confirm: {exc}", file=sys.stderr)
    record = lnj("seller", "lookupinvoice", payment_hash)
    if record.get("state") != "SETTLED" or int(record.get("amt_paid_sat", 0)) != AMOUNT:
        raise LabError(f"Invoice not verified settled: {record.get('state')}; do not auto-retry")
    after = {n: channels(n) for n in NODES}
    payments = lnj("buyer", "listpayments").get("payments", [])
    successful = [p for p in payments if p.get("payment_hash") == payment_hash
                  and p.get("status") == "SUCCEEDED"]
    if len(successful) != 1:
        raise LabError("Seller settled but sender evidence is incomplete. Do not retry.")
    payment = successful[0]
    routes = [[h.get("pub_key") for h in a.get("route", {}).get("hops", [])]
              for a in payment.get("htlcs", []) if a.get("status") == "SUCCEEDED"]
    if not routes or any(route != [keys["router"], keys["seller"]] for route in routes):
        raise LabError("Payment settled but expected two-hop route is not proven. Do not retry.")
    report = {"result": "SETTLED_TWO_HOP", "network": "regtest",
              "bitcoin_version": data(btc("getnetworkinfo"))["subversion"],
              "lnd_versions": {n: node_info(n).get("version") for n in NODES},
              "payment_hash": payment_hash, "amount_sat": AMOUNT,
              "sender_fee_sat": payment.get("fee_sat"), "routes": routes,
              "funding_proofs": [channel_proof("buyer", keys["router"]),
                                 channel_proof("router", keys["seller"])],
              "before": before, "after": after}
    print(json.dumps(report, indent=2))
    print("Sender, receiver, local route and confirmed funding outputs verified.")


def stop():
    guard_local_docker()
    print(dc("stop"))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=["up", "setup", "pay", "status", "stop"])
    args = parser.parse_args()
    actions = {"up": up, "setup": setup, "pay": pay, "status": status,
               "stop": stop}
    try:
        actions[args.command]()
    except (LabError, KeyError, ValueError, OSError, subprocess.TimeoutExpired) as exc:
        print(f"STOP: {exc}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
