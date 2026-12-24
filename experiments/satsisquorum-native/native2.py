#!/usr/bin/env python3
"""Actual synthetic Regtest 2-actor bidirectional star (transport smoke only). Local loopback ONLY.
Explicit one-attempt journal; bounded memory guard. No mainnet, Docker or public identities.
"""
from pathlib import Path
import argparse, datetime, decimal, hashlib, ipaddress, json, os, re, secrets, signal, socket, subprocess, sys, threading, time, traceback
BASE=Path(__file__).resolve().parent
RESULT=Path(__file__).resolve().parent/"actual2-transport"
CORE=BASE/"bitcoin-32.1/bin"
LND=BASE/"lnd-linux-amd64-v0.21.8-beta"
ARCHIVES={"core":(BASE/"bitcoin-32.1-x86_64-linux-gnu.tar.gz",BASE/"SHA256SUMS.core"),"lnd":(BASE/"lnd-linux-amd64-v0.21.8-beta.tar.gz",BASE/"manifest-lnd.txt")}
ACTORS=tuple(f"actor{i:02d}" for i in range(1,3)); NODES=("router",*ACTORS)
CAPACITY=100000; PUSH=50000; WALLET_FUND=150000; PAYMENT=10000; FEE_CAP=100
PUB=re.compile(r"0[23][a-f0-9]{64}"); TXID=re.compile(r"[a-f0-9]{64}")
MIN_AVAILABLE_FRACTION=.30
class LabFailure(RuntimeError): pass
class ResourceStop(LabFailure): pass
def check(v,m):
 if not v:raise LabFailure(m)
def integer(v):
 if isinstance(v,str) and v.isdigit(): v=int(v)
 check(type(v) is int and v>=0,"unexpected RPC integer");return v
def sats(v):
 x=decimal.Decimal(str(v))*100_000_000;check(x.is_finite() and x==x.to_integral_value(),"invalid output value");return int(x)
def utc():return datetime.datetime.now(datetime.timezone.utc).isoformat()
def sha(path):
 with path.open("rb") as f:return hashlib.file_digest(f,"sha256").hexdigest()
# Pins were independently read from the exact published release manifests and
# extracted binaries used in the actual native reference run. No fetching here.
ARCHIVE_PINS={"core":"61545c17c3120fb7412f896d248b11993af04ec8817aad3649c55b2afb044963",
              "lnd":"4910a14801e10164ca2ea67f5935e2486874331d56bbd0638a68c6158a8e82c9"}
BINARY_PINS={CORE/"bitcoind":"580ac61190154da31aac3f82d13c4254ef453d70e1bf2c39d338dac5129c92ac",
             CORE/"bitcoin-cli":"83dad233fb62b1b2931efd446f7c66fe02585055143e0f0087c742732c75b52d",
             LND/"lnd":"daa1a6c0c1c83fd48cc6f283b39ce6882828ecb00205dd03ecd3c539545677e8",
             LND/"lncli":"5674a245ff3a3a0edca1483689222bdd3d013c09870c1cf08e875341808a7f2d"}
def release_manifest():
 out={}
 for name,(archive,manifest) in ARCHIVES.items():
  check(archive.is_file() and manifest.is_file() and not archive.is_symlink() and not manifest.is_symlink(),f"{name} release files missing or linked")
  expected=[x.split()[0] for x in manifest.read_text().splitlines() if len(x.split())==2 and x.split()[1].lstrip("*")==archive.name]
  check(expected==[ARCHIVE_PINS[name]] and sha(archive)==ARCHIVE_PINS[name],f"{name} pinned archive checksum mismatch")
  out[name]=ARCHIVE_PINS[name]
 binaries={}
 for path,pin in BINARY_PINS.items():
  check(path.is_file() and not path.is_symlink() and sha(path)==pin,f"{path.name} pinned executable checksum mismatch")
  binaries[path.name]=pin
 out["verified_binary_sha256"]=binaries
 return out
def port():
 with socket.socket() as s:s.bind(("127.0.0.1",0));return s.getsockname()[1]
def meminfo():
 a={}
 for line in Path("/proc/meminfo").read_text().splitlines():
  key,_,rest=line.partition(":")
  if key in ("MemTotal","MemAvailable"):a[key]=int(rest.strip().split()[0])
 check(len(a)==2,"cannot verify system memory")
 return a["MemTotal"],a["MemAvailable"]
