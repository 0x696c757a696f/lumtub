"""A job run again uploads its files once more: without `overwrite` GitHub
refuses them (409), and the second attempt fails for its first one's file."""

import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
STEP = re.compile(r"uses: actions/upload-artifact@.*\n((?: {8,}.*\n)+)")


class ArtifactUploads(unittest.TestCase):
    def test_every_upload_overwrites(self):
        checked = 0
        for path in sorted((ROOT / ".github/workflows").glob("*.yml")):
            for step in STEP.findall(path.read_text(encoding="utf-8")):
                checked += 1
                self.assertIn("overwrite: true", step, path.name)
        self.assertGreater(checked, 15)


if __name__ == "__main__":
    unittest.main()
