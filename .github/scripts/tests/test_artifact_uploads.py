"""A job run again uploads its files once more: without `overwrite` GitHub
refuses them (409), and the second attempt fails for its first one's file."""

import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
STEP = re.compile(r"uses: actions/upload-artifact@.*\n((?: {8,}.*\n)+)")


class ArtifactUploads(unittest.TestCase):
    def test_every_upload_of_the_build_overwrites(self):
        workflow = (ROOT / ".github/workflows/build.yml").read_text(encoding="utf-8")
        steps = STEP.findall(workflow)
        self.assertGreater(len(steps), 10)
        for step in steps:
            self.assertIn("overwrite: true", step)


if __name__ == "__main__":
    unittest.main()
