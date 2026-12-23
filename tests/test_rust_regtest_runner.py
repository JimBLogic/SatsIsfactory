"""Orchestration regression checks, deliberately no Docker/Rust execution."""
import contextlib
import io
import json
from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from scripts import rust_regtest as runner


class RunnerGateTests(unittest.TestCase):
    def execute(self, args, setup_error=None, settlement_error=None, startup_error=None):
        with tempfile.TemporaryDirectory() as d:
            root=Path(d)
            binary=root/"test-core.exe"
            binary.write_bytes(b"synthetic mocked executable")
            seen=[]
            def run_case(parent,size,amount,scenario,mode):
                name=f"{mode}-{size}-{scenario}"
                seen.append(name)
                path=parent/name/"report.json"
                if mode=="regtest" and settlement_error:
                    raise settlement_error
                if mode=="offline":
                    return path, {"status":"OFFLINE_SIGNATURES_ONLY","rust_calls":{},"negative_rust_key_link_checks":5}
                return path,{"status":"CONFIRMED","funding_txid":"f"*64,"payout_txid":"a"*64,
                             "payout_confirmations":1,"rust_calls":{},"checks":{}}
            def ready(mark):
                mark("docker_start")
                if startup_error:
                    raise startup_error
                seen.append("bitcoin_ready")
            def setup():
                seen.append("lightning_setup")
                if setup_error:
                    raise setup_error
            with patch.object(runner,"ROOT",root),patch.object(runner,"CRATE",root / "rust-core"),patch.object(runner,"BINARY",binary), \
                 patch.object(runner,"OFFLINE_CASES",[(7,100_000,"seller-win")]), \
                 patch.object(runner,"CASES",[(7,100_000,"seller-win")]), \
                 patch.object(runner,"run_case",side_effect=run_case), \
                 patch.object(runner,"ready_for_regtest",side_effect=ready), \
                 patch.object(runner.lab,"setup",side_effect=setup), \
                 patch("sys.argv",["rust_regtest.py",*args]), \
                 contextlib.redirect_stdout(io.StringIO()),contextlib.redirect_stderr(io.StringIO()):
                code=runner.main()
            result_path=next((root/"results").glob("rust-regtest-*/summary.json"))
            result=json.loads(result_path.read_text())
            self.assertEqual(result["lock_retained"],(root/"results"/".rust-regtest-running").exists())
            return code,result,seen

    def test_preflight_failure_reports_stage_and_releases_lock(self):
        code,s,seen=self.execute(["--regtest","--rewards"],startup_error=runner.lab.LabError("Timeout waiting for Bitcoin Core"))
        self.assertEqual(code,1)
        self.assertEqual(s["regtest"],"NOT_TESTED")
        self.assertEqual(s["lightning"],"NOT_TESTED")
        self.assertEqual(s["stage"],"docker_start")
        self.assertIn("Timeout",s["failure_reason"])
        self.assertFalse(s["lock_retained"])
        self.assertEqual(seen,["offline-7-seller-win"])

    def test_lightning_failure_preserves_confirmed_bitcoin_result(self):
        code,s,seen=self.execute(["--regtest","--rewards"],setup_error=runner.lab.LabError("Timeout waiting for two-hop route"))
        self.assertEqual(code,1)
        self.assertEqual(s["regtest"],"PASS")
        self.assertEqual(s["lightning"],"FAILED_OR_UNCERTAIN")
        self.assertEqual(s["stage"],"lightning_setup")
        self.assertEqual(s["counts"]["confirmed_settlements"],1)
        self.assertTrue(s["lock_retained"])
        self.assertLess(seen.index("regtest-7-seller-win"),seen.index("lightning_setup"))

    def test_onchain_only_success_never_runs_lightning_setup(self):
        code,s,seen=self.execute(["--regtest"])
        self.assertEqual(code,0)
        self.assertEqual(s["regtest"],"PASS")
        self.assertEqual(s["lightning"],"NOT_TESTED")
        self.assertNotIn("lightning_setup",seen)
        self.assertFalse(s["lock_retained"])

    def test_uncertain_settlement_keeps_lock(self):
        code,s,seen=self.execute(["--regtest"],settlement_error=runner.escrow.EscrowError("payout not confirmed"))
        self.assertEqual(code,1)
        self.assertEqual(s["regtest"],"FAILED_OR_UNCERTAIN")
        self.assertTrue(s["lock_retained"])

    def test_doctor_is_read_only_when_route_unavailable(self):
        node={"version":"test","synced_to_chain":True}
        channel={"active":True,"local_balance":"123"}
        with patch.object(runner.lab,"preflight"),patch.object(runner.lab,"verify_runtime_network",return_value={"Internal":True}), \
             patch.object(runner.lab,"chain_info",return_value={"chain":"regtest","blocks":123}), \
             patch.object(runner.lab,"node_info",return_value=node),patch.object(runner.lab,"channels",return_value=[channel]), \
             patch.object(runner.lab,"topology",return_value={"router":"router","seller":"seller"}), \
             patch.object(runner.lab,"active",return_value=True), \
             patch.object(runner.lab,"lnj",side_effect=runner.lab.LabError("unable to find a path")), \
             patch.object(runner.lab,"up") as up,patch.object(runner.lab,"setup") as setup,patch.object(runner.lab,"mine") as mine, \
             contextlib.redirect_stdout(io.StringIO()) as output:
            self.assertEqual(runner.doctor(),1)
            data=json.loads(output.getvalue())
        self.assertEqual(data["status"],"DEGRADED")
        self.assertFalse(data["route_available"])
        self.assertIn("unable to find a path",data["route_detail"])
        up.assert_not_called();setup.assert_not_called();mine.assert_not_called()

    def test_diagnostic_redacts_credentials_and_hex(self):
        value=runner.lab_error_detail(runner.lab.LabError("rpcpassword=secret123 "+("a"*64)+" unable to find a path"))
        self.assertNotIn("secret123",value)
        self.assertNotIn("a"*64,value)
        self.assertIn("unable to find a path",value)

