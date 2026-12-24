#!/usr/bin/env python3
"""Windows-friendly, local-only CypherLab v2 test runner.

Default: offline unittest cases. Optional --regtest explicitly starts the
guarded local Docker lab and performs one synthetic Lightning payment.
Share report.md, summary.json and test logs, not the underlying machine.
"""
from __future__ import annotations

import argparse
import contextlib
import datetime as dt
from fractions import Fraction
import hashlib
import io
import importlib.metadata
from decimal import Decimal
import json
import os
from pathlib import Path
import platform
import re
import subprocess
import sys
import time
import unittest
import uuid

ROOT = Path(__file__).resolve().parents[1]
SCHEMA = "cypherlab.run-suite.v2"
STATUSES = ("PASS", "FAIL", "SKIP", "NOT TESTED")
SAFE_ID = re.compile(r"[A-Za-z_][A-Za-z0-9_.-]{0,249}\Z")
SAFE_HEX64 = re.compile(r"[0-9a-f]{64}\Z")
SAFE_HEX66 = re.compile(r"[0-9a-f]{66}\Z")
SAFE_VERSION = re.compile(r"[A-Za-z0-9._:/()+ -]{1,100}\Z")
SENSITIVE_ID = re.compile(
    r"(?i)(?:nsec1[0-9a-z]+|(?:password|private.key|macaroon|secret|token)\s*[:=])"
)
# Only explicitly reviewed internal paths can run in offline mode.
# Test modules can remain ordinary unittest tests without any runner dependency.
# Future network-capable tests must use an integration_*.py filename instead.
OFFLINE_TEST = re.compile(r"test_[A-Za-z0-9_]+\.py\Z")
# Static, reviewed expected values; never read credentials or actual personal data.
SYNTHETIC_NOTICE = (
    "Only synthetic laboratory identities and values. "
    "Never add real personal details, secrets, payment requests or wallet seeds."
)


def utcnow():
    return dt.datetime.now(dt.timezone.utc).isoformat()


def safe_id(value):
    """Test IDs come from checked-in Python names, not from user-supplied values."""
    if not isinstance(value, str) or not SAFE_ID.fullmatch(value) or SENSITIVE_ID.search(value):
        return "redacted_id_" + hashlib.sha256(
            str(type(value).__name__).encode("ascii")
        ).hexdigest()[:10]
    return value


def safe_version(value):
    if isinstance(value, str) and SAFE_VERSION.fullmatch(value) and not SENSITIVE_ID.search(value):
        return value
    return None



def progress(label, state, *, elapsed=None, counts=None):
    """Live status only. Never print subprocess streams, paths or parameters."""
    if state not in ("START", "COMPLETE", "INTERRUPTED", "OBSERVED", "PARTIAL", *STATUSES):
        raise ValueError("invalid progress state")
    parts = [f"[CypherLab] {safe_id(label)}: {state}"]
    if type(elapsed) in (int, float) and 0 <= elapsed <= 86400:
        parts.append(f"{elapsed:.2f}s")
    if isinstance(counts, dict):
        parts.extend(f"{k}={counts[k]}" for k in STATUSES
                     if type(counts.get(k)) is int and counts[k] >= 0)
    try:
        print(" | ".join(parts), file=sys.stderr, flush=True)
    except (OSError, ValueError):
        # A closed/broken console cannot cancel a settlement or alter its outcome.
        pass


def progress_record(record):
    progress(record["test_id"], record["status"], elapsed=record.get("elapsed_seconds"))


def run_phase(label, func, *args):
    """Announce actual completion; no guessed percentages or extra test runs."""
    started = time.monotonic()
    progress(label, "START")
    try:
        result = func(*args)
    except BaseException:
        progress(label, "INTERRUPTED", elapsed=time.monotonic()-started)
        raise
    entries = result if isinstance(result, list) else [result] if isinstance(result, dict) and "status" in result else []
    if entries:
        progress(label, "COMPLETE", elapsed=time.monotonic()-started, counts=summary_counts(entries))
    else:
        progress(label, "COMPLETE", elapsed=time.monotonic()-started)
    return result


def command(args, timeout=120, cwd=ROOT, env=None):
    """Capture in memory; never persist untrusted stdout/stderr or arguments."""
    started = time.monotonic()
    try:
        p = subprocess.run(
            args, cwd=cwd, env=env, capture_output=True, check=False,
            text=True, encoding="utf-8", errors="replace", timeout=timeout,
        )
        return {
            "returncode": p.returncode,
            "elapsed_seconds": round(time.monotonic() - started, 3),
            "stdout": p.stdout, "stderr": p.stderr, "execution": "completed",
        }
    except subprocess.TimeoutExpired:
        return {"returncode": None, "elapsed_seconds": round(time.monotonic() - started, 3),
                "stdout": "", "stderr": "", "execution": "timeout"}
    except OSError:
        return {"returncode": None, "elapsed_seconds": round(time.monotonic() - started, 3),
                "stdout": "", "stderr": "", "execution": "unavailable"}


def git_identity(root=ROOT):
    data = command(["git", "rev-parse", "--verify", "HEAD"], cwd=root, timeout=8)
    sha = data["stdout"].strip()
    if data["returncode"] != 0 or not re.fullmatch(r"[a-f0-9]{40,64}", sha):
        return {"commit": None, "dirty": None}
    state = command(["git", "status", "--porcelain", "--untracked-files=no"], cwd=root, timeout=8)
    return {"commit": sha, "dirty": bool(state["stdout"].strip()) if state["returncode"] == 0 else None}


def source_fingerprints(root=ROOT):
    paths=[root/"README.md",root/"compose.yaml",root/"requirements-commerce.txt"]
    for folder in ("scripts","tests"):
        paths.extend(sorted((root/folder).glob("*.py")))
    return {f.relative_to(root).as_posix():hashlib.sha256(f.read_bytes()).hexdigest()
            for f in paths if f.is_file() and not f.is_symlink()}


def dependency_versions():
    out={}
    for name in ("coincurve","qrcode","colorama"):
        try: out[name]=importlib.metadata.version(name)
        except importlib.metadata.PackageNotFoundError: out[name]=None
    return out


def make_record(test_id, status, expected, observed, elapsed_seconds=0.0, **extra):
    if status not in STATUSES:
        raise ValueError("invalid test status")
    return {"test_id": safe_id(test_id), "status": status, "expected": expected,
            "observed": observed, "elapsed_seconds": round(elapsed_seconds, 3), **extra}


def trace_locator(err):
    """Keep location not exception message, values, arguments or source lines."""
    error_type, _, tb = err
    frames = []
    while tb:
        code = tb.tb_frame.f_code
        try:
            path = Path(code.co_filename).resolve().relative_to(ROOT)
        except (ValueError, OSError):
            path = Path("external")
        name = path.as_posix()
        if re.fullmatch(r"(?:scripts|tests)/[a-zA-Z0-9_/-]+\.py", name):
            frames.append({"file": name, "line": tb.tb_lineno})
        tb = tb.tb_next
    return {"exception_type": safe_id(getattr(error_type, "__name__", "unknown")),
            "locations": frames[-8:]}


class RecordingResult(unittest.TestResult):
    """Allowlist structured outcomes. Don't serialize TestResult traceback strings."""
    def __init__(self):
        super().__init__()
        self.records = []
        self.pending = {}
        self.started = {}

    def startTest(self, test):
        super().startTest(test)
        self.started[test] = time.monotonic()

    def _record(self, test, status, observed, **extra):
        previous = self.pending.get(test)
        # Preserve failure rather than later successful subtest/skip.
        if previous is not None and (previous["status"] == "FAIL" and status != "FAIL" or
                                     previous["status"] == "SKIP" and status == "PASS"):
            return
        # Prefer static Python method/class names; arbitrary subtest parameters are not logged.
        try:
            identifier = test.id() if isinstance(test, unittest.TestCase) else type(test).__name__
        except Exception:
            identifier = "unknown_test"
        # Multiple failed subtests are represented by one case and a count.
        if previous is not None and previous["status"] == "FAIL" and status == "FAIL":
            extra["failed_subtests"] = previous.get("failed_subtests", 1) + 1
        self.pending[test] = make_record(
            identifier, status, "all test assertions hold", observed,
            elapsed_seconds=0.0, **extra,
        )
        if test not in self.started:  # setUpClass/tearDownClass/discovery failures
            self.records.append(self.pending.pop(test))

    def stopTest(self, test):
        super().stopTest(test)
        record = self.pending.pop(test, None)
        started = self.started.pop(test, time.monotonic())
        if record is None:
            record = make_record(test.id(), "FAIL", "test outcome recorded",
                                 "worker did not produce an outcome")
        record["elapsed_seconds"] = round(time.monotonic() - started, 3)
        self.records.append(record)

    def addSuccess(self, test):
        self._record(test, "PASS", "all assertions passed")

    def addFailure(self, test, err):
        # Keep unittest counters but do not invoke its traceback formatter.
        self.failures.append((test, "redacted"))
        self._record(test, "FAIL", "assertion did not hold", **trace_locator(err))

    def addError(self, test, err):
        self.errors.append((test, "redacted"))
        self._record(test, "FAIL", "test or setup raised an error", **trace_locator(err))

    def addSkip(self, test, reason):
        self.skipped.append((test, "reason omitted"))
        # unittest can call addSkip(SubTest) without a corresponding startTest.
        parent = getattr(test, "test_case", test)
        self._record(parent, "SKIP", "test or subtest skipped; reason omitted")

    def addExpectedFailure(self, test, err):
        self.expectedFailures.append((test, "redacted"))
        self._record(test, "SKIP", "known expected failure; feature not demonstrated",
                     **trace_locator(err))

    def addUnexpectedSuccess(self, test):
        self.unexpectedSuccesses.append(test)
        self._record(test, "FAIL", "unexpected success of an expected-failure test")

    def addSubTest(self, test, subtest, err):
        if err is not None:
            # subtest.id() may contain arbitrary user values; use parent test id only.
            self.failures.append((test, "redacted"))
            self._record(test, "FAIL", "subtest did not hold",
                         failed_subtests=1, **trace_locator(err))


