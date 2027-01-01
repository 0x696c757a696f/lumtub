"""Android takes a package for an update only when its version code went up,
and the code comes from `build` in nsh.json. A release whose `build` was
forgotten is refused only once every package was built, so `build` is the
version's own number: 0.3.5 is 305."""

import json
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]


class Version(unittest.TestCase):
    def test_build_is_the_number_of_the_version(self):
        app = json.loads((ROOT / "nsh-shell/nsh.json").read_text(encoding="utf-8"))
        major, minor, patch = (int(part) for part in app["version"].split("."))
        self.assertLess(max(minor, patch), 100)
        self.assertEqual(app["build"], major * 10_000 + minor * 100 + patch)


if __name__ == "__main__":
    unittest.main()
