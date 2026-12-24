#!/usr/bin/env python3
"""Read-only static Compose candidate verifier. Never starts or mutates a daemon."""
from __future__ import annotations

import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys

BASE = Path(__file__).resolve().parent
SIZES = {"20": 20, "30": 30, "mining500": 0}
CORE_IMAGE = "bitcoin/bitcoin:32.1"
LND_IMAGE = "lightninglabs/lnd:v0.21.8-beta"
AUTH = "-rpcauth=cypherlab:cypherlab20261222$a2411fbdefefa68fc9ca8fd7d753e1560345f92d1eb5ae99e700ae7a1dd5ef1f"
AUTH_ESCAPED = AUTH.replace("$", "$$")
PARSER_SHA256 = "7af95166a730b87e172d4fc9aefea8725d3c6c7327d59149267b452114ddb7d4"  # upstream v2.39.4 Linux x86_64
CORE_BASE = [
    "bitcoind", "-regtest", "-server=1", "-listen=0", "-connect=0", "-dnsseed=0",
    "-discover=0", "-listenonion=0", "-fallbackfee=0.0002", "-txindex=1", "-dbcache=64", AUTH,
]
CORE_LND = ["-rpcbind=0.0.0.0:18443", "-rpcallowip=0.0.0.0/0",
            "-zmqpubrawblock=tcp://0.0.0.0:28332", "-zmqpubrawtx=tcp://0.0.0.0:28333"]
CORE_ONLY = ["-rpcbind=127.0.0.1:18443", "-rpcallowip=127.0.0.1"]
LND_ARGS = [
    "--bitcoin.active", "--bitcoin.regtest", "--bitcoin.node=bitcoind",
    "--bitcoind.rpchost=bitcoin:18443", "--bitcoind.rpcuser=cypherlab",
    "--bitcoind.rpcpass=regtest-only-not-a-real-secret",
    "--bitcoind.zmqpubrawblock=tcp://bitcoin:28332", "--bitcoind.zmqpubrawtx=tcp://bitcoin:28333",
    "--listen=0.0.0.0:9735", "--rpclisten=127.0.0.1:10009", "--norest",
    "--nobootstrap", "--noseedbackup", "--trickledelay=1000", "--gossip.sub-batch-delay=250ms",
    "--debuglevel=warn",
]
CORE_HEALTH = {
    "test": ["CMD", "bitcoin-cli", "-regtest", "-rpcuser=cypherlab",
             "-rpcpassword=regtest-only-not-a-real-secret", "getblockchaininfo"],
    "interval": "5s", "timeout": "5s", "retries": 30, "start_period": "15s",
}
LND_HEALTH = {
    "test": ["CMD", "lncli", "--network=regtest", "getinfo"],
    "interval": "10s", "timeout": "5s", "retries": 30, "start_period": "30s",
}
LND_ENV = {"GOMAXPROCS": "2", "GOMEMLIMIT": "180MiB"}
FORBIDDEN_OVERRIDES = (
    "DOCKER_HOST", "DOCKER_CONTEXT", "COMPOSE_PROJECT_NAME", "COMPOSE_FILE",
    "COMPOSE_PROFILES", "COMPOSE_ENV_FILES", "COMPOSE_PATH_SEPARATOR", "COMPOSE_COMPATIBILITY",
)

class GuardError(ValueError):
    pass

def need(ok, reason):
    if not ok:
        raise GuardError(reason)

def roster(profile):
    need(profile in SIZES, "Unknown fixed profile")
    n = SIZES[profile]
    return ("bitcoin", "router", *(f"actor{i:02d}" for i in range(1, n + 1))) if n else ("bitcoin",)

def project(profile):
    need(profile in SIZES, "Unknown fixed profile")
    return f"satsisquorum-{profile}-regtest"

def core_command(profile):
    return CORE_BASE + (CORE_LND if SIZES[profile] else CORE_ONLY)

def command_normalized(value):
    need(isinstance(value, list) and all(type(a) is str for a in value), "Expected command argument list")
    return [AUTH if a == AUTH_ESCAPED else a for a in value]

def check_exact(obj, keys, reason, optional=()):
    need(isinstance(obj, dict) and set(keys) <= set(obj) <= set(keys) | set(optional), reason)