def proc_usage(pid):
 try:
  status=Path(f"/proc/{pid}/status").read_text()
  rss=int(re.search(r"^VmRSS:\s+(\d+)\s+kB",status,re.M).group(1))
  fields=Path(f"/proc/{pid}/stat").read_text().rsplit(")",1)[1].split()
  cpu=(int(fields[11])+int(fields[12]))/os.sysconf("SC_CLK_TCK")
  return rss,cpu
 except (FileNotFoundError,ProcessLookupError,AttributeError):return None
def ip(hexip):
 b=bytes.fromhex(hexip)
 if len(b)==4:return ipaddress.IPv4Address(b[::-1])
 return ipaddress.IPv6Address(b"".join(b[i:i+4][::-1] for i in range(0,16,4)))
def local(a):return a.is_loopback or (getattr(a,"ipv4_mapped",None) and a.ipv4_mapped.is_loopback)
def verify_sockets(pids):
 owners=set()
 for pid in pids:
  for fd in Path(f"/proc/{pid}/fd").iterdir():
   try:s=os.readlink(fd)
   except FileNotFoundError:continue
   if (m:=re.fullmatch(r"socket:\[(\d+)\]",s)):owners.add(m.group(1))
 n=0
 for table in ("/proc/net/tcp","/proc/net/tcp6","/proc/net/udp","/proc/net/udp6"):
  for line in Path(table).read_text().splitlines()[1:]:
   a=line.split()
   if len(a)<10 or a[9] not in owners:continue
   host=ip(a[1].split(":")[0]);peer=ip(a[2].split(":")[0])
   check(local(host),"non-loopback/wildcard socket bind refused")
   if not peer.is_unspecified:check(local(peer),"non-loopback peer socket refused")
   n+=1
 check(n>=len(pids),"fewer sockets than native processes")
 return n
