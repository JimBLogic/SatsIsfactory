import copy
import importlib.util
import unittest
from pathlib import Path

spec = importlib.util.spec_from_file_location("lab", Path(__file__).parents[1] / "scripts" / "lab.py")
lab = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lab)


def config():
    return {"networks": {"labnet": {"internal": True}}, "services": {
        name: {"image": image, "networks": {"labnet": None}, "volumes": [],
               "command": ["-regtest" if name == "bitcoin" else "--bitcoin.regtest"]}
        for name, image in lab.EXPECTED_IMAGES.items()}}


class SafetyTests(unittest.TestCase):
    def test_allowed_config(self):
        lab.verify_config(config())

    def test_reject_public_network(self):
        c = config()
        c["networks"]["labnet"]["internal"] = False
        with self.assertRaises(lab.LabError):
            lab.verify_config(c)

    def test_reject_ports(self):
        c = config()
        c["services"]["bitcoin"]["ports"] = [{"published": "18443"}]
        with self.assertRaises(lab.LabError):
            lab.verify_config(c)

    def test_reject_host_mount(self):
        c = config()
        c["services"]["buyer"]["volumes"] = [{"type": "bind"}]
        with self.assertRaises(lab.LabError):
            lab.verify_config(c)

    def test_reject_wrong_chain(self):
        for chain in ["main", "test", "signet", None]:
            with self.subTest(chain=chain), self.assertRaises(lab.LabError):
                lab.require_regtest(chain)
        lab.require_regtest("regtest")

    def test_reject_missing_service(self):
        c = config()
        del c["services"]["adversary"]
        with self.assertRaises(lab.LabError):
            lab.verify_config(c)

    def test_reject_incorrect_image(self):
        c = config()
        c["services"]["buyer"]["image"] = "lightninglabs/lnd:latest"
        with self.assertRaises(lab.LabError):
            lab.verify_config(c)

    def test_invoice_checks(self):
        seller = "02" + "1" * 64
        decoded = {"destination": seller, "num_satoshis": "10000", "payment_hash": "1" * 64}
        lab.verify_invoice("lnbcrt1-test-fixture", decoded, seller)
        for invoice, fields in [
            ("lnbc1-not-real", {}),
            ("lntb1-not-real", {}),
            ("lnbcrt1-test-fixture", {"destination": "other"}),
            ("lnbcrt1-test-fixture", {"num_satoshis": "10001"}),
            ("lnbcrt1-test-fixture", {"payment_hash": "bad"}),
        ]:
            with self.subTest(invoice=invoice, fields=fields), self.assertRaises(lab.LabError):
                lab.verify_invoice(invoice, {**decoded, **fields}, seller)


if __name__ == "__main__":
    unittest.main()