def volume_names(profile):
    return {f"{project(profile)}_{n}-data" for n in roster(profile)}

def verify_config(config, profile):
    """Check normalized parser data, not a YAML text approximation."""
    nodes = roster(profile)
    p = project(profile)
    check_exact(config, {"name", "services", "networks", "volumes"}, "Unexpected top-level configuration",
                optional={"x-lnd"} if SIZES[profile] else ())
    need(config["name"] == p, "Wrong fixed project name")
    need(isinstance(config["services"], dict) and set(config["services"]) == set(nodes), "Wrong service roster")
    need(isinstance(config["networks"], dict) and set(config["networks"]) == {"labnet"}, "Unexpected networks")
    net = config["networks"]["labnet"]
    check_exact(net, {"name", "driver", "internal"}, "Unexpected network options", optional={"ipam", "external"})
    need(net["name"] == p + "_labnet" and net["driver"] == "bridge" and net["internal"] is True
         and not net.get("external") and net.get("ipam", {}) == {}, "Network must be project-scoped internal bridge")
    vols = config["volumes"]
    need(isinstance(vols, dict) and set(vols) == {n + "-data" for n in nodes}, "Unexpected volumes")
    for n, svc in config["services"].items():
        is_core = n == "bitcoin"
        common = {"image", "command", "networks", "volumes", "security_opt", "restart",
                  "pull_policy", "mem_limit", "cpus", "stop_grace_period", "healthcheck"}
        extra = set() if is_core else {"environment", "depends_on", "hostname"}
        check_exact(svc, common | extra, f"{n}: extra/missing service fields (host access refused)", optional={"entrypoint"})
        need(svc.get("entrypoint") is None, f"{n}: runtime entrypoint override")
        need(svc["image"] == (CORE_IMAGE if is_core else LND_IMAGE), f"{n}: unexpected image")
        need(command_normalized(svc["command"]) == (core_command(profile) if is_core else LND_ARGS),
             f"{n}: unexpected Regtest command")
        need(svc["networks"] in ({"labnet": None}, {"labnet": {}}), f"{n}: unexpected network attachments/aliases")
        need(svc["security_opt"] == ["no-new-privileges:true"] and svc["restart"] == "no"
             and svc["pull_policy"] == "missing", f"{n}: unexpected security/restart/pull policy")
        need(svc["mem_limit"] in ("536870912", 536870912) and type(svc["cpus"]) in (int, float)
             and svc["cpus"] == (2 if is_core else 1), f"{n}: unexpected resources")
        need(svc["stop_grace_period"] in (("60s", "1m0s") if is_core else ("45s",)), f"{n}: unsafe stop grace period")
        need(svc["healthcheck"] == (CORE_HEALTH if is_core else LND_HEALTH), f"{n}: changed read-only healthcheck")
        if not is_core:
            need(svc["environment"] == LND_ENV and svc["hostname"] == n, f"{n}: unexpected environment/hostname")
            dep = svc["depends_on"]
            need(dep in ({"bitcoin": {"condition": "service_healthy", "required": True}},
                         {"bitcoin": {"condition": "service_healthy", "required": True, "restart": False}}),
                 f"{n}: unexpected dependency")
        mounts = svc["volumes"]
        target = "/home/bitcoin/.bitcoin" if is_core else "/root/.lnd"
        need(isinstance(mounts, list) and len(mounts) == 1, f"{n}: wrong mount count")
        m = mounts[0]
        check_exact(m, {"type", "source", "target"}, f"{n}: unexpected mount options", optional={"volume"})
        need(m["type"] == "volume" and m["source"] == n + "-data" and m["target"] == target
             and m.get("volume", {}) == {}, f"{n}: nonlocal/shared persistence refused")
        v = vols[n + "-data"]
        check_exact(v, {"name"}, f"{n}: unexpected volume options", optional={"driver", "external"})
        need(v["name"] == p + "_" + n + "-data" and not v.get("external")
             and v.get("driver", "local") == "local", f"{n}: wrong project volume")
    return {"profile": profile, "project": p, "services": len(nodes), "lnd_services": len(nodes)-1,
            "named_volumes": len(vols), "internal_network": True, "published_ports": 0,
            "real_funds": False, "automatic_mining": False, "static_config": "PASS",
            "docker_runtime": "NOT_TESTED", "windows_runtime": "NOT_TESTED"}

