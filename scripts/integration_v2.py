#!/usr/bin/env python3
"""Signed cross-module digital-goods laboratory; no money, network or real user data.

One common contract, two simulated operator offers, pre-funding jury, private
synthetic evidence and three verdicts. This is not the independent Core escrow.
"""
from __future__ import annotations

import argparse
import hashlib
import json
import re
import secrets
from pathlib import Path

from coincurve import PrivateKey
try:
    from . import commerce as c, gateway_v2 as g, jury_v2 as j, privacy_v2 as p, escrow_v2 as esc, rewards_v2 as rewards
except ImportError:
    import commerce as c, gateway_v2 as g, jury_v2 as j, privacy_v2 as p, escrow_v2 as esc, rewards_v2 as rewards

ROOT=Path(__file__).resolve().parents[1]
T=1_800_000_000  # synthetic clock; no claim of external timestamping
SCHEMA="cypherlab-integrated-signed-fixture-v2"
CASES={
    "cooperative": ("ACCEPTED", None),
    "receipt-only": ("RECEIVED", None),
    "seller-win": ("DISPUTED","seller_100"),
    "buyer-win": ("DISPUTED","buyer_100"),
    "partial": ("DISPUTED","seller_70"),
    "no-quorum": ("DISPUTED",None),
}
EXPECTED=b"CypherLab synthetic digital deliverable v2\nAll placeholders fictional.\n"
ALTERED=b"CypherLab synthetic wrong deliverable v2\n"
CANARY="SYNTHETIC_ONLY_BUYER_POSTAL_DO_NOT_SHARE_6031"
def h(b): return hashlib.sha256(b).hexdigest()


class IntegrationError(ValueError):
    pass


def need(x,reason):
    if not x: raise IntegrationError(reason)


def prefund_object(intent,bundle,terms,policy,chain_hash,funding_fixture):
    return {"schema":SCHEMA, "order":intent["order"], "buyer":intent["buyer"],
            "seller":intent["seller"], "amount_sat":intent["amount_sat"], 
            "deliverable_commitment":intent["deliverable_commitment"],
            "gateway_genesis":g.genesis(bundle),
            "jury_prefund_hash":j.sha(j.prefund_terms(terms)),
            "jury_policy_hash":j.sha(policy),
            "escrow_contract_hash":chain_hash,"synthetic_funding_outpoint":funding_fixture,
            "recovery_policy":"NO_QUORUM_IS_NOT_GUILT_SEPARATE_PREAGREED_CHAIN_PATH",
            "funding":"NOT_RUN"}