def write_json(path, value):
    path.write_text(json.dumps(value, ensure_ascii=False, indent=2, allow_nan=False) + "\n",
                    encoding="utf-8")


class NullOutput(io.TextIOBase):
    """Avoid accumulating/retaining arbitrary test output."""
    def write(self, s):
        return len(s)

    @property
    def encoding(self):
        return "utf-8"


def run_worker(module_filename, destination, root=ROOT):
    if not OFFLINE_TEST.fullmatch(module_filename):
        raise ValueError("invalid offline test filename")
    source = root / "tests" / module_filename
    if not source.is_file() or source.is_symlink():
        raise ValueError("missing or symlinked test module")
    # Discovery happens inside a separate process. Don't leak output printed by imports.
    # Support ordinary tests importing either scripts as modules or repository modules.
    sys.path.insert(0, str(root))
    result = RecordingResult()
    with contextlib.redirect_stdout(NullOutput()), contextlib.redirect_stderr(NullOutput()):
        try:
            suite = unittest.defaultTestLoader.discover(
                start_dir=str(root / "tests"), pattern=module_filename
            )
            suite.run(result)
        except Exception as exc:
            result.records.append(make_record(module_filename, "FAIL",
                "module discovers and executes", "worker raised an error",
                exception_type=safe_id(type(exc).__name__)))
    if not result.records:
        result.records.append(make_record(module_filename, "FAIL",
            "at least one test executes", "no test records generated"))
    write_json(destination, result.records)
    return 1 if any(x["status"] == "FAIL" for x in result.records) else 0


def load_worker_records(path):
    if not path.is_file():
        return []
    raw = json.loads(path.read_text(encoding="utf-8"))
    if not isinstance(raw, list):
        return []
    # Defend against malformed worker records. The schema contains no raw details.
    allowed = {"test_id", "status", "expected", "observed", "elapsed_seconds",
               "exception_type", "locations", "failed_subtests"}
    result = []
    for record in raw:
        if not isinstance(record, dict) or set(record) - allowed:
            continue
        if record.get("status") not in STATUSES:
            continue
        if safe_id(record.get("test_id")) != record.get("test_id"):
            continue
        if record.get("expected") not in {
            "all test assertions hold", "test outcome recorded",
            "module discovers and executes", "at least one test executes",
        }:
            continue
        if record.get("observed") not in {
            "all assertions passed", "assertion did not hold", "test or setup raised an error",
            "test or subtest skipped; reason omitted", "known expected failure; feature not demonstrated",
            "unexpected success of an expected-failure test", "subtest did not hold",
            "worker did not produce an outcome", "worker raised an error", "no test records generated",
        }:
            continue
        elapsed = record.get("elapsed_seconds")
        if type(elapsed) not in (int, float) or not 0 <= elapsed <= 86400:
            continue
        clean = make_record(record["test_id"], record["status"], record["expected"],
                            record["observed"], elapsed)
        if "exception_type" in record:
            clean["exception_type"] = safe_id(record["exception_type"])
        if type(record.get("failed_subtests")) is int and record["failed_subtests"] >= 1:
            clean["failed_subtests"] = record["failed_subtests"]
        locations = record.get("locations", [])
        if isinstance(locations, list):
            clean["locations"] = [{
                "file": x["file"], "line": x["line"]
            } for x in locations[:8] if isinstance(x, dict) and
                isinstance(x.get("file"), str) and re.fullmatch(
                    r"(?:scripts|tests)/[a-zA-Z0-9_/-]+\.py", x["file"]
                ) and type(x.get("line")) is int and x["line"] > 0]
        if not clean.get("locations"):
            clean.pop("locations", None)
        result.append(clean)
    return result


def offline_suite(run_dir, timeout, root=ROOT):
    tests = root / "tests"
    sources = sorted(p for p in tests.glob("test_*.py") if OFFLINE_TEST.fullmatch(p.name)
                     and p.is_file() and not p.is_symlink())
    if not sources:
        return [make_record("offline.discovery", "FAIL", "test modules found", "no offline tests discovered")]
    records = []
    for i, source in enumerate(sources):
        progress(source.name, "START")
        wire = run_dir / f".worker-{i:03d}.json"
        data = command([sys.executable, "-B", str(root / "scripts" / "run_suite_v2.py"),
                        "--worker", source.name, "--worker-output", str(wire)],
                       timeout=timeout, cwd=root)
        try:
            got = load_worker_records(wire)
        except (OSError, ValueError, TypeError):
            got = []
        finally:
            wire.unlink(missing_ok=True)
        if data["execution"] != "completed" or not got:
            status = "FAIL" if data["execution"] in ("timeout", "completed") else "NOT TESTED"
            records.append(make_record(source.name, status, "module completes within timeout",
                "worker " + data["execution"] + "; no valid outcomes", data["elapsed_seconds"],
                exit_code=data["returncode"]))
            progress_record(records[-1])
            continue
        for record in got:
            record["module"] = source.name
            record["worker_exit_code"] = data["returncode"]
        records.extend(got)
        expected_rc = 1 if any(x["status"] == "FAIL" for x in got) else 0
        if expected_rc != data["returncode"]:
            records.append(make_record(source.name + ".exit", "FAIL",
                "process exit status matches reported tests", "exit status mismatch",
                data["elapsed_seconds"], exit_code=data["returncode"]))
            got.append(records[-1])
        progress(source.name, "COMPLETE", elapsed=data["elapsed_seconds"], counts=summary_counts(got))
    return records


def local_docker_host(host):
    """Only unix/npipe; reject remote TCP/SSH contexts, including localhost TCP."""
    return isinstance(host, str) and (
        host.startswith("unix:///") or host.startswith("npipe:////./pipe/")
    )


def docker_preflight():
    # Environment can control Docker's destination even when a context is inspected.
    env_host = os.environ.get("DOCKER_HOST")
    if env_host and not local_docker_host(env_host):
        return "FAIL", "non-local DOCKER_HOST refused"
    data = command(["docker", "context", "inspect", "--format", "{{json .Endpoints.docker.Host}}"],
                   timeout=15)
    if data["execution"] != "completed":
        return "NOT TESTED", "Docker unavailable"
    if data["returncode"] != 0:
        return "NOT TESTED", "Docker context unavailable"
    try:
        host = json.loads(data["stdout"].strip())
    except ValueError:
        return "FAIL", "Docker endpoint could not be verified"
    if not local_docker_host(host):
        return "FAIL", "non-local Docker context refused"
    # Crucial: inspect the configured Compose before doing any start or payment.
    data = command([sys.executable, "-B", "-c",
        "import sys; sys.path.insert(0,'scripts'); import lab; lab.preflight()"], timeout=45)
    if data["returncode"] != 0:
        return ("NOT TESTED" if data["execution"] == "unavailable" else "FAIL",
                "local Compose/Regtest configuration preflight did not pass")
    return "PASS", "local Docker endpoint and internal Regtest Compose verified"



