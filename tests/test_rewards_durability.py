"""Replay and crash-safety tests. All Core/LND calls mocked; no Docker."""
from contextlib import ExitStack, redirect_stderr
import io
import copy
import json
from pathlib import Path
import sqlite3
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "scripts"))
import rewards_v2 as rewards


PAYOUT = "a" * 64
FUNDING = "b" * 64
JUROR = "c" * 64
HASH = "d" * 64
GENESIS = rewards.REGTEST_GENESIS
DIGEST = "e" * 64


def proof(payout=PAYOUT, funding=FUNDING, vout=0):
    return {"funding_txid": funding, "funding_vout": vout, "payout_txid": payout,
            "payout_confirmations": 2, "blockhash": "1" * 64}


def reward_plan():
    return {"binding": "FIXED_SYNTHETIC_NOSTR_ECDSA_PANEL_BOUND_TO_ESCROW_TEMPLATE",
            "recipients": [{"test_pubkey": JUROR, "amount_sat": 1_000}],
            "recipient_count": 1, "total_reward_sat": 1_000, "max_total_sat": 100_000}


def rows(db, table):
    with sqlite3.connect(str(db)) as connection:
        return connection.execute("SELECT * FROM " + table).fetchall()


class SharedLedgerTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.db = self.root / "shared" / "rewards.sqlite3"

    def reserve(self, p=None):
        return rewards.reserve_shared_payout(self.db, GENESIS, p or proof(), DIGEST)

    def test_same_payout_and_same_outpoint_are_independently_unique(self):
        self.reserve()
        for p in (proof(), proof(payout="f" * 64), proof(funding="f" * 64)):
            with self.subTest(p=p):
                with self.assertRaises(rewards.RewardError):
                    self.reserve(p)
        self.assertEqual(len(rows(self.db, "reward_claims")), 1)
        self.reserve(proof(payout="f" * 64, vout=1))
        self.assertEqual(len(rows(self.db, "reward_claims")), 2)

    def test_fresh_shared_database_exactly_one_concurrent_claim(self):
        # Independent processes, not a single Python process/memory lock.
        modules = str(Path(rewards.__file__).resolve().parent)
        code = ("import sys; sys.path.insert(0,sys.argv[1]); "
                "import rewards_v2 as r; from pathlib import Path\n"
                "try:\n r.reserve_shared_payout(Path(sys.argv[2]),r.REGTEST_GENESIS,"
                "{'funding_txid':'b'*64,'funding_vout':0,'payout_txid':'a'*64},'e'*64)\n"
                " print('CLAIMED')\n"
                "except r.RewardError:\n print('BLOCKED')\n")
        processes = [subprocess.Popen([sys.executable, "-c", code, modules, str(self.db)],
                                      stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True)
                     for _ in range(6)]
        outputs = []
        try:
            for process in processes:
                stdout, stderr = process.communicate(timeout=30)
                self.assertEqual(process.returncode, 0, stderr)
                outputs.append(stdout.strip())
        finally:
            for process in processes:
                if process.poll() is None:
                    process.kill()
                    process.communicate()
        self.assertEqual(outputs.count("CLAIMED"), 1, outputs)
        self.assertEqual(outputs.count("BLOCKED"), 5, outputs)
        self.assertEqual(len(rows(self.db, "reward_claims")), 1)

    def test_process_exit_after_durable_reservation_does_not_allow_replay(self):
        modules = str(Path(rewards.__file__).resolve().parent)
        code = ("import os,sys; sys.path.insert(0,sys.argv[1]); "
                "import rewards_v2 as r; from pathlib import Path; "
                "p={'funding_txid':'b'*64,'funding_vout':0,'payout_txid':'a'*64}; "
                "owner=r.reserve_shared_payout(Path(sys.argv[2]),r.REGTEST_GENESIS,p,'e'*64); "
                "r.reserve_shared_payment(Path(sys.argv[2]),r.REGTEST_GENESIS,p,owner,'c'*64,'d'*64,1000); "
                "os._exit(17)")
        child=subprocess.run([sys.executable,"-c",code,modules,str(self.db)],capture_output=True,timeout=30)
        self.assertEqual(child.returncode,17,child.stderr)
        self.assertEqual(rows(self.db,"reward_attempts")[0][4],HASH)
        self.assertIsNone(rows(self.db,"reward_attempts")[0][-1])
        with self.assertRaises(rewards.RewardError):
            self.reserve()

    def test_empty_corrupt_or_unexpected_database_fails_closed(self):
        self.db.parent.mkdir()
        for content in (b"", b"not an SQLite database"):
            with self.subTest(content=content):
                # Simulate damaged storage; only isolated test paths altered.
                self.db.write_bytes(content)
                with self.assertRaises(rewards.RewardError):
                    self.reserve()
                self.assertEqual(self.db.read_bytes(), content)
        other = self.root / "wrong.sqlite3"
        with sqlite3.connect(str(other)) as db:
            db.execute("PRAGMA user_version=1")
            db.execute("CREATE TABLE unrelated (x TEXT)")
        with self.assertRaises(rewards.RewardError):
            rewards.reserve_shared_payout(other, GENESIS, proof(), DIGEST)

    def test_payment_attempt_cannot_recreate_missing_database(self):
        owner = "0"*64
        with self.assertRaises(rewards.RewardError):
            rewards.reserve_shared_payment(self.db, GENESIS, proof(), owner, JUROR, HASH, 1_000)
        self.assertFalse(self.db.exists())

    def test_duplicate_payment_hash_gates_all_claims(self):
        p2 = proof(payout="f" * 64, funding="2" * 64)
        owner = self.reserve()
        second_owner = self.reserve(p2)
        rewards.reserve_shared_payment(self.db, GENESIS, proof(), owner, JUROR, HASH, 1_000)
        with self.assertRaises(rewards.RewardError):
            rewards.reserve_shared_payment(self.db, GENESIS, p2, second_owner, JUROR, HASH, 1_000)
        with self.assertRaises(rewards.RewardError):
            rewards.reserve_shared_payment(self.db, GENESIS, proof(), owner, JUROR, "f" * 64, 1_000)
        self.assertEqual(len(rows(self.db, "reward_attempts")), 1)

    def test_confirmation_only_for_original_reserved_identity_hash_amount(self):
        owner = self.reserve()
        rewards.reserve_shared_payment(self.db, GENESIS, proof(), owner, JUROR, HASH, 1_000)
        for p, juror, h, amount in ((proof(payout="f"*64), JUROR, HASH, 1_000),
                                    (proof(), "f"*64, HASH, 1_000),
                                    (proof(), JUROR, "f"*64, 1_000),
                                    (proof(), JUROR, HASH, 999)):
            with self.assertRaises(rewards.RewardError):
                rewards.confirm_shared_payment(self.db, GENESIS, p, owner, juror, h, amount)
        self.assertIsNone(rows(self.db, "reward_attempts")[0][-1])
        rewards.confirm_shared_payment(self.db, GENESIS, proof(), owner, JUROR, HASH, 1_000)
        self.assertIsNotNone(rows(self.db, "reward_attempts")[0][-1])
        with self.assertRaises(rewards.RewardError):
            rewards.confirm_shared_payment(self.db, GENESIS, proof(), owner, JUROR, HASH, 1_000)

    def test_attempt_owned_only_by_creator_of_claim(self):
        owner = self.reserve()
        with self.assertRaises(rewards.RewardError):
            rewards.reserve_shared_payment(self.db, GENESIS, proof(), "0"*64, JUROR, HASH, 1_000)
        rewards.reserve_shared_payment(self.db, GENESIS, proof(), owner, JUROR, HASH, 1_000)
        with self.assertRaises(rewards.RewardError):
            rewards.confirm_shared_payment(self.db, GENESIS, proof(), "0"*64, JUROR, HASH, 1_000)
        with self.assertRaises(rewards.RewardError):
            rewards.confirm_shared_payment(self.db, GENESIS, proof(), owner, JUROR, HASH, "1000")
        self.assertIsNone(rows(self.db, "reward_attempts")[0][-1])

    def test_genesis_and_outpoint_validation(self):
        for chain, p in (("other", proof()), (GENESIS, proof(vout=2**32)),
                         (GENESIS, proof(vout=True)), (GENESIS, proof(payout=FUNDING))):
            with self.subTest(chain=chain, p=p):
                with self.assertRaises(rewards.RewardError):
                    rewards.reserve_shared_payout(self.db, chain, p, DIGEST)
        self.assertFalse(self.db.exists())

    def test_chain_identity_requires_regtest_and_canonical_genesis(self):
        with patch.object(rewards.lab, "chain_info", return_value={"chain": "main"}), \
             patch.object(rewards.lab, "btc") as btc:
            with self.assertRaises(rewards.RewardError):
                rewards.chain_identity()
            btc.assert_not_called()
        with patch.object(rewards.lab, "chain_info", return_value={"chain": "regtest"}), \
             patch.object(rewards.lab, "btc", return_value="0" * 64):
            with self.assertRaises(rewards.RewardError):
                rewards.chain_identity()
        with patch.object(rewards.lab, "chain_info", return_value={"chain": "regtest"}), \
             patch.object(rewards.lab, "btc", return_value=GENESIS):
            self.assertEqual(rewards.chain_identity(), GENESIS)

    def test_shared_location_does_not_depend_on_checkout(self):
        with patch.object(Path, "home", return_value=self.root):
            with patch.object(rewards, "ROOT", self.root / "one"):
                one = rewards.shared_ledger_path()
            with patch.object(rewards, "ROOT", self.root / "two"):
                self.assertEqual(one, rewards.shared_ledger_path())


class PayReplayTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.db = self.root / "shared" / "rewards.sqlite3"
        self.ch1 = self.root / "checkout-1"
        self.ch2 = self.root / "checkout-2"
        self.calls = []
        self.keys = {"buyer":"buyer", "router": "router", "seller": "seller"}

    def execute(self, checkout, *, payment_error=False, verify_error=False,
                reserve_error=False, channel_override=None):
        out = checkout / "results" / "run"
        out.mkdir(parents=True, exist_ok=False)
        report = {"status": "NOT_TESTED"}
        self.report = report
        self.out = out
        self.calls.clear()
        def channels(node):
            c = {"remote_pubkey": "router" if node == "buyer" else "seller",
                 "local_balance": "100000", "active": True, "capacity": "200000",
                 "pending_htlcs": [], "unsettled_balance": "0", "local_chan_reserve_sat": "2000"}
            if channel_override:
                c.update(channel_override)
            return [c]
        def lnj(node, cmd, *args):
            self.calls.append(("lnj", cmd))
            if cmd == "addinvoice":
                self.assertEqual(len(rows(self.db, "reward_claims")), 1)
                return {"payment_request": "lnbcrt-fixture"}
            if cmd == "decodepayreq":
                return {"destination": "seller", "num_satoshis": "1000", "payment_hash": HASH}
            raise AssertionError(cmd)
        def ln(node, cmd, *args):
            self.calls.append(("ln", cmd))
            self.assertEqual(cmd, "payinvoice")
            attempt = rows(self.db, "reward_attempts")
            self.assertEqual(len(attempt), 1)
            self.assertEqual(attempt[0][4], HASH)
            self.assertIsNone(attempt[0][-1])
            local = json.loads((out / "report.json").read_text())
            self.assertEqual(local["payments"][0]["status"], "PAYMENT_ATTEMPT_RESERVED")
            self.assertEqual(local["payments"][0]["payment_hash"], HASH)
            if payment_error:
                raise RuntimeError("Ambiguous command return")
            return ""
        def verify(*args):
            self.calls.append(("verify", "payment"))
            if verify_error:
                raise rewards.RewardError("Unable to verify")
            return {"payment_hash": HASH, "amount_sat":1_000,
                    "receiver_state":"SETTLED","sender_state":"SUCCEEDED"}
        with ExitStack() as stack:
            fn = lambda obj, attr, **kwargs: stack.enter_context(patch.object(obj, attr, **kwargs))
            fn(rewards, "ROOT", new=checkout)
            fn(rewards, "shared_ledger_path", return_value=self.db)
            fn(rewards, "local_docker_guard")
            fn(rewards.lab, "preflight")
            fn(rewards.lab, "verify_runtime_network", return_value={"Internal":True})
            fn(rewards, "chain_identity", return_value=GENESIS)
            fn(rewards.lab, "topology", return_value=self.keys)
            fn(rewards.lab, "active", return_value=True)
            fn(rewards.lab, "channels", side_effect=channels)
            fn(rewards, "verify_settlement", return_value=proof())
            fn(rewards.lab, "lnj", side_effect=lnj)
            fn(rewards.lab, "ln", side_effect=ln)
            fn(rewards, "verify_payment", side_effect=verify)
            if reserve_error:
                fn(rewards, "reserve_shared_payment", side_effect=rewards.RewardError("write interrupted"))
            rewards.pay_regtest({}, reward_plan(), out, report, fresh_fixture=True)
        return report

    def test_success_and_cross_checkout_replay(self):
        report = self.execute(self.ch1)
        self.assertEqual(report["status"], "PASS_REGTEST_FIXTURE_PAYMENTS")
        self.assertEqual(self.calls.count(("ln", "payinvoice")), 1)
        self.assertIsNotNone(rows(self.db, "reward_attempts")[0][-1])
        self.assertEqual(report["replay_guard"]["chain_id"], GENESIS)
        self.assertNotIn(rows(self.db, "reward_claims")[0][-1], json.dumps(report))
        with self.assertRaises(rewards.RewardError):
            self.execute(self.ch2)
        self.assertEqual(self.calls, [])

    def test_command_error_with_confirmed_payment_is_not_retried(self):
        report = self.execute(self.ch1, payment_error=True)
        self.assertEqual(report["status"], "PASS_REGTEST_FIXTURE_PAYMENTS")
        self.assertTrue(report["payments"][0]["command_returned_exception"])
        self.assertEqual(self.calls.count(("ln", "payinvoice")), 1)
        self.assertIsNotNone(rows(self.db, "reward_attempts")[0][-1])

    def test_ambiguous_payment_leaves_reserved_hash_and_blocks_other_checkout(self):
        with self.assertRaises(rewards.RewardError):
            self.execute(self.ch1, payment_error=True, verify_error=True)
        self.assertEqual(self.report["status"], "STOP_NO_RETRY")
        self.assertEqual(self.calls.count(("ln", "payinvoice")), 1)
        self.assertEqual(rows(self.db, "reward_attempts")[0][4], HASH)
        self.assertIsNone(rows(self.db, "reward_attempts")[0][-1])
        with self.assertRaises(rewards.RewardError):
            self.execute(self.ch2)
        self.assertEqual(self.calls, [])

    def test_shared_reservation_failure_before_payment(self):
        with self.assertRaises(rewards.RewardError):
            self.execute(self.ch1, reserve_error=True)
        self.assertEqual(self.report["status"], "STOP_NO_RETRY")
        self.assertNotIn(("ln", "payinvoice"), self.calls)
        self.assertEqual(len(rows(self.db, "reward_claims")), 1)
        self.assertEqual(rows(self.db, "reward_attempts"), [])

    def test_legacy_checkout_marker_also_preserves_shared_claim(self):
        old = self.ch1 / "results" / "rewards-ledger" / PAYOUT
        old.mkdir(parents=True)
        (old / "report.json").write_text("legacy local marker", encoding="utf-8")
        with self.assertRaises(rewards.RewardError):
            self.execute(self.ch1)
        self.assertEqual(self.calls, [])
        self.assertEqual(len(rows(self.db, "reward_claims")), 1)
        self.assertEqual((old / "report.json").read_text(), "legacy local marker")
        with self.assertRaises(rewards.RewardError):
            self.execute(self.ch2)
        self.assertEqual(self.calls, [])

    def test_historical_report_refused_before_any_docker_call(self):
        with patch.object(rewards, "local_docker_guard") as guard:
            with self.assertRaises(rewards.RewardError):
                rewards.pay_regtest({}, reward_plan(), None, {})
            guard.assert_not_called()
        with patch.object(rewards, "local_docker_guard") as guard, \
             patch.object(sys, "argv", ["rewards_v2.py", "--mode", "regtest", "--yes-regtest",
                                        "--escrow-report", "old.json", "--out", "historical"]), \
             redirect_stderr(io.StringIO()) as err:
            with self.assertRaises(SystemExit) as exc:
                rewards.main()
            self.assertEqual(exc.exception.code, 2)
            self.assertIn("historical", err.getvalue())
            guard.assert_not_called()

    def test_route_preflight_accounts_reserve_and_pending_htlcs(self):
        for changes in ({"local_balance": "3000"}, {"pending_htlcs": [{}]},
                        {"unsettled_balance": "1"}, {"local_chan_reserve_sat": None}):
            with self.subTest(changes=changes):
                checkout = self.root / str(len(list(self.root.iterdir())))
                with self.assertRaises(rewards.RewardError):
                    self.execute(checkout, channel_override=changes)
                self.assertEqual(self.calls, [])
                self.assertFalse(self.db.exists())

    def test_ambiguous_channel_topology_fails_closed(self):
        c = {"remote_pubkey":"peer", "local_balance":"100000", "active":True,
             "capacity":"200000", "pending_htlcs":[], "unsettled_balance":"0",
             "local_chan_reserve_sat":"2000"}
        self.assertEqual(rewards.spendable_channel([c], "peer"), 98000)
        for channels in ([], [c, c], [c, {**c, "active":False}], [{**c, "active":"true"}]):
            with self.assertRaises(rewards.RewardError):
                rewards.spendable_channel(channels, "peer")

    def test_malformed_direct_plan_cannot_reach_docker(self):
        for field, value in (("recipient_count", 2), ("total_reward_sat", 1_001),
                             ("max_total_sat", 999), ("recipients", [])):
            p = copy.deepcopy(reward_plan())
            p[field] = value
            with patch.object(rewards, "local_docker_guard") as guard:
                with self.assertRaises(rewards.RewardError):
                    rewards.pay_regtest({}, p, None, {}, fresh_fixture=True)
                guard.assert_not_called()


