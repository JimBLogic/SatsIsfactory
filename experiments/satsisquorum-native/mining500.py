#!/usr/bin/env python3
"""500 sequential synthetic coinbase outputs, local Regtest, one wallet.

Never launches by default. Requires pinned Linux x86_64 Core 32.1 and fresh
private output dir. Does not spend anything or instantiate real miners.
"""
import argparse
import base64
import collections
from decimal import Decimal
import hashlib
import http.client
import json
import os
from pathlib import Path
import secrets
import shutil
import socket
import subprocess
import time

COIN = 100_000_000
COUNT = 500
MATURITY_BLOCKS = 100
BINARY_PIN = "580ac61190154da31aac3f82d13c4254ef453d70e1bf2c39d338dac5129c92ac"
ARCHIVE_PIN = "61545c17c3120fb7412f896d248b11993af04ec8817aad3649c55b2afb044963"


def digest(path):
    with path.open("rb") as f:
        return hashlib.file_digest(f, "sha256").hexdigest()


def require(condition):
    if not condition:
        raise RuntimeError("InvariantViolation")


def guard(path):
    mem = dict((line.split(":")[0], int(line.split()[1]))
               for line in Path("/proc/meminfo").read_text().splitlines()
               if line.startswith(("MemTotal:", "MemAvailable:")))
    require(mem["MemAvailable"] * 100 >= 30 * mem["MemTotal"])
    require(shutil.disk_usage(path).free > 1536 * 1024**2)


def sat(value):
    exact = Decimal(value) * COIN
    require(exact == int(exact))
    return int(exact)


