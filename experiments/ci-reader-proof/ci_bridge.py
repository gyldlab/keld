#!/usr/bin/env python3
"""Test-only interception of the existing ci_inputs.py CLI for shell parity runs.

This runs only when a temporary PATH shim from parity.py explicitly intercepts
the original classifier. No KELD workflow or CI script references this file.
"""

import os
from pathlib import Path
import sys
from unittest import mock

from shadow import ShadowProof, ci_inputs


def main():
    if len(sys.argv) < 2:
        raise ValueError("missing original classifier root")
    root = Path(sys.argv[1]).resolve()
    pinned = os.environ["GH1275_TEST_BASELINE"]
    contract = ShadowProof(root, pinned).reconstruct()
    with mock.patch.object(ci_inputs, "load", return_value=contract):
        sys.argv = [str(root / "tools/ci_inputs.py"), *sys.argv[1:]]
        return ci_inputs.main()


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (ValueError, OSError) as error:
        print(f"SHADOW-REFUSED: {error}", file=sys.stderr)
        raise SystemExit(1) from error
