#!/usr/bin/env python3
"""N01 orchestration only: fixed fresh local Regtest, Rust case and signer.
Reuse the pinned native transport monitor; no real wallets, external peers,
auto-retry, public Nostr activity, or arbitrary payout profiles.
"""
import argparse
import decimal
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import selectors
import subprocess
import sys
import time
import traceback

ROOT=Path(__file__).resolve().parents[2]
SOURCE=ROOT/"experiments/satsisquorum-native/native2.py"
PRINCIPAL=50_000_000
FEE=2_000
REWARD=7_142
SEATS=7
JURORS=tuple(f"juror{i:02d}" for i in range(1,SEATS+1))
PREFIX="SatsIsfactory synthetic Regtest reward proof v1: "
MAX_LINE=262144


def check(ok,why):
    if not ok: raise RuntimeError(why)


def canonical(obj):
    return json.dumps(obj,sort_keys=True,separators=(",",":"),ensure_ascii=False)


def save(path,obj):
    data=canonical(obj)+"\n"
    with path.open("x",encoding="utf-8") as f:
        f.write(data);f.flush();os.fsync(f.fileno())


def digest(path):
    with path.open("rb") as f:return hashlib.file_digest(f,"sha256").hexdigest()


def transport(binpath):
    spec=importlib.util.spec_from_file_location("n01_pinned_transport",SOURCE)
    check(spec is not None and spec.loader is not None,"native transport unavailable")
    m=importlib.util.module_from_spec(spec);spec.loader.exec_module(m)
    # Fixed local star, reusing native2 guard, pin checks, setup and shutdown.
    m.BASE=binpath
    m.CORE=binpath/"bitcoin-32.1/bin";m.LND=binpath/"lnd-linux-amd64-v0.21.8-beta"
    m.ARCHIVES={"core":(binpath/"bitcoin-32.1-x86_64-linux-gnu.tar.gz",binpath/"SHA256SUMS.core"),
                "lnd":(binpath/"lnd-linux-amd64-v0.21.8-beta.tar.gz",binpath/"manifest-lnd.txt")}
    m.BINARY_PINS={m.CORE/"bitcoind":"580ac61190154da31aac3f82d13c4254ef453d70e1bf2c39d338dac5129c92ac",
                   m.CORE/"bitcoin-cli":"83dad233fb62b1b2931efd446f7c66fe02585055143e0f0087c742732c75b52d",
                   m.LND/"lnd":"daa1a6c0c1c83fd48cc6f283b39ce6882828ecb00205dd03ecd3c539545677e8",
                   m.LND/"lncli":"5674a245ff3a3a0edca1483689222bdd3d013c09870c1cf08e875341808a7f2d"}
    m.ACTORS=("buyer",*JURORS);m.NODES=("router",*m.ACTORS)
    m.CAPACITY=200_000;m.PUSH=80_000;m.WALLET_FUND=300_000;m.PAYMENT=REWARD;m.FEE_CAP=100
    return m