PROVENANCE_IMAGES = {"bitcoin": "bitcoin/bitcoin:32.1", **{
    n: "lightninglabs/lnd:v0.21.8-beta" for n in ("buyer", "router", "seller", "adversary")
}}
IMAGE_ID = re.compile(r"sha256:[0-9a-f]{64}\Z")
CORE_VERSION = re.compile(r"/Satoshi:([0-9]{1,5}(?:\.[0-9]{1,5}){1,3})/\Z")
LND_VERSION = re.compile(r"v?([0-9]{1,4}(?:\.[0-9]{1,4}){2}(?:-(?:beta|alpha|rc|dev)(?:\.?[0-9]{1,4})?)?)(?: commit=(v?[0-9]{1,4}(?:\.[0-9]{1,4}){2}(?:-(?:beta|alpha|rc|dev)(?:\.?[0-9]{1,4})?)?|[0-9a-f]{7,64}))?\Z")


def sanitized_docker_provenance(obj):
    """Allowlist image digests and binary versions; omit IDs/labels/config/paths."""
    if not isinstance(obj, dict) or obj.get("network") != "regtest" or obj.get("internal") is not True:
        return None
    raw = obj.get("services")
    if not isinstance(raw, dict) or set(raw) != set(PROVENANCE_IMAGES):
        return None
    output = {}
    for service, expected in PROVENANCE_IMAGES.items():
        row = raw[service]
        if not isinstance(row, dict):
            return None
        image_id = row.get("image_id")
        if not isinstance(image_id, str) or not IMAGE_ID.fullmatch(image_id):
            return None
        repo = expected.rsplit(":", 1)[0]
        names = {repo, "docker.io/" + repo, "index.docker.io/" + repo,
                 "registry-1.docker.io/" + repo}
        observed_digests = row.get("repo_digests", [])
        if not isinstance(observed_digests, list) or len(observed_digests) > 100:
            observed_digests = []
        digests = []
        for item in observed_digests:
            if isinstance(item, str):
                name, sep, digest = item.partition("@")
                if sep and name in names and IMAGE_ID.fullmatch(digest):
                    digests.append(name + "@" + digest)
        version = row.get("version")
        match = (CORE_VERSION if service == "bitcoin" else LND_VERSION).fullmatch(version) if isinstance(version, str) else None
        observed_version = match.group(1) if match else None
        requested_release = expected.rsplit(":", 1)[1]
        version_matches = (observed_version in (requested_release, requested_release + ".0")
                           if service == "bitcoin" else observed_version == requested_release.lstrip("v")) if observed_version else None
        output[service] = {
            "configured_image": expected,
            "running_image_ref_matches_config": row.get("expected_ref") is True,
            "image_id": image_id,
            "local_repo_digests": sorted(set(digests)),
            "binary_version": observed_version,
            "binary_matches_requested_release": version_matches,
        }
        if service != "bitcoin" and match and match.group(2):
            output[service]["reported_build"] = match.group(2)
    complete = all(row["running_image_ref_matches_config"] and row["local_repo_digests"] and
                   row["binary_matches_requested_release"] is True for row in output.values())
    return {"status": "OBSERVED" if complete else "PARTIAL", "network": "regtest",
            "internal_network": True, "services": output,
            "note": "Local image-store digests and service versions, not a registry lookup or signature attestation."}


def docker_provenance(root=ROOT):
    """Read-only snapshot of the five guarded, running test containers.

    Does not pull/start images, mine, modify wallets, call public registries,
    or retry any payment. Kept outside the PASS count and settlement gates.
    """
    probe = r"""
import json, re, sys
sys.path.insert(0, "scripts")
import lab
lab.preflight()
net = lab.verify_runtime_network()
if lab.chain_info()["chain"] != "regtest" or net["Internal"] is not True:
    raise ValueError("unverified local network")
ids = lab.dc("ps", "-q").splitlines()
rows = lab.data(lab.run(["docker", "inspect", *ids]))
services = {}
for row in rows:
    service = row["Config"]["Labels"].get("com.docker.compose.service")
    if service not in lab.EXPECTED_IMAGES or service in services or row["State"]["Running"] is not True:
        raise ValueError("unverified local service")
    image_id = row["Image"]
    if not isinstance(image_id, str) or not re.fullmatch(r"sha256:[0-9a-f]{64}", image_id):
        raise ValueError("invalid image identity")
    local = lab.data(lab.run(["docker", "image", "inspect", image_id]))[0]
    if local["Id"] != image_id:
        raise ValueError("local image identity mismatch")
    version = lab.data(lab.btc("getnetworkinfo")).get("subversion") if service == "bitcoin" else lab.node_info(service).get("version")
    services[service] = {"image_id": image_id, "repo_digests": local.get("RepoDigests"),
                         "version": version, "expected_ref": row["Config"].get("Image") == lab.EXPECTED_IMAGES[service]}
print(json.dumps({"network": "regtest", "internal": True, "services": services}))
"""
    data = command([sys.executable, "-B", "-c", probe], timeout=120, cwd=root)
    sanitized = None
    if data["returncode"] == 0:
        try:
            sanitized = sanitized_docker_provenance(json.loads(data["stdout"]))
        except (ValueError, TypeError):
            pass
    if sanitized is None:
        sanitized = {"status": "NOT TESTED", "network": "regtest",
                     "reason": "local runtime provenance unavailable or invalid; no raw output retained"}
    sanitized["observed_utc"] = utcnow()
    sanitized["elapsed_seconds"] = data["elapsed_seconds"]
    return sanitized


def json_objects(stdout):
    """Extract whole JSON objects from command stdout; do not retain raw stdout."""
    decoder = json.JSONDecoder()
    for match in re.finditer(r"(?m)^\s*\{", stdout):
        try:
            obj, _ = decoder.raw_decode(stdout[match.start():].lstrip())
        except ValueError:
            continue
        if isinstance(obj, dict):
            yield obj


def integer(value, minimum=0, maximum=21_000_000 * 100_000_000):
    if type(value) is int:
        n = value
    elif isinstance(value, str) and re.fullmatch(r"[0-9]{1,16}", value):
        n = int(value)
    else:
        return None
    return n if minimum <= n <= maximum else None


def payment_evidence(stdout):
    """Whitelist public synthetic Regtest proof fields from lab.py pay."""
    for obj in json_objects(stdout):
        if obj.get("network") != "regtest" or obj.get("result") != "SETTLED_TWO_HOP":
            continue
        p_hash = obj.get("payment_hash")
        amount = integer(obj.get("amount_sat"), 1)
        fee = integer(obj.get("sender_fee_sat"), 0)
        if not isinstance(p_hash, str) or not SAFE_HEX64.fullmatch(p_hash) or amount != 10_000 or fee is None:
            continue
        routes = obj.get("routes")
        if not isinstance(routes, list) or not routes or len(routes) > 20 or not all(
            isinstance(route, list) and len(route) == 2 and all(
                isinstance(k, str) and SAFE_HEX66.fullmatch(k) for k in route
            ) for route in routes
        ):
            continue
        proofs = obj.get("funding_proofs")
        if not isinstance(proofs, list) or len(proofs) != 2:
            continue
        kept = []
        for proof in proofs:
            if not isinstance(proof, dict):
                break
            txid = proof.get("funding_txid")
            confirmations = integer(proof.get("confirmations"), 1)
            capacity = integer(proof.get("capacity_sat"), 1)
            if not isinstance(txid, str) or not SAFE_HEX64.fullmatch(txid) or confirmations is None or capacity is None:
                break
            kept.append({"funding_txid": txid, "confirmations": confirmations,
                         "capacity_sat": capacity})
        if len(kept) != 2:
            continue
        return {"network": "regtest", "result": "SETTLED_TWO_HOP",
                "payment_hash": p_hash, "amount_sat": amount, "sender_fee_sat": fee,
                "routes": routes, "funding_proofs": kept,
                "bitcoin_version": safe_version(obj.get("bitcoin_version"))}
    return None


def regtest_suite(enabled):
    steps = {
        "regtest.preflight": "local Docker and internal Regtest configuration",
        "regtest.up": "five guarded local lab containers start",
        "regtest.setup": "fake funds and two-hop channels verified",
        "regtest.pay": "10,000 fake sats settle exactly once through expected two-hop route",
    }
    if not enabled:
        return [make_record(k, "NOT TESTED", v, "opt-in --regtest was not supplied") for k, v in steps.items()]
    started = time.monotonic()
    progress("regtest.preflight", "START")
    status, observed = docker_preflight()
    records = [make_record("regtest.preflight", status, steps["regtest.preflight"],
                           observed, time.monotonic()-started)]
    progress_record(records[-1])
    for name in ("up", "setup", "pay"):
        ident = "regtest." + name
        if records[-1]["status"] != "PASS":
            records.append(make_record(ident, "NOT TESTED", steps[ident], "previous guarded step did not pass"))
            progress_record(records[-1])
            continue
        progress(ident, "START")
        data = command([sys.executable, "-B", str(ROOT / "scripts" / "lab.py"), name],
                       timeout={"up": 900, "setup": 900, "pay": 240}[name])
        ok = data["returncode"] == 0
        proof = payment_evidence(data["stdout"]) if ok and name == "pay" else None
        if name == "pay" and proof is None:
            ok = False
        # lab.py has its own verified guard; don't let success-without-evidence certify a payment.
        evidence = {"exit_code": data["returncode"], "execution": data["execution"]}
        if proof:
            evidence["proof"] = proof
        records.append(make_record(ident, "PASS" if ok else "FAIL", steps[ident],
                      "guarded command passed" if ok else
                      "command or required proof failed; no automatic retry",
                      data["elapsed_seconds"], **evidence))
        progress_record(records[-1])
    return records



