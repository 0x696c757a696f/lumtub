"""Tests for upstream.py's libmpv pins: each system's release and checksums move
together, also when every system is pinned to the same release."""

import sys
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent.parent))

import upstream

OLD = "libmpv-20261216-af46702b0"
NEW = "libmpv-20261221-af4a2cd74"
FLAVORS = {"X86_64": "x86_64", "X86_64_V3": "x86_64-v3", "AARCH64": "aarch64"}


def pins(release, linux, macos, windows):
    lines = [f"MPV_RELEASE={release}"]
    lines += [f"MPV_SHA256_{key}={linux * 64}" for key in FLAVORS]
    lines += [f"MACOS_MPV_RELEASE={release}", f"MACOS_MPV_SHA256={macos * 64}"]
    lines += [f"WINDOWS_MPV_RELEASE={release}"]
    lines += [f"WINDOWS_MPV_SHA256_{key}={windows * 64}" for key in FLAVORS]
    return "\n".join(lines) + "\n"


def asset(name, digit):
    return {"name": name, "digest": f"sha256:{digit * 64}", "state": "uploaded"}


RELEASE = {
    "tag_name": NEW,
    "draft": False,
    "prerelease": False,
    "assets": [asset(f"libmpv-linux-{f}-{NEW}.tar.gz", "a") for f in FLAVORS.values()]
    + [asset(f"libmpv-windows-{f}-{NEW}.7z", "c") for f in FLAVORS.values()]
    + [asset(f"libmpv-macos-universal-{NEW}.tar.gz", "b")],
}


class LibmpvPins(unittest.TestCase):
    def test_every_system_gets_its_own_checksums(self):
        text, changes = pins(OLD, "1", "2", "3"), []
        with mock.patch.object(upstream, "get", return_value=[RELEASE]):
            for check in (upstream.mpv_prebuilt, upstream.macos_mpv, upstream.windows_mpv):
                text = check(text, changes)
        self.assertEqual(text, pins(NEW, "a", "b", "c"))
        self.assertEqual(len(changes), 3)


if __name__ == "__main__":
    unittest.main()