def subsidy(height):
    return (50 * COIN) >> (height // 150)


def canonical_hash(value):
    return hashlib.sha256(json.dumps(value, sort_keys=True, separators=(",", ":"),
                                     default=str).encode()).hexdigest()


def secure_json(path, value):
    with path.open("x", encoding="utf-8") as f:
        json.dump(value, f, indent=2, sort_keys=True)
        f.write("\n")


class RPC:
    def __init__(self, port, user, password, path):
        self.port = port
        self.auth = "Basic " + base64.b64encode(f"{user}:{password}".encode()).decode()
        self.path = path
        self.seq = 0

    def call(self, method, *params, wallet=False):
        guard(self.path)
        self.seq += 1
        req_id = self.seq
        conn = http.client.HTTPConnection("127.0.0.1", self.port, timeout=30)
        try:
            conn.request("POST", "/wallet/participants" if wallet else "/",
                         json.dumps({"jsonrpc":"1.0", "id":req_id, "method":method,
                                     "params":list(params)}),
                         {"Authorization":self.auth,"Content-Type":"application/json"})
            res = conn.getresponse()
            result = json.loads(res.read(), parse_float=Decimal)
            require(result.get("id") == req_id)
            if result.get("error"):
                raise RuntimeError("RPCError")
            require(res.status == 200)
            return result["result"]
        finally:
            conn.close()


def run(args):
    binary = args.core_dir / "bitcoin-32.1/bin/bitcoind"
    archive = args.core_dir / "bitcoin-32.1-x86_64-linux-gnu.tar.gz"
    require(digest(binary) == BINARY_PIN and digest(archive) == ARCHIVE_PIN)
    root = args.output.resolve()
    require(root != Path("/") and not root.exists())
    guard(root.parent)
    if not args.run_regtest:
        print("Verified pinned binaries. Plan only: generate 500 individual coinbases and 100 maturity blocks; no spend.")
        return
    os.umask(0o077)
    root.mkdir(mode=0o700)
    datadir = root / "data"
    datadir.mkdir(mode=0o700)
    journal = root / "journal.txt"
    stage = "created"
    p = None
    t0 = time.monotonic()
    report = {"result":"STOP", "scope":"synthetic local Regtest; one wallet; no spending"}
    with socket.socket() as reserve:
        reserve.bind(("127.0.0.1", 0))
        port = reserve.getsockname()[1]
    user, password = "lab", secrets.token_hex(32)
    rpc = RPC(port,user,password,root)
    try:
        journal.write_text("one attempt; no automatic retry\n")
        stage = "starting"
        with (root / "core.log").open("xb") as log:
            p = subprocess.Popen([str(binary), f"-datadir={datadir}", "-regtest",
                                  "-server=1", "-listen=0", "-connect=0", "-dnsseed=0",
                                  "-discover=0", "-listenonion=0",
                                  f"-rpcbind=127.0.0.1:{port}", "-rpcallowip=127.0.0.1",
                                  f"-rpcport={port}", f"-rpcuser={user}", f"-rpcpassword={password}",
                                  "-fallbackfee=0.0002", "-dbcache=64",
                                  "-printtoconsole=1", "-daemon=0"], stdout=log, stderr=subprocess.STDOUT)
        for _ in range(160):
            require(p.poll() is None)
            try:
                info = rpc.call("getblockchaininfo")
                break
            except (ConnectionError, RuntimeError, http.client.HTTPException):
                time.sleep(.25)
        else:
            raise TimeoutError("CoreStartup")
        stage = "verify_fresh_isolation"
        require(info["chain"] == "regtest" and info["blocks"] == 0)
        require(rpc.call("getpeerinfo") == [] and rpc.call("getnetworkinfo")["connections"] == 0)
        require(rpc.call("getmempoolinfo")["size"] == 0)
        stage = "create_wallet"
        rpc.call("createwallet", "participants")
        stage = "create_500_addresses"
        addresses = [rpc.call("getnewaddress", "", "bech32", wallet=True) for _ in range(COUNT)]
        reserve_address = rpc.call("getnewaddress", "", "bech32", wallet=True)
        require(len(set(addresses + [reserve_address])) == COUNT + 1)
        for address in addresses + [reserve_address]:
            address_info = rpc.call("getaddressinfo",address,wallet=True)
            require(address.startswith("bcrt1q") and address_info["iswitness"]
                    and address_info["witness_version"] == 0 and
                    len(address_info["witness_program"]) == 40)
        # Private join metadata, never copied into report or repo.
        secure_json(root / "private-address-map.json",
                    [{"participant":f"P{i:03d}","height":i,"address":a}
                     for i,a in enumerate(addresses,1)])
        stage = "one_block_per_address"
        observed = []
        buckets = collections.Counter()
        for h,a in enumerate(addresses,1):
            hashes = rpc.call("generatetoaddress",1,a,wallet=True)
            require(len(hashes)==1)
            block = rpc.call("getblock",hashes[0],2)
            require(block["height"] == h and len(block["tx"])==1)
            tx=block["tx"][0]
            require("coinbase" in tx["vin"][0])
            selected=[v for v in tx["vout"] if v["scriptPubKey"].get("address")==a]
            require(len(selected)==1)
            output=selected[0]
            require(output["scriptPubKey"]["type"]=="witness_v0_keyhash")
            amount=sat(output["value"])
            require(amount==subsidy(h))
            require(sum(sat(v["value"]) for v in tx["vout"])==amount)
            observed.append({"height":h,"txid":tx["txid"],"vout":output["n"],
                             "address":a,"sats":amount,"blockhash":hashes[0]})
            buckets[amount]+=1
            if h % 50 == 0:
                with journal.open("a") as f:
                    f.write(f"observed coinbases: {h}\n")
        require(rpc.call("getblockcount")==COUNT)
        require(len(set((x["txid"],x["vout"]) for x in observed))==COUNT)
        latest=observed[-1]
        stage = "verify_immature_latest"
        before=rpc.call("gettxout",latest["txid"],latest["vout"],True)
        require(before["coinbase"] and before["confirmations"]==1)
        available_before=rpc.call("listunspent",1,9999999,[],True,wallet=True)
        require(not any(u["txid"]==latest["txid"] and u["vout"]==latest["vout"]
                        for u in available_before))
        stage = "generate_excluded_maturity_blocks"
        extra_hashes=rpc.call("generatetoaddress",MATURITY_BLOCKS,reserve_address,wallet=True)
        require(len(extra_hashes)==MATURITY_BLOCKS)
        extra_total=0
        extra_evidence=[]
        for h, bh in enumerate(extra_hashes,COUNT+1):
            block=rpc.call("getblock",bh,2)
            tx=block["tx"][0]
            require(block["height"]==h and len(block["tx"])==1
                    and "coinbase" in tx["vin"][0])
            selected=[v for v in tx["vout"] if v["scriptPubKey"].get("address")==reserve_address]
            require(len(selected)==1)
            amount=sat(selected[0]["value"])
            require(amount==subsidy(h) and sum(sat(v["value"]) for v in tx["vout"])==amount)
            extra_evidence.append((h,bh,tx["txid"],amount))
            extra_total+=amount
        stage = "verify_all_500_mature"
        tip=rpc.call("getblockchaininfo")
        require(tip["chain"]=="regtest" and tip["blocks"]==600)
        require(rpc.call("getpeerinfo")==[] and rpc.call("getnetworkinfo")["connections"]==0)
        require(rpc.call("getmempoolinfo")["size"]==0)
        unspent=rpc.call("listunspent",1,9999999,[],True,wallet=True)
        by_utxo={(u["txid"],u["vout"]):u for u in unspent}
        confirmations=[]
        for item in observed:
            k=(item["txid"],item["vout"])
            u=by_utxo[k]
            readback=rpc.call("gettxout",*k,True)
            require(readback["coinbase"] and readback["confirmations"]==601-item["height"])
            require(readback["confirmations"]>=101 and u["confirmations"]==readback["confirmations"])
            require(readback["scriptPubKey"]["address"]==item["address"]
                    and u["address"]==item["address"] and
                    sat(readback["value"])==sat(u["amount"])==item["sats"] and u["spendable"])
            confirmations.append(readback["confirmations"])
        stage = "exact_budget"
        total=sum(x["sats"] for x in observed)
        retained=sum(x["sats"]//5 for x in observed)
        liquidity=sum(x["sats"]-(x["sats"]//5) for x in observed)
        require(total==1_339_375_000_000 and retained+liquidity==total)
        require(retained==267_875_000_000 and liquidity==1_071_500_000_000)
        require(extra_total==62_187_500_000)
        require(buckets=={5_000_000_000:149,2_500_000_000:150,
                          1_250_000_000:150,625_000_000:51})
        report.update({"result":"PASS","core_binary_sha256":BINARY_PIN,
                       "core_archive_sha256":ARCHIVE_PIN,
                       "participant_coinbases":COUNT,"distinct_addresses":COUNT,
                       "chain_tip_height":tip["blocks"],"extra_blocks":MATURITY_BLOCKS,
                       "subsidy_buckets_sats":dict(buckets),
                       "participant_minted_sats":total,"participant_retained_20pct_sats":retained,
                       "liquidity_budget_80pct_sats":liquidity,"excluded_maturity_rewards_sats":extra_total,
                       "mature_participant_outputs":len(confirmations),
                       "minimum_confirmations":min(confirmations),
                       "max_confirmations":max(confirmations),
                       "latest_immature_before_extra_blocks":True,
                       "peer_connections":0,"wallets":1,"actual_channels_opened":0,
                       "observed_coinbase_commitment_sha256":canonical_hash(observed),
                       "observed_extra_blocks_commitment_sha256":canonical_hash(extra_evidence),
                       "observed_mature_outputs_commitment_sha256":canonical_hash(unspent),
                       "limits":"One wallet, not 500 independent miners; Nostr links and channels not exercised; reserves and liquidity are accounting only."})
    except Exception as exc:
        report["failed_stage"]=stage
        report["error_class"]=type(exc).__name__
    finally:
        if p is not None and p.poll() is None:
            try:
                rpc.call("stop")
                p.wait(timeout=45)
            except Exception:
                p.terminate()
                try:
                    p.wait(timeout=20)
                except subprocess.TimeoutExpired:
                    p.kill()
                    p.wait(timeout=5)
        report["owned_daemon_stopped"]=p is not None and p.poll() is not None
        report["runtime_seconds"]=round(time.monotonic()-t0,3)
        secure_json(root/"report.json",report)
    print(json.dumps(report,indent=2,sort_keys=True))
    raise SystemExit(0 if report["result"]=="PASS" else 1)


if __name__=="__main__":
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--core-dir",type=Path,required=True)
    parser.add_argument("--output",type=Path,required=True)
    parser.add_argument("--run-regtest",action="store_true",help="Explicit opt-in to isolated synthetic mining")
    run(parser.parse_args())