SYNTHETIC_PRIVACY = {
    "legal_identity": "CYLAB-CANARY-ALICE-TEST",
    "postal_address": "CYLAB-CANARY-TEST AVENUE 987",
    "tracking_number": "CYLAB-CANARY-TRACK-0000123",
    "phone": "+1-202-555-0142",
    "email": "cylab-canary@example.com",
    "gps_exif": "CYLAB-CANARY-GPS-00.1234",
    "filename": "CYLAB-CANARY-PRIVATE-PHOTO.jpg",
    "wallet_reference": "CYLAB-CANARY-WALLET-PRIVATE",
}
PRIVACY_CHECKS = (
    "local_opening", "schema_rejected_injected_raw", "canary_rejected_injected_raw",
    "receipt_not_acceptance", "receipt_no_release_authority",
    "acceptance_claim_no_release_authority", "independent_buyer_alias",
)


def privacy_evidence(obj, show_fixtures=False):
    """Report only exact, synthetic fixture known values and observed checks."""
    if not isinstance(obj, dict) or obj.get("synthetic_only") is not True:
        return None
    checks = obj.get("checks")
    if not isinstance(checks, dict) or set(checks) != set(PRIVACY_CHECKS) or not all(
        type(v) is bool for v in checks.values()
    ):
        return None
    juror, public = obj.get("juror_view"), obj.get("public_view")
    if not isinstance(juror, dict) or not isinstance(public, dict):
        return None
    # Compare against exact fixtures without outputting whatever unexpected data was found.
    views = {"assigned_jurors": json.dumps(juror, ensure_ascii=False).casefold(),
             "public": json.dumps(public, ensure_ascii=False).casefold()}
    audiences = {}
    for field, fixture in SYNTHETIC_PRIVACY.items():
        rec = {"expected": {"local_vault": "only here", "assigned_jurors": False, "public": False},
               "observed": {"local_vault": "verified opening; raw not exposed" if checks["local_opening"] else "opening failed",
                            **{k: fixture.casefold() in view for k, view in views.items()}}}
        if show_fixtures:
            # Never copy untrusted values from the child. These are frozen fake constants.
            rec["synthetic_fixture_value"] = fixture
        audiences[field] = rec
    has_leak = any(a["observed"]["assigned_jurors"] or a["observed"]["public"] for a in audiences.values())
    public_suppressed = public.get("audience") == "public" and public.get("case_count") == "suppressed_under_5"
    local_matches = (
        obj.get("local_synthetic_fixture_only") == SYNTHETIC_PRIVACY if show_fixtures else None
    )
    status = all(checks.values()) and not has_leak and public_suppressed and local_matches is not False
    return {"synthetic_only": True, "checks": checks,
            "canaries_by_audience": audiences, "public_suppressed_under_5": public_suppressed,
            "local_fixture_match": local_matches, "local_commitment_verified": checks["local_opening"],
            "all_checks_pass": status,
            "limitation": "Synthetic canary assertions do not prove absence of all private data."}


def privacy_experiment(show_fixtures, root=ROOT):
    source = root / "scripts" / "privacy_v2.py"
    if not source.is_file() or source.is_symlink():
        return make_record("privacy.demo", "NOT TESTED", "synthetic privacy audience assertions",
                           "privacy module unavailable")
    args = [sys.executable, "-B", str(source)]
    if show_fixtures:
        args.append("--show-synthetic-private")
    cmd = command(args, timeout=60, cwd=root)
    try:
        shown = privacy_evidence(json.loads(cmd["stdout"]), show_fixtures)
    except (ValueError, TypeError):
        shown = None
    status = "PASS" if cmd["returncode"] == 0 and shown and shown["all_checks_pass"] else "FAIL"
    return make_record("privacy.demo", status, "private canaries local only, public small-count suppressed",
                       "seven checks and audience scan passed" if status == "PASS" else
                       "privacy demonstration or required checks did not pass",
                       cmd["elapsed_seconds"], exit_code=cmd["returncode"],
                       proof=shown)




ECON_AMOUNTS = (100_000, 500_000, 1_000_000, 5_000_000, 10_000_000,
                50_000_000, 100_000_000, 1_000_000_000)
ECON_LABELS = ("ordinary_hypothesis", "correlated_outage", "hostile_pool_and_evidence")
ECON_DECIMAL = re.compile(r"-?[0-9]{1,2000}(?:\.[0-9]{1,2000})?(?:[eE][+-]?[0-9]{1,5})?\Z")
ECON_FRACTION = re.compile(r"-?[0-9]{1,2000}/[1-9][0-9]{0,1999}\Z")
ECON_TOP_FIELDS = {
    "jury", "cost_inputs", "conditional_on_dispute", "costs",
    "prob_wrong_per_trade", "prob_no_quorum_per_trade",
    "minimum_honest_turnout_for_no_quorum_at_most_1pct",
    "dissent_sensitivity", "minimum_invitations_before_funding_for_99pct",
    "monthly_demand", "monthly_trades_for_target_review_frequency", "operator",
    "fraud_sensitivity", "sybil_reward_farming", "manufactured_dispute_ev_sat", "matrix",
}


def numeric_model_data(value, depth=0):
    """Only numeric/synthetic model fields, no free text or arbitrary payloads."""
    if depth > 12:
        raise ValueError("model nesting exceeds schema")
    if value is None or type(value) is bool or type(value) is int:
        return value
    if isinstance(value, str) and (value in ECON_LABELS or ECON_DECIMAL.fullmatch(value) or ECON_FRACTION.fullmatch(value)):
        return value
    if isinstance(value, list) and len(value) <= 216:
        return [numeric_model_data(x, depth+1) for x in value]
    if isinstance(value, dict) and len(value) <= 100 and all(
        isinstance(k, str) and re.fullmatch(r"[a-z][a-z0-9_]{0,100}", k)
        and not re.search(r"password|secret|macaroon|private_key|token", k)
        for k in value
    ):
        return {k: numeric_model_data(v, depth+1) for k, v in value.items()}
    raise ValueError("non-numeric model data")


def exact_fraction(obj):
    if not isinstance(obj, dict) or set(obj) != {"exact", "decimal"} or not isinstance(obj.get("exact"), str) or not ECON_FRACTION.fullmatch(obj["exact"]):
        raise ValueError("invalid exact fraction")
    return Fraction(obj["exact"])


def economics_evidence(obj):
    if not isinstance(obj, dict) or obj.get("label") != "SYNTHETIC SCENARIOS ONLY; no empirical probabilities or real funds":
        return None
    if not ECON_TOP_FIELDS <= set(obj):
        return None
    matrix = obj.get("matrix")
    if not isinstance(matrix, list) or len(matrix) != 216:
        return None
    seen = set()
    try:
        for row in matrix:
            jury, costs = row["jury"], row["cost_inputs"]
            key = (costs["amount_sat"], jury["size"], jury["quorum"],
                   exact_fraction(costs["dispute_rate"]), row["scenario"])
            a, n, q, d, label = key
            if (a not in ECON_AMOUNTS or (n, q) not in ((1,1),(7,5),(10,7)) or
                    d not in (Fraction(1,1000), Fraction(1,100), Fraction(5,100)) or label not in ECON_LABELS or key in seen):
                return None
            seen.add(key)
            outcomes = row["conditional_on_dispute"]
            values = [exact_fraction(outcomes[x]) for x in ("correct", "wrong", "no_quorum")]
            if any(not 0 <= v <= 1 for v in values) or sum(values) != 1:
                return None
        return {key: numeric_model_data(obj[key]) for key in sorted(ECON_TOP_FIELDS)}
    except (KeyError, ValueError, TypeError, ZeroDivisionError, AttributeError):
        return None


