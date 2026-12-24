"""Offline unit tests of the read-only verifier; no Docker daemon or wallet."""
import copy
import json
import unittest
from unittest.mock import patch

import verify_compose as v

def fixture(profile):
    p=v.project(profile)
    services={}
    for n in v.roster(profile):
        core=n=="bitcoin"
        svc={
            "image":v.CORE_IMAGE if core else v.LND_IMAGE,
            "command":v.core_command(profile) if core else list(v.LND_ARGS),
            "entrypoint":None,
            "networks":{"labnet":None},
            "volumes":[{"type":"volume","source":n+"-data","target":"/home/bitcoin/.bitcoin" if core else "/root/.lnd","volume":{}}],
            "security_opt":["no-new-privileges:true"],"restart":"no","pull_policy":"missing",
            "mem_limit":"536870912","cpus":2 if core else 1,
            "stop_grace_period":"1m0s" if core else "45s",
            "healthcheck":copy.deepcopy(v.CORE_HEALTH if core else v.LND_HEALTH),
        }
        if not core:
            svc.update(environment=dict(v.LND_ENV),hostname=n,depends_on={"bitcoin":{"condition":"service_healthy","required":True}})
        services[n]=svc
    return {"name":p,"services":services,
            "networks":{"labnet":{"name":p+"_labnet","driver":"bridge","ipam":{},"internal":True}},
            "volumes":{n+"-data":{"name":p+"_"+n+"-data"} for n in services}}

class StaticGuardTests(unittest.TestCase):
    def test_fixed_profiles_and_volume_disjointness(self):
        names=set()
        for profile,num in (("20",22),("30",32),("mining500",1)):
            with self.subTest(profile=profile):
                cfg=fixture(profile)
                r=v.verify_config(cfg,profile)
                self.assertEqual(r["services"],num)
                self.assertEqual(r["lnd_services"],num-1)
                self.assertEqual(r["docker_runtime"],"NOT_TESTED")
                self.assertFalse(names & v.volume_names(profile))
                names |= v.volume_names(profile)
        self.assertEqual(len(names),55)
    def test_reject_dangerous_or_wrong_config(self):
        mutations={
            "host port":lambda x:x["services"]["bitcoin"].update(ports=[{"published":"18443","target":18443}]),
            "host mount":lambda x:x["services"]["actor01"]["volumes"][0].update(type="bind",source="/host/.lnd"),
            "privileged":lambda x:x["services"]["router"].update(privileged=True),
            "remote network":lambda x:x["networks"]["labnet"].update(internal=False),
            "external volume":lambda x:x["volumes"]["bitcoin-data"].update(external=True),
            "shared volume":lambda x:x["services"]["actor02"]["volumes"][0].update(source="actor01-data"),
            "other project volume":lambda x:x["volumes"]["bitcoin-data"].update(name="satsisquorum-30-regtest_bitcoin-data"),
            "other project":lambda x:x.update(name="satsisquorum-30-regtest"),
            "extra service":lambda x:x["services"].update(unknown={}),
            "mainnet":lambda x:x["services"]["bitcoin"]["command"].append("-chain=main"),
            "auto mining":lambda x:x["services"]["bitcoin"]["command"].append("generatetoaddress"),
            "mutating health check":lambda x:x["services"]["bitcoin"]["healthcheck"].update(test=["CMD","bitcoin-cli","generatetoaddress"]),
            "restart always":lambda x:x["services"]["router"].update(restart="always"),
            "arbitrary image":lambda x:x["services"]["router"].update(image="arbitrary:latest"),
            "host PID":lambda x:x["services"]["router"].update(pid="host"),
            "entrypoint override":lambda x:x["services"]["router"].update(entrypoint=[]),
            "extra env":lambda x:x["services"]["router"]["environment"].update(UNCHECKED="extra"),
            "runtime alias":lambda x:x["services"]["actor01"]["networks"].update(labnet={"aliases":["other"]}),
            "volume driver options":lambda x:x["volumes"]["actor01-data"].update(driver_opts={"device":"/host"}),
        }
        for label,change in mutations.items():
            with self.subTest(label=label):
                c=fixture("20")
                change(c)
                with self.assertRaises(v.GuardError):
                    v.verify_config(c,"20")
    def test_mining_core_only_rejects_lnd_and_zmq(self):
        for label,mutate in (("LND",lambda x:x["services"].update(router={})),
                             ("ZMQ",lambda x:x["services"]["bitcoin"]["command"].extend(v.CORE_LND))):
            with self.subTest(label=label):
                c=fixture("mining500")
                mutate(c)
                with self.assertRaises(v.GuardError):
                    v.verify_config(c,"mining500")
    def test_compose_auth_escape(self):
        c=fixture("20")
        i=c["services"]["bitcoin"]["command"].index(v.AUTH)
        c["services"]["bitcoin"]["command"][i]=v.AUTH_ESCAPED
        self.assertEqual(v.verify_config(c,"20")["static_config"],"PASS")

