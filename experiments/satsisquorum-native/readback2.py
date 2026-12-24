#!/usr/bin/env python3
"""Read-only aggregate checks for a locally retained native2 report.
This validates the report's internal consistency, not live chain state.
Never exports raw keys, payment hash fingerprints, wallet data or invoices.
"""
import argparse, hashlib, json, statistics
from pathlib import Path
p=argparse.ArgumentParser(description=__doc__)
p.add_argument("report",type=Path)
path=p.parse_args().report
raw=path.read_bytes()
r=json.loads(raw)
a=r["payments"];f=r["funding_proofs"];n=r["node_identity_fingerprints"];q=r["resources"];s=q["per_process"]
def require(ok,reason):
 if not ok: raise ValueError(reason)
require(r["schema"]=="satsisfactory-native2-transport-star-v1" and r["status"]=="PASS_REGTEST_2_ACTOR_TRANSPORT_RING" and r["stage"]=="complete" and r["all_child_processes_stopped"],"not completed/stopped")
require(r["network"]=="regtest" and r["real_funds"] is False and r["native_loopback_verified"] is True and r["docker_tested"] is False and r["nostr_live_relay_tested"] is False,"wrong declared test scope")
require(len(n)==len(set(n.values()))==3 and len(f)==len(set(v["funding_point_fingerprint"] for v in f))==2 and all(v["confirmations"]>=1 and v["capacity_sat"]==100000 for v in f),"distinct nodes/funding points")
require(len(a)==len(set(v["payment_hash_fingerprint"] for v in a))==2 and all(v["state"]=="PASS" and v["receiver_state"]=="SETTLED" and v["sender_state"]=="SUCCEEDED" and v["route_hops"]==2 and v["recipient_delta_sat"]==10000 and v["amount_sat"]==10000 and 0<=v["fee_msat"]<=100000 for v in a),"payment evidence")
require(len(set(v["sender"] for v in a))==len(set(v["receiver"] for v in a))==2 and set(v["sender"] for v in a)==set(v["receiver"] for v in a),"ring participation")
require(sum(v["fee_msat"] for v in a)==r["total_routing_fee_msat"] and sum(v["recipient_delta_sat"] for v in a)==r["total_recipient_delta_sat"] and sum(v["source_delta_sat"]-v["amount_sat"] for v in a)==r["total_actor_net_debit_sat"],"aggregate balance")
for actor,channel in r["before_channels"].items():
 pay=next(v for v in a if v["sender"]==actor)
 require(channel["local_sat"]-r["after_actor_local_sat"][actor]==pay["source_delta_sat"]-pay["amount_sat"],"actor net channel delta")
require(r["wallet_funding_sat"]==300_000 and r["channel_capacity_total_sat"]==200_000,"funding cap")
require(q["peak_system_used_fraction"]<.7 and q["min_disk_available_bytes"]>=q["minimum_disk_available_bytes"] and len(s)==4,"resources")
actors=[v for k,v in s.items() if k.startswith("actor")];lnd=[v for k,v in s.items() if k!="bitcoin"]
require(len(actors)==2 and len(lnd)==3,"process metrics")
summary={k:r[k] for k in ("status","network","real_funds","native_lnd_ready","distinct_node_count","native_loopback_verified","core_version","lnd_versions","wallet_funding_sat","channel_capacity_total_sat","payments_verified","distinct_payment_hashes","total_routing_fee_msat","total_recipient_delta_sat","total_actor_net_debit_sat","elapsed_seconds","all_child_processes_stopped")}
summary.update(report_sha256=hashlib.sha256(raw).hexdigest(),confirmed_funding_points=len(f),minimum_confirmations=min(v["confirmations"] for v in f),peak_aggregate_owned_rss_kib=q["peak_aggregate_owned_rss_kib"],peak_system_used_fraction=q["peak_system_used_fraction"],min_memory_available_kib=q["min_available_kib"],min_disk_available_bytes=q["min_disk_available_bytes"],resource_samples=q["sample_count"],actor_final_rss_kib_mean=statistics.mean(v["rss_last_kib"] for v in actors),actor_peak_rss_kib_mean=statistics.mean(v["peak_rss_kib"] for v in actors),lnd_cpu_seconds_sum=sum(v["cpu_seconds"] for v in lnd),core_cpu_seconds=s["bitcoin"]["cpu_seconds"],per_process=s)
print(json.dumps(summary,indent=2,sort_keys=True))
