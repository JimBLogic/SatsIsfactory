#!/usr/bin/env python3
"""Regtest-only cooperative 2-of-2 exercise; not jury-enforced escrow."""
import argparse
import hashlib
import json
import sys
from decimal import Decimal

from coincurve import PrivateKey
if __package__:
    from . import commerce as c, lab
else:
    import commerce as c
    import lab

TEST_PRICE_SAT = 10_000
TEST_FEE_SAT = 1_000  # deliberately visible research fee, not a market estimate
BASE58 = "123456789ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz"


def sats_btc(sats):
    if type(sats) is not int or sats < 0:
        raise c.EvidenceError("invalid sat amount")
    return f"{Decimal(sats) / Decimal(100_000_000):.8f}"


def regtest_wif(key):
    # Standard compressed test-network WIF encoding, not cryptographic signing.
    # These ephemeral keys are only used inside the already verified regtest lab.
    data = b"\xef" + key.secret + b"\x01"
    raw = data + hashlib.sha256(hashlib.sha256(data).digest()).digest()[:4]
    number = int.from_bytes(raw, "big")
    enc = ""
    while number:
        number, remainder = divmod(number, 58)
        enc = BASE58[remainder] + enc
    return enc


def report_to(report, dest):
    (dest / "report.json").write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")


def cooperative_test(report, dest):
    if report["state"] != "ACCEPTED" or report["cooperative_eligible"] is not True:
        raise c.EvidenceError("No acceptance: do not even fund the chain exercise")
    lab.preflight()
    lab.verify_runtime_network()
    lab.chain_info()
    lab.ready_nodes()
    lab.miner_wallet()
    # Independent temporary BTC keys, never reused as Nostr identities.
    keys = [PrivateKey(), PrivateKey()]
    pubs = [k.public_key.format(compressed=True).hex() for k in keys]
    multisig = lab.data(lab.btc("createmultisig", 2, json.dumps(pubs), "bech32"))
    address, script = multisig["address"], multisig["redeemScript"]
    seller = lab.lnj("seller", "newaddress", "p2wkh")["address"]
    if not address.startswith("bcrt1") or not seller.startswith("bcrt1"):
        raise c.EvidenceError("Refusing non-regtest address")
    spk = lab.data(lab.btc("validateaddress", address))["scriptPubKey"]
    # Confirm the advertised P2WSH commits to the actual witness script.
    if spk != "0020" + hashlib.sha256(bytes.fromhex(script)).hexdigest():
        raise c.EvidenceError("Wrong witness script commitment")
    amount = TEST_PRICE_SAT + TEST_FEE_SAT
    report["chain_experiment"] = {"network": "regtest", "escrow_address": address,
                                   "script_type": "P2WSH_2_OF_2", "funded_sat": amount,
                                   "seller_output_sat": TEST_PRICE_SAT, "spend_fee_sat": TEST_FEE_SAT,
                                   "status": "FUNDING_ATTEMPT"}
    report_to(report, dest)
    # No auto retry; only the trusted local fictional miner wallet funds the exercise.
    txid = lab.miner("sendtoaddress", address, sats_btc(amount))
    report["chain_experiment"]["funding_txid"] = txid
    report_to(report, dest)
    print("Regtest funding TXID:", txid)
    lab.mine(1)
    funding = lab.data(lab.btc("getrawtransaction", txid, "true"))
    outs = [o for o in funding["vout"] if o["scriptPubKey"]["hex"] == spk
            and Decimal(str(o["value"])) * 100_000_000 == amount]
    if len(outs) != 1 or funding.get("confirmations", 0) < 1:
        raise c.EvidenceError("Funded output not uniquely confirmed")
    vout = outs[0]["n"]
    inp = json.dumps([{"txid": txid, "vout": vout}])
    raw = lab.btc("createrawtransaction", inp, json.dumps({seller: sats_btc(TEST_PRICE_SAT)}))
    prev = json.dumps([{"txid": txid, "vout": vout, "scriptPubKey": spk,
                        "witnessScript": script, "amount": sats_btc(amount)}])
    try:
        # Bitcoin Core signs with actual ECDSA private test keys, not Nostr signatures.
        partial = lab.data(lab.btc("signrawtransactionwithkey", raw,
                                   json.dumps([regtest_wif(keys[0])]), prev, "ALL"))
        if partial["complete"] is not False:
            raise c.EvidenceError("Single signer must not complete 2-of-2")
        denied = lab.data(lab.btc("testmempoolaccept", json.dumps([partial["hex"]])))[0]
        if denied.get("allowed") is not False:
            raise c.EvidenceError("Single signer unexpectedly accepted by mempool")
        signed = lab.data(lab.btc("signrawtransactionwithkey", partial["hex"],
                                  json.dumps([regtest_wif(keys[1])]), prev, "ALL"))
        if signed["complete"] is not True:
            raise c.EvidenceError("Two-signature transaction incomplete")
    except (lab.LabError, KeyError) as exc:
        # Never log a signing RPC's argument list or temporary WIF.
        raise c.EvidenceError("Regtest signing RPC failed; do not retry automatically") from exc
    check = lab.data(lab.btc("testmempoolaccept", json.dumps([signed["hex"]])))[0]
    if check.get("allowed") is not True:
        raise c.EvidenceError("Bitcoin Core rejected 2-of-2 payout")
    report["chain_experiment"].update({"funding_vout": vout, "one_signature_rejected": True,
                                       "two_signatures_preflight": True, "status": "PAYOUT_ATTEMPT",
                                       "payout_candidate_txid": check["txid"]})
    report_to(report, dest)
    payout_txid = lab.btc("sendrawtransaction", signed["hex"])
    if payout_txid != check["txid"]:
        raise c.EvidenceError("Payout TXID changed unexpectedly")
    report["chain_experiment"]["payout_txid"] = payout_txid
    report_to(report, dest)
    lab.mine(1)
    payout = lab.data(lab.btc("getrawtransaction", payout_txid, "true"))
    if (payout.get("confirmations", 0) < 1 or len(payout["vin"]) != 1 or len(payout["vout"]) != 1
            or payout["vin"][0]["txid"] != txid or payout["vin"][0]["vout"] != vout
            or payout["vin"][0].get("txinwitness", [])[-1:] != [script]
            or payout["vout"][0]["scriptPubKey"].get("address") != seller
            or Decimal(str(payout["vout"][0]["value"])) * 100_000_000 != TEST_PRICE_SAT):
        raise c.EvidenceError("Confirmed payout evidence mismatch")
    report["chain_experiment"].update({"status": "CONFIRMED_COOPERATIVE_2_OF_2",
                                      "payout_confirmations": payout["confirmations"],
                                      "funding_confirmations": funding["confirmations"],
                                      "payout_vsize": payout["vsize"]})
    report["escrow"] = "REGTEST_COOPERATIVE_CONFIRMED"
    report_to(report, dest)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--gate", choices=("auto-test", "manual"), default="manual")
    parser.add_argument("--scenario", choices=("unconfirmed", "received-only", "accepted", "refused"),
                        default="accepted")
    parser.add_argument("--out", default="commerce-chain-01")
    args = parser.parse_args()
    report, dest = None, None
    try:
        if not c.human_gate(args.gate):
            raise c.EvidenceError("human gate denied; no test transaction")
        report = c.demo(TEST_PRICE_SAT, args.scenario, args.gate)
        dest = c.export_report(report, args.out)  # make report before any chain action
        if not report["cooperative_eligible"]:
            print("NO_FUNDING: receipt/acceptance policy, not proof of nondelivery")
            return 0
        cooperative_test(report, dest)
        print(json.dumps(report["chain_experiment"], indent=2))
    except (c.EvidenceError, lab.LabError, KeyError, ValueError, OSError) as exc:
        if report is not None and dest is not None and "chain_experiment" in report:
            report["chain_experiment"]["status"] = "FAILED_OR_UNCERTAIN_DO_NOT_RETRY"
            report_to(report, dest)
        print(f"STOP: {exc}; inspect the report and the original transaction before repeating.", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