def run_readonly(args):
    p = subprocess.run(args, cwd=BASE, capture_output=True, text=True, timeout=60, check=False)
    if p.returncode:
        # Keep daemon/error details local, never echo command arguments or wallet data.
        raise GuardError(f"Read-only command failed (exit {p.returncode})")
    return p.stdout

def no_overrides():
    bad = [v for v in FORBIDDEN_OVERRIDES if os.environ.get(v)]
    need(not bad, "Unset environment overrides before verification: " + ", ".join(bad))
    need(not (BASE / ".env").exists(), "Remove local .env override from this candidate folder; do not bypass")

def parser_prefix(standalone):
    if not standalone:
        return ["docker", "compose"]
    path = Path(standalone).resolve()
    need(path.is_file() and not Path(standalone).is_symlink(), "Invalid standalone parser file")
    with path.open("rb") as f:
        need(hashlib.file_digest(f, "sha256").hexdigest() == PARSER_SHA256,
             "Only exact upstream v2.39.4 Linux standalone parser checksum permitted")
    return [str(path)]

def parse_config(profile, prefix):
    path = BASE / f"compose.{profile}.yaml"
    need(path.is_file() and not path.is_symlink(), "Missing or linked fixed Compose candidate")
    return json.loads(run_readonly([*prefix, "-p", project(profile), "-f", str(path), "config", "--format", "json"]))

def check_local_daemon():
    """Additional optional read-only check, NOT a static parser result."""
    context = run_readonly(["docker", "context", "show"]).strip()
    need(bool(context), "No Docker context")
    endpoint = json.loads(run_readonly(["docker", "context", "inspect", context,
                                       "--format", "{{json .Endpoints.docker.Host}}"]))
    need(endpoint in ("npipe:////./pipe/dockerDesktopLinuxEngine", "npipe:////./pipe/docker_engine",
                      "unix:///var/run/docker.sock"), "Remote or unexpected Docker endpoint refused")
    need(run_readonly(["docker", "info", "--format", "{{.OSType}}"]).strip() == "linux",
         "Require local Linux containers")
    return context

def verify_volume_inspection(v, profile, logical):
    p = project(profile)
    labels = v.get("Labels") or {}
    need(v.get("Name") == f"{p}_{logical}" and v.get("Driver") == "local"
         and v.get("Scope") == "local" and not v.get("Options")
         and labels.get("com.docker.compose.project") == p
         and labels.get("com.docker.compose.volume") == logical,
         "Existing volume is not the expected project-scoped local Compose volume")

