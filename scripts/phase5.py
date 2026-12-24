#!/usr/bin/env python3
"""Linked 5/7 and 7/10 Regtest experiments; fixed local synthetic networks only.
No external endpoints, real funds, historical payout replay or automatic retries.
"""
from __future__ import annotations
import argparse
import copy
from contextlib import contextmanager
import hashlib
import json
from pathlib import Path
import secrets
import subprocess
import sys
import tempfile
import time

try:
    from . import independent_jurors as lnlab, rust_regtest as rust, jury_v2 as jury, escrow_v2 as escrow, rewards_v2 as rewards, lab
except ImportError:
    import independent_jurors as lnlab, rust_regtest as rust, jury_v2 as jury, escrow_v2 as escrow, rewards_v2 as rewards, lab

ROOT=Path(__file__).resolve().parents[1]
PROJECT="satsisfactory-phase5-regtest"
SCENARIOS={"seller-win":{"project":PROJECT,"journal":"phase5-linked-ledger","marker":"phase5-linked-v1","outcome":"seller","completed":7,"verdict":"seller_100","status":"PASS_REGTEST_LINKED_5_OF_7"},
           "no-quorum":{"project":"satsisfactory-phase5-noquorum-regtest","journal":"phase5-noquorum-ledger","marker":"phase5-noquorum-v1","outcome":"recovery","completed":4,"verdict":None,"status":"PASS_REGTEST_LINKED_NO_QUORUM"},
           "invalid-proof":{"project":"satsisfactory-phase5-invalid-proof-regtest","journal":"phase5-invalid-proof-ledger","marker":"phase5-invalid-proof-v1","outcome":"seller","completed":7,"verdict":"seller_100","status":"PASS_STOPPED_INVALID_PROOF","escrow_scenario":"seller-win"}}
# Fixed research profiles, not an arbitrary production payment surface.
# 10 basis points = 0.1% of the principal. A fixed per-seat integer amount
# leaves the rounding residue and absent seats unspent, never redistributed.
for prefix,amount,jury_size,quorum in (("50m",50_000_000,7,5),("1btc",100_000_000,10,7)):
    for variant,completed,verdict,outcome in (("seller-win",jury_size,"seller_100","seller"),("no-quorum",quorum-1,None,"recovery")):
        name=f"{prefix}-{variant}"
        SCENARIOS[name]={"project":f"satsisfactory-budget-{name}-regtest","journal":f"budget-{name}-ledger",
            "marker":f"budget-{name}-v1","outcome":outcome,"completed":completed,"verdict":verdict,
            "status":"PASS_REGTEST_BUDGET_LINKED" if verdict else "PASS_REGTEST_BUDGET_NO_QUORUM",
            "escrow_scenario":variant,"principal_sat":amount,"jury_size":jury_size,"quorum":quorum,"reward_basis_points":10}
SCHEMA="satsisfactory-phase5-linked-v1"
PROOF_PREFIX="SatsIsfactory synthetic Regtest reward proof v1: "


def require(ok,msg):
    if not ok: raise lnlab.JurorLabError(msg)


def profile(scenario):
    cfg=SCENARIOS[scenario]
    principal=cfg.get("principal_sat",100_000)
    q,n,_=jury.rules(principal)
    require(q==cfg.get("quorum",5) and n==cfg.get("jury_size",7),"profile violates signed-jury threshold")
    bp=cfg.get("reward_basis_points")
    budget=principal*bp//10_000 if bp is not None else 100_000
    per_seat=budget//n if bp is not None else 10_000
    require(0<per_seat and per_seat*n<=budget<=100_000,"budget exceeds synthetic verifier ceiling")
    return principal,n,q,budget,per_seat,bp


def plan(scenario="seller-win"):
    cfg=SCENARIOS[scenario];principal,n,q,budget,per_seat,bp=profile(scenario)
    expected=cfg["completed"]*per_seat
    return {"schema":SCHEMA,"target_network":"regtest","real_funds":False,"status":"OFFLINE_PLAN_ONLY",
            "project":cfg["project"],"principal_sat":principal,"escrow_fee_sat":2000,"quorum":q,"jury_size":n,
            "scenario":scenario,"reward_basis_points":bp,"reward_budget_sat":budget,"reward_per_seat_sat":per_seat,
            "rounding_residue_sat":budget-per_seat*n if bp is not None else None,
            "expected_reward_sat":expected,"expected_unspent_budget_sat":budget-expected,
            "receiver_count":cfg["completed"],"expected_actual_payments":0 if scenario=="invalid-proof" else cfg["completed"],
            "limit":"Synthetic signed jury votes generated in one test process, not real delivery, independent humans or atomic onchain/Lightning payment; network fees are separate"}