class ContinuityMetadataTests(unittest.TestCase):
    def valid_volume(self,profile,logical):
        return {"Name":v.project(profile)+"_"+logical,"Driver":"local","Scope":"local","Options":None,
                "Labels":{"com.docker.compose.project":v.project(profile),"com.docker.compose.volume":logical}}
    def test_wrong_volume_labels_driver_options(self):
        expected=self.valid_volume("20","bitcoin-data")
        v.verify_volume_inspection(expected,"20","bitcoin-data")
        for change in (
            lambda x:x["Labels"].update({"com.docker.compose.project":v.project("30")}),
            lambda x:x.update(Options={"device":"/host"}),
            lambda x:x.update(Driver="remote"),
            lambda x:x.update(Scope="global")
        ):
            with self.subTest(change=change):
                x=copy.deepcopy(expected)
                change(x)
                with self.assertRaises(v.GuardError):
                    v.verify_volume_inspection(x,"20","bitcoin-data")
    def mock_daemon(self,profile,existing,foreign_holder=False):
        def read(args):
            if args[:3]==["docker","volume","ls"]:
                return "\n".join(sorted(existing))
            if args[:3]==["docker","network","ls"]:
                return ""
            if args[:3]==["docker","volume","inspect"]:
                return json.dumps([self.valid_volume(profile,args[3].removeprefix(v.project(profile)+"_"))])
            if args[:3]==["docker","ps","-a"]:
                if foreign_holder and args[4].startswith("volume="):
                    return "foreign\n"
                return ""
            raise AssertionError(f"Unexpected read-only mock call: {args[:3]}")
        return read
    def test_resume_missing_state_and_fresh_existing_rejected(self):
        p="20";expected=v.volume_names(p)
        with patch.object(v,"check_local_daemon",return_value="desktop-linux"),patch.object(v,"run_readonly",side_effect=self.mock_daemon(p,set())):
            with self.assertRaisesRegex(v.GuardError,"missing"):
                v.verify_existing_state(p,"resume",fixture(p))
            self.assertEqual(v.verify_existing_state(p,"fresh",fixture(p))["existing_expected_volumes"],0)
        with patch.object(v,"check_local_daemon",return_value="desktop-linux"),patch.object(v,"run_readonly",side_effect=self.mock_daemon(p,expected)):
            with self.assertRaisesRegex(v.GuardError,"Existing project state"):
                v.verify_existing_state(p,"fresh",fixture(p))
            r=v.verify_existing_state(p,"resume",fixture(p))
            self.assertEqual(r["existing_expected_volumes"],22)
            self.assertEqual(r["balances_channels_payments"],"NOT_CHECKED")
        with patch.object(v,"check_local_daemon",return_value="desktop-linux"),patch.object(v,"run_readonly",side_effect=self.mock_daemon(p,expected,foreign_holder=True)):
            with self.assertRaisesRegex(v.GuardError,"foreign container"):
                v.verify_existing_state(p,"resume",fixture(p))

if __name__=="__main__":
    unittest.main()