def economics_experiment(run_dir, root=ROOT):
    source = root / "scripts" / "economics_v2.py"
    if not source.is_file() or source.is_symlink():
        return make_record("economics.demo", "NOT TESTED", "216 exact model rows",
                           "economics module unavailable")
    cmd = command([sys.executable, "-B", str(source), "--matrix"], timeout=180, cwd=root)
    try:
        evidence = economics_evidence(json.loads(cmd["stdout"])) if cmd["returncode"] == 0 else None
    except (ValueError, TypeError):
        evidence = None
    if evidence is not None:
        report = {"synthetic_only": True, "empirical_validation": False, **evidence}
        write_json(run_dir / "economics-matrix.json", report)
    return make_record("economics.demo", "PASS" if evidence is not None else "FAIL",
        "216 unique model rows with correct+wrong+no_quorum exactly 1",
        "arithmetic verified, not economic viability" if evidence is not None else "model generation or exact arithmetic check failed",
        cmd["elapsed_seconds"], exit_code=cmd["returncode"],
        model_report="economics-matrix.json" if evidence is not None else None)


INTEGRATED_CASES = (
    ("cooperative", "ACCEPTED", None),
    ("receipt-only", "RECEIVED", None),
    ("seller-win", "DISPUTED", "seller_100"),
    ("buyer-win", "DISPUTED", "buyer_100"),
    ("partial", "DISPUTED", "seller_70"),
    ("no-quorum", "DISPUTED", None),
)


def integrated_experiments(run_id, root=ROOT):
    source = root / "scripts" / "integration_v2.py"
    records = []
    for amount, n in ((50_000_000, 7), (100_000_000, 10)):
        for scenario, state, verdict in INTEGRATED_CASES:
            test = f"integrated.{n}.{scenario}"
            progress(test, "START")
            expected = f"strict common-contract signatures, status {state}, verdict {verdict}; no real funds"
            if not source.is_file() or source.is_symlink():
                records.append(make_record(test,"NOT TESTED",expected,"module unavailable"))
                progress_record(records[-1])
                continue
            folder = f"integrated-{run_id}-{n}-{scenario}"
            cmd = command([sys.executable,"-B",str(source),"--scenario",scenario,
                           "--amount-sat",str(amount),"--out",folder],timeout=120,cwd=root)
            reportpath = root/"results"/folder/"report.json"
            proof = None
            try:
                if cmd["returncode"] == 0:
                    obj=json.loads(cmd["stdout"])
                    # Re-read and independently re-run verification, not just exit code.
                    check=command([sys.executable,"-B",str(source),"--verify",str(reportpath)],
                                  timeout=120,cwd=root)
                    verified=json.loads(check["stdout"]) if check["returncode"]==0 else None
                    if (obj==verified and obj["gateway_status"]==state and
                        obj["observed_verdict"]==verdict and obj["expected_verdict"]==verdict and
                        obj["jury_size"]==n and obj["quorum"]==(5 if n==7 else 7) and
                        obj["artifact_sha256_matches"] is (scenario!="buyer-win") and
                        obj["operator_fee_sat_modelled"]==(amount+9999)//10000 and
                        obj["jury_fee_sat_modelled"]==(0 if state!="DISPUTED" else
                              ((5 if n==7 else 7)-1 if scenario=="no-quorum" else n)*10000) and
                        obj["joint_binding_verified"] is True and obj["second_operator_verified"] is True and
                        obj["escrow_template_and_payout_witness_verified"] is True and
                        obj["linked_chain_juror_keys_verified"] is True and
                        obj["reward_plan_recipient_count"]==(0 if state!="DISPUTED" else
                              ((5 if n==7 else 7)-1 if scenario=="no-quorum" else n)) and
                        obj["miner_fee_sat_modelled"]==2000 and
                        obj["reward_plan_binding"]==("FIXED_SYNTHETIC_NOSTR_ECDSA_PANEL_BOUND_TO_ESCROW_TEMPLATE"
                                                     if state=="DISPUTED" else "NO_JURY_REWARD_DUE") and
                        obj["buyer_private_canary_in_export"] is False and
                        obj["funds_moved"] is False and obj["onchain_settlement"]=="NOT_RUN" and
                        obj["lightning"]=="NOT_RUN"):
                        proof={k:obj[k] for k in ("gateway_status","expected_verdict","observed_verdict",
                            "artifact_sha256_matches","joint_binding_verified","second_operator_verified",
                            "escrow_template_and_payout_witness_verified","linked_chain_juror_keys_verified",
                            "reward_plan_binding","reward_plan_recipient_count","miner_fee_sat_modelled",
                            "operator_fee_sat_modelled","jury_fee_sat_modelled","jury_size","quorum",
                            "buyer_private_canary_in_export","funds_moved","onchain_settlement","lightning")}
            except (OSError,ValueError,TypeError,KeyError):
                proof=None
            records.append(make_record(test,"PASS" if proof else "FAIL",expected,
                "generated and independently re-verified signed synthetic transcript" if proof else
                "transcript or expected state not verified",cmd["elapsed_seconds"],
                exit_code=cmd["returncode"],proof=proof,
                source_report=reportpath.relative_to(root).as_posix() if proof else None))
            progress_record(records[-1])
    return records