def paths(scenario="seller-win"):
    cfg=SCENARIOS[scenario]
    results=ROOT/"results"; journal=results/cfg["journal"]; shared=Path.home().resolve()/".satsisfactory"; marker=shared/cfg["marker"]
    for p in (results,shared,journal,marker):lnlab.plain_directory(p)
    return results,journal,shared,marker


@contextmanager
def docker_scope(scenario="seller-win"):
    # Fixed independent project; no externally selectable daemon, paths, or port.
    _,n,_,_,per_seat,_=profile(scenario)
    with lnlab.topology_scope(n,per_seat):
        old=(lnlab.PROJECT,lnlab.COMPOSE,lnlab.WALLET,lnlab.journal_paths)
        lnlab.PROJECT=SCENARIOS[scenario]["project"]
        lnlab.COMPOSE=["docker","compose","-p",lnlab.PROJECT,"-f",str(lnlab.COMPOSE_FILE)]
        lnlab.WALLET="satsisfactory-phase5-miner"
        lnlab.journal_paths=lambda:paths(scenario)
        try:yield
        finally:lnlab.PROJECT,lnlab.COMPOSE,lnlab.WALLET,lnlab.journal_paths=old


@contextmanager
def core_scope(config):
    # Reuse the already verified escrow code, but only on the same scoped
    # experiment's guarded Core. Never select the old five-container ledger.
    old=(lab.btc,lab.preflight,lab.verify_runtime_network,lab.WALLET)
    lab.btc=lnlab.btc; lab.preflight=lambda:lnlab.verify_runtime(config)
    lab.verify_runtime_network=lambda:lnlab.verify_runtime(config);lab.WALLET=lnlab.WALLET
    try:yield
    finally:lab.btc,lab.preflight,lab.verify_runtime_network,lab.WALLET=old


def verify_bundle(context,events,proofs,*,accepted=True,expected_count=7,per_seat=10000):
    # Only public synthetic event/identity evidence is written to temporary files.
    # Context is constructed independently from decoded invoices and the verified jury.
    with tempfile.TemporaryDirectory(prefix="sats-phase5-bundle-") as temp:
        files=[]
        for name,obj in (("context",context),("events",events),("proofs",proofs)):
            p=Path(temp)/(name+".json");p.write_text(jury.canonical(obj),encoding="utf-8");files.append(str(p))
        res=subprocess.run([str(rust.BINARY),"verify-beneficiary-proofs",*files],capture_output=True,timeout=20,check=False)
        if not accepted:
            require(res.returncode != 0 and not res.stdout.strip(),"Rust accepted modified proof")
            return True
        require(res.returncode==0,"Rust rejected beneficiary batch")
        result=json.loads(res.stdout)
        require(result.get("status")=="PASS_SYNTHETIC_DUAL_KEY_BINDING" and result.get("payment_authority") is False
                and result.get("funds_moved") is False and result.get("recipient_count")==expected_count and result.get("total_reward_sat")==per_seat*expected_count
                and result.get("nostr_signatures_verified")==expected_count and result.get("lnd_key_signatures_verified")==expected_count,
                "Incomplete Rust beneficiary result")
        return result


def mutation_checks(context,events,proofs,expected_count=7,per_seat=10000):
    checks={}
    for name in ("changed_invoice_hash","changed_amount","changed_outpoint","changed_payout","replayed_payout","replayed_outpoint", "expired_context","missing_event","wrong_nostr_signature","missing_proof","swapped_lnd_signature","duplicate_proof"):
        c,e,p=copy.deepcopy((context,events,proofs))
        if name=="changed_invoice_hash":c["recipients"][0]["payment_hash"]="ab"*32
        elif name=="changed_amount":c["recipients"][0]["amount_sat"]-=1
        elif name=="changed_outpoint":c["funding_vout"]+=1
        elif name=="changed_payout":c["payout_txid"]="cd"*32
        elif name=="replayed_payout":c["used_payout_txids"]=[c["payout_txid"]]
        elif name=="replayed_outpoint":c["used_funding_outpoints"]=[f'{c["funding_txid"]}:{c["funding_vout"]}']
        elif name=="expired_context":c["observed_at"]=c["valid_until"]+1
        elif name=="missing_event":e.pop()
        elif name=="wrong_nostr_signature":e[0]["sig"]="00"*64
        elif name=="missing_proof":p.pop()
        elif name=="swapped_lnd_signature":p[0]["signature"]=p[1]["signature"]
        elif name=="duplicate_proof":p[1]=p[0]
        require(verify_bundle(c,e,p,accepted=False,expected_count=expected_count,per_seat=per_seat),"negative proof gate failed")
        checks[name]="REJECTED_BEFORE_PAYMENT"
    return checks


