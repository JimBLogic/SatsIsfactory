#!/usr/bin/env python3
"""Linux-only OS write-limit regression, on disposable owned B6 journals.

Uses the child process's RLIMIT_FSIZE (not shared disk exhaustion), with
SIGXFSZ ignored so write errors can propagate normally through Rust I/O.
Never touches an existing journal and never retries a write past a stale lock.
"""

import argparse
import errno
import hashlib
import json
from pathlib import Path
import resource
import signal
import subprocess
import sys
import tempfile


def require(condition, reason):
    if not condition:
        raise RuntimeError(reason)


def limit_child_file_size(limit):
    def setup():
        signal.signal(signal.SIGXFSZ, signal.SIG_IGN)
        resource.setrlimit(resource.RLIMIT_FSIZE, (limit, limit))

    return setup


def run(binary, command, root, case, slot, seats, *, byte_limit=None):
    kwargs = {}
    if byte_limit is not None:
        kwargs["preexec_fn"] = limit_child_file_size(byte_limit)
        kwargs["restore_signals"] = False
    return subprocess.run(
        [str(binary), command, str(root), str(case), str(slot), *map(str, seats)],
        capture_output=True,
        text=True,
        timeout=15,
        check=False,
        **kwargs,
    )


def snapshot(root):
    entries = {}
    for p in root.iterdir():
        if p.is_file():
            entries[p.name] = p.read_bytes()
        else:
            require(p.name == "writer.lock" and p.is_dir(), "unexpected entry")
            require(not list(p.iterdir()), "unexpected lock contents")
            entries[p.name] = None
    return entries


def experiment(binary, byte_limit):
    # This directory and all children are newly created and owned by this test;
    # neither existing data nor shared disk capacity is modified.
    with tempfile.TemporaryDirectory(prefix="satsisfactory-b6-os-limit-") as tmp:
        root = Path(tmp) / "journal"
        first = run(binary, "reserve", root, 3, 2, [8, 9])
        require(first.returncode == 0 and first.stdout.strip() == "Committed",
                "cannot seed fixture")
        before = snapshot(root)
        require(len(before) == 1, "unexpected seeded journal")
        result = run(binary, "reserve", root, 7, 2, [1, 3, 5], byte_limit=byte_limit)
        require(result.returncode == 1, "expected ordinary child I/O error")
        require(f"code: {errno.EFBIG}" in result.stderr, "expected EFBIG")
        interrupted = snapshot(root)
        expected = dict(before, **{"writer.lock": None})
        expected["pending.record"] = b"7;2;1,3,5\n"[:byte_limit]
        require(interrupted == expected, "interrupted bytes differ")
        readback = run(binary, "inspect-interrupted", root, 7, 2, [1, 3, 5])
        require(readback.returncode != 0, "incomplete pending must not be accepted")
        require(snapshot(root) == interrupted, "read-only inspector changed state")
        # Ordinary B5 entrypoint must remain Busy, not retry an uncertain write.
        blocked = run(binary, "reserve", root, 7, 2, [1, 3, 5])
        require(blocked.returncode == 0 and blocked.stdout.strip() == "Busy",
                "expected stale-lock stop")
        require(snapshot(root) == interrupted, "blocked request changed evidence")
        require(not (root / "00000000000000000007.record").exists(),
                "unexpected commit after I/O error")
        return {
            "limit_bytes": byte_limit,
            "observed_errno": errno.EFBIG,
            "errno_name": "EFBIG",
            "writer_exit_code": result.returncode,
            "writer_stderr": result.stderr.strip(),
            "pending_bytes": len(interrupted["pending.record"]),
            "pending_sha256": hashlib.sha256(interrupted["pending.record"]).hexdigest(),
            "prior_committed_bytes_unchanged": True,
            "lock_preserved": True,
            "readback_exit_code": readback.returncode,
            "readback_stopped": True,
            "subsequent_reservation": "Busy",
            "interrupted_bytes_unchanged": True,
            "new_commit_created": False,
        }


def main():
    if not sys.platform.startswith("linux"):
        raise SystemExit("NOT_TESTED: the experiment requires Linux RLIMIT_FSIZE")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", required=True, type=Path,
                        help="trusted locally built satsisquorum-fair-queue CLI")
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    require(binary.is_file() and binary.name == "satsisquorum-fair-queue",
            "expected the locally built experiment CLI")
    cases = [experiment(binary, limit) for limit in (0, 4)]
    print(json.dumps({
        "schema": "satsisfactory-b6-linux-write-limit-v1",
        "status": "PASS_OS_EFBIG",
        "failure_mode": "actual child process file-size limit; not ENOSPC or power loss",
        "platform": sys.platform,
        "operating_system_test": True,
        "real_funds": False,
        "network_used": False,
        "automatic_retry_or_unlock": False,
        "cases": cases,
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
