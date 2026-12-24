import copy
import contextlib
import io
import json
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

from scripts import independent_jurors as j


def keys():
    return {n: "02" + f"{i+1:064x}" for i,n in enumerate(j.NODES)}


def graph(k, paid=False):
    data = {n:[] for n in j.NODES}
    for i,(a,b) in enumerate(j.PAIRS):
        capacity=j.CHANNELS[(a,b)]
        amount=(70_007 if a=="buyer" else 10_000) if paid else 0
        # A minimal, exact paired channel fixture.
        base={"active":True,"pending_htlcs":[],"channel_point":f"{i+1:064x}:0",
              "capacity":str(capacity),"local_chan_reserve_sat":"2000","unsettled_balance":"0"}
        data[a].append({**base,"remote_pubkey":k[b],"local_balance":str(capacity-amount),"remote_balance":str(amount)})
        data[b].append({**base,"remote_pubkey":k[a],"local_balance":str(amount),"remote_balance":str(capacity-amount)})
    return data


def pays(k):
    return [{"node":n,"recipient_pubkey":k[n],"payment_hash":f"{i+1:064x}","fee_sat":1,"fee_msat":1000,
             "amount_sat":10000,"sender_state":"SUCCEEDED","receiver_state":"SETTLED"}
            for i,n in enumerate(j.JURORS)]



def config_model():
    bitcoin_args=["bitcoind","-regtest","-server=1","-listen=0","-connect=0","-dnsseed=0",
                  "-discover=0","-rpcbind=0.0.0.0:18443","-rpcallowip=0.0.0.0/0",j.RPC_AUTH_ESCAPED,
                  "-fallbackfee=0.0002","-txindex=1","-zmqpubrawblock=tcp://0.0.0.0:28332",
                  "-zmqpubrawtx=tcp://0.0.0.0:28333"]
    lnd_args=["--bitcoin.active","--bitcoin.regtest","--bitcoin.node=bitcoind",
              "--bitcoind.rpchost=bitcoin:18443","--bitcoind.rpcuser=cypherlab",
              "--bitcoind.rpcpass=regtest-only-not-a-real-secret",
              "--bitcoind.zmqpubrawblock=tcp://bitcoin:28332","--bitcoind.zmqpubrawtx=tcp://bitcoin:28333",
              "--listen=0.0.0.0:9735","--rpclisten=127.0.0.1:10009",
              "--restlisten=127.0.0.1:8080","--nobootstrap","--noseedbackup","--debuglevel=info"]
    return {"name":j.PROJECT,"networks":{"labnet":{"driver":"bridge","name":j.PROJECT+"_labnet","internal":True}},
            "volumes":{n+"-data":{"name":j.PROJECT+"_"+n+"-data"} for n in j.IMAGES},
            "services":{n:{"image":image,"hostname":n,"command":bitcoin_args[:] if n=="bitcoin" else lnd_args[:],
                           "networks":{"labnet":None},"volumes":[{"type":"volume","source":n+"-data",
                                   "target":"/home/bitcoin/.bitcoin" if n=="bitcoin" else "/root/.lnd"}]}
                        for n,image in j.IMAGES.items()}}


def runtime_model(config):
    net={"Name":j.PROJECT+"_labnet","Internal":True,"Driver":"bridge","Containers":{}}
    rows=[]
    for i,(n,service) in enumerate(config["services"].items()):
        container_id=f"{i:064x}"
        net["Containers"][container_id]={}
        rows.append({"Id":container_id,"Config":{"Labels":{"com.docker.compose.service":n,
                    "com.docker.compose.project":j.PROJECT},"Image":service["image"],
                    "Cmd":j.runtime_command(service["command"])},
                    "HostConfig":{},"NetworkSettings":{"Networks":{net["Name"]:{}}},
                    "Mounts":[{"Type":"volume","Name":j.PROJECT+"_"+n+"-data",
                               "Destination":service["volumes"][0]["target"]}]})
    volumes=[{"Name":j.PROJECT+"_"+n+"-data","Driver":"local","Options":None,
              "Labels":{"com.docker.compose.project":j.PROJECT}} for n in j.IMAGES]
    return net,rows,volumes