class Session:
    def __init__(self,rust,work):
        self.err=(work/"rust.private.log").open("xb")
        self.p=subprocess.Popen([str(rust),"--local-regtest-session"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=self.err,bufsize=0)
        self.rust=rust
    def step(self,stage,data,expected,guard):
        guard();check(self.p.poll() is None,"Rust ceremony closed")
        packet=(canonical({"stage":stage,"data":data})+"\n").encode()
        check(self.p.stdin.write(packet)==len(packet),"partial Rust request; stop")
        self.p.stdin.flush()
        deadline=time.monotonic()+30
        line=bytearray()
        with selectors.DefaultSelector() as sel:
            sel.register(self.p.stdout,selectors.EVENT_READ)
            while b"\n" not in line:
                guard();check(time.monotonic()<deadline,"Rust stage timeout; stop")
                if not sel.select(.5):continue
                chunk=os.read(self.p.stdout.fileno(),4096)
                check(chunk,"Rust ended before expected response")
                line.extend(chunk);check(len(line)<=MAX_LINE,"Rust stage response too large")
        check(line.count(b"\n")==1,"unexpected multiple Rust responses")
        msg=json.loads(line)
        check(set(msg)=={"stage","data"} and msg["stage"]==expected,"Rust stage mismatch")
        return msg["data"]
    def close(self):
        if self.p.poll() is None:
            self.p.terminate()
            try:self.p.wait(5)
            except subprocess.TimeoutExpired:self.p.kill();self.p.wait(5)
        self.err.close()

def independent_rust(rust,flag,path):
    r=subprocess.run([str(rust),flag,str(path)],capture_output=True,timeout=30,check=False,text=True)
    check(r.returncode==0 and len(r.stdout)<=MAX_LINE,"independent Rust readback failed")
    return json.loads(r.stdout)

def verify_output(m,dec,txid,vout,sequence,outputs):
    check(len(dec["vin"])==1 and dec["vin"][0]["txid"]==txid and dec["vin"][0]["vout"]==vout and
          dec["vin"][0]["sequence"]==sequence and dec["version"]==2,"decoded candidate input mismatch")
    actual=[[m.sats(o["value"]),o["scriptPubKey"]["hex"]] for o in dec["vout"]]
    check(actual==outputs,"decoded candidate outputs mismatch")

def execute(m,lab,rust,work):
    # Reuse actual Core + nine LND local processes. No transport ring payments.
    lab.start_network();lab.fund();lab.open_channels();lab.verify_runtime()
    sess=Session(rust,work)
    try:
        # Distinct LND node keys are now observed and fixed in prefunding agreement.
        p=sess.step("local_regtest_roster",{"network":"regtest","lnd_keys":[lab.keys[n] for n in JURORS]},"prefunding",lab.guard)
        save(work/"prefunding.private.json",p)
        script=independent_rust(rust,"--verify-prefunding",work/"prefunding.private.json")
        check(script==p["core_script"],"prefunding readback differs")
        lab.report.update(case_commitment=p["commitment"],prefunding_verified=True,prefunding_sha256=digest(work/"prefunding.private.json"))
        lab.stage("prefunding_core_decode")
        decoded=lab.btc("decodescript",script["script"])
        address=decoded["segwit"]["address"]
        check(address.startswith("bcrt1") and lab.btc("validateaddress",address)["scriptPubKey"]==script["script_pub_key"],"Core prefunding script differs")
        blank=lab.btc("createrawtransaction","[]",json.dumps({address:format(decimal.Decimal(PRINCIPAL+FEE)/100_000_000,"f")}),raw=True)
        funded=lab.miner("fundrawtransaction",blank,'{"fee_rate":2,"replaceable":false}')
        signed=lab.miner("signrawtransactionwithwallet",funded["hex"])
        check(signed["complete"] is True,"test wallet funding signature missing")
        raw=signed["hex"];decoded=lab.btc("decoderawtransaction",raw)
        check(decoded["vin"] and all(v.get("txinwitness") and not v.get("scriptSig",{}).get("hex","") for v in decoded["vin"]),"funding inputs must be native witness")
        outs=[o for o in decoded["vout"] if o["scriptPubKey"]["hex"]==script["script_pub_key"] and m.sats(o["value"])==PRINCIPAL+FEE]
        check(len(outs)==1,"unique funded script expected")
        txid=decoded["txid"];vout=outs[0]["n"]
        fee=m.sats(funded["fee"])
        inputs=sum(m.sats(lab.btc("getrawtransaction",x["txid"],"true")["vout"][x["vout"]]["value"]) for x in decoded["vin"])
        check(inputs-sum(m.sats(o["value"]) for o in decoded["vout"])==fee,"funding fee independent readback differs")
        candidate={"network":"regtest","txid":txid,"vout":vout,"amount_sats":PRINCIPAL+FEE,"script_pub_key":script["script_pub_key"]}
        prep=sess.step("funding_candidate",candidate,"prefunded_templates",lab.guard)
        save(work/"prefunded-templates.private.json",prep)
        t=p["terms"]
        for name,expected in [("seller",[[PRINCIPAL,t["seller_output"]]]),("buyer",[[PRINCIPAL,t["buyer_output"]]])]:
            info=prep[name+"_template"]; d=lab.btc("decoderawtransaction",info["stripped"])
            check(d["txid"]==info["txid"],"unsigned template TXID mismatch")
            verify_output(m,d,txid,vout,4294967294,expected)
        recover=lab.btc("decoderawtransaction",prep["joint_recovery"]["raw"])
        check(recover["txid"]==prep["joint_recovery"]["txid"],"joint recovery TXID mismatch")
        verify_output(m,recover,txid,vout,6,t["recovery_outputs"])
        lab.report.update(prefunded_templates_verified=True,funding_fee_sat=fee,funding_candidate_fingerprint=hashlib.sha256(bytes.fromhex(txid)).hexdigest())
        check(lab.btc("testmempoolaccept",json.dumps([raw]))[0]["allowed"] is True,"funding rejected")
        lab.stage("ESCROW_FUNDING_ATTEMPT_RESERVED")
        check(lab.btc("sendrawtransaction",raw,raw=True)==txid,"funding TXID differs; do not retry")
        lab.mine(1)
        tx=lab.btc("getrawtransaction",txid,"true");utxo=lab.btc("gettxout",txid,vout,"true")
        check(tx["confirmations"]>=1 and utxo and m.sats(utxo["value"])==PRINCIPAL+FEE and
              utxo["scriptPubKey"]["hex"]==script["script_pub_key"],"funding readback differs")
        f={**candidate,"synthetic_not_broadcast":False,"confirmations":tx["confirmations"]}
        lab.report.update(escrow_funding_confirmed=True,funding_confirmations=tx["confirmations"])
        lab.stage("funding_confirmed_close_review")
        closed=sess.step("funding_observation",f,"closed_case_and_candidate",lab.guard)
        b=closed["bundle"];spend=closed["spend"]
        save(work/"closed-case.private.json",b)
        read=independent_rust(rust,"--verify",work/"closed-case.private.json")
        check(read["case_commitment"]==p["commitment"] and read["outcome"]=="seller" and read["verified_reviews"]==7 and
              read["review_credit_sats"]==49_994 and read["unused_budget_sats"]==6,"closed case readback differs")
        d=lab.btc("decoderawtransaction",spend["raw"])
        check(d["txid"]==spend["txid"]==prep["seller_template"]["txid"] and
              d["vin"][0]["txinwitness"][-1]==script["script"],"case-linked payout witness differs")
        verify_output(m,d,txid,vout,4294967294,[[PRINCIPAL,t["seller_output"]]])
        # Recovery is an independently pre-agreed alternative, not a directional verdict.
        check(lab.btc("testmempoolaccept",json.dumps([prep["joint_recovery"]["raw"]]))[0]["allowed"] is False,"recovery accepted before agreed delay")
        result=lab.btc("testmempoolaccept",json.dumps([spend["raw"]]))[0]
        check(result["allowed"] is True and result["txid"]==spend["txid"],"closed-case payout rejected")
        lab.report.update(closed_case_verified=True,closed_case_sha256=digest(work/"closed-case.private.json"),closure_event=b["closure"]["id"],payout_candidate_fingerprint=hashlib.sha256(bytes.fromhex(spend["txid"])).hexdigest())
        lab.stage("ESCROW_PAYOUT_ATTEMPT_RESERVED")
        check(lab.btc("sendrawtransaction",spend["raw"],raw=True)==spend["txid"],"payout TXID differs; no retry")
        lab.mine(1)
        actual=lab.btc("getrawtransaction",spend["txid"],"true")
        verify_output(m,actual,txid,vout,4294967294,[[PRINCIPAL,t["seller_output"]]])
        check(actual["confirmations"]>=1 and actual["vin"][0]["txinwitness"][-1]==script["script"],"confirmed payout differs")
        spent=lab.btc("gettxout",txid,vout,"true",raw=True)
        check(not spent or json.loads(spent) is None,"funding output still unspent")
        pf={"network":"regtest","txid":actual["txid"],"confirmations":actual["confirmations"],"funding_txid":txid,"funding_vout":vout,
            "output_sat":m.sats(actual["vout"][0]["value"]),"output_script":actual["vout"][0]["scriptPubKey"]["hex"],
            "fee_sat":PRINCIPAL+FEE-m.sats(actual["vout"][0]["value"]),"funding_spent":True}
        check(pf["fee_sat"]==FEE,"settlement fee mismatch")
        lab.report.update(escrow_payout_confirmed=True,principal_paid_sat=PRINCIPAL,payout_fee_sat=FEE,payout_vsize=actual["vsize"])
        lab.stage("verified_principal_waiting_reward_proofs")
        # Every invoice decoded and open before the complete proof batch.
        refs=[];invoices={}
        for seat,n in enumerate(JURORS,1):
            lab.verify_runtime()
            inv=lab.ln(n,"addinvoice",f"--amt={REWARD}","--memo=N01-local-synthetic-review")["payment_request"]
            check(inv.startswith("lnbcrt"),"non-Regtest invoice")
            dd=lab.ln("buyer","decodepayreq",inv);h=dd["payment_hash"]
            check(m.TXID.fullmatch(h) and h not in {r["payment_hash"] for r in refs} and
                  dd["destination"]==lab.keys[n] and m.integer(dd["num_satoshis"])==REWARD,"invoice differs from fixed seat")
            check(lab.ln(n,"lookupinvoice",h)["state"]=="OPEN","not unpaid test invoice")
            refs.append({"seat":seat,"lnd_key":lab.keys[n],"payment_hash":h,"amount_sat":REWARD});invoices[n]=inv
        # The Rust stage consumes payout then invoice references before responding.
        # Send both in sequence on the same held ephemeral-key session.
        packet=(canonical({"stage":"payout_observation","data":pf})+"\n").encode()
        check(sess.p.stdin.write(packet)==len(packet),"partial payout observation; stop");sess.p.stdin.flush()
        events=sess.step("invoice_references",refs,"case_scoped_reward_events",lab.guard)
        proofs=[]
        for n,event in zip(JURORS,events):
            signature=lab.ln(n,"signmessage","--msg="+PREFIX+event["id"])["signature"]
            proofs.append({"event_id":event["id"],"lnd_pubkey":lab.keys[n],"signature":signature})
        rb=sess.step("lnd_key_proofs",proofs,"reward_binding_readback",lab.guard)
        save(work/"reward-evidence.private.json",rb["evidence"])
        independent=independent_rust(rust,"--verify-reward-evidence",work/"reward-evidence.private.json")
        check(independent==rb["verification"] and independent["verified_distinct_reward_bindings"]==SEATS and
              independent["verified_distinct_lnd_key_proofs"]==SEATS and independent["payment_authorized"] is False,"reward proof readback differs")
        check(sess.p.wait(timeout=10)==0,"Rust session did not finish normally")
        lab.report.update(reward_bindings_verified=SEATS,lnd_key_proofs_verified=SEATS,reward_evidence_sha256=digest(work/"reward-evidence.private.json"))
        lab.stage("reward_batch_verified_before_payment")
        def route(n):
            return any([h["pub_key"] for h in row["hops"]]==[lab.keys["router"],lab.keys[n]]
                       for row in lab.ln("buyer","queryroutes",lab.keys[n],REWARD).get("routes",[]))
        for n in JURORS:lab.wait(f"route buyer -> {n}",lambda n=n:route(n),seconds=120)
        buyer_before=m.integer(lab.pair("buyer")[0]["local_balance"])
        recipient_before={n:m.integer(lab.pair(n)[0]["local_balance"]) for n in JURORS}
        check(buyer_before-m.integer(lab.pair("buyer")[0]["local_chan_reserve_sat"])>=SEATS*(REWARD+m.FEE_CAP),"aggregate user-funded reward capacity insufficient")
        lab.stage("settle_seven_verified_reward_invoices")
        for n,ref in zip(JURORS,refs):
            h=ref["payment_hash"];inv=invoices[n]
            check(route(n) and lab.ln(n,"lookupinvoice",h)["state"]=="OPEN","route or invoice changed; stop")
            r0=m.integer(lab.pair(n)[0]["local_balance"]);s0=m.integer(lab.pair("buyer")[0]["local_balance"])
            pay={"seat":ref["seat"],"case_commitment":p["commitment"],"payment_hash_fingerprint":hashlib.sha256(bytes.fromhex(h)).hexdigest(),
                 "recipient_identity_fingerprint":hashlib.sha256(bytes.fromhex(lab.keys[n])).hexdigest(),"amount_sat":REWARD,"state":"ATTEMPT_RESERVED"}
            lab.report["payments"].append(pay);lab.file_report()
            lab.ln("buyer","payinvoice","--force",f"--fee_limit={m.FEE_CAP}","--timeout=45s","--json",inv)
            received=lab.ln(n,"lookupinvoice",h)
            sent=[z for z in lab.ln("buyer","listpayments").get("payments",[]) if z["payment_hash"]==h and z["status"]=="SUCCEEDED"]
            check(received["state"]=="SETTLED" and m.integer(received["amt_paid_sat"])==REWARD and len(sent)==1,"actual sender/receiver readback missing; no retry")
            fee_msat=m.integer(sent[0]["fee_msat"])
            check(m.integer(sent[0]["value_sat"])==REWARD and fee_msat<=m.FEE_CAP*1000,"actual reward amount or fee exceeds cap")
            routes=[[h["pub_key"] for h in o["route"]["hops"]] for o in sent[0]["htlcs"] if o["status"]=="SUCCEEDED"]
            check(routes and all(row==[lab.keys["router"],lab.keys[n]] for row in routes),"wrong local route")
            credit=m.integer(lab.pair(n)[0]["local_balance"])-r0;debit=s0-m.integer(lab.pair("buyer")[0]["local_balance"])
            check(credit==REWARD and REWARD+fee_msat//1000<=debit<=REWARD+(fee_msat+999)//1000,"reward balance difference")
            pay.update(state="PASS",sender_state="SUCCEEDED",receiver_state="SETTLED",fee_msat=fee_msat,recipient_delta_sat=credit,payer_delta_sat=debit)
            lab.file_report()
        # Independent live readback after all sends, before stopping owned daemons.
        lab.verify_runtime()
        totals=lab.ln("buyer","listpayments").get("payments",[])
        check(len(totals)==SEATS and {z["payment_hash"] for z in totals}=={r["payment_hash"] for r in refs} and all(z["status"]=="SUCCEEDED" for z in totals),"unexpected payer records")
        for n,ref in zip(JURORS,refs):
            row=lab.ln(n,"lookupinvoice",ref["payment_hash"])
            check(row["state"]=="SETTLED" and m.integer(row["amt_paid_sat"])==REWARD and
                  m.integer(lab.pair(n)[0]["local_balance"])-recipient_before[n]==REWARD,"final independent receipt/balance readback differs")
        final_debit=buyer_before-m.integer(lab.pair("buyer")[0]["local_balance"])
        check(final_debit==sum(z["payer_delta_sat"] for z in lab.report["payments"]),"final payer debit does not reconcile")
        check(sum(m.integer(z["value_sat"]) for z in totals)==49_994,"final rewards differ")
        lab.report.update(status="PASS_REGTEST_N01_CASE_BOUND_5_OF_7",stage="complete",payment_count=SEATS,rewards_paid_sat=49_994,
                          unused_reward_budget_sat=6,actual_routing_fee_msat=sum(m.integer(z["fee_msat"]) for z in totals),
                          actual_payer_debit_sat=final_debit,final_receipt_readback_verified=True,
                          physical_truth_proven=False,human_independence_proven=False,mainnet_ready=False)
        lab.file_report()
    finally:sess.close()


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binaries",type=Path,required=True,help="Directory with checksum-pinned official archives and executables")
    parser.add_argument("--rust-bin",type=Path,required=True,help="Locked built case-binding executable")
    parser.add_argument("--work",type=Path,required=True,help="Fresh private result path; refuse if it exists")
    parser.add_argument("--verify-only",action="store_true")
    parser.add_argument("--yes-regtest",action="store_true")
    args=parser.parse_args()
    check(args.verify_only!=args.yes_regtest,"Choose exactly one plan or explicit local Regtest action")
    binpath=args.binaries.resolve(strict=True);rust=args.rust_bin.resolve(strict=True)
    check(rust.is_file() and os.access(rust,os.X_OK),"local Rust executable required")
    m=transport(binpath);hashes=m.release_manifest()
    work=args.work.absolute()
    check(not work.exists() and not work.is_symlink() and work.parent.is_dir(),"fresh absolute work path required")
    total,available=m.meminfo();disk=os.statvfs(work.parent)
    free=disk.f_frsize*disk.f_bavail;disk_total=disk.f_frsize*disk.f_blocks
    plan={"network":"regtest","case":"fixed 50m/5-of-7","native_LND_target":len(m.NODES),"memory_available_kib":available,"disk_free_bytes":free,
          "source_sha256":digest(Path(__file__)),"native_transport_sha256":digest(SOURCE),"rust_binary_sha256":digest(rust),"binary_pins":hashes,"real_funds":False}
    print(json.dumps(plan,indent=2),flush=True)
    if args.verify_only:return 0
    check(available>=total*.30 and free>max(2*1024**3,disk_total*.30),"resource preflight refused")
    os.umask(0o077);work.mkdir(mode=0o700)
    lab=m.Lab(work,hashes)
    lab.report.update(schema="satsisfactory-n01-native-local-v1",status="NOT_TESTED",scope="synthetic single case; 9 LND processes, 8 channels, Core; not independent people",
                      target_principal_sat=PRINCIPAL,target_budget_sat=50_000,rust_binary_sha256=digest(rust),runner_source_sha256=digest(Path(__file__)))
    lab.file_report();lab.monitor.start()
    try:
        execute(m,lab,rust,work);print("PASS: fixed N01 local Regtest case",flush=True);return 0
    except BaseException as e:
        lab.report.update(status="STOP_RESOURCE_NO_RETRY" if lab.stop.is_set() else "STOP_NO_RETRY",error_class=type(e).__name__,reason=lab.resource_error)
        (work/"exception.private.txt").write_text(traceback.format_exc(),encoding="utf-8")
        lab.file_report();print("STOP: inspect private original journal; no automatic retry",flush=True);return 1
    finally:lab.close()
if __name__=="__main__":sys.exit(main())