def linked_offline_experiments(run_id, root=ROOT):
    source=root/"scripts"/"escrow_v2.py"
    rewards_source=root/"scripts"/"rewards_v2.py"
    records=[]
    scenarios={"cooperative":"seller","seller-win":"seller","buyer-win":"buyer",
               "partial":"partial","no-quorum":"recovery","receipt-only":"recovery","timeout":"recovery"}
    for n,amount in ((7,100_000),(10,100_000_000)):
        for scenario,outcome in scenarios.items():
            case=f"linked_offline.{n}.{scenario}"
            progress(case, "START")
            folder=f"linked-{run_id}-{n}-{scenario}"
            expected=f"serialized P2WSH {n} jury, {outcome}, linked BIP340/ECDSA; no chain"
            if not source.is_file():
                records.append(make_record(case,"NOT TESTED",expected,"escrow module unavailable"))
                progress_record(records[-1])
                continue
            cmd=command([sys.executable,"-B",str(source),"--mode","offline","--scenario",scenario,
                         "--amount-sat",str(amount),"--jury",str(n),"--link-jury","--out",folder],
                        timeout=120,cwd=root)
            path=root/"results"/folder/"report.json"
            proof=None
            try:
                if cmd["returncode"]==0:
                    obj=json.loads(path.read_text(encoding="utf-8"))
                    check=command([sys.executable,"-B",str(source),"--verify-file",str(path)],
                                  timeout=120,cwd=root)
                    verified=json.loads(check["stdout"]) if check["returncode"]==0 else {}
                    if (obj["network"]=="offline" and obj["status"]=="OFFLINE_SIGNATURES_ONLY" and
                        obj["outcome"]==outcome and obj["scenario"]==scenario and obj["jury_size"]==n and
                        obj["quorum"]==(5 if n==7 else 7) and obj["amount_sat"]==amount and
                        verified.get("script_commitment")=="PASS" and
                        verified.get("preauthorized_templates")=="PASS" and
                        verified.get("synthetic_jury_links")=="PASS" and
                        verified.get("payout_witness")=="PASS_OFFLINE_SIGNATURES_AND_STRUCTURE"):
                        proof={"verification":verified,"contract_hash":obj["contract_hash"],
                               "fixture_funding_txid":obj["fixture_funding_txid"],
                               "recovery_candidate_txid":obj["recovery_candidate_txid"],
                               "outcome":outcome,"amount_sat":amount,"jury_size":n,
                               "quorum":obj["quorum"],"checks":obj["checks"]}
            except (OSError,ValueError,TypeError,KeyError):
                proof=None
            records.append(make_record(case,"PASS" if proof else "FAIL",expected,
                "linked and independently re-verified" if proof else "signature or linkage missing",
                cmd["elapsed_seconds"],exit_code=cmd["returncode"],proof=proof,
                source_report=path.relative_to(root).as_posix() if path.is_file() else None))
            progress_record(records[-1])
            if scenario not in ("seller-win","buyer-win","partial","no-quorum","timeout"):
                continue
            reward_case=f"reward_plan.{n}.{scenario}"
            progress(reward_case, "START")
            expected_fee=(n if outcome!="recovery" else (5 if n==7 else 7)-1)*10000
            reward_expected=f"linked fixture fee {expected_fee} sats and no payments"
            if not proof or not rewards_source.is_file():
                records.append(make_record(reward_case,"NOT TESTED",reward_expected,"linked source unavailable"))
                progress_record(records[-1])
                continue
            reward_name=f"reward-plan-{run_id}-{n}-{scenario}"
            cmd=command([sys.executable,"-B",str(rewards_source),"--escrow-report",str(path),
                         "--out",reward_name],timeout=120,cwd=root)
            rp=root/"results"/reward_name/"report.json"
            evidence=None
            try:
                if cmd["returncode"]==0:
                    rr=json.loads(rp.read_text(encoding="utf-8")); plan=rr["plan"]
                    if (rr["status"]=="PASS_OFFLINE_PLAN_ONLY" and rr["network"]=="offline" and
                        plan["binding"]=="FIXED_SYNTHETIC_NOSTR_ECDSA_PANEL_BOUND_TO_ESCROW_TEMPLATE" and
                        plan["total_reward_sat"]==expected_fee and
                        len(plan["recipients"])==expected_fee//10000):
                        evidence={"binding":plan["binding"],"total_reward_sat":plan["total_reward_sat"],
                                  "recipient_count":plan["recipient_count"],"funds_moved":False}
            except (OSError,ValueError,TypeError,KeyError):
                evidence=None
            records.append(make_record(reward_case,"PASS" if evidence else "FAIL",reward_expected,
                "matched signed completed voters, model only" if evidence else "reward plan not verified",
                cmd["elapsed_seconds"],exit_code=cmd["returncode"],proof=evidence,
                source_report=rp.relative_to(root).as_posix() if rp.is_file() else None))
            progress_record(records[-1])
    return records


ESCROW_CASES = (
    (7, "cooperative", 100_000, "seller"),
    (7, "seller-win", 100_000, "seller"),
    (7, "buyer-win", 100_000, "buyer"),
    (7, "partial", 100_000, "partial"),
    (7, "no-quorum", 100_000, "recovery"),
    (7, "receipt-only", 100_000, "recovery"),
    (7, "timeout", 100_000, "recovery"),
    (10, "seller-win", 100_000_000, "seller"),
    (10, "no-quorum", 100_000_000, "recovery"),
)
ESCROW_NEGATIVE_CHECKS = (
    "one_cooperative_signer", "cross_branch_replay", "jury_redirected_output",
    "jury_insufficient_quorum", "recovery_before_delay",
)
ESCROW_POSITIVE_CHECKS = (
    "jury_seller", "jury_buyer", "jury_partial", "chosen_settlement_preflight",
)


def escrow_evidence(obj, jury, scenario, amount, outcome):
    if not isinstance(obj, dict) or obj.get("schema") != "cypherlab-escrow-v2":
        return None
    if obj.get("network") != "regtest" or obj.get("status") != "CONFIRMED" or obj.get("outcome") != outcome:
        return None
    if obj.get("scenario") != scenario or obj.get("jury_size") != jury:
        return None
    if obj.get("quorum") != (5 if jury == 7 else 7):
        return None
    if obj.get("funding_utxo_spent") is not True:
        return None
    if integer(obj.get("amount_sat"), 1) != amount:
        return None
    fee, confirmations = integer(obj.get("fee_sat"), 1), integer(obj.get("payout_confirmations"), 1)
    vout = integer(obj.get("funding_vout"))
    if fee is None or confirmations is None or vout is None:
        return None
    if integer(obj.get("funded_sat"), 1) != amount + fee:
        return None
    hashes = {}
    for key in ("contract_hash", "funding_txid", "payout_txid"):
        value = obj.get(key)
        if not isinstance(value, str) or not SAFE_HEX64.fullmatch(value):
            return None
        hashes[key] = value
    checks = obj.get("checks")
    if not isinstance(checks, dict):
        return None
    positive = list(ESCROW_POSITIVE_CHECKS)
    if scenario == "cooperative":
        positive.append("two_cooperative_signers_after_acceptance")
    if outcome == "recovery":
        positive.append("recovery_after_delay")
    extracted = {}
    for key, allowed in [(k, False) for k in ESCROW_NEGATIVE_CHECKS] + [(k, True) for k in positive]:
        check = checks.get(key)
        if not isinstance(check, dict) or check.get("allowed") is not allowed or check.get("expected") is not allowed or check.get("result") != "PASS":
            return None
        extracted[key] = {"allowed": allowed, "expected": allowed, "result": "PASS"}
    outputs = obj.get("payout_outputs")
    if not isinstance(outputs, list) or not 1 <= len(outputs) <= 3:
        return None
    payout = []
    for output in outputs:
        if not isinstance(output, dict):
            return None
        sats = integer(output.get("sat"), 1)
        script = output.get("script_pub_key")
        if sats is None or not isinstance(script, str) or not re.fullmatch(r"[a-f0-9]{2,1000}", script):
            return None
        payout.append({"sat": sats, "script_pub_key": script})
    expected_amounts = [amount] if outcome in ("seller", "buyer") else (
        [amount * 70 // 100, amount - amount * 70 // 100] if outcome == "partial" else
        [amount // 2, amount - amount // 2]
    )
    if [p["sat"] for p in payout] != expected_amounts:
        return None
    manifest = obj.get("manifest", {})
    if not isinstance(manifest, dict) or not isinstance(manifest.get("outcomes"), dict):
        return None
    if manifest["outcomes"].get(outcome) != [[p["sat"], p["script_pub_key"]] for p in payout]:
        return None
    return {"schema": "cypherlab-escrow-v2", "network": "regtest", "status": "CONFIRMED",
            "scenario": scenario, "outcome": outcome, "jury_size": jury,
            "quorum": 5 if jury == 7 else 7, "amount_sat": amount, "fee_sat": fee,
            "funded_sat": amount + fee,
            "payout_confirmations": confirmations, "funding_vout": vout,
            "funding_utxo_spent": True, **hashes,
            "checks": extracted, "payout_outputs": payout}


def escrow_suite(enabled, run_id, baseline_ok, root=ROOT):
    records = []
    source = root / "scripts" / "escrow_v2.py"
    ready = enabled and baseline_ok and source.is_file() and not source.is_symlink()
    for jury, scenario, amount, outcome in ESCROW_CASES:
        case = f"escrow.{jury}.{scenario}"
        expected = f"Regtest {5 if jury == 7 else 7}/{jury} {amount} sats: confirmed {outcome}"
        if not ready:
            reason = "opt-in --escrow-regtest not supplied" if not enabled else "previous guard or escrow case did not pass"
            records.append(make_record(case, "NOT TESTED", expected, reason))
            if enabled:
                progress_record(records[-1])
            continue
        progress(case, "START")
        # The escrow script creates a unique report folder beneath results. Preserve
        # that original synthetic report on disk, but use the strict allowlist here.
        folder = "suite-escrow-" + run_id + "-" + str(jury) + "-" + scenario
        cmd = command([sys.executable, "-B", str(source), "--mode", "regtest",
                       "--yes-regtest", "--scenario", scenario, "--out", folder,
                       "--jury", str(jury), "--amount-sat", str(amount), "--link-jury"], timeout=900, cwd=root)
        report = root / "results" / folder / "report.json"
        try:
            raw_report = report.read_bytes() if cmd["returncode"] == 0 and report.stat().st_size <= 5_000_000 else None
            proof = escrow_evidence(json.loads(raw_report), jury, scenario, amount,
                                    outcome) if raw_report is not None else None
            if proof:
                check=command([sys.executable,"-B",str(source),"--verify-file",str(report)],timeout=120,cwd=root)
                verified=json.loads(check["stdout"]) if check["returncode"]==0 else {}
                if (verified.get("synthetic_jury_links")!="PASS" or
                    verified.get("payout_witness")!="PASS_OFFLINE_SIGNATURES_AND_STRUCTURE"):
                    proof=None
                elif report.read_bytes() != raw_report:
                    proof=None
                else:
                    proof["saved_report_verification"]=verified
                    proof["source_report_sha256"]=hashlib.sha256(raw_report).hexdigest()
        except (OSError, ValueError, TypeError):
            proof = None
        ready = proof is not None
        records.append(make_record(case, "PASS" if ready else "FAIL", expected,
            "confirmed expected outcome and negative/positive signature checks" if ready else
            "command or required evidence failed; stop remaining escrow cases, do not retry",
            cmd["elapsed_seconds"], exit_code=cmd["returncode"], proof=proof,
            source_report=report.relative_to(root).as_posix() if report.is_file() else None))
        progress_record(records[-1])
    return records


def core_offline_decoder(exe, records, root=ROOT):
    """Independent Bitcoin Core transaction decoding, zero RPC. Explicit binary path only."""
    if exe is None:
        return []
    exe=exe.resolve()
    version=command([str(exe),"--version"],timeout=15,cwd=root)
    lines=version["stdout"].splitlines()
    ver=lines[0] if lines else ""
    if (version["returncode"]!=0 or not re.fullmatch(r"Bitcoin Core bitcoin-tx utility version v32\.1(?:\.0)?",ver)):
        return [make_record("core_decoder.version","FAIL","Bitcoin Core bitcoin-tx v32.1.0",
                            "unavailable or unexpected version",version["elapsed_seconds"])]
    output=[]
    for row in records:
        if not (row["test_id"].startswith(("integrated.","linked_offline.")) and row["status"]=="PASS"):
            continue
        name="core_decoder."+row["test_id"]
        expectation="Bitcoin Core independently decodes exact signed candidate; NOT consensus validation"
        progress(name, "START")
        try:
            path=(root/row["source_report"]).resolve()
            if not path.is_relative_to((root/"results").resolve()):
                raise ValueError("unexpected report path")
            if path.stat().st_size>5_000_000: raise ValueError("large fixture")
            obj=json.loads(path.read_text(encoding="utf-8"))
            escrow=obj.get("escrow_fixture",obj)
            raw=escrow["payout_raw_tx"]
            if not re.fullmatch(r"[a-f0-9]{2,10000}",raw): raise ValueError("invalid raw hex")
            cmd=command([str(exe),"-regtest","-json",raw],timeout=30,cwd=root)
            proof=None
            if cmd["returncode"]==0:
                x=json.loads(cmd["stdout"],parse_float=Decimal)
                outputs=[[int(o["value"]*100_000_000),o["scriptPubKey"]["hex"]] for o in x["vout"]]
                if (x["txid"]==escrow["payout_candidate_txid"] and x["version"]==2 and len(x["vin"])==1
                    and x["vin"][0]["txid"]==escrow["fixture_funding_txid"]
                    and x["vin"][0]["vout"]==escrow["fixture_funding_vout"]
                    and x["vin"][0]["txinwitness"][-1]==escrow["witness_script_hex"]
                    and outputs==escrow["manifest"]["outcomes"][escrow["outcome"]]
                    and sum(o[0] for o in outputs)==escrow["amount_sat"]):
                    proof={"bitcoin_tx_version":ver,"candidate_txid":x["txid"],"vsize":x["vsize"],
                           "outputs_sat":[v[0] for v in outputs],"sequence":x["vin"][0]["sequence"],
                           "witness_script_matches":True,"chain_consensus":"NOT TESTED"}
            output.append(make_record(name,"PASS" if proof else "FAIL",expectation,
                                      "independent decode matches" if proof else "decoder mismatch",
                                      cmd["elapsed_seconds"],proof=proof,source_report=row["source_report"]))
        except (OSError,ValueError,TypeError,KeyError,IndexError,ArithmeticError):
            output.append(make_record(name,"FAIL",expectation,"could not verify independent decode"))
        progress_record(output[-1])
    return output


def rewards_regtest(enabled, run_id, escrow_records, root=ROOT):
    name="regtest.reward-linked"
    expected="seven 10000-sat synthetic jury invoices settled with Core-confirmed linked template, 70000-sat total"
    if not enabled:
        return make_record(name,"NOT TESTED",expected,"opt-in --rewards-regtest not supplied")
    expected_cases = {f"escrow.{n}.{scenario}" for n, scenario, _, _ in ESCROW_CASES}
    if (len(escrow_records or []) != len(expected_cases)
            or {r.get("test_id") for r in escrow_records} != expected_cases
            or any(r.get("status") != "PASS" for r in escrow_records)):
        return make_record(name,"NOT TESTED",expected,"all required escrow cases must first pass")
    match=[r for r in escrow_records if r.get("test_id")=="escrow.7.seller-win"]
    if len(match)!=1 or not match[0].get("source_report"):
        return make_record(name,"NOT TESTED",expected,"confirmed linked source report unavailable")
    source=root/"scripts"/"rewards_v2.py"
    if not source.is_file():
        return make_record(name,"NOT TESTED",expected,"rewards module unavailable")
    if not re.fullmatch(r"[0-9]{8}T[0-9]{6}Z-[a-f0-9]{8}",run_id):
        return make_record(name,"FAIL",expected,"invalid fresh-run identity; no payment")
    # Use the exact newly created report from this live suite invocation,
    # never the standalone historical-report payment CLI. Compare both the
    # recorded file digest and independently reverified escrow evidence.
    expected_source = Path("results") / f"suite-escrow-{run_id}-7-seller-win" / "report.json"
    if match[0]["source_report"] != expected_source.as_posix():
        return make_record(name,"FAIL",expected,"reward source is not from this run; no payment")
    folder=f"regtest-rewards-{run_id}"
    reportpath=root/"results"/folder/"report.json"
    started=time.monotonic()
    report=None
    owns_output=False
    code=1
    proof=None
    try:
        try:
            from . import rewards_v2 as rewards, escrow_v2 as escrow, jury_v2 as jury
        except ImportError:
            import rewards_v2 as rewards
            import escrow_v2 as escrow
            import jury_v2 as jury
        source_path=root/expected_source
        if (root.resolve()!=rewards.ROOT.resolve() or source_path.resolve()!=root.resolve()/expected_source
                or source_path.stat().st_size>5_000_000):
            raise ValueError("unexpected fresh reward source")
        raw=source_path.read_bytes()
        previous=match[0]["proof"]
        if hashlib.sha256(raw).hexdigest()!=previous["source_report_sha256"]:
            raise ValueError("fresh escrow report changed")
        escrow_report=json.loads(raw)
        current=escrow_evidence(escrow_report,7,"seller-win",100_000,"seller")
        original={k:v for k,v in previous.items()
                  if k not in ("saved_report_verification","source_report_sha256")}
        if current is None or current!=original:
            raise ValueError("fresh escrow evidence differs")
        saved=escrow.verify_saved_report(escrow_report)
        if saved!=previous["saved_report_verification"]:
            raise ValueError("fresh escrow signature evidence differs")
        jury_report,bound=rewards.load_linked_jury(escrow_report,None,False,lambda _:saved)
        decision=jury.verify_report(jury_report)
        plan=rewards.plan(escrow_report,jury_report,decision,100_000,binding_verified=bound)
        if (plan["total_reward_sat"]!=70_000 or plan["recipient_count"]!=7
                or len(plan["recipients"])!=7 or any(row["amount_sat"]!=10_000 for row in plan["recipients"])):
            raise ValueError("unexpected baseline reward distribution")
        reportpath.parent.mkdir(exist_ok=False)
        owns_output=True
        report={"schema":"cypherlab-rewards-v2","mode":"regtest","started_at":rewards.now(),
                "network":"offline","status":"NOT_TESTED","synthetic_only":True,
                "production_ready":False,"plan":plan}
        rewards.write_report(reportpath.parent,report)
        rewards.pay_regtest(escrow_report,plan,reportpath.parent,report,fresh_fixture=True)
        code=0
        # The report persisted by the reward driver, not just its return value,
        # must reproduce the existing strict evidence gate.
        obj=json.loads(reportpath.read_text(encoding="utf-8"))
        plan=obj["plan"]; payments=obj["payments"]
        if (obj["network"]=="regtest" and obj["status"]=="PASS_REGTEST_FIXTURE_PAYMENTS" and
            plan["binding"]=="FIXED_SYNTHETIC_NOSTR_ECDSA_PANEL_BOUND_TO_ESCROW_TEMPLATE" and
            plan["total_reward_sat"]==70_000 and len(payments)==7 and
            obj["settlement"]["payout_txid"]==previous["payout_txid"] and
            len({row["payment_hash"] for row in payments})==7 and
            all(row["status"]=="PASS" and row["sender_state"]=="SUCCEEDED" and
                row["receiver_state"]=="SETTLED" and row["amount_sat"]==10_000 and
                SAFE_HEX64.fullmatch(row["payment_hash"]) for row in payments)):
            proof={"linked_payout":obj["settlement"]["payout_txid"],"recipient_count":len(payments),
                   "total_rewards_sat":sum(row["amount_sat"] for row in payments),
                   "receiver_model":plan["receiver_model"],
                   "payment_hashes":[row["payment_hash"] for row in payments]}
    except Exception as exc:
        # In-process orchestration is bounded by the existing local RPC command
        # timeouts. Never retry a failed or uncertain payment. Do not overwrite
        # another run's report or serialize raw exception details.
        if owns_output and report is not None and report.get("status") not in (
                "STOP_NO_RETRY","PASS_REGTEST_FIXTURE_PAYMENTS"):
            report.update({"status":"FAIL_NO_RETRY","error_class":type(exc).__name__,"finished_at":rewards.now()})
            try:
                rewards.write_report(reportpath.parent,report)
            except Exception:
                pass  # The shared claim, if acquired, remains fail-closed.
    return make_record(name,"PASS" if proof else "FAIL",expected,
        "verified unique invoices, sender and receiver records; one receiver node model" if proof else
        "unproven or partial, inspect original journal; never auto-retry",
        time.monotonic()-started,exit_code=code,proof=proof,
        source_report=reportpath.relative_to(root).as_posix() if owns_output and reportpath.is_file() else None)


def create_run_dir(output_root):
    root = Path(output_root).resolve()
    root.mkdir(parents=True, exist_ok=True)
    name = dt.datetime.now(dt.timezone.utc).strftime("%Y%m%dT%H%M%SZ") + "-" + uuid.uuid4().hex[:8]
    path = root / name
    path.mkdir(exist_ok=False)
    return path


def summary_counts(records):
    return {status: sum(x["status"] == status for x in records) for status in STATUSES}


def write_report(run_dir, meta, records):
    logs = run_dir / "tests"
    logs.mkdir(exist_ok=False)
    for i, record in enumerate(records, 1):
        content = {"schema": SCHEMA, "run_id": run_dir.name, "git": meta["git"], **record}
        # Numbered names avoid OS reserved filenames and path traversal.
        filename = f"{i:04d}-{record['status'].lower().replace(' ', '-')}.json"
        write_json(logs / filename, content)
        record["log"] = "tests/" + filename
    counts = summary_counts(records)
    summary = {"schema": SCHEMA, **meta, "counts": counts, "tests": records,
               "raw_subprocess_logs": "not saved; allowlisted structured fields only",
               "limitations": [
                   "Offline tests are synthetic and are not production proof.",
                   "Regtest only demonstrates fake coins; does not establish real-world loss rates.",
                   "Jury and privacy simulations are not a production escrow protocol.",
                   "Do not share raw project files, credentials, wallet seeds or unrelated Docker logs."
               ]}
    write_json(run_dir / "summary.json", summary)
    lines = ["# CypherLab · test run", "", f"Run: {run_dir.name}", "",
             f"Started UTC: {meta['started_utc']}", f"Ended UTC: {meta['ended_utc']}",
             f"Mode: {meta['mode']}", f"Git commit: {meta['git']['commit'] or 'unknown (ZIP or no Git)'}",
             f"Tracked working files modified: {meta['git']['dirty']}",
             f"Python: {meta['python']} | OS: {meta['os']}", "",
             "## Outcomes", "",
             " · ".join(f"{k}: {v}" for k, v in counts.items()), "",
             "| Result | Test | Expected | Observed | Seconds | Evidence |",
             "|---|---|---|---|---:|---|"]
    for row in records:
        def md(value):
            return str(value).replace("|", r"\|").replace("\n", " ")
        lines.append("| " + " | ".join([
            row["status"], md(row["test_id"]), md(row["expected"]), md(row["observed"]),
            str(row["elapsed_seconds"]), f"[JSON]({row['log']})"
        ]) + " |")
    provenance = meta.get("docker_provenance", {"status": "NOT TESTED"})
    lines += ["", "## Local runtime provenance", "",
              f"Status: {provenance['status']}. Observed once after guarded setup; not a new payment or a test count."]
    if provenance.get("services"):
        lines += ["", "| Service | Image ID | Observed binary | Local repo digests |",
                  "|---|---|---|---|"]
        for service,row in provenance["services"].items():
            lines.append(f"| {service} | {row['image_id']} | {row['binary_version'] or 'unknown'} | {', '.join(row['local_repo_digests']) or 'not available'} |")
        lines += ["", "These are local image-store observations, not remote signature validation."]
    lines += ["", "## Sharing", "",
              "Attach summary.json and report.md, optionally a specific test JSON.",
              "Raw subprocess output, exception messages and sensitive parameters aren't stored.",
              "Any additional synthetic fixture data is labelled fake, not actual evidence.",
              "NOT TESTED means no evidence was collected. SKIP is distinct from PASS.",
              "No command is automatically retried and lab volumes are not deleted."]
    (run_dir / "report.md").write_text("\n".join(lines) + "\n", encoding="utf-8")
    return summary


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--regtest", action="store_true", help="explicitly run local isolated fake-BTC Docker tests")
    parser.add_argument("--escrow-regtest", action="store_true", help="add escrow scenario matrix after successful --regtest")
    parser.add_argument("--rewards-regtest", action="store_true", help="fake LN reward payments after ALL linked escrow cases pass")
    parser.add_argument("--output-root", type=Path, default=ROOT / "results" / "suite",
                        help="location for one fresh timestamped report subfolder")
    parser.add_argument("--test-timeout", type=int, default=180, help="per offline module timeout in seconds")
    parser.add_argument("--core-tx",type=Path,help="optional trusted local Bitcoin Core 32.1 bitcoin-tx executable; offline decode only")
    parser.add_argument("--include-synthetic-fixtures", action="store_true",
                        help="include vetted static fake fixture context only; never raw secrets")
    parser.add_argument("--worker", help=argparse.SUPPRESS)
    parser.add_argument("--worker-output", type=Path, help=argparse.SUPPRESS)
    args = parser.parse_args(argv)
    if args.escrow_regtest and not args.regtest:
        parser.error("--escrow-regtest requires explicit --regtest")
    if args.rewards_regtest and not (args.regtest and args.escrow_regtest):
        parser.error("--rewards-regtest requires explicit --regtest --escrow-regtest")
    if args.worker or args.worker_output:
        if not args.worker or not args.worker_output or args.regtest:
            parser.error("invalid internal worker invocation")
        return run_worker(args.worker, args.worker_output)
    if not 1 <= args.test_timeout <= 3600:
        parser.error("--test-timeout must be from 1 to 3600 seconds")
    run_dir = create_run_dir(args.output_root)
    meta = {"run_id": run_dir.name, "started_utc": utcnow(), "mode": "offline+regtest+escrow+rewards" if args.rewards_regtest else "offline+regtest+escrow" if args.escrow_regtest else "offline+regtest" if args.regtest else "offline",
            "git": git_identity(), "python": platform.python_version(),
            "os": platform.system(), "test_timeout_sec": args.test_timeout,
            "dependencies":dependency_versions(),"source_sha256":source_fingerprints()}
    if args.include_synthetic_fixtures:
        meta["synthetic_fixture_context"] = {
            "notice": SYNTHETIC_NOTICE, "network": "regtest",
            "expected_payment_sat": 10_000, "expected_path": ["buyer", "router", "seller"],
            "observed": "see individual privacy demo log for exact synthetic audience assertions",
        }
    records = run_phase("phase.offline.tests", offline_suite, run_dir, args.test_timeout)
    records.append(run_phase("phase.privacy", privacy_experiment, args.include_synthetic_fixtures))
    records.append(run_phase("phase.economics", economics_experiment, run_dir))
    records.extend(run_phase("phase.integrated", integrated_experiments, run_dir.name))
    records.extend(run_phase("phase.linked_offline", linked_offline_experiments, run_dir.name))
    if args.core_tx is not None:
        records.extend(run_phase("phase.core_decoder", core_offline_decoder, args.core_tx, records))
    # Fail closed: don't start Docker if offline code tests have failed.
    if args.regtest and any(r["status"] in ("FAIL", "NOT TESTED") for r in records):
        extra = regtest_suite(False)
        for record in extra:
            record["observed"] = "offline safety or module gate did not pass"
        baseline = extra
    else:
        baseline = run_phase("phase.regtest", regtest_suite, args.regtest)
    records.extend(baseline)
    # Capture provenance once after the verified setup; independent of payment outcome.
    if args.regtest and any(r["test_id"]=="regtest.setup" and r["status"]=="PASS" for r in baseline):
        progress("phase.docker_provenance", "START")
        meta["docker_provenance"] = docker_provenance()
        progress("phase.docker_provenance", meta["docker_provenance"]["status"],
                 elapsed=meta["docker_provenance"]["elapsed_seconds"])
    else:
        meta["docker_provenance"] = {"status":"NOT TESTED","reason":"guarded local setup was not verified"}
    escrow_records=run_phase("phase.escrow", escrow_suite, args.escrow_regtest, run_dir.name,
                               all(r["status"] == "PASS" for r in baseline))
    records.extend(escrow_records)
    records.append(run_phase("phase.rewards", rewards_regtest, args.rewards_regtest,run_dir.name,escrow_records))
    meta["ended_utc"] = utcnow()
    summary = write_report(run_dir, meta, records)
    print("Report: " + str(run_dir / "report.md"))
    print("Summary: " + str(run_dir / "summary.json"))
    print(" | ".join(f"{k}: {v}" for k, v in summary["counts"].items()))
    if summary["counts"]["FAIL"]:
        return 1
    # Opt-in validation incomplete isn't success.
    if any(x["status"] == "NOT TESTED" and (args.rewards_regtest or x["test_id"]!="regtest.reward-linked")
           and (args.escrow_regtest or not x["test_id"].startswith("escrow."))
           and (args.regtest or not x["test_id"].startswith("regtest.")) for x in records):
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