class FreshRunnerTests(unittest.TestCase):
    RUN_ID = "20261224T060000Z-1234abcd"

    def setUp(self):
        import run_suite_v2 as runner
        import escrow_v2 as escrow
        import jury_v2 as jury
        self.runner, self.escrow, self.jury = runner, escrow, jury
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        (self.root / "scripts").mkdir()
        (self.root / "scripts" / "rewards_v2.py").write_text("# mock", encoding="utf-8")
        self.source = Path("results") / f"suite-escrow-{self.RUN_ID}-7-seller-win" / "report.json"
        path = self.root / self.source
        path.parent.mkdir(parents=True)
        checks = {k: {"allowed":False, "expected":False, "result":"PASS"}
                  for k in runner.ESCROW_NEGATIVE_CHECKS}
        checks.update({k: {"allowed":True, "expected":True, "result":"PASS"}
                       for k in runner.ESCROW_POSITIVE_CHECKS})
        script = "0014" + "aa"*20
        self.fixture = {
            "schema":"cypherlab-escrow-v2","network":"regtest","status":"CONFIRMED",
            "scenario":"seller-win","outcome":"seller","jury_size":7,"quorum":5,
            "funding_utxo_spent":True,"amount_sat":100_000,"fee_sat":2000,"funded_sat":102_000,
            "payout_confirmations":1,"funding_vout":0,"contract_hash":"1"*64,
            "funding_txid":FUNDING,"payout_txid":PAYOUT,"checks":checks,
            "payout_outputs":[{"sat":100_000,"script_pub_key":script}],
            "manifest":{"outcomes":{"seller":[[100_000,script]]}}
        }
        raw=json.dumps(self.fixture).encode()
        path.write_bytes(raw)
        import hashlib
        evidence=runner.escrow_evidence(self.fixture,7,"seller-win",100_000,"seller")
        self.saved={"synthetic_jury_links":"PASS","payout_witness":"PASS_OFFLINE_SIGNATURES_AND_STRUCTURE"}
        evidence.update({"source_report_sha256":hashlib.sha256(raw).hexdigest(),
                         "saved_report_verification":self.saved})
        self.records=[{"test_id":f"escrow.{n}.{scenario}","status":"PASS"}
                      for n, scenario, _, _ in runner.ESCROW_CASES]
        self.seller=next(r for r in self.records if r["test_id"]=="escrow.7.seller-win")
        self.seller.update({"proof":evidence,"source_report":self.source.as_posix()})
        self.plan={"binding":"FIXED_SYNTHETIC_NOSTR_ECDSA_PANEL_BOUND_TO_ESCROW_TEMPLATE",
                   "total_reward_sat":70_000,"recipient_count":7,"receiver_model":"synthetic single receiver",
                   "recipients":[{"test_pubkey":f"{n:064x}","amount_sat":10_000} for n in range(1,8)]}

    def call(self, *, change_saved=False, no_paid_status=False):
        def pay(e,p,out,report,*,fresh_fixture=False):
            self.assertTrue(fresh_fixture)
            self.assertEqual(e,self.fixture)
            self.assertEqual(p,self.plan)
            report.update({"network":"regtest","status":"STOP_NO_RETRY" if no_paid_status else
                           "PASS_REGTEST_FIXTURE_PAYMENTS",
                           "settlement":{"payout_txid":PAYOUT},
                           "payments":[{"status":"PASS","sender_state":"SUCCEEDED",
                            "receiver_state":"SETTLED","amount_sat":10_000,
                            "payment_hash":f"{n:064x}"} for n in range(1,8)]})
            rewards.write_report(out,report)
        with patch.object(rewards,"ROOT",self.root), \
             patch.object(self.escrow,"verify_saved_report",return_value={} if change_saved else self.saved), \
             patch.object(rewards,"load_linked_jury",return_value=({},True)), \
             patch.object(self.jury,"verify_report",return_value={}), \
             patch.object(rewards,"plan",return_value=self.plan), \
             patch.object(rewards,"pay_regtest",side_effect=pay) as called, \
             patch.object(self.runner,"command",side_effect=AssertionError("no subprocess reward CLI")):
            result=self.runner.rewards_regtest(True,self.RUN_ID,self.records,root=self.root)
        return result,called.call_count

    def test_current_suite_uses_fresh_in_process_reward_and_persisted_evidence(self):
        result,count=self.call()
        self.assertEqual(count,1)
        self.assertEqual(result["status"],"PASS",result)
        self.assertEqual(result["proof"]["total_rewards_sat"],70_000)

    def test_suite_rejects_replaced_or_historical_report(self):
        self.seller["source_report"]="results/old/report.json"
        self.assertEqual(self.call()[0]["status"],"FAIL")
        self.seller["source_report"]=self.source.as_posix()
        (self.root/self.source).write_text(json.dumps({**self.fixture,"note":"changed"}),encoding="utf-8")
        result,count=self.call()
        self.assertEqual(count,0)
        self.assertEqual(result["status"],"FAIL")

    def test_suite_rechecks_saved_signatures_and_does_not_infer_payment_success(self):
        result,count=self.call(change_saved=True)
        self.assertEqual(count,0)
        self.assertEqual(result["status"],"FAIL")
        result,count=self.call(no_paid_status=True)
        self.assertEqual(count,1)
        self.assertEqual(result["status"],"FAIL")

    def test_suite_requires_all_distinct_fresh_cases(self):
        self.records[-1]=self.records[0]
        result,count=self.call()
        self.assertEqual(count,0)
        self.assertEqual(result["status"],"NOT TESTED")


if __name__ == "__main__":
    unittest.main()