def open_invoice(node,invoice,expected_hash,key,amount):
    decoded=lnlab.lj("buyer","decodepayreq",invoice)
    actual=rewards.check_invoice(invoice,decoded,key,amount)
    require(actual==expected_hash,"invoice changed")
    state=lnlab.lj(node,"lookupinvoice",expected_hash)
    require(state.get("state")=="OPEN" and rewards.rpc_uint(state.get("amt_paid_sat"),"received amount")==0,
            "invoice not open/unpaid; stop without retry")


def verify_selected_balances(keys,before,after,payments,selected,per_seat=10000):
    require([p["node"] for p in payments]==list(selected) and len({p["payment_hash"] for p in payments})==len(selected)
            and len({p["recipient_pubkey"] for p in payments})==len(selected)
            and all(p["recipient_pubkey"]==keys[p["node"]] and lnlab.TXID.fullmatch(p["payment_hash"])
                    and p["sender_state"]=="SUCCEEDED" and p["receiver_state"]=="SETTLED" and p["amount_sat"]==per_seat
                    and 0<=p["fee_msat"]<=100000 and p["fee_sat"]==p["fee_msat"]//1000 for p in payments),"Incorrect selected recipient payments")
    a,b=lnlab.channel_map(keys,before),lnlab.channel_map(keys,after)
    require(all(a[p][0]["channel_point"]==b[p][0]["channel_point"] for p in lnlab.PAIRS),"Channel point changed")
    def bal(c):return rewards.rpc_uint(c["local_balance"],"balance")
    for node in lnlab.JURORS:
        require(bal(b[("router",node)][1])-bal(a[("router",node)][1])==(per_seat if node in selected else 0),"Absent or selected juror balance differs")
    fees=sum(p["fee_msat"] for p in payments);amount=per_seat*len(selected)
    payer=bal(a[("buyer","router")][0])-bal(b[("buyer","router")][0])
    require(amount+fees//1000<=payer<=amount+(fees+999)//1000,"Payer balance delta differs")
    return {"verified_recipient_delta_sat":amount,"verified_payer_delta_sat":payer,"total_fee_msat":fees,
            "reported_fee_sat_sum":sum(p["fee_sat"] for p in payments),"unpaid_juror_count":len(lnlab.JURORS)-len(selected)}


def execute(config,report,directory,persist,scenario="seller-win"):
    cfg=SCENARIOS[scenario];expected_count=cfg["completed"];escrow_scenario=cfg.get("escrow_scenario",scenario)
    principal,n,q,budget,per_seat,bp=profile(scenario)
    require(len(lnlab.JURORS)==n and lnlab.AMOUNT==per_seat,"wrong isolated transport profile")
    keys=lnlab.setup_fresh(config,report,persist)
    report["stage"]="rust_escrow"
    persist()
    signers=[]
    args=argparse.Namespace(amount_sat=principal,fee_sat=2000,jury=n,delay_blocks=6,link_jury=True,juror_fee_sat=per_seat,
                            scenario=escrow_scenario,reward_signer_sink=signers.append)
    er={"schema":"cypherlab-escrow-v2","network":"regtest","status":"NOT_STARTED","scenario":escrow_scenario,
        "amount_sat":principal,"fee_sat":2000,"jury_size":n,"quorum":q,"delay_blocks":6,
        "synthetic_only":True,"crypto_backend":"rust-bitcoin/libsecp256k1","settlement_engine":"RUST_BITCOIN_FIXTURE","production_ready":False}
    erpath=directory/"escrow.json"; escrow.record(erpath,er)
    rust.CALLS.clear();rust.RustSpend.txid_hex.cache_clear();rust.RustSpend.digest.cache_clear()
    with core_scope(config):
        escrow.regtest(args,er,erpath,contract_factory=rust.RustContract)
        require(er.get("status")=="CONFIRMED" and er.get("outcome")==cfg["outcome"], "expected Rust escrow settlement not confirmed")
        require(all(rust.CALLS[c]>0 for c in ("script","tx","digest","sign","wire","verify-synthetic-links")),"Rust execution missing")
        er["rust_calls"]=dict(rust.CALLS); escrow.record(erpath,er)
        settlement=rewards.verify_settlement(er); genesis=rewards.chain_identity()
    require(len(signers)==1,"eligible signer capability missing")
    checked=escrow.verify_saved_report(er)
    transcript,bound=rewards.load_linked_jury(er,None,False,lambda _:checked)
    verdict=jury.verify_report(transcript)
    require(transcript["policy"]["fee_per_completed_sat_modelled"]==per_seat,"signed policy reward differs")
    reward_plan=rewards.plan(er,transcript,verdict,budget,binding_verified=bound)
    require(reward_plan["binding"]=="FIXED_SYNTHETIC_NOSTR_ECDSA_PANEL_BOUND_TO_ESCROW_TEMPLATE" and len(reward_plan["recipients"])==expected_count
            and all(r["amount_sat"]==per_seat for r in reward_plan["recipients"]) and reward_plan["total_reward_sat"]==per_seat*expected_count,"unexpected eligible roster or budget")
    report.update(stage="confirmed_escrow",settlement=settlement,verdict=verdict["verdict"],
                  rust_calls=dict(rust.CALLS),core_checks=er["checks"],eligible_jurors=expected_count,escrow_fixture_id=er["contract_hash"])
    persist()
    # The scoped test LND keys map only to the verified juror roster.
    # All invoices must be open and the complete dual-signature batch valid BEFORE payment.
    invoices={};recipients=[]; roster={}
    require(verdict["verdict"]==cfg["verdict"],"Unexpected signed verdict")
    eligible={r["test_pubkey"]:r for r in reward_plan["recipients"]}
    panel=sorted(transcript["panel"]["selected"])
    require(len(panel)==n and set(eligible)<=set(panel),"Invalid panel roster")
    report["panel_mapping"]=dict(zip(lnlab.JURORS,panel))
    for node,pk in report["panel_mapping"].items():
        if pk not in eligible:continue
        row=eligible[pk]
        report["stage"]="create_invoice_"+node;persist()
        invoice=lnlab.lj(node,"addinvoice",f"--amt={per_seat}","--memo=SatsIsfactory-phase5-linked-synthetic")["payment_request"]
        decoded=lnlab.lj("buyer","decodepayreq",invoice);h=rewards.check_invoice(invoice,decoded,keys[node],per_seat)
        require(h not in {r["payment_hash"] for r in recipients},"duplicate invoice hash")
        open_invoice(node,invoice,h,keys[node],per_seat)
        rec={"juror_pubkey":row["test_pubkey"],"lnd_pubkey":keys[node],"payment_hash":h,"amount_sat":per_seat}
        recipients.append(rec);invoices[node]=invoice;roster[node]=rec
    now=int(time.time())
    context={"schema":"satsisfactory-reward-binding-v1","network":"OFFLINE_SYNTHETIC","session_id":secrets.token_hex(32),
             "funding_txid":settlement["funding_txid"],"funding_vout":settlement["funding_vout"],"payout_txid":settlement["payout_txid"],
             "valid_from":now-1,"valid_until":now+600,"observed_at":now,"recipients":recipients,"used_event_ids":[],
             "used_funding_outpoints":[],"used_payment_hashes":[],"used_payout_txids":[],"used_session_ids":[]}
    # The actual selected synthetic juror's Nostr key authorizes its own actual invoice.
    # After one batch, release the synthetic signer capability; never expose keys.
    signer=signers.pop();events=signer(context);del signer
    event_by_pub={e["pubkey"]:e for e in events};proofs=[]
    require(len(event_by_pub)==expected_count,"duplicate juror signature")
    for node,rec in roster.items():
        event=event_by_pub[rec["juror_pubkey"]]
        sig=lnlab.lj(node,"signmessage","--msg="+PROOF_PREFIX+event["id"])["signature"]
        proofs.append({"event_id":event["id"],"lnd_pubkey":rec["lnd_pubkey"],"signature":sig})
    report.update(stage="beneficiary_verification",payment_attempts=0,recipient_count=expected_count)
    persist()
    if scenario=="invalid-proof":
        # Deliberate, observable failure of the actual combined payment gate.
        # The valid escrow has already confirmed, but an invalid beneficiary
        # batch MUST NOT be converted into a partial or substitute payment.
        broken=copy.deepcopy(proofs);broken[0]["signature"]=broken[1]["signature"]
        require(verify_bundle(context,events,broken,accepted=False,expected_count=expected_count,per_seat=per_seat),"invalid proof was accepted")
        # Confirm actual nodes, invoices and sender state, not just zero loop count.
        lnlab.verify_runtime(config)
        for node,rec in roster.items():open_invoice(node,invoices[node],rec["payment_hash"],keys[node],per_seat)
        require(lnlab.lj("buyer","listpayments").get("payments")==[],"payment present after invalid proof")
        after=lnlab.snapshot();before=report["before_channels"]
        balance=verify_selected_balances(keys,before,after,[],{},per_seat)
        with core_scope(config):final_proof=rewards.verify_settlement(er)
        require(final_proof["payout_txid"]==settlement["payout_txid"],"escrow unexpectedly changed")
        # There was no reward claim or send: retain permanent test reservation
        # and record the stopped state rather than attempting a corrected batch.
        report.update(status=cfg["status"],stage="stopped_before_reward_claim",payment_attempts=0,payments=[],
                      invalid_beneficiary_proof="REJECTED",invoices_open=expected_count,shared_payout_claim_created=False,
                      after_channels=after,confirmed_escrow_preserved=True,**balance,finished_at=rewards.now(),
                      limitation="Actual escrow confirmed, reward batch refused; demonstrates non-atomic settlement and need for liveness/recovery design.")
        for name,obj in (("context",context),("events",events),("broken-proofs",broken)):
            (directory/(name+".json")).write_text(jury.canonical(obj),encoding="utf-8")
        persist();return
    result=verify_bundle(context,events,proofs,expected_count=expected_count,per_seat=per_seat)
    report["negative_proof_checks"]=mutation_checks(context,events,proofs,expected_count=expected_count,per_seat=per_seat)
    report["beneficiary_verification"]=result
    # Test the actual local invoice guard with mismatched expectations only.
    # These are read-only negative checks, not attempted transfers.
    first=next(iter(roster));rec=roster[first]; live_checks={}
    for name,h,key,amount in (("wrong_hash","aa"*32,keys[first],per_seat),
                              ("wrong_receiver",rec["payment_hash"],keys["router"],per_seat),
                              ("wrong_amount",rec["payment_hash"],keys[first],per_seat-1)):
        try:open_invoice(first,invoices[first],h,key,amount)
        except (rewards.RewardError,lnlab.JurorLabError):live_checks[name]="REJECTED_BEFORE_PAYMENT"
        else:raise lnlab.JurorLabError("live invoice mismatch accepted")
    report["negative_live_invoice_checks"]=live_checks
    # Public synthetic proof data only. No encoded invoices, secrets or preimages.
    for name,obj in (("context",context),("events",events),("proofs",proofs)):
        p=directory/(name+".json");p.write_text(jury.canonical(obj),encoding="utf-8")
    # Fresh actual chain and invoice revalidation before any payment. Local
    # SQLite replay gate independently prevents repeated outpoints and hashes.
    lnlab.verify_runtime(config)
    before=lnlab.snapshot();lnlab.liquidity(lnlab.channel_map(keys,before))
    for node,rec in roster.items():
        open_invoice(node,invoices[node],rec["payment_hash"],keys[node],per_seat)
        require(lnlab.lj("buyer","queryroutes",keys[node],per_seat).get("routes"),"missing route before any payment")
    with core_scope(config):
        require(rewards.verify_settlement(er)["payout_txid"]==settlement["payout_txid"],"settlement changed")
    db=rewards.shared_ledger_path();digest=rewards.plan_digest({"context":context,"events":events,"proofs":proofs,"settlement":settlement})
    owner=rewards.reserve_shared_payout(db,genesis,settlement,digest)
    report.update(stage="payment_plan_reserved",plan_sha256=digest,before_channels=before,payments=[])
    persist()
    # Dry duplicate claim must be refused; never execute a second payment.
    try:rewards.reserve_shared_payout(db,genesis,settlement,digest)
    except rewards.RewardError:report["duplicate_payout_claim"]="REJECTED_BEFORE_PAYMENT"
    else:raise lnlab.JurorLabError("duplicate payout claim accepted")
    for node,rec in roster.items():
        require(int(time.time())<=context["valid_until"],"reward proof expired; no retry")
        h=rec["payment_hash"];open_invoice(node,invoices[node],h,keys[node],per_seat)
        with core_scope(config):rewards.verify_settlement(er)
        rewards.reserve_shared_payment(db,genesis,settlement,owner,rec["juror_pubkey"],h,per_seat)
        entry={"node":node,"juror_pubkey":rec["juror_pubkey"],"recipient_pubkey":keys[node],"payment_hash":h,"amount_sat":per_seat,"status":"PAYMENT_ATTEMPT_RESERVED"}
        report["payments"].append(entry);report["payment_attempts"]+=1;report["stage"]="pay_"+node;persist()
        try:lnlab.ln("buyer","payinvoice","--force","--fee_limit=100","--timeout=45s","--json",invoices[node])
        except Exception:entry["command_returned_exception"]=True;persist()
        entry.update(lnlab.payment_evidence(node,h,keys))
        rewards.confirm_shared_payment(db,genesis,settlement,owner,rec["juror_pubkey"],h,per_seat)
        entry["status"]="PASS";persist()
    after=lnlab.snapshot();report["after_channels"]=after;report.update(verify_selected_balances(keys,before,after,report["payments"],roster,per_seat))
    report.update(stage="complete",status=cfg["status"],finished_at=rewards.now(),
                  reward_budget_unused_sat=budget-report["verified_recipient_delta_sat"],
                  limitations=["Synthetic locally selected jury; votes modelled before funding, not real delivery", "Nostr public relay not used", "One local operator controls independent LND processes", "Separate Bitcoin and Lightning settlements, not atomic", "No real funds"])
    persist()


def status(scenario):
    cfg=SCENARIOS[scenario]
    try:
        _,directory,_,marker=paths(scenario)
        loc=f'results/{cfg["journal"]}/report.json'
        if not directory.exists():
            value={"status":"SHARED_ATTEMPT_RESERVED_NO_LOCAL_REPORT" if marker.exists() else "NOT_TESTED","report":loc,"retry_forbidden":marker.exists()}
        else:
            path=directory/"report.json";require(path.is_file() and not lnlab.is_link(path),"unsafe or missing report")
            r=rewards.read_json(path);require(r.get("schema")==SCHEMA and r.get("scenario")==scenario,"wrong report schema/scenario")
            value={"status":r["status"],"stage":r["stage"],"report":loc,"payment_attempts":r.get("payment_attempts",0),
                   "payments_confirmed":sum(x.get("status")=="PASS" for x in r.get("payments",[])),"retry_forbidden":True,
                   "shared_attempt_reserved":marker.exists(),"source":"READ_ONLY_SAVED_REPORT_NOT_LIVE_VERIFICATION"}
        print(json.dumps(value,indent=2));return 0 if value["status"] in ("NOT_TESTED",cfg["status"]) else 1
    except Exception:
        print(json.dumps({"status":"JOURNAL_UNREADABLE_NO_RETRY","retry_forbidden":True}));return 1


def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument("--status",action="store_true");p.add_argument("--regtest",action="store_true");p.add_argument("--yes-regtest",action="store_true");p.add_argument("--scenario",choices=tuple(SCENARIOS),default="seller-win")
    args=p.parse_args()
    if args.regtest!=args.yes_regtest:p.error("explicit Regtest flag pair required")
    if args.status:
        if args.regtest:p.error("status is read-only and cannot run a test")
        return status(args.scenario)
    if not args.regtest:print(json.dumps(plan(args.scenario),indent=2));return 0
    if not rust.BINARY.is_file():p.error("build the existing Rust release binary first")
    report={**plan(args.scenario),"status":"NOT_TESTED","network":"regtest","stage":"preflight","started_at":rewards.now(),"payment_attempts":0}
    with docker_scope(args.scenario):
        try:config=lnlab.preflight();directory=lnlab.reserve_attempt()
        except Exception as exc:print(f"STOP: {type(exc).__name__}. Preserve existing journal; no retry.",file=sys.stderr);return 1
        def persist():rewards.write_report(directory,report);print(report["stage"],report["status"],flush=True)
        try:persist();execute(config,report,directory,persist,args.scenario)
        except BaseException as exc:
            report.update(status="STOP_NO_RETRY",error_class=type(exc).__name__,finished_at=rewards.now());persist();return 1
    print(f'{report["status"]}: results/{SCENARIOS[args.scenario]["journal"]}/report.json');return 0

if __name__=="__main__":sys.exit(main())