class IndependentJurorTests(unittest.TestCase):

    def test_config_escaped_auth_and_mutations(self):
        conf=config_model(); j.verify_config(conf)
        self.assertIn(j.RPC_AUTH,j.runtime_command(conf["services"]["bitcoin"]["command"]))
        for mutation in (
            lambda c:c["networks"]["labnet"].update(internal=False),
            lambda c:c["networks"]["labnet"].update(driver_opts={"test":"x"}),
            lambda c:c["services"]["juror01"].update(ports=["9735:9735"]),
            lambda c:c["services"]["router"].update(extra_hosts=["public:1.2.3.4"]),
            lambda c:c["services"]["juror02"]["command"].append("--bitcoin.mainnet"),
            lambda c:c["services"]["buyer"].update(build="."),
            lambda c:c["volumes"]["juror02-data"].update(driver_opts={"type":"none","o":"bind","device":"/"}),
            lambda c:c["volumes"]["buyer-data"].update(name="cypherlab-regtest_buyer-data"),
            lambda c:c["services"]["juror07"].update(image="lightninglabs/lnd:latest"),
            lambda c:c["services"]["bitcoin"]["command"].append("-regtest"),
        ):
            changed=copy.deepcopy(conf); mutation(changed)
            with self.subTest(changed=changed), self.assertRaises(j.JurorLabError):
                j.verify_config(changed)

    def test_runtime_config_and_mutations(self):
        conf=config_model()
        for mutation in (
            None,
            lambda n,r,v:n.update(Internal=False),
            lambda n,r,v:r[1]["HostConfig"].update(PortBindings={"9735/tcp":[{}]}),
            lambda n,r,v:r[1]["Config"]["Labels"].update({"com.docker.compose.project":"unexpected"}),
            lambda n,r,v:r[1]["Config"].update(Image="unexpected:latest"),
            lambda n,r,v:r[0]["Config"]["Cmd"].append("-testnet"),
            lambda n,r,v:n["Containers"].update({"foreign":{}}),
            lambda n,r,v:v[0].update(Options={"device":"/host","o":"bind"}),
        ):
            net,rows,volumes=runtime_model(conf)
            if mutation: mutation(net,rows,volumes)
            with patch.object(j.lab,"run",side_effect=["network-id",json.dumps([net]),json.dumps(rows),
                                                        json.dumps(volumes)]),\
                 patch.object(j,"dc",return_value="\n".join(r["Id"] for r in rows)):
                if mutation:
                    with self.assertRaises(j.JurorLabError): j.verify_runtime(conf)
                else:
                    self.assertEqual(j.verify_runtime(conf),net)

    def test_fractional_fee_balance_rounding(self):
        k=keys(); p=pays(k); after=graph(k,True)
        for row in p: row["fee_msat"]=1010
        self.assertEqual(j.verify_balances(k,graph(k),after,p)["total_fee_msat"],7070)
        after["buyer"][0]["local_balance"]=str(200000-70008)
        after["router"][0]["remote_balance"]=str(200000-70008)
        self.assertEqual(j.verify_balances(k,graph(k),after,p)["verified_payer_delta_sat"],70008)
        after["buyer"][0]["local_balance"]=str(200000-70009)
        after["router"][0]["remote_balance"]=str(200000-70009)
        with self.assertRaises(j.JurorLabError): j.verify_balances(k,graph(k),after,p)

    def test_reciprocal_and_unsettled_rejected(self):
        k=keys(); rows=graph(k)
        rows["buyer"][0]["unsettled_balance"]="1"
        with self.assertRaises(j.JurorLabError): j.channel_map(k,rows)
        rows=graph(k); rows["buyer"][0]["local_balance"]="199999"
        with self.assertRaises(j.JurorLabError): j.channel_map(k,rows)

    def test_exact_receiver_identity_required_even_if_distinct(self):
        k=keys(); p=pays(k)
        p[1]["recipient_pubkey"],p[0]["recipient_pubkey"]=p[0]["recipient_pubkey"],p[1]["recipient_pubkey"]
        with self.assertRaises(j.JurorLabError): j.verify_balances(k,graph(k),graph(k,True),p)

    def test_fixed_plan(self):
        p=j.plan()
        self.assertEqual(len(p["nodes"]),9)
        self.assertEqual(len(p["recipients"]),7)
        self.assertEqual(len(p["channels"]),8)
        self.assertEqual(p["total_payment_sat"],70_000)
        self.assertEqual(p["total_funding_sat"],860_000)
        self.assertFalse(p["production_ready"])
        self.assertIn("NOT_LINKED",p["binding"])

    def test_distinct_identities(self):
        k=keys()
        infos={n:{"identity_pubkey":key} for n,key in k.items()}
        self.assertEqual(j.keys_from_infos(infos),k)
        infos["juror07"]=infos["juror01"]
        with self.assertRaises(j.JurorLabError):
            j.keys_from_infos(infos)

    def test_graph_exact_and_liquidity(self):
        k=keys()
        rows=graph(k)
        m=j.channel_map(k,rows)
        self.assertEqual(len(m),8)
        j.liquidity(m)
        rows["buyer"][0]["local_balance"]="7200"
        rows["router"][0]["remote_balance"]="7200"
        with self.assertRaises(j.JurorLabError):
            j.liquidity(j.channel_map(k,rows))

    def test_inactive_channel_refused(self):
        k=keys(); rows=graph(k)
        rows["juror02"][0]["active"]=False
        with self.assertRaises(j.JurorLabError):
            j.channel_map(k,rows)

    def test_pending_htlc_refused(self):
        k=keys(); rows=graph(k)
        rows["juror04"][0]["pending_htlcs"]=[{"amount":"1"}]
        with self.assertRaises(j.JurorLabError):
            j.channel_map(k,rows)

    def test_channel_point_mismatch_refused(self):
        k=keys(); rows=graph(k)
        rows["juror04"][0]["channel_point"]="f"*64+":1"
        with self.assertRaises(j.JurorLabError):
            j.channel_map(k,rows)

    def test_unexpected_peer_refused(self):
        k=keys(); rows=graph(k)
        rows["juror01"][0]["remote_pubkey"]=k["buyer"]
        with self.assertRaises(j.JurorLabError):
            j.channel_map(k,rows)

    def test_duplicate_channel_funding_refused(self):
        k=keys(); rows=graph(k)
        index = 2
        old=rows["router"][index]["channel_point"]
        rows["router"][index]["channel_point"]=rows["router"][1]["channel_point"]
        for node in j.JURORS:
            if rows[node][0]["channel_point"]==old:
                rows[node][0]["channel_point"]=rows["router"][1]["channel_point"]
        with self.assertRaises(j.JurorLabError):
            j.channel_map(k,rows)

    def test_each_endpoint_balance_and_payer_reconcile(self):
        k=keys(); before=graph(k); after=graph(k,True); payment=pays(k)
        self.assertEqual(j.verify_balances(k,before,after,payment),
                         {"verified_recipient_delta_sat":70000,"verified_payer_delta_sat":70007,"reported_fee_sat_sum":7,"total_fee_msat":7000})

    def test_wrong_recipient_delta_refused(self):
        k=keys(); after=graph(k,True); after["juror03"][0]["local_balance"]="9999"
        with self.assertRaises(j.JurorLabError):
            j.verify_balances(k,graph(k),after,pays(k))

    def test_duplicate_hash_or_receiver_refused(self):
        k=keys(); p=pays(k)
        p[1]["payment_hash"]=p[0]["payment_hash"]
        with self.assertRaises(j.JurorLabError):
            j.verify_balances(k,graph(k),graph(k,True),p)
        p=pays(k); p[1]["recipient_pubkey"]=p[0]["recipient_pubkey"]
        with self.assertRaises(j.JurorLabError):
            j.verify_balances(k,graph(k),graph(k,True),p)

    def test_replaced_channel_refused(self):
        k=keys(); after=graph(k,True)
        after["buyer"][0]["channel_point"]=after["router"][0]["channel_point"]="f"*64+":0"
        with self.assertRaises(j.JurorLabError):
            j.verify_balances(k,graph(k),after,pays(k))

    def test_payment_proof_matches_exact_destination_route(self):
        k=keys(); h="a"*64; n="juror01"
        rec={"state":"SETTLED","amt_paid_sat":"10000"}
        payment={"payment_hash":h,"status":"SUCCEEDED","value_sat":"10000","fee_sat":"1","fee_msat":"1000",
                 "htlcs":[{"status":"SUCCEEDED","route":{"hops":[{"pub_key":k["router"]},{"pub_key":k[n]}]}}]}
        with patch.object(j,"lj",side_effect=[rec,{"payments":[payment]}]):
            proof=j.payment_evidence(n,h,k)
            self.assertEqual(proof["recipient_pubkey"],k[n])
            self.assertEqual(proof["receiver_state"],"SETTLED")
        payment["htlcs"][0]["route"]["hops"][1]["pub_key"]=k["juror02"]
        with patch.object(j,"lj",side_effect=[rec,{"payments":[payment]}]):
            with self.assertRaises(j.JurorLabError):
                j.payment_evidence(n,h,k)

    def test_receiver_unsettled_refused(self):
        with patch.object(j,"lj",return_value={"state":"OPEN","amt_paid_sat":"0"}):
            with self.assertRaises(j.JurorLabError):
                j.payment_evidence("juror01","a"*64,keys())

    def test_rpc_uncertainty_never_retries(self):
        k=keys(); report={}; h="a"*64; snapshots=[]
        def persist(): snapshots.append(copy.deepcopy(report))
        invoice="lnbcrt-fixture"
        decoded={"destination":k["juror01"],"num_satoshis":"10000","payment_hash":h}
        with patch.object(j,"setup_fresh",return_value=k), patch.object(j,"lj",
               side_effect=[{"payment_request":invoice},decoded]), patch.object(j,"ln",
               side_effect=TimeoutError) as send, patch.object(j,"payment_evidence",
               side_effect=j.JurorLabError("uncertain")):
            with self.assertRaises(j.JurorLabError):
                j.execute({},report,persist)
            self.assertEqual(send.call_count,1)
            self.assertEqual(len(report["payments"]),1)
            reserved=[s for s in snapshots if s.get("payments") and
                      s["payments"][0].get("status")=="PAYMENT_ATTEMPT_RESERVED"]
            self.assertTrue(reserved)
            self.assertEqual(reserved[0]["payments"][0]["payment_hash"],h)
            self.assertTrue(report["payments"][0]["command_returned_exception"])

    def test_duplicate_invoice_stops_before_second_send(self):
        k=keys(); report={}; h="a"*64
        def lj(n,op,*args):
            if op=="addinvoice": return {"payment_request":"lnbcrt-fixture"}
            if op=="decodepayreq":
                node=report["payments"][-1]["node"]
                return {"destination":k[node],"num_satoshis":"10000","payment_hash":h}
            raise AssertionError(op)
        with patch.object(j,"setup_fresh",return_value=k),patch.object(j,"lj",side_effect=lj),\
             patch.object(j,"ln") as send,patch.object(j,"payment_evidence",return_value={"payment_hash":h}):
            with self.assertRaises(j.JurorLabError): j.execute({},report,lambda:None)
            self.assertEqual(send.call_count,1)

    def test_offline_entry_no_docker(self):
        output=io.StringIO()
        with tempfile.TemporaryDirectory() as tmp,patch.object(j,"ROOT",Path(tmp)),\
             patch.object(Path,"home",return_value=Path(tmp)),\
             patch("sys.argv",["independent_jurors.py"]),patch.object(j,"preflight") as pre,\
             contextlib.redirect_stdout(output):
            self.assertEqual(j.main(),0)
            self.assertEqual(list(Path(tmp).iterdir()),[])
        pre.assert_not_called()
        self.assertEqual(json.loads(output.getvalue())["status"],"OFFLINE_PLAN_ONLY")

    def test_status_reads_only_and_reports_existing_journal(self):
        with tempfile.TemporaryDirectory() as tmp,patch.object(j,"ROOT",Path(tmp)),\
             patch.object(Path,"home",return_value=Path(tmp)),\
             patch("sys.argv",["independent_jurors.py","--status"]),patch.object(j,"preflight") as pre:
            output=io.StringIO()
            with contextlib.redirect_stdout(output):
                self.assertEqual(j.main(),0)
            self.assertEqual(json.loads(output.getvalue())["status"],"NOT_TESTED")
            directory=Path(tmp)/"results"/"independent-jurors-ledger"
            directory.mkdir(parents=True)
            j.rewards.write_report(directory,{"status":"STOP_NO_RETRY","stage":"reward_juror02","payments":[{"status":"PASS","payment_hash":"a"*64},{"status":"PAYMENT_ATTEMPT_RESERVED","payment_hash":"b"*64}]})
            output=io.StringIO()
            with contextlib.redirect_stdout(output): self.assertEqual(j.main(),1)
            status=json.loads(output.getvalue())
            self.assertEqual(status["payments_confirmed"],1)
            self.assertEqual(status["payment_attempts_recorded"],2)
            self.assertTrue(status["retry_forbidden"])
            pre.assert_not_called()


    def test_two_checkout_roots_one_shared_attempt(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp)/"zip1"; root.mkdir()
            second=Path(tmp)/"zip2"; second.mkdir()
            home=Path(tmp)/"home"; home.mkdir()
            marker=home/".satsisfactory"/"independent-jurors-v1"
            with patch.object(Path,"home",return_value=home),patch("sys.argv",["independent_jurors.py","--regtest","--yes-regtest"]),\
                 patch.object(j,"preflight",return_value={}),patch.object(j,"execute",side_effect=RuntimeError) as run,\
                 contextlib.redirect_stderr(io.StringIO()):
                with patch.object(j,"ROOT",root): self.assertEqual(j.main(),1)
                self.assertTrue(marker.is_dir())
                with patch.object(j,"ROOT",second): self.assertEqual(j.main(),1)
                self.assertEqual(run.call_count,1)
                self.assertFalse((second/"results").exists())
            report=(root/"results"/"independent-jurors-ledger"/"report.json").read_text()
            self.assertTrue(json.loads(report)["shared_attempt_reserved"])
            self.assertNotIn(str(marker),report)
            out=io.StringIO()
            with patch.object(j,"ROOT",second),patch.object(Path,"home",return_value=home),contextlib.redirect_stdout(out):
                self.assertEqual(j.report_status(),1)
            self.assertEqual(json.loads(out.getvalue())["status"],"SHARED_ATTEMPT_RESERVED_NO_LOCAL_REPORT")
            self.assertNotIn(str(marker),out.getvalue())

    def test_preflight_failure_and_status_never_reserve(self):
        with tempfile.TemporaryDirectory() as tmp,patch.object(j,"ROOT",Path(tmp)),\
             patch.object(Path,"home",return_value=Path(tmp)),\
             patch("sys.argv",["independent_jurors.py","--regtest","--yes-regtest"]),\
             patch.object(j,"preflight",side_effect=FileNotFoundError),contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(j.main(),1)
            self.assertEqual(list(Path(tmp).iterdir()),[])
            with contextlib.redirect_stdout(io.StringIO()): self.assertEqual(j.report_status(),0)
            self.assertEqual(list(Path(tmp).iterdir()),[])

    def test_marker_survives_local_journal_creation_failure(self):
        with tempfile.TemporaryDirectory() as tmp:
            root=Path(tmp)/"root"; root.mkdir()
            home=Path(tmp)/"home"; home.mkdir()
            journal=root/"results"/"independent-jurors-ledger"
            marker=home/".satsisfactory"/"independent-jurors-v1"
            original=Path.mkdir
            def fail_journal(self,*args,**kwargs):
                if self==journal: raise PermissionError("test checkout failure")
                return original(self,*args,**kwargs)
            with patch.object(j,"ROOT",root),patch.object(Path,"home",return_value=home),\
                 patch.object(Path,"mkdir",new=fail_journal):
                with self.assertRaises(PermissionError): j.reserve_attempt()
                self.assertTrue(marker.is_dir())
                self.assertFalse(journal.exists())
                with self.assertRaises(j.JurorLabError): j.reserve_attempt()

    def test_linked_results_or_shared_directories_refused(self):
        for kind in ("results","journal","shared","marker"):
            with self.subTest(kind=kind),tempfile.TemporaryDirectory() as tmp:
                root=Path(tmp)/"root"; root.mkdir()
                home=Path(tmp)/"home"; home.mkdir()
                target=Path(tmp)/"target"; target.mkdir()
                paths={"results":root/"results","journal":root/"results"/"independent-jurors-ledger",
                       "shared":home/".satsisfactory","marker":home/".satsisfactory"/"independent-jurors-v1"}
                path=paths[kind]; path.parent.mkdir(exist_ok=True)
                try: path.symlink_to(target,target_is_directory=True)
                except OSError: self.skipTest("symlink creation unavailable in this environment")
                with patch.object(j,"ROOT",root),patch.object(Path,"home",return_value=home):
                    with self.assertRaises(j.JurorLabError): j.reserve_attempt()
                    out=io.StringIO()
                    with contextlib.redirect_stdout(out): self.assertEqual(j.report_status(),1)
                    self.assertEqual(json.loads(out.getvalue())["status"],"JOURNAL_UNREADABLE_NO_RETRY")
                    self.assertEqual(list(target.iterdir()),[])

    def test_status_refuses_linked_report(self):
        with tempfile.TemporaryDirectory() as tmp,patch.object(j,"ROOT",Path(tmp)),patch.object(Path,"home",return_value=Path(tmp)):
            journal=Path(tmp)/"results"/"independent-jurors-ledger"; journal.mkdir(parents=True)
            private=Path(tmp)/"outside.json"; private.write_text('{"status":"UNAUTHORIZED_MARKER"}')
            try: (journal/"report.json").symlink_to(private)
            except OSError: self.skipTest("symlink creation unavailable in this environment")
            out=io.StringIO()
            with contextlib.redirect_stdout(out): self.assertEqual(j.report_status(),1)
            self.assertNotIn("UNAUTHORIZED_MARKER",out.getvalue())
            self.assertEqual(json.loads(out.getvalue())["status"],"JOURNAL_UNREADABLE_NO_RETRY")

    def test_explicit_pair_of_flags_required(self):
        for arg in ("--regtest","--yes-regtest"):
            with patch("sys.argv",["independent_jurors.py",arg]),contextlib.redirect_stderr(io.StringIO()):
                with self.assertRaises(SystemExit) as exc: j.main()
                self.assertEqual(exc.exception.code,2)

    def test_journal_survives_failure_and_second_attempt_refused(self):
        with tempfile.TemporaryDirectory() as tmp,patch.object(j,"ROOT",Path(tmp)),\
             patch.object(Path,"home",return_value=Path(tmp)),\
             patch("sys.argv",["independent_jurors.py","--regtest","--yes-regtest"]),\
             patch.object(j,"preflight",return_value={}),patch.object(j,"execute",side_effect=RuntimeError) as run,\
             contextlib.redirect_stderr(io.StringIO()):
            self.assertEqual(j.main(),1)
            self.assertEqual(j.main(),1)
            self.assertEqual(run.call_count,1)
            report=json.loads((Path(tmp)/"results"/"independent-jurors-ledger"/"report.json").read_text())
            self.assertEqual(report["status"],"STOP_NO_RETRY")

    def test_mainnet_core_rejected(self):
        with patch.object(j,"bj",return_value={"chain":"main"}):
            with self.assertRaises(j.JurorLabError):
                j.chain()

    def test_mainnet_node_rejected(self):
        with patch.object(j,"lj",return_value={"chains":[{"network":"mainnet"}],"identity_pubkey":keys()["buyer"]}):
            with self.assertRaises(j.JurorLabError):
                j.node_info("buyer")


if __name__=="__main__":
    unittest.main()
