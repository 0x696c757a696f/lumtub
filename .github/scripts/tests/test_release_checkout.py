"""The release jobs take only some folders of the repository, and run only when
a release is published: a file their signing tool is compiled with that is not
among them stops the release after every package was built. Every file the
crates include must be in the folders each such job names."""

import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
JOB = re.compile(r"^  [\w-]+:$", re.M)
FOLDERS = re.compile(r"sparse-checkout: \|\n((?: {12}\S+\n)+)")
INCLUDE = re.compile(r"include_(?:str|bytes)!\(\s*\"([^\"]+)\"")


def included():
    """The files the crates include outside their tests."""
    for source in sorted(ROOT.glob("crates/*/src/**/*.rs")):
        if source.stem.endswith("tests"):
            continue
        text = source.read_text(encoding="utf-8").split("#[cfg(test)]\nmod ")[0]
        for name in INCLUDE.findall(text):
            yield (source.parent / name).resolve().relative_to(ROOT)


class ReleaseCheckout(unittest.TestCase):
    def test_the_signing_tool_finds_every_file(self):
        workflow = (ROOT / ".github/workflows/build.yml").read_text(encoding="utf-8")
        checked = 0
        for job in JOB.split(workflow):
            folders = FOLDERS.search(job)
            if not folders or "lumtub-sign" not in job:
                continue
            checked += 1
            names = [Path(line.strip()) for line in folders[1].splitlines()]
            missing = [
                str(file)
                for file in included()
                if not any(file.is_relative_to(name) for name in names)
            ]
            self.assertEqual(missing, [])
        self.assertEqual(checked, 2)


if __name__ == "__main__":
    unittest.main()