class ReconnectExistingTests(unittest.TestCase):
    KEYS = {"buyer":"02"+"11"*32,"router":"02"+"22"*32,"seller":"03"+"33"*32}
    def test_inactive_existing_channels_use_fixed_compose_dns(self):
        connections=set()
        calls=[]
        def ln(sender,*args):
            calls.append((sender,args))
            connections.add((sender,self.KEYS["router"] if sender=="buyer" else self.KEYS["seller"]))
            return ""
        with patch.object(runner.lab,"active",return_value=False), \
             patch.object(runner.lab,"peer_connected",side_effect=lambda n,k:(n,k) in connections), \
             patch.object(runner.lab,"ln",side_effect=ln):
            runner.lab.reconnect_existing("buyer","router",self.KEYS)
            runner.lab.reconnect_existing("router","seller",self.KEYS)
        self.assertEqual(calls,[
            ("buyer",("connect","--perm","--timeout=15s",self.KEYS["router"]+"@router:9735")),
            ("router",("connect","--perm","--timeout=15s",self.KEYS["seller"]+"@seller:9735")),
        ])

    def test_active_existing_channel_does_not_reconnect(self):
        with patch.object(runner.lab,"active",return_value=True),patch.object(runner.lab,"ln") as ln:
            runner.lab.reconnect_existing("buyer","router",self.KEYS)
        ln.assert_not_called()

    def test_wrong_peer_pair_refused(self):
        with patch.object(runner.lab,"ln") as ln:
            with self.assertRaises(runner.lab.LabError):
                runner.lab.reconnect_existing("buyer","seller",self.KEYS)
        ln.assert_not_called()

    def test_setup_restores_existing_channels_without_mining_or_funding(self):
        with patch.object(runner.lab,"preflight"),patch.object(runner.lab,"verify_runtime_network"), \
             patch.object(runner.lab,"chain_info",return_value={"blocks":163}), \
             patch.object(runner.lab,"miner_wallet"),patch.object(runner.lab,"ready_nodes"), \
             patch.object(runner.lab,"node_info",return_value={"synced_to_chain":True}), \
             patch.object(runner.lab,"topology",return_value=self.KEYS), \
             patch.object(runner.lab,"linked",return_value=True),patch.object(runner.lab,"active",return_value=True), \
             patch.object(runner.lab,"lnj",return_value={"routes":[{}]}), \
             patch.object(runner.lab,"reconnect_existing") as reconnect, \
             patch.object(runner.lab,"mine") as mine,patch.object(runner.lab,"miner") as miner, \
             patch.object(runner.lab,"ln") as ln:
            runner.lab.setup()
        self.assertEqual(reconnect.call_count,2)
        mine.assert_not_called();miner.assert_not_called();ln.assert_not_called()

if __name__=="__main__":
    unittest.main()