def verify_existing_state(profile, mode, config):
    """Read-only continuity preflight. Does not verify channel/payment state."""
    need(mode in ("fresh", "resume"), "Unknown state mode")
    p = project(profile)
    context = check_local_daemon()
    expected = volume_names(profile)
    existing_names = set(run_readonly(["docker", "volume", "ls", "--format", "{{.Name}}"]).splitlines())
    existing = expected & existing_names
    foreign = {n for n in existing_names if n.startswith(p + "_")} - expected
    need(not foreign, "Unexpected volumes with this project's prefix; preserve and inspect")
    actual_networks = set(run_readonly(["docker", "network", "ls", "--format", "{{.Name}}"]).splitlines())
    net_name = p + "_labnet"
    ids = run_readonly(["docker", "ps", "-a", "--filter", f"label=com.docker.compose.project={p}",
                        "--format", "{{.ID}}"]).split()
    if mode == "fresh":
        need(not existing and net_name not in actual_networks and not ids,
             "Existing project state: do not run fresh; inspect/resume without deleting")
    else:
        need(existing == expected, "One or more persisted volumes missing: no silent reinitialization")
        for n in roster(profile):
            logical = n + "-data"
            row = json.loads(run_readonly(["docker", "volume", "inspect", p + "_" + logical]))
            need(isinstance(row, list) and len(row) == 1, "Unexpected volume inspection")
            verify_volume_inspection(row[0], profile, logical)
            holders = set(run_readonly(["docker", "ps", "-a", "--filter", f"volume={p}_{logical}",
                                        "--format", "{{.ID}}"]).split())
            need(holders <= set(ids), "A project volume is also mounted by a foreign container")
        attached = set()
        if net_name in actual_networks:
            rows = json.loads(run_readonly(["docker", "network", "inspect", net_name]))
            need(len(rows) == 1, "Unexpected runtime network count")
            net = rows[0]
            labels = net.get("Labels") or {}
            need(net.get("Name") == net_name and net.get("Internal") is True
                 and net.get("Driver") == "bridge" and labels.get("com.docker.compose.project") == p
                 and labels.get("com.docker.compose.network") == "labnet", "Existing network mismatch")
            attached = set((net.get("Containers") or {}).keys())
        need(not attached or bool(ids), "Unexpected foreign container on the isolated network")
        if ids:
            rows = json.loads(run_readonly(["docker", "inspect", *ids]))
            need(len(rows) == len(ids), "Unexpected container inspection")
            need(attached <= {row.get("Id") for row in rows}, "A foreign container is attached to the isolated network")
            seen = set()
            for row in rows:
                cfg = row.get("Config") or {}
                host = row.get("HostConfig") or {}
                labels = cfg.get("Labels") or {}
                n = labels.get("com.docker.compose.service")
                need(n in roster(profile) and n not in seen and labels.get("com.docker.compose.project") == p,
                     "Unexpected project container")
                seen.add(n)
                need(cfg.get("Image") == config["services"][n]["image"] and
                     command_normalized(cfg.get("Cmd")) == command_normalized(config["services"][n]["command"]),
                     "Existing container image or command differs")
                need(not any(host.get(k) for k in ("Privileged", "PublishAllPorts", "PortBindings", "CapAdd", "Devices")),
                     "Existing container has host access")
                linked = set((row.get("NetworkSettings") or {}).get("Networks") or {})
                running = (row.get("State") or {}).get("Running") is True
                need(linked == {net_name} if running else linked in ({net_name}, set()),
                     "Existing container has another network or an active container is disconnected")
                mounts = row.get("Mounts", [])
                target = "/home/bitcoin/.bitcoin" if n == "bitcoin" else "/root/.lnd"
                need(len(mounts) == 1 and mounts[0].get("Type") == "volume" and
                     mounts[0].get("Name") == p+"_"+n+"-data" and mounts[0].get("Destination") == target,
                     "Existing container data mount mismatch")
    return {"state_mode":mode,"context":context,"existing_expected_volumes":len(existing),
            "expected_volumes":len(expected),"existing_project_containers":len(ids),
            "continuity_preflight":"PASS_READ_ONLY_METADATA","balances_channels_payments":"NOT_CHECKED"}

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--profile", choices=("all", *SIZES), default="all")
    parser.add_argument("--compose-bin", type=Path, help="Optional exact checksum-pinned Linux standalone parser; static checks only")
    parser.add_argument("--state", choices=("fresh", "resume"), help="Optional local Docker Desktop metadata preflight for one fixed profile")
    a = parser.parse_args()
    try:
        no_overrides()
        need(not a.state or (a.profile != "all" and not a.compose_bin), "--state requires one profile and local Docker CLI")
        prefix = parser_prefix(a.compose_bin)
        profiles = tuple(SIZES) if a.profile == "all" else (a.profile,)
        version = run_readonly([*prefix, "version", "--short"]).strip()
        outputs = []
        all_names = set()
        for profile in profiles:
            cfg = parse_config(profile, prefix)
            result = verify_config(cfg, profile)
            names = volume_names(profile)
            need(not (all_names & names), "Volume identity overlaps another profile")
            all_names.update(names)
            if a.state:
                result["local_state"] = verify_existing_state(profile, a.state, cfg)
            outputs.append(result)
        print(json.dumps({"compose_parser_version": version, "profiles": outputs, "mutating_calls": 0}, indent=2))
        return 0
    except (GuardError, OSError, subprocess.SubprocessError, json.JSONDecodeError) as e:
        print(f"STOP: {e}", file=sys.stderr)
        return 1

if __name__ == "__main__":
    raise SystemExit(main())
