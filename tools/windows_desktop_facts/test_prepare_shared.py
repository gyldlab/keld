"""Destination controls for the shared-source export helper."""
import os
from pathlib import Path
import runpy
import subprocess
import tempfile
import unittest

HELPER = runpy.run_path(str(Path(__file__).with_name("prepare_shared.py")))


def without_is_junction():
    """Model Python 3.10/3.11, where Path has no is_junction method."""
    owner = next(cls for cls in Path.__mro__ if "is_junction" in vars(cls))
    saved = vars(owner)["is_junction"]
    delattr(owner, "is_junction")
    return lambda: setattr(owner, "is_junction", saved)


@unittest.skipUnless(os.name == "nt", "directory junctions are Windows-only")
class FreshDestinationTests(unittest.TestCase):
    def test_empty_junction_destination_is_refused_without_is_junction(self):
        with tempfile.TemporaryDirectory() as temp:
            target = Path(temp) / "target"
            target.mkdir()
            link = Path(temp) / "out"
            subprocess.run(["cmd", "/c", "mklink", "/J", str(link), str(target)],
                           check=True, capture_output=True, timeout=15)
            restore = without_is_junction() if hasattr(Path, "is_junction") else (lambda: None)
            try:
                with self.assertRaisesRegex(HELPER["ExportError"], "not a link"):
                    HELPER["require_fresh_destination"](link)
            finally:
                restore()
            # A real empty directory is still accepted.
            HELPER["require_fresh_destination"](target)


if __name__ == "__main__":
    unittest.main()
