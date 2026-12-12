#!/usr/bin/env python3
"""Verify exact coverage of the production Nextest slices."""

import hashlib
import json
from pathlib import Path
import sys


def selected(path):
    suites = json.loads(path.read_text())["rust-suites"]
    suite = suites["keld-host::no_flag_macos"]
    if suite["status"] != "listed":
        raise ValueError(f"{path.name}: GUI binary not listed")
    return {
        name
        for name, case in suite["testcases"].items()
        if not case["ignored"] and case["filter-match"]["status"] == "matches"
    }


def verify(inventory, shard):
    full = selected(inventory / "full.json")
    if not full:
        raise ValueError("baseline is empty")
    seen = set()
    parts = {}
    for number in (1, 2, 3):
        cases = selected(inventory / f"{number}.json")
        if not cases or seen & cases:
            raise ValueError(f"slice {number} is empty or overlaps another slice")
        parts[number] = sorted(cases)
        seen.update(cases)
    if seen != full:
        raise ValueError(f"coverage mismatch: missing {sorted(full - seen)}, extra {sorted(seen - full)}")
    digest = hashlib.sha256(json.dumps(parts, sort_keys=True).encode()).hexdigest()
    sizes = [len(cases) for cases in parts.values()]
    print(f"MACOS_SHARD_PARITY full={len(full)} sizes={sizes} manifest_sha256={digest}")
    for name in parts[shard]:
        print(f"MACOS_SHARD_SELECTED {name}")
    return digest


if __name__ == "__main__":
    shard = int(sys.argv[2])
    digest = verify(Path(sys.argv[1]), shard)
    if len(sys.argv) == 4:
        # Each matrix leg sets a different key; empty outputs are not published.
        with Path(sys.argv[3]).open("a", encoding="utf-8") as output:
            print(f"inventory_{shard}={digest}", file=output)
