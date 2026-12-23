"""Offline unit tests. No Docker, network, external wallets or funds."""
import copy
import hashlib
import json
import struct
import sys
import types
import unittest
from unittest.mock import patch
from scripts import escrow_v2 as e


def fixture(size=7, delay=6):
    return e.Contract(100_003, 2_000, size, delay, *(
        b"\x00\x14" + bytes([i])*20 for i in (1, 2, 3))).reserve_templates("ab"*32, 1)


def parse_stack(tx, raw):
    """Check witness shape independently from Spend.wire (not script interpreter)."""
    offset = 6 + len(tx.body())
    def compact():
        nonlocal offset
        prefix = raw[offset]
        offset += 1
        if prefix < 253:
            return prefix
        size = {253: 2, 254: 4, 255: 8}[prefix]
        n = int.from_bytes(raw[offset:offset+size], "little")
        offset += size
        return n
    result = []
    count = compact()
    for _ in range(count):
        size = compact()
        result.append(raw[offset:offset+size])
        offset += size
    assert raw[offset:] == bytes(4)
    return result


class EscrowUnitTests(unittest.TestCase):
    def setUp(self):
        self.c = fixture()

    def test_compact_size_and_script_numbers(self):
        self.assertEqual(e.cs(252), b"\xfc")
        self.assertEqual(e.cs(253), b"\xfd\xfd\x00")
        self.assertEqual(e.cs(65536), b"\xfe\x00\x00\x01\x00")
        self.assertEqual(e.scriptnum(16), b"\x60")
        self.assertEqual(e.scriptnum(17), b"\x01\x11")
        self.assertEqual(e.scriptnum(144), b"\x02\x90\x00")
        for value in (-1, 2**64, True, 1.2):
            with self.assertRaises(e.EscrowError):
                e.cs(value)

    def test_branch_key_separation_and_commitment(self):
        c = self.c
        allkeys = [e.pubkey(k) for group in (c.coop, c.templates, c.recovery, c.jury) for k in group]
        self.assertEqual(len(set(allkeys)), 13)
        self.assertEqual(e.sha256(e.canonical(c.manifest)), c.commitment)
        self.assertEqual(c.script[:35], b"\x20" + c.commitment + b"\x75\x63")
        self.assertEqual(c.spk, b"\x00\x20" + hashlib.sha256(c.script).digest())
        with self.assertRaises(e.EscrowError):
            e.build_script(c.commitment, allkeys[:2], allkeys[:2], allkeys[4:6], allkeys[6:], c.m, c.delay)
        with self.assertRaises(e.EscrowError):
            e.build_script(c.commitment, allkeys[:2], allkeys[2:4], allkeys[4:6], allkeys[6:], 4, c.delay)

    def test_policy_boundaries(self):
        for bad in ((9_999, 2_000, 7, 6), (10_000, 2_001, 7, 6),
                    (1_000_000_001, 2_000, 7, 6), (100_000, 999, 7, 6),
                    (100_000, 2_000, 5, 6), (100_000, 2_000, 7, 1),
                    (100_000, 2_000, 7, 145), (True, 2_000, 7, 6)):
            with self.assertRaises(e.EscrowError):
                e.valid_params(*bad)
        self.assertEqual(fixture(10).m, 7)

    def test_outcomes_exact_sats_no_rounding_loss(self):
        c = self.c
        self.assertEqual(c.outcomes["seller"][0][0], 100_003)
        self.assertEqual(c.outcomes["buyer"][0][1], c.dest["buyer"])
        self.assertEqual([x[0] for x in c.outcomes["partial"]], [70_002, 30_001])
        self.assertEqual([x[0] for x in c.outcomes["recovery"]], [50_001, 50_002])
        for outputs in c.outcomes.values():
            self.assertEqual(sum(a for a, _ in outputs), c.funded - c.fee)

    def test_all_presignatures_verify_against_specific_templates(self):
        c = self.c
        self.assertEqual(set(c.signed_templates), {"seller", "buyer", "partial", "recovery"})
        candidates = set()
        for name, (tx, sigs) in c.signed_templates.items():
            group = c.recovery if name == "recovery" else c.templates
            self.assertEqual(len(sigs), 2)
            self.assertTrue(all(e.verify(e.pubkey(k), sig, tx.digest(c.funded, c.script))
                                for k, sig in zip(group, sigs)))
            candidates.add(tx.txid_hex())
        self.assertEqual(len(candidates), 4)
        with self.assertRaises(e.EscrowError):
            c.reserve_templates("cd"*32, 0)

    def test_output_amount_prevout_sequence_and_script_mutation_fail(self):
        c = self.c
        tx, paired = c.signed_templates["seller"]
        altered = [
            e.Spend(tx.txid, tx.vout, tx.sequence, ((c.amount, c.dest["adversary"]),)),
            e.Spend(tx.txid, tx.vout, tx.sequence, ((c.amount-1, c.dest["seller"]),)),
            e.Spend("cd"*32, tx.vout, tx.sequence, tx.outputs),
            e.Spend(tx.txid, tx.vout+1, tx.sequence, tx.outputs),
            e.Spend(tx.txid, tx.vout, tx.sequence-1, tx.outputs),
        ]
        for k, sig in zip(c.templates, paired):
            p = e.pubkey(k)
            self.assertTrue(all(not e.verify(p, sig, a.digest(c.funded, c.script)) for a in altered))
            self.assertFalse(e.verify(p, sig, tx.digest(c.funded+1, c.script)))
            self.assertFalse(e.verify(p, sig, tx.digest(c.funded, c.script+b"\x75")))
            self.assertFalse(e.verify(p, sig[:-1]+b"\x81", tx.digest(c.funded, c.script)))

    def test_cross_branch_replay_cannot_be_authorized_by_other_keygroup(self):
        c = self.c
        for name, (tx, paired) in c.signed_templates.items():
            digest = tx.digest(c.funded, c.script)
            self.assertTrue(all(not e.verify(e.pubkey(k), sig, digest) for k in c.coop for sig in paired))
            wrong = c.templates if name == "recovery" else c.recovery
            self.assertTrue(all(not e.verify(e.pubkey(k), sig, digest) for k in wrong for sig in paired))

    def test_jury_threshold_witness_shapes_and_cryptographic_signatures(self):
        for size in (7, 10):
            c = fixture(size)
            tx, raw = c.dispute("partial")
            stack = parse_stack(tx, raw)
            self.assertEqual(stack[0], b"")
            self.assertEqual(stack[c.m+1], b"")
            self.assertEqual(stack[-3:], [b"\x01", b"", c.script])
            self.assertEqual(len(stack), c.m+7)
            votes = stack[1:c.m+1]
            self.assertTrue(all(e.verify(e.pubkey(k), sig, tx.digest(c.funded, c.script))
                                for k, sig in zip(c.jury[1:1+c.m], votes)))
            fewer = parse_stack(tx, c.dispute("partial", c.m-1)[1])
            self.assertEqual(fewer[c.m], b"")  # missing signature
            with self.assertRaises(e.EscrowError):
                c.dispute("partial", c.m+1)

    def test_cooperative_one_signature_and_timeout_witness_shapes(self):
        c = self.c
        tx, raw = c.cooperative(False)
        stack = parse_stack(tx, raw)
        self.assertEqual(stack[0], b"")
        self.assertEqual(stack[2:], [b"", b"\x01", c.script])
        tx2, raw2 = c.cooperative()
        self.assertEqual(tx.txid_hex(), tx2.txid_hex())
        self.assertNotEqual(raw, raw2)
        self.assertTrue(all(parse_stack(tx2, raw2)[i] for i in (1, 2)))
        rt, rr = c.recovery_tx()
        rs = parse_stack(rt, rr)
        self.assertEqual(rt.sequence, c.delay)
        self.assertEqual(rs[0], b"")
        self.assertEqual(rs[-3:], [b"", b"", c.script])
        self.assertTrue(all(e.verify(e.pubkey(k), sig, rt.digest(c.funded, c.script))
                            for k, sig in zip(c.recovery, rs[1:3])))
        self.assertNotEqual(rt.txid_hex(), tx.txid_hex())

    def test_bip143_exact_serialization_manual_preimage(self):
        # Standalone known structure for one input, one P2WPKH output, version 2.
        tx = e.Spend("ab"*32, 3, 0xfffffffe, ((10_000, bytes.fromhex("0014"+"01"*20)),))
        op = bytes.fromhex("ab"*32 + "03000000")
        seq = bytes.fromhex("feffffff")
        output = bytes.fromhex("1027000000000000160014"+"01"*20)
        script = b"\x51"
        dsha = lambda x: hashlib.sha256(hashlib.sha256(x).digest()).digest()
        expected = (bytes.fromhex("02000000") + dsha(op) + dsha(seq) + op + bytes.fromhex("0151") +
                    bytes.fromhex("f82a000000000000") + seq + dsha(output) + bytes.fromhex("0000000001000000"))
        self.assertEqual(tx.preimage(11_000, script), expected)
        self.assertEqual(tx.digest(11_000, script), dsha(expected))
        self.assertEqual(tx.stripped(), bytes.fromhex("0200000001")+op+b"\x00"+seq+b"\x01"+output+bytes(4))

    def test_offline_never_claims_chain_confirmed(self):
        for size in (7, 10):
            for scenario in e.SCENARIOS:
                args = types.SimpleNamespace(amount_sat=100_000, fee_sat=2_000, jury=size,
                                             delay_blocks=6, scenario=scenario)
                report = e.offline(args, {})
                self.assertEqual(report["status"], "OFFLINE_SIGNATURES_ONLY")
                self.assertEqual(report["checks"]["bitcoin_core_consensus"], "NOT_TESTED")
                self.assertNotIn("funding_txid", report)
                self.assertNotIn("payout_txid", report)
                self.assertEqual(report["outcome"], e.scenario_outcome(scenario))
                self.assertNotIn("private_key", json.dumps(report))

    def test_receipt_only_never_generates_full_cooperative_signature(self):
        args = types.SimpleNamespace(amount_sat=100_000, fee_sat=2_000, jury=7,
                                     delay_blocks=6, scenario="receipt-only")
        original = e.Contract.cooperative
        with patch.object(e.Contract, "cooperative", autospec=True, side_effect=original) as spy:
            report = e.offline(args, {})
            self.assertEqual(report["outcome"], "recovery")
            self.assertEqual(spy.call_count, 1)
            self.assertEqual(spy.call_args.kwargs, {"full": False})

    def test_regtest_flag_is_required_before_any_output_or_rpc(self):
        with patch.object(sys, "argv", ["escrow_v2.py", "--mode", "regtest"]), \
             patch.object(e, "report_path") as path, patch.object(e, "regtest") as rpc:
            self.assertEqual(e.main(), 1)
            path.assert_not_called()
            rpc.assert_not_called()

    def test_reject_unsafe_output_name_before_writing(self):
        for out in ("../escape", "/tmp/file", ".", "a/b", "x"*82):
            with self.assertRaises(e.EscrowError):
                e.report_path(out)

    def test_redirected_output_and_cross_branch_construct_without_valid_templates(self):
        c = self.c
        self.assertGreater(len(c.redirected()), 100)
        self.assertGreater(len(c.cross_branch()), 100)
        self.assertNotEqual(c.redirected(), c.dispute("seller")[1])


    def test_saved_report_reconstructs_contract_and_rejects_tampering(self):
        args = types.SimpleNamespace(amount_sat=100_000, fee_sat=2_000, jury=7,
                                     delay_blocks=6, scenario="partial")
        r = e.offline(args, {})
        self.assertEqual(e.verify_saved_report(r)["preauthorized_templates"], "PASS")
        for field in ("witness_script_hex", "contract_hash", "escrow_script_pub_key", "recovery_raw_tx"):
            bad = copy.deepcopy(r)
            bad[field] = "00" + bad[field][2:]
            # If original happens to begin 00, change first byte to FF instead.
            if bad[field] == r[field]:
                bad[field] = "ff" + bad[field][2:]
            with self.assertRaises((e.EscrowError, ValueError)):
                e.verify_saved_report(bad)
        bad = copy.deepcopy(r)
        bad["template_authorizations"]["partial"] = bad["template_authorizations"]["seller"]
        with self.assertRaises(e.EscrowError):
            e.verify_saved_report(bad)
        bad = copy.deepcopy(r)
        bad["manifest"]["outcomes"]["partial"][0][0] -= 1
        with self.assertRaises(e.EscrowError):
            e.verify_saved_report(bad)

    def test_invalid_ordered_jury_signer_indices_fail(self):
        c = self.c
        for indices in ([0, 0, 1, 2, 3], [4, 3, 2, 1, 0], [1, 2, 3, 4], [1, 2, 3, 4, 7]):
            with self.assertRaises(e.EscrowError):
                c.dispute("seller", indices=indices)

    @unittest.skipUnless(e.BACKEND == "coincurve", "linked jury needs coincurve")
    def test_linked_panel_dual_key_signatures_bind_to_script(self):
        try:
            from scripts import jury_v2
        except ImportError:
            self.skipTest("jury_v2 is integrated on the main research branch")
        for size, amount, wanted in ((7, 100_000, 5), (10, 100_000_000, 7)):
            for scenario in ("seller-win", "buyer-win", "partial", "no-quorum", "cooperative"):
                args = types.SimpleNamespace(amount_sat=amount, fee_sat=2_000, jury=size,
                                             delay_blocks=6, scenario=scenario, link_jury=True)
                r = e.offline(args, {})
                link = r["linked_jury"]
                b = link["prefunding_bundle"]
                self.assertEqual(e.verify_saved_report(r)["synthetic_jury_links"], "PASS")
                self.assertTrue(jury_v2.verify_key_links(b["policy"], b["panel"], b["key_links"]))
                self.assertEqual([x["onchain_pub"] for x in b["key_links"]], r["manifest"]["jury_keys"])
                self.assertEqual(len(link["fixture_verdict_chain_indices"]),
                                 0 if scenario in ("no-quorum", "cooperative") else wanted)
        bad = copy.deepcopy(r)
        bad["linked_jury"]["prefunding_bundle"]["key_links"][0]["onchain_pub"] = (
            bad["linked_jury"]["prefunding_bundle"]["key_links"][1]["onchain_pub"])
        with self.assertRaises((e.EscrowError, ValueError)):
            e.verify_saved_report(bad)

    @unittest.skipUnless(e.BACKEND == "coincurve", "linked jury needs coincurve")
    def test_linked_panel_rejects_wrong_threshold(self):
        try:
            from scripts import jury_v2
        except ImportError:
            self.skipTest("jury_v2 unavailable in standalone branch")
        args = types.SimpleNamespace(amount_sat=100_000, fee_sat=2_000, jury=10,
                                     delay_blocks=6, scenario="cooperative", link_jury=True)
        with self.assertRaises(e.EscrowError):
            e.make_linker(args)


    def test_payout_artifact_all_offline_cases_and_tampered_locktime(self):
        for size in (7, 10):
            for scenario in e.SCENARIOS:
                args = types.SimpleNamespace(amount_sat=100_000, fee_sat=2_000, jury=size,
                                             delay_blocks=6, scenario=scenario)
                r = e.offline(args, {})
                self.assertEqual(r["status"], "OFFLINE_SIGNATURES_ONLY")
                self.assertNotIn("payout_txid", r)
                self.assertEqual(e.verify_saved_report(r)["payout_witness"], "PASS_OFFLINE_SIGNATURES_AND_STRUCTURE")
                bad = copy.deepcopy(r)
                bad["payout_raw_tx"] = bad["payout_raw_tx"][:-2] + "ff"
                with self.assertRaises(e.EscrowError):
                    e.verify_saved_report(bad)

    def test_same_txid_invalid_witness_rejected(self):
        c = fixture()
        for scenario, chosen, full, wrong in (
            ("cooperative", "seller", c.cooperative(), c.cross_branch()),
            ("seller-win", "seller", c.dispute("seller"), c.dispute("seller", c.m-1)[1]),
            ("no-quorum", "recovery", c.recovery_tx(),
             c.recovery_tx()[1][:-5] + bytes([c.recovery_tx()[1][-5] ^ 1]) + c.recovery_tx()[1][-4:])
        ):
            tx, raw = full
            r = c.evidence()
            r.update(scenario=scenario, outcome=chosen, network="regtest", status="PAYOUT_ATTEMPT",
                     funding_candidate_txid=tx.txid, funding_vout=tx.vout,
                     payout_candidate_txid=tx.txid_hex(), payout_raw_tx=raw.hex())
            self.assertEqual(e.verify_saved_report(r)["payout_witness"], "PASS_OFFLINE_SIGNATURES_AND_STRUCTURE")
            r["payout_raw_tx"] = wrong.hex()
            with self.assertRaises(e.EscrowError):
                e.verify_saved_report(r)

    @unittest.skipUnless(e.BACKEND == "coincurve", "linked jury needs coincurve")
    def test_linked_final_jurors_must_match_verified_vote_indices(self):
        try:
            from scripts import jury_v2
        except ImportError:
            self.skipTest("jury_v2 unavailable in standalone branch")
        for size, amount in ((7, 100_000), (10, 100_000_000)):
            for scenario in e.SCENARIOS:
                args = types.SimpleNamespace(amount_sat=amount, fee_sat=2_000, jury=size,
                                             delay_blocks=6, scenario=scenario, link_jury=True)
                r = e.offline(args, {})
                self.assertEqual(e.verify_saved_report(r)["payout_witness"], "PASS_OFFLINE_SIGNATURES_AND_STRUCTURE")
            args = types.SimpleNamespace(amount_sat=amount, fee_sat=2_000, jury=size,
                                         delay_blocks=6, scenario="seller-win", link_jury=True)
            c = e.Contract(amount, 2_000, size, 6, *(
                bytes.fromhex("0014") + bytes([i])*20 for i in (1, 2, 3)),
                panel_linker=e.make_linker(args)).reserve_templates("ab"*32, 3)
            tx, raw = c.dispute("seller", indices=c.linked_jury["fixture_verdict_chain_indices"])
            r = c.evidence()
            r.update(scenario="seller-win", outcome="seller", network="regtest", status="PAYOUT_ATTEMPT",
                     funding_candidate_txid=tx.txid, funding_vout=tx.vout,
                     payout_candidate_txid=tx.txid_hex(), payout_raw_tx=raw.hex())
            self.assertEqual(e.verify_saved_report(r)["payout_witness"], "PASS_OFFLINE_SIGNATURES_AND_STRUCTURE")
            r["payout_raw_tx"] = c.dispute("seller")[1].hex()
            with self.assertRaises(e.EscrowError):
                e.verify_saved_report(r)

if __name__ == "__main__":
    unittest.main()