def demo(scenario,amount=50_000_000):
    need(scenario in CASES,"unknown scenario")
    buyer,seller,op_a,op_b=[PrivateKey() for _ in range(4)]
    intent=g.make_intent(buyer,seller,amount,"digital-good",T,ttl=600)
    intent["deliverable_commitment"]=h(EXPECTED)
    order=intent["order"]
    g.check_intent(intent,T)
    regs=[g.registry(op_a,"cypherlab-a","@synthetic_cypherlab_abot",2,T),
          g.registry(op_b,"cypherlab-b","@synthetic_cypherlab_bbot",1,T)]
    quotes=[g.make_quote(key,reg,intent,T) for key,reg in zip((op_a,op_b),regs)]
    # Select cheapest independently of the verdict. Chosen op coordinates but has no vote.
    bundle=g.create_bundle(intent,regs[1],quotes[1],buyer,seller,T+21)
    policy=j.make_policy(order,amount,c.pub(buyer),c.pub(seller),c.pub(op_b),
                        T,T+10,T+20,T+30,T+60,10_000,20_000)
    jurors={j.pub(k):k for k in (PrivateKey() for _ in range(24))}
    offers=[j.offer(k,policy,T+1) for k in jurors.values()]
    freeze=j.freeze_pool(policy,offers,op_b)
    seed=secrets.token_hex(32)
    invited=j.rank_pool(policy,offers,freeze,seed)
    checkins=[{"event":j.checkin(jurors[k],policy,freeze,seed,T+11),"observed_at":T+12}
              for k in invited[2:]]
    panel=j.finalize_jury(policy,offers,freeze,seed,checkins,T+20)

    # Joint contract commits to panel and fees, but not a future disputed dossier.
    placeholder=j.contract(policy,panel,"0"*64)
    def link_chain_keys(chain_keys):
        links=[]
        for pk,chain_key in zip(panel["selected"],chain_keys):
            chain_pub=esc.pubkey(chain_key).hex()
            payload=j.key_link_payload(policy,panel,chain_pub)
            event=j.sign_event(jurors[pk],order,"KEY_LINK",payload,T+20)
            links.append({"event":event,"onchain_pub":chain_pub,
                          "ecdsa_sig_hex":esc.sign(chain_key,bytes.fromhex(event["id"]))[:-1].hex()})
        j.verify_key_links(policy,panel,links)
        return {"prefunding_bundle":{"policy":policy,"panel":panel,"key_links":links,
                                     "prefund_terms":j.prefund_terms(placeholder)},
                "fixture_transcript":None,"fixture_verdict_chain_indices":[],
                "key_links_verified":True,"signed_fixture_verified":False,
                "limitation":"Synthetic common contract; no actual chain outpoint, no real adjudication"}
    funding_fixture=c.digest(["NOT_A_REAL_UTXO",order])
    chain=esc.Contract(amount,2000,policy["jury_size"],6,
                     *(b"\x00\x14"+bytes([i])*20 for i in (1,2,3)),
                     panel_linker=link_chain_keys).reserve_templates(funding_fixture,0)
    binding=prefund_object(intent,bundle,placeholder,policy,chain.commitment.hex(),funding_fixture)
    bindhash=c.digest(binding)
    bindings=[c.sign_event(k,order,"JOINT_PREFUND",{"binding_hash":bindhash},T+21)
              for k in (buyer,seller)]
    agreements=[j.agree(k,policy,placeholder,T+21) for k in (buyer,seller)]
    initial=g.genesis(bundle)
    bundle=g.append_status(bundle,buyer,"RECEIVED",T+24,trusted_operator=c.pub(op_b))
    if scenario=="cooperative":
        bundle=g.append_status(bundle,buyer,"ACCEPTED",T+25,trusted_operator=c.pub(op_b))
    elif CASES[scenario][0]=="DISPUTED":
        bundle=g.append_status(bundle,buyer,"REFUSED",T+25,trusted_operator=c.pub(op_b))
        bundle=g.append_status(bundle,seller,"DISPUTED",T+26,trusted_operator=c.pub(op_b))
    gateway_state=g.verify_bundle(bundle,T+60,trusted_operator=c.pub(op_b),known_head=initial)
    handoff={"binding_hash":bindhash,"gateway_head":gateway_state["head"],
             "bundle_hash":c.digest(bundle),"status":"READ_ONLY_OPERATOR_HANDOFF"}
    handoff_sig=c.sign_event(op_a,order,"PORTABLE_HANDOFF",handoff,T+60)

    # Local synthetic bytes let us demonstrate deterministic hash checks. The public
    # status does not establish that a real delivery happened. No raw buyer canary in export.
    received=ALTERED if scenario=="buyer-win" else EXPECTED
    seller_decl={"binding_hash":bindhash,"declared_sha256":h(EXPECTED)}
    buyer_decl={"binding_hash":bindhash,"observed_sha256":h(received)}
    delivery=c.sign_event(seller,order,"DIGITAL_DECLARATION",seller_decl,T+23)
    observation=c.sign_event(buyer,order,"DIGITAL_OBSERVATION",buyer_decl,T+24)
    vault=p.SyntheticCase()
    vault.add_claim(role="buyer",kind="digital_artifact",
                   observation="claimed_matches" if h(received)==h(EXPECTED) else "claimed_mismatch",
                   raw=(CANARY+"|"+h(received)).encode())
    vault.set_claims(receipt="claimed_received",inspection={
        "cooperative":"claimed_accepted","receipt-only":"not_done"}.get(scenario,"claimed_refused"))
    dossier=vault.dossier(canaries=(CANARY,))
    evidence={"binding_hash":bindhash,"minimized_dossier":dossier,
              "seller_statement":delivery,"buyer_statement":observation}
    terms=j.contract(policy,panel,c.digest(evidence))
    jury_report=None
    if CASES[scenario][0]=="DISPUTED":
        snapshot=j.snapshot_evidence(op_b,policy,terms,T+30)
        case=j.JuryCase(policy,offers,freeze,seed,checkins,terms["evidence_hash"],agreements,snapshot)
        q,n=policy["quorum"],policy["jury_size"]
        expected=CASES[scenario][1]
        if expected is None:
            votes=["seller_100"]*(q-1)
        else:
            minority="buyer_100" if expected!="buyer_100" else "seller_100"
            votes=[expected]*q+[minority]*(n-q)
        records=[{"event":j.sign_vote(jurors[k],terms,v,T+40),"observed_at":T+41}
                 for k,v in zip(panel["selected"],votes)]
        for row in records: case.submit(row["event"],row["observed_at"])
        jury_report={"network":"OFFLINE_SYNTHETIC","policy":policy,"offers":offers,"freeze":freeze,
                     "seed":seed,"checkins":checkins,"panel":panel,"terms":terms,
                     "agreements":agreements,"evidence_snapshot":snapshot,"votes":records,
                     "finalized_at":T+60,"result":case.result(T+60)}
    # For no dispute, a zero-vote transcript verifies the fixed roster and signatures,
    # not an arbitration event. No juror fee. Recovery remains only a candidate.
    linked=chain.linked_jury
    if jury_report is None:
        snapshot=j.snapshot_evidence(op_b,policy,terms,T+30)
        case=j.JuryCase(policy,offers,freeze,seed,checkins,terms["evidence_hash"],agreements,snapshot)
        fixture_transcript={"network":"OFFLINE_SYNTHETIC","policy":policy,"offers":offers,"freeze":freeze,
                            "seed":seed,"checkins":checkins,"panel":panel,"terms":terms,
                            "agreements":agreements,"evidence_snapshot":snapshot,"votes":[],
                            "finalized_at":T+60,"result":case.result(T+60)}
    else:
        fixture_transcript=jury_report
    result=j.verify_report(fixture_transcript)
    linked["fixture_transcript"]=fixture_transcript
    linked["signed_fixture_verified"]=True
    winner=result["verdict"]
    if winner is not None:
        completed=set(result["completed_jurors"])
        signers={v["event"]["pubkey"] for v in fixture_transcript["votes"]
                 if v["event"]["pubkey"] in completed and json.loads(v["event"]["content"])["outcome"]==winner}
        linked["fixture_verdict_chain_indices"]=[idx for idx,k in enumerate(panel["selected"]) if k in signers][:policy["quorum"]]
    chosen=esc.scenario_outcome(scenario)
    if scenario=="cooperative":
        tx,raw=chain.cooperative()
    elif chosen=="recovery":
        tx,raw=chain.recovery_tx()
    else:
        tx,raw=chain.dispute(chosen,indices=linked["fixture_verdict_chain_indices"])
    escrow={"schema":"cypherlab-escrow-v2","status":"OFFLINE_SIGNATURES_ONLY",
            "network":"offline","scenario":scenario,"amount_sat":amount,"fee_sat":2000,
            "jury_size":policy["jury_size"],"quorum":policy["quorum"],
            "fixture_funding_txid":funding_fixture,"fixture_funding_vout":0,
            "outcome":chosen,"payout_candidate_txid":tx.txid_hex(),"payout_raw_tx":raw.hex(),
            **chain.evidence()}
    escrow["saved_report_verification"]=esc.verify_saved_report(escrow)
    report={"schema":SCHEMA,"scenario":scenario,"synthetic":True,"network":"OFFLINE_SYNTHETIC",
            "operator_profiles":regs,"operator_quotes":quotes,"gateway":bundle,
            "gateway_anchor":initial,"operator_handoff":handoff_sig,
            "prefund_binding":binding,"binding_signatures":bindings,
            "policy":policy,"offers":offers,"freeze":freeze,"seed":seed,"checkins":checkins,
            "panel":panel,"terms":terms,"jury_agreements":agreements,
            "evidence":evidence,"jury_report":jury_report,"escrow_fixture":escrow,
            "fixture_artifact":{"expected_utf8":EXPECTED.decode(),"received_utf8":received.decode()},
            "limitations":["SIGNED_ESCROW_TEMPLATES_ON_SYNTHETIC_OUTPOINT_ONLY","NO_ACTUAL_ESCROW_OR_LIGHTNING","NO_REAL_MEDIA","LOCAL_SYNTHETIC_TIME_AND_RANDOMNESS",
                            "FIXTURE_VOTES_NOT_REAL_REVIEW","NO_EXTERNAL_TRUST_OR_REPUTATION"]}
    report["result"]=verify(report)
    return report


