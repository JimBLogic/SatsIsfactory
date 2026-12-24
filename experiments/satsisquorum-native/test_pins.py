"""Offline regression for release pin enforcement using fictional tiny files.
These tests do not attest the actual release; verify-only checks real artifacts.
"""
import importlib.util
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

BASE=Path(__file__).parent

def profile(size):
 spec=importlib.util.spec_from_file_location(f"native{size}",BASE/f"native{size}.py")
 module=importlib.util.module_from_spec(spec);spec.loader.exec_module(module)
 return module

class Pins(unittest.TestCase):
 def test_both_fixed_profiles(self):
  for size in (20,30):
   with self.subTest(size=size):
    m=profile(size)
    self.assertEqual(len(m.ACTORS),size)
    self.assertEqual(len(m.NODES),size+1)
    self.assertEqual(set(m.ARCHIVE_PINS),{"core","lnd"})
    self.assertEqual(set(p.name for p in m.BINARY_PINS),{"bitcoind","bitcoin-cli","lnd","lncli"})

 def test_pin_checks(self):
  for size in (20,30):
   m=profile(size)
   with self.subTest(size=size),tempfile.TemporaryDirectory() as temp:
    d=Path(temp);archives={};archive_pins={};binary_pins={}
    for name in ("core","lnd"):
     a=d/f"{name}.tar.gz";a.write_bytes(f"fake pinned {name}".encode())
     pin=m.sha(a);manifest=d/f"{name}.manifest"
     manifest.write_text(f"{pin}  {a.name}\n")
     archives[name]=(a,manifest);archive_pins[name]=pin
    for name in ("bitcoind","bitcoin-cli","lnd","lncli"):
     p=d/name;p.write_bytes(f"fake pinned {name}".encode());binary_pins[p]=m.sha(p)
    with patch.object(m,"ARCHIVES",archives),patch.object(m,"ARCHIVE_PINS",archive_pins),patch.object(m,"BINARY_PINS",binary_pins):
     actual=m.release_manifest()
     self.assertEqual(actual["core"],archive_pins["core"])
     self.assertEqual(actual["verified_binary_sha256"],{p.name:h for p,h in binary_pins.items()})
     a,mf=archives["core"];original=a.read_bytes();manifest=mf.read_text()
     a.write_bytes(b"changed")
     mf.write_text(f"{m.sha(a)}  {a.name}\n")
     with self.assertRaisesRegex(m.LabFailure,"pinned archive checksum mismatch"):m.release_manifest()
     a.write_bytes(original);mf.write_text(manifest)
     path=next(iter(binary_pins));path.write_bytes(b"malicious replacement")
     with self.assertRaisesRegex(m.LabFailure,"pinned executable checksum mismatch"):m.release_manifest()

if __name__=="__main__":unittest.main()
