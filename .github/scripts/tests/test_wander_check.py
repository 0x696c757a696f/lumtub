"""YouTube stops answering a runner after some dozens of requests; the check
of the Wander collections then ends at once instead of waiting out its time
limit, and a single request without an answer does not end it."""

import importlib.util
import sys
import types
import unittest
import urllib.error
from pathlib import Path
from unittest import mock

SCRIPT = Path(__file__).resolve().parents[1] / "wander_check.py"


def load():
    """The script without yt-dlp, which only its listings use."""
    spec = importlib.util.spec_from_file_location("wander_check", SCRIPT)
    script = importlib.util.module_from_spec(spec)
    with mock.patch.dict(sys.modules, yt_dlp=types.ModuleType("yt_dlp")):
        spec.loader.exec_module(script)
    return script


class Silence(unittest.TestCase):
    def setUp(self):
        self.script = load()
        patch = mock.patch.object(self.script.time, "sleep")
        patch.start()
        self.addCleanup(patch.stop)

    def asked(self, **answer):
        return mock.patch.object(self.script.urllib.request, "urlopen", **answer)

    def test_requests_in_a_row_without_an_answer_end_the_run(self):
        with self.asked(side_effect=TimeoutError) as asked:
            for _ in range(self.script.SILENT - 1):
                self.assertIsNone(self.script.exists("a"))
            with self.assertRaises(self.script.SilentError):
                self.script.facts("a")
            self.assertEqual(asked.call_count, 3 * self.script.SILENT)

    def test_a_video_that_is_gone_is_an_answer(self):
        gone = urllib.error.HTTPError("", 404, "Not Found", None, None)
        for _ in range(self.script.SILENT):
            with self.asked(side_effect=TimeoutError):
                self.assertEqual(self.script.feed_videos("UC"), [])
            with self.asked(side_effect=gone):
                self.assertIs(self.script.exists("a"), False)