def verify(report):
    required={"schema","scenario","synthetic","network","operator_profiles","operator_quotes",
              "gateway","gateway_anchor","operator_handoff","prefund_binding",
              "binding_signatures","policy","offers","freeze","seed","checkins","panel","terms",
              "jury_agreements","evidence","jury_report","escrow_fixture","fixture_artifact","limitations"}
    need(type(report) is dict and set(report) in (required,required|{"result"}),"unexpected report fields")
    need(report.get("synthetic") is True,"only synthetic fixtures accepted")
    need(report.get("schema")==SCHEMA and report.get("network")=="OFFLINE_SYNTHETIC","unknown schema")
    scenario=report["scenario"]
    need(scenario in CASES,"unknown scenario")
    bundle=report["gateway"]; intent=bundle["intent"]
    policy=j.validate_policy(report["policy"])
    choices=report["operator_profiles"];quotes=report["operator_quotes"]
    need(len(choices)==len(quotes)==2 and len({e["pubkey"] for e in choices})==2,"two operators required")
    info=[g.verify_quote(q,r,intent,T+21,r["pubkey"]) for q,r in zip(quotes,choices)]
    need(bundle["registry"]==choices[1] and bundle["quote"]==quotes[1] and
        info[1]["fee_sat"]<=info[0]["fee_sat"],"wrong selected quote")
    need(policy["order"]==intent["order"] and policy["buyer"]==intent["buyer"] and
         policy["seller"]==intent["seller"] and policy["amount_sat"]==intent["amount_sat"] and
         policy["coordinator"]==choices[1]["pubkey"],"cross-module identity mismatch")
    state=g.verify_bundle(bundle,T+60,trusted_operator=choices[1]["pubkey"],
                         known_head=report["gateway_anchor"])
    need(report["gateway_anchor"]==g.genesis(bundle),"wrong initial anchor")
    panel=j.finalize_jury(policy,report["offers"],report["freeze"],report["seed"],
                         report["checkins"],policy["ready_deadline"])
    need(panel==report["panel"],"panel mismatch")
    evidence=report["evidence"]
    need(type(evidence) is dict and set(evidence)=={"binding_hash","minimized_dossier",
                                                 "seller_statement","buyer_statement"},
         "unexpected evidence fields")
    terms=j.contract(policy,panel,c.digest(evidence))
    need(terms==report["terms"],"evidence/term mismatch")
    j.verify_agreement(policy,terms,report["jury_agreements"])
    escrow=report["escrow_fixture"]
    need(type(escrow) is dict and set(escrow)=={"schema","status","network","scenario","amount_sat","fee_sat",
         "jury_size","quorum","fixture_funding_txid","fixture_funding_vout","outcome","payout_candidate_txid",
         "payout_raw_tx","contract_hash","manifest","witness_script_hex","escrow_script_pub_key","funded_sat",
         "recovery_raw_tx","recovery_candidate_txid","template_candidate_txids","template_authorizations",
         "linked_jury","saved_report_verification"},"unexpected escrow fixture fields")
    need(escrow["schema"]=="cypherlab-escrow-v2" and escrow["status"]=="OFFLINE_SIGNATURES_ONLY" and
         escrow["network"]=="offline" and escrow["scenario"]==scenario and
         escrow["fixture_funding_txid"]==c.digest(["NOT_A_REAL_UTXO",intent["order"]]) and
         escrow["fixture_funding_vout"]==0 and escrow["amount_sat"]==policy["amount_sat"],"wrong escrow fixture")
    proof=esc.verify_saved_report(escrow)
    need(proof==escrow["saved_report_verification"] and proof["payout_witness"]=="PASS_OFFLINE_SIGNATURES_AND_STRUCTURE"
         and proof["synthetic_jury_links"]=="PASS","escrow proof mismatch")
    link=escrow["linked_jury"]
    need(link["prefunding_bundle"]["policy"]==policy and link["prefunding_bundle"]["panel"]==panel and
         link["prefunding_bundle"]["prefund_terms"]==j.prefund_terms(terms),"foreign escrow committee")
    chain_jury=link["fixture_transcript"]
    need(chain_jury["terms"]==terms and chain_jury["agreements"]==report["jury_agreements"],
         "foreign escrow transcript")
    need((report["jury_report"] is None and chain_jury["votes"]==[]) or
         chain_jury==report["jury_report"],"escrow fixture vote mismatch")
    binding=prefund_object(intent,bundle,terms,policy,escrow["contract_hash"],escrow["fixture_funding_txid"])
    need(binding==report["prefund_binding"],"joint prefund terms differ")
    bindhash=c.digest(binding)
    need(len(report["binding_signatures"])==2,"joint agreement requires both signatures")
    for e,key in zip(report["binding_signatures"],(intent["buyer"],intent["seller"])):
        c.verify_event(e,key=key,order=intent["order"],action="JOINT_PREFUND",
                       payload={"binding_hash":bindhash},now=T+21,earliest=T+21)
    handoff={"binding_hash":bindhash,"gateway_head":state["head"],
             "bundle_hash":c.digest(bundle),"status":"READ_ONLY_OPERATOR_HANDOFF"}
    c.verify_event(report["operator_handoff"],key=choices[0]["pubkey"],order=intent["order"],
                   action="PORTABLE_HANDOFF",payload=handoff,now=T+60,earliest=T+60)
    p.validate_dossier(evidence["minimized_dossier"])
    p.assert_no_canary(report,(CANARY,))
    need(evidence["binding_hash"]==bindhash,"dossier from different contract")
    need(type(report["fixture_artifact"]) is dict and
         set(report["fixture_artifact"])=={"expected_utf8","received_utf8"},"unexpected fixture fields")
    expected=report["fixture_artifact"]["expected_utf8"].encode()
    observed=report["fixture_artifact"]["received_utf8"].encode()
    need(expected==EXPECTED and observed in (EXPECTED,ALTERED),"not recognized synthetic fixture")
    need(h(expected)==intent["deliverable_commitment"],"pre-agreed artifact changed")
    need((h(expected)==h(observed))==(scenario!="buyer-win"), "fixture artifact not matching scenario")
    dossier=evidence["minimized_dossier"]
    need(dossier["receipt_claim"]=="claimed_received" and
         dossier["inspection_claim"]=={"cooperative":"claimed_accepted","receipt-only":"not_done"}.get(scenario,"claimed_refused"),
         "fixture receipt/inspection mismatch")
    need(len(dossier["evidence"])==1 and dossier["evidence"][0]["role"]=="buyer" and
         dossier["evidence"][0]["kind"]=="digital_artifact" and
         dossier["evidence"][0]["observation"]==("claimed_matches" if h(expected)==h(observed) else "claimed_mismatch"),
         "minimized claim differs from signed synthetic observation")
    for e,key,action,payload,ts in (
            (evidence["seller_statement"],intent["seller"],"DIGITAL_DECLARATION",
             {"binding_hash":bindhash,"declared_sha256":h(expected)},T+23),
            (evidence["buyer_statement"],intent["buyer"],"DIGITAL_OBSERVATION",
             {"binding_hash":bindhash,"observed_sha256":h(observed)},T+24)):
        c.verify_event(e,key=key,order=intent["order"],action=action,payload=payload,now=ts,earliest=ts)
    outcome=None; fee=0; reward_plan=None; jr=report["jury_report"]
    if CASES[scenario][0]=="DISPUTED":
        need(type(jr) is dict and set(jr)=={"network","policy","offers","freeze","seed","checkins","panel",
             "terms","agreements","evidence_snapshot","votes","finalized_at","result"},"unexpected jury transcript fields")
        for key in ("policy","offers","freeze","seed","checkins","panel","terms"):
            need(jr[key]==report[key],"jury transcript belongs to a different contract")
        need(jr["agreements"]==report["jury_agreements"],"jury agreement mismatch")
        decision=j.verify_report(jr)
        outcome=decision["verdict"]
        fee=decision["total_compensation_sat_modelled"]
        linked_report,linked=rewards.load_linked_jury(escrow,jr,False,esc.verify_saved_report)
        need(linked and linked_report==jr,"reward participants not from common contract")
        reward_plan=rewards.plan(escrow,jr,decision,100_000,binding_verified=linked)
        need(reward_plan["total_reward_sat"]==fee,"linked reward amount mismatch")
    else:
        need(jr is None,"no jury fee or votes for cooperative/receipt only")
    need((state["state"],outcome)==CASES[scenario],"fixture outcome differs from expected")
    expected_fee=0 if CASES[scenario][0]!="DISPUTED" else (
        policy["quorum"]-1 if scenario=="no-quorum" else policy["jury_size"])*policy["fee_per_completed_sat_modelled"]
    need(fee==expected_fee,"fixture remuneration differs from expected participants")
    result={"gateway_status":state["state"],"expected_verdict":CASES[scenario][1],
            "observed_verdict":outcome,"artifact_sha256_matches":h(expected)==h(observed),
            "joint_binding_verified":True,"second_operator_verified":True,
            "escrow_template_and_payout_witness_verified":True,
            "linked_chain_juror_keys_verified":True,
            "reward_plan_binding":reward_plan["binding"] if reward_plan else "NO_JURY_REWARD_DUE",
            "reward_plan_recipient_count":reward_plan["recipient_count"] if reward_plan else 0,
            "miner_fee_sat_modelled":escrow["fee_sat"],
            "operator_fee_sat_modelled":state["fee_sat_modelled"],
            "jury_fee_sat_modelled":fee,"jury_size":policy["jury_size"],"quorum":policy["quorum"],
            "buyer_private_canary_in_export":False,"funds_moved":False,
            "onchain_settlement":"NOT_RUN","lightning":"NOT_RUN"}
    if "result" in report: need(report["result"]==result,"reported result tampered")
    return result


def main():
    a=argparse.ArgumentParser(description=__doc__)
    a.add_argument("--scenario",choices=CASES,default="seller-win")
    a.add_argument("--amount-sat",type=int,default=50_000_000)
    a.add_argument("--out",required=False)
    a.add_argument("--verify",type=Path)
    args=a.parse_args()
    if args.verify:
        result=verify(json.loads(args.verify.read_text(encoding="utf-8")))
    else:
        report=demo(args.scenario,args.amount_sat); result=report["result"]
        if args.out:
            need(re.fullmatch(r"[a-zA-Z0-9_-]+",args.out),"unique name under results/")
            root=(ROOT/"results").resolve()
            need(root.parent==ROOT.resolve(),"redirected results")
            target=root/args.out
            target.mkdir(parents=True,exist_ok=False)
            (target/"report.json").write_text(json.dumps(report,indent=2,ensure_ascii=False),encoding="utf-8")
            (target/"escrow-fixture.json").write_text(json.dumps(report["escrow_fixture"],indent=2),encoding="utf-8")
    print(json.dumps(result,indent=2,ensure_ascii=False))


if __name__=="__main__":
    main()