class Lab:
 def __init__(self,path,archive_hashes):
  self.path=path;self.start=time.monotonic();self.procs={};self.cmds={};self.handles=[];self.lock=threading.RLock();self.stop=threading.Event();self.monitor_done=threading.Event();self.resource_error=None
  self.stats={};self.peak_used_frac=0.;self.max_total_rss=0;self.min_mem_available=None;self.samples=0;self.total_memory_kib=meminfo()[0];self.min_disk_available_bytes=None;self.disk_total_bytes=None
  self.ports={};seen=set()
  for name in ("bitcoin",*NODES):
   (path/name).mkdir(mode=0o700)
   pp=[]
   for _ in range(1 if name=="bitcoin" else 2):
    p=port()
    while p in seen:p=port()
    seen.add(p);pp.append(p)
   self.ports[name]=pp
  self.secret=secrets.token_hex(24)
  self.report={"schema":"satsisfactory-native2-transport-star-v1","stage":"preflight","status":"NOT_TESTED","started_at":utc(),"network":"regtest","real_funds":False,"public_p2p":False,"docker_tested":False,"nostr_live_relay_tested":False,"model_200":False,"actual_actor_target":len(ACTORS),"actual_lightning_process_target":len(NODES),"capacity_per_channel_sat":CAPACITY,"push_sat":PUSH,"wallet_funding_per_actor_sat":WALLET_FUND,"fixed_test_payment_sat":PAYMENT,"fee_limit_sat":FEE_CAP,"upstream_archive_sha256":archive_hashes,"payments":[],"funding":[],"channel_open_calls":[]}
  self.monitor=threading.Thread(target=self.monitor_resources,daemon=True)
 def snapshot_resource(self):
  total,available=meminfo();used=(total-available)/total
  disk=os.statvfs(self.path);disk_total=disk.f_frsize*disk.f_blocks;disk_available=disk.f_frsize*disk.f_bavail;self.disk_total_bytes=disk_total;self.min_disk_available_bytes=disk_available if self.min_disk_available_bytes is None else min(self.min_disk_available_bytes,disk_available)
  with self.lock:
   self.samples+=1;self.peak_used_frac=max(self.peak_used_frac,used);self.min_mem_available=available if self.min_mem_available is None else min(self.min_mem_available,available)
   total_rss=0
   for n,p in self.procs.items():
    u=proc_usage(p.pid)
    if not u:continue
    rss,cpu=u;stat=self.stats.setdefault(n,{"peak_rss_kib":0,"cpu_seconds":0.0,"rss_last_kib":0})
    stat["rss_last_kib"]=rss;stat["peak_rss_kib"]=max(stat["peak_rss_kib"],rss);stat["cpu_seconds"]=max(stat["cpu_seconds"],cpu);total_rss+=rss
   self.max_total_rss=max(self.max_total_rss,total_rss)
  if disk_available<max(1024**3,disk_total*MIN_AVAILABLE_FRACTION):
   self.resource_error=f"disk available {disk_available} bytes below minimum threshold"
   self.stop.set()
   return False
  if available<total*MIN_AVAILABLE_FRACTION:
   self.resource_error=f"memory available {available} KiB < 30% of {total} KiB"
   self.stop.set()
   return False
  return True
 def monitor_resources(self):
  while not self.monitor_done.wait(.5):
   try:
    if self.snapshot_resource():continue
   except Exception as e:
    self.resource_error=f"cannot prove resource bounds: {type(e).__name__}";self.stop.set()
   # Resource stop has priority. Stop only the owned child processes, never other tasks.
   with self.lock:
    for p in self.procs.values():
     if p.poll() is None:
      try:os.killpg(p.pid,signal.SIGTERM)
      except ProcessLookupError:pass
   return
 def guard(self):
  if self.stop.is_set() or not self.snapshot_resource():raise ResourceStop(self.resource_error or "resource guard")
  for n,p in self.procs.items():check(p.poll() is None,f"{n} exited; inspect private log")
 def file_report(self):
  self.report["elapsed_seconds"]=round(time.monotonic()-self.start,3)
  with self.lock:self.report["resources"]={"sample_count":self.samples,"memory_total_kib":self.total_memory_kib,"min_available_kib":self.min_mem_available,"peak_system_used_fraction":round(self.peak_used_frac,5),"peak_aggregate_owned_rss_kib":self.max_total_rss,"per_process":{n:dict(st) for n,st in self.stats.items()},"threshold_maximum_used_fraction":.7,"disk_total_bytes":self.disk_total_bytes,"min_disk_available_bytes":self.min_disk_available_bytes,"minimum_disk_available_bytes":max(1024**3,(self.disk_total_bytes or 0)*.30)}
  tmp=self.path/"report.tmp";tmp.write_text(json.dumps(self.report,indent=2,sort_keys=True)+"\n")
  with tmp.open("rb") as f:os.fsync(f.fileno())
  tmp.replace(self.path/"report.json")
  fd=os.open(self.path,os.O_RDONLY);os.fsync(fd);os.close(fd)
 def stage(self,stage):
  self.report["stage"]=stage;self.file_report();print(f"{time.strftime('%H:%M:%S')} {stage}: {self.report['status']}",flush=True)
 def exec(self,args,timeout=90,read=False):
  self.guard()
  res=subprocess.run([str(x) for x in args],cwd=BASE,capture_output=True,text=True,timeout=timeout,check=False)
  self.guard()
  if res.returncode:
   # Only local private exception output. Avoid command/invoice arguments.
   msg=(res.stderr.strip() or res.stdout.strip())[-500:]
   raise LabFailure(f"native RPC failed: {res.returncode}: {msg}")
  return res.stdout.strip()
 def spawn(self,n,args):
  self.guard()
  f=(self.path/f"{n}.stdout.log").open("xb");self.handles.append(f)
  env=os.environ.copy();env["HOME"]=str(self.path);env["GOMAXPROCS"]="2";env["GOMEMLIMIT"]="180MiB"
  p=subprocess.Popen([str(x) for x in args],cwd=BASE,env=env,stdout=f,stderr=subprocess.STDOUT,start_new_session=True)
  with self.lock:self.procs[n]=p;self.cmds[n]=list(map(str,args))
 def btc(self,*args,raw=False):
  cmd=[CORE/"bitcoin-cli","-regtest",f"-datadir={self.path/'bitcoin'}","-rpcconnect=127.0.0.1",f"-rpcport={self.ports['bitcoin'][0]}","-rpcuser=quorum",f"-rpcpassword={self.secret}",*args]
  text=self.exec(cmd)
  if raw:return text
  return json.loads(text,parse_float=decimal.Decimal)
 def miner(self,*args,raw=False):return self.btc("-rpcwallet=quorum2-transport-miner",*args,raw=raw)
 def ln(self,n,*args):
  check(n in NODES,"unexpected local LND node")
  d=self.path/n;rpc,p2p=self.ports[n]
  text=self.exec([LND/"lncli",f"--lnddir={d}","--network=regtest",f"--rpcserver=127.0.0.1:{rpc}",f"--tlscertpath={d/'tls.cert'}",f"--macaroonpath={d/'data/chain/bitcoin/regtest/admin.macaroon'}",*args])
  return json.loads(text)
 def wait(self,label,f,seconds=120):
  end=time.monotonic()+seconds;last=None
  while time.monotonic()<end:
   self.guard()
   try:
    if result:=f(): return result
   except ResourceStop:raise
   except (LabFailure,ValueError,subprocess.TimeoutExpired) as e:last=e
   time.sleep(.5)
  raise LabFailure(f"{label} readiness expired; {last}")
 def core_chain(self):
  c=self.btc("getblockchaininfo");check(c["chain"]=="regtest","wrong chain")
  check(self.btc("getnetworkinfo")["connections"]==0 and self.btc("getpeerinfo")==[],"Bitcoin external peer refused")
  return c
 def node_info(self,n):
  i=self.ln(n,"getinfo");check(len(i["chains"])==1 and i["chains"][0]["network"]=="regtest","wrong LND network")
  check(PUB.fullmatch(i["identity_pubkey"]),"bad LND node ID");return i
 def start_network(self):
  self.stage("start_core");self.guard()
  rpc=self.ports["bitcoin"][0];d=self.path/"bitcoin"
  self.spawn("bitcoin",[CORE/"bitcoind","-regtest",f"-datadir={d}","-server=1","-listen=0","-connect=0","-dnsseed=0","-discover=0","-listenonion=0",f"-rpcbind=127.0.0.1:{rpc}","-rpcallowip=127.0.0.1",f"-rpcport={rpc}","-rpcuser=quorum",f"-rpcpassword={self.secret}","-fallbackfee=0.0002","-txindex=1","-dbcache=64","-printtoconsole=1","-daemon=0"])
  check(self.wait("Core",self.core_chain)["blocks"]==0,"not fresh chain")
  self.stage("start_lnd")
  # Start in groups of four, guard before/after each process and wallet readiness.
  for i in range(0,len(NODES),4):
   batch=NODES[i:i+4]
   for n in batch:
    nrpc,np2p=self.ports[n];d=self.path/n
    self.spawn(n,[LND/"lnd",f"--lnddir={d}","--bitcoin.active","--bitcoin.regtest","--bitcoin.node=bitcoind",f"--bitcoind.rpchost=127.0.0.1:{rpc}","--bitcoind.rpcuser=quorum",f"--bitcoind.rpcpass={self.secret}","--bitcoind.rpcpolling","--bitcoind.blockpollinginterval=250ms","--bitcoind.txpollinginterval=250ms",f"--listen=127.0.0.1:{np2p}",f"--rpclisten=127.0.0.1:{nrpc}","--norest","--nobootstrap","--noseedbackup","--tlsdisableautofill","--tlsextraip=127.0.0.1","--trickledelay=1000","--gossip.sub-batch-delay=250ms","--debuglevel=warn"])
   for n in batch:self.wait(n,lambda n=n:self.node_info(n))
   self.report["native_lnd_ready"]=min(i+len(batch),len(NODES));self.file_report();print("native LND ready",self.report["native_lnd_ready"],"/",len(NODES),flush=True)
  self.verify_runtime(fresh=True)
 def verify_runtime(self,fresh=False):
  self.guard();check(set(self.procs)=={"bitcoin",*NODES},"native process roster mismatch")
  self.core_chain()
  for n,p in self.procs.items():
   cmdline=Path(f"/proc/{p.pid}/cmdline").read_bytes().rstrip(b"\0").decode().split("\0")
   check(cmdline==self.cmds[n],"process command line mismatch")
  infos={n:self.node_info(n) for n in NODES}
  keys={n:i["identity_pubkey"] for n,i in infos.items()};check(len(set(keys.values()))==len(NODES),"duplicate LND identities")
  for n in NODES:
   peers=self.ln(n,"listpeers").get("peers",[])
   expected=set(keys.values()) if not fresh else set()
   check(all(p["pub_key"] in expected and p.get("address","").startswith("127.0.0.1:") for p in peers),"external or unexpected Lightning peer")
   if fresh:
    check(integer(self.ln(n,"walletbalance")["total_balance"])==0,"not fresh wallet")
    check(not self.ln(n,"listchannels").get("channels",[]) and not self.ln(n,"pendingchannels").get("pending_open_channels",[]),"preexisting channels")
  self.report["native_socket_count"]=verify_sockets([p.pid for p in self.procs.values()])
  self.report["native_loopback_verified"]=True
  self.report["distinct_node_count"]=len(set(keys.values()))
  self.report["node_identity_fingerprints"]={n:hashlib.sha256(bytes.fromhex(k)).hexdigest() for n,k in keys.items()}
  self.report["core_version"]=self.btc("getnetworkinfo")["subversion"];self.report["lnd_versions"]=sorted(set(i["version"] for i in infos.values()))
  self.keys=keys;self.file_report()
 def mine(self,n):
  self.core_chain();a=self.miner("getnewaddress",raw=True);check(a.startswith("bcrt1"),"wrong test address")
  h=self.btc("generatetoaddress",n,a);check(len(h)==n and all(TXID.fullmatch(x) for x in h),"wrong block count")
 def fund(self):
  self.stage("fund_fresh_wallets");self.btc("createwallet","quorum2-transport-miner");self.mine(105)
  for n in NODES:self.wait(f"{n} synced",lambda n=n:self.node_info(n)["synced_to_chain"])
  for n in ACTORS:
   a=self.ln(n,"newaddress","p2wkh")["address"];check(a.startswith("bcrt1"),"wrong test funding address")
   # One funding attempt per actor; journal before RPC.
   self.report["funding"].append({"actor":n,"sat":WALLET_FUND,"state":"ATTEMPT_RESERVED"});self.file_report()
   tx=self.miner("sendtoaddress",a,format(decimal.Decimal(WALLET_FUND)/100_000_000,"f"),raw=True)
   check(TXID.fullmatch(tx),"funding txid absent; no retry")
   self.report["funding"][-1].update(state="SUBMITTED",transaction_sha256=hashlib.sha256(bytes.fromhex(tx)).hexdigest());self.file_report()
  self.mine(6)
  for n in ACTORS:self.wait(f"{n} funded",lambda n=n:integer(self.ln(n,"walletbalance")["confirmed_balance"])>=WALLET_FUND)
  self.report["wallet_funding_sat"]=sum(x["sat"] for x in self.report["funding"]);check(self.report["wallet_funding_sat"]==len(ACTORS)*WALLET_FUND,"funding cap mismatch")
 def channels(self,n):return self.ln(n,"listchannels").get("channels",[])
 def pair(self,n):
  a=self.channels(n);b=[c for c in self.channels("router") if c["remote_pubkey"]==self.keys[n]]
  check(len(a)==len(b)==1 and a[0]["remote_pubkey"]==self.keys["router"],"wrong star edges")
  a,b=a[0],b[0];check(a["active"] and b["active"] and a["channel_point"]==b["channel_point"],"inactive/mismatched funding point")
  check(integer(a["capacity"])==integer(b["capacity"])==CAPACITY,"capacity mismatch")
  for ch in(a,b):check(not ch.get("pending_htlcs") and integer(ch["unsettled_balance"])==0,"unsettled channel")
  check(integer(a["local_balance"])==integer(b["remote_balance"]) and integer(a["remote_balance"])==integer(b["local_balance"]),"balance reciprocity")
  return a,b
 def open_channels(self):
  self.stage("open_channels")
  for n in ACTORS:
   self.report["channel_open_calls"].append({"actor":n,"state":"ATTEMPT_RESERVED"});self.file_report()
   self.ln(n,"openchannel",f"--node_key={self.keys['router']}",f"--connect=127.0.0.1:{self.ports['router'][1]}",f"--local_amt={CAPACITY}",f"--push_amt={PUSH}","--sat_per_vbyte=2")
   self.report["channel_open_calls"][-1]["state"]="SUBMITTED";self.file_report()
   self.mine(10)
   self.wait(f"{n} active channel",lambda n=n:self.pair(n),seconds=120)
   self.report["channel_open_calls"][-1]["state"]="ACTIVE";self.file_report()
   print("active channels",len(self.report["channel_open_calls"]),"/",len(ACTORS),flush=True)
  self.verify_runtime()
  check(len(self.channels("router"))==len(ACTORS),"wrong router channel count")
  proofs=[];before={}
  for n in ACTORS:
   a,b=self.pair(n);txid,idx=a["channel_point"].rsplit(":",1);check(TXID.fullmatch(txid) and idx.isdigit(),"bad funding point")
   t=self.btc("getrawtransaction",txid,"true");outputs=[x for x in t["vout"] if x["n"]==int(idx)]
   check(t["confirmations"]>=1 and len(outputs)==1 and sats(outputs[0]["value"])==CAPACITY and outputs[0]["scriptPubKey"]["type"]=="witness_v0_scripthash","actual Core funding proof mismatch")
   proofs.append({"actor":n,"funding_point_fingerprint":hashlib.sha256(a["channel_point"].encode()).hexdigest(),"confirmations":t["confirmations"],"capacity_sat":CAPACITY})
   before[n]={"local_sat":integer(a["local_balance"]),"remote_sat":integer(a["remote_balance"]),"local_reserve_sat":integer(a["local_chan_reserve_sat"]),"remote_reserve_sat":integer(b["local_chan_reserve_sat"])}
   check(before[n]["local_sat"]-before[n]["local_reserve_sat"]>=PAYMENT+FEE_CAP and before[n]["remote_sat"]-before[n]["remote_reserve_sat"]>=PAYMENT,"bidirectional liquidity insufficient")
  check(len({x["funding_point_fingerprint"] for x in proofs})==len(ACTORS),"duplicate funding point")
  self.report["funding_proofs"]=proofs;self.report["channel_capacity_total_sat"]=len(ACTORS)*CAPACITY;self.report["before_channels"]=before;self.file_report()
 def payments(self):
  self.stage("verify_routes")
  ring=[(a,ACTORS[(i+1)%len(ACTORS)]) for i,a in enumerate(ACTORS)]
  def route(a,b):
   rows=self.ln(a,"queryroutes",self.keys[b],PAYMENT).get("routes",[])
   return any([h["pub_key"] for h in x["hops"]]==[self.keys["router"],self.keys[b]] for x in rows)
  for a,b in ring:self.wait(f"route {a} -> {b}",lambda a=a,b=b:route(a,b),seconds=120)
  self.report["preflight_routes_verified"]=len(ring);self.file_report();self.stage("settle_ring")
  hashes=set();fee_total=0
  for a,b in ring:
   self.guard(); check(route(a,b),"route changed before sending")
   s_before=integer(self.pair(a)[0]["local_balance"]);r_before=integer(self.pair(b)[0]["local_balance"])
   invoice=self.ln(b,"addinvoice",f"--amt={PAYMENT}","--memo=isolated-native2-transport-ring")
   encoded=invoice["payment_request"];check(encoded.startswith("lnbcrt"),"non-Regtest invoice")
   d=self.ln(a,"decodepayreq",encoded);h=d["payment_hash"]
   check(TXID.fullmatch(h) and h not in hashes and d["destination"]==self.keys[b] and integer(d["num_satoshis"])==PAYMENT,"invoice mismatch")
   check(self.ln(b,"lookupinvoice",h)["state"]=="OPEN","not unpaid test invoice")
   hashes.add(h)
   rec={"sender":a,"receiver":b,"payment_hash_fingerprint":hashlib.sha256(bytes.fromhex(h)).hexdigest(),"amount_sat":PAYMENT,"state":"ATTEMPT_RESERVED"};self.report["payments"].append(rec);self.file_report()
   # Never retry; if RPC errors after send, preserve journal and stop.
   self.ln(a,"payinvoice","--force",f"--fee_limit={FEE_CAP}","--timeout=45s","--json",encoded)
   received=self.ln(b,"lookupinvoice",h)
   sent=[p for p in self.ln(a,"listpayments").get("payments",[]) if p.get("payment_hash")==h and p.get("status")=="SUCCEEDED"]
   check(received["state"]=="SETTLED" and integer(received["amt_paid_sat"])==PAYMENT and len(sent)==1,"actual sender/recipient evidence missing")
   p=sent[0];fee=integer(p["fee_msat"])
   check(integer(p["value_sat"])==PAYMENT and fee<=FEE_CAP*1000,"payment fee/value mismatch")
   routes=[[x["pub_key"] for x in o["route"]["hops"]] for o in p["htlcs"] if o["status"]=="SUCCEEDED"]
   check(routes and all(x==[self.keys["router"],self.keys[b]] for x in routes),"wrong actual payment path")
   s_after=integer(self.pair(a)[0]["local_balance"]);r_after=integer(self.pair(b)[0]["local_balance"])
   debit=s_before-s_after;credit=r_after-r_before
   check(credit==PAYMENT and PAYMENT+fee//1000<=debit<=PAYMENT+(fee+999)//1000,"actual channel payment delta differs")
   rec.update(state="PASS",sender_state="SUCCEEDED",receiver_state="SETTLED",fee_msat=fee,route_hops=2,source_delta_sat=debit,recipient_delta_sat=credit)
   self.file_report();fee_total+=fee;print("settled",len(self.report["payments"]),"/",len(ring),flush=True)
  self.verify_runtime()
  after={n:integer(self.pair(n)[0]["local_balance"]) for n in ACTORS};before=self.report["before_channels"]
  # Every participant has made one payment and accepted one payment.
  for n in ACTORS:
   row=next(x for x in self.report["payments"] if x["sender"]==n)
   diff=before[n]["local_sat"]-after[n]
   check(diff==row["source_delta_sat"]-PAYMENT,"final participant balance mismatch")
  self.report.update(after_actor_local_sat=after,payments_verified=len(ring),distinct_payment_hashes=len(hashes),total_recipient_delta_sat=len(ring)*PAYMENT,total_routing_fee_msat=fee_total,total_actor_net_debit_sat=sum(before[n]["local_sat"]-after[n] for n in ACTORS),all_actors_sent_received=True)
 def close(self):
  self.monitor_done.set()
  if self.monitor.is_alive():self.monitor.join(timeout=3)
  try:self.snapshot_resource()
  except Exception:pass
  for n,p in reversed(list(self.procs.items())):
   if p.poll() is None:
    try:os.killpg(p.pid,signal.SIGTERM)
    except ProcessLookupError:pass
  for n,p in self.procs.items():
   try:p.wait(timeout=10)
   except subprocess.TimeoutExpired:
    try:os.killpg(p.pid,signal.SIGKILL)
    except ProcessLookupError:pass
    p.wait(timeout=5)
  for f in self.handles:f.close()
  self.report["all_child_processes_stopped"]=all(p.poll() is not None for p in self.procs.values());self.file_report()
def main():
 a=argparse.ArgumentParser();a.add_argument("--verify-only",action="store_true");a.add_argument("--yes-regtest",action="store_true");args=a.parse_args()
 hashes=release_manifest()
 total,available=meminfo()
 print(json.dumps({"upstream_sha256":hashes,"memory_total_kib":total,"memory_available_kib":available,"actual_lnd_target":len(NODES),"capacity_sat":CAPACITY*len(ACTORS),"wallet_funding_sat":WALLET_FUND*len(ACTORS),"planned_ring_payments":len(ACTORS),"regtest_only":True},indent=2),flush=True)
 if args.verify_only:return 0
 if not args.yes_regtest:a.error("explicit fictional Regtest confirmation required")
 check(available>=total*MIN_AVAILABLE_FRACTION,"not enough memory before reservation")
 disk=os.statvfs(RESULT.parent);check(disk.f_frsize*disk.f_bavail>max(2*1024**3,disk.f_frsize*disk.f_blocks*MIN_AVAILABLE_FRACTION),"disk preflight failed (>2GiB and 30% required)")
 os.umask(0o077);p=RESULT;p.mkdir(mode=0o700) # one attempt, no reset, no reuse
 lab=Lab(p,hashes);lab.file_report();lab.monitor.start()
 try:
  lab.start_network();lab.fund();lab.open_channels();lab.payments()
  lab.report.update(status="PASS_REGTEST_2_ACTOR_TRANSPORT_RING",stage="complete",finished_at=utc());lab.file_report();print("PASS",flush=True);return 0
 except BaseException as e:
  lab.report.update(status="STOP_RESOURCE_NO_RETRY" if isinstance(e,ResourceStop) or lab.stop.is_set() else "STOP_NO_RETRY",finished_at=utc(),error_class=type(e).__name__,reason=lab.resource_error)
  (p/"exception.private.txt").write_text(traceback.format_exc());lab.file_report();print(f"STOP: {type(e).__name__}; inspect private report",flush=True);return 1
 finally:lab.close()
if __name__=="__main__":raise SystemExit(main())
