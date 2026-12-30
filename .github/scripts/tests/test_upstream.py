"""Tests for upstream.py's libmpv pins: each system's release and checksums move
together, also when every system is pinned to the same release, a checksum of
another file is found, and what waits too long is told."""

import datetime
import sys
import tempfile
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

    def test_a_checksum_left_behind_is_found(self):
        with mock.patch.object(upstream, "get", return_value=RELEASE):
            self.assertEqual(upstream.wrong_pins(pins(NEW, "a", "b", "c")), [])
            wrong = upstream.wrong_pins(pins(NEW, "a", "2", "c"))
        self.assertEqual(
            wrong, [f"MACOS_MPV_SHA256 is not the checksum of libmpv-macos-universal-{NEW}.tar.gz"]
        )


class Stuck(unittest.TestCase):
    def told(self, pinned, now, ahead):
        releases = [
            {**RELEASE, "published_at": "2026-12-21T11:35:11Z"},
            {**RELEASE, "tag_name": OLD, "published_at": "2026-12-16T23:42:21Z"},
        ]

        def get(url, raw=False):
            if "/releases" in url:
                return releases
            return {"ahead_by": ahead} if "/compare/" in url else [{"sha": "f" * 40}]

        with tempfile.NamedTemporaryFile("w", encoding="utf-8") as file:
            file.write(pins(pinned, "a", "b", "c").replace("MACOS", "ANDROID", 1))
            file.write(f"MACOS_MPV_RELEASE={NEW}\n")
            file.flush()
            with (
                mock.patch.object(upstream, "get", get),
                mock.patch.object(upstream, "BUILD", file.name),
            ):
                return upstream.stuck(datetime.datetime.fromisoformat(now))

    def test_nothing_is_told_in_time(self):
        self.assertEqual(self.told(NEW, "2027-02-01T00:00:00Z", 0), [])
        self.assertEqual(self.told(OLD, "2026-12-29T00:00:00Z", 0), [])

    def test_a_release_no_pin_takes(self):
        lines = self.told(OLD, "2027-01-02T00:00:00Z", 0)
        self.assertEqual(len(lines), 3)
        self.assertIn("`MPV_RELEASE`", lines[0])

    def test_commits_no_release_has(self):
        lines = self.told(NEW, "2026-12-30T00:00:00Z", 4)
        self.assertEqual(len(lines), 1)
        self.assertIn("af4a2cd74", lines[0])


if __name__ == "__main__":
    unittest.main()
