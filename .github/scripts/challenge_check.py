"""Solves today's player's challenges with Lumtub's provider and with
yt-dlp's Deno provider, through yt-dlp's provider interface, and fails when
the answers differ. Works where YouTube asks CI to sign in: only the player
file is downloaded, in the variant yt-dlp itself asks for.

Exits 3 when Deno, the reference, fails: there is nothing to compare with,
and the cause is upstream rather than the change being checked.

    python challenge_check.py <cache folder> <lumtub_jsc.py>
"""

import importlib.util
import random
import re
import string
import sys
import time
import urllib.request

from yt_dlp import YoutubeDL
from yt_dlp.extractor.youtube import YoutubeIE
from yt_dlp.extractor.youtube.jsc._builtin.deno import DenoJCP
from yt_dlp.extractor.youtube.jsc.provider import (
    JsChallengeRequest,
    JsChallengeType,
    NChallengeInput,
    SigChallengeInput,
)

spec = importlib.util.spec_from_file_location("lumtub_jsc", sys.argv[2])
lumtub = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lumtub)


class Log:
    def trace(self, message):
        pass

    def debug(self, message, *, once=False):
        if "took" in message or "player" in message.lower():
            print(f"  debug: {message}")

    def info(self, message, *, once=False):
        print(f"  info: {message}")

    def warning(self, message, *, once=False):
        print(f"  warning: {message}")

    def error(self, message, cause=None):
        print(f"  error: {message}")


request = urllib.request.Request(
    "https://www.youtube.com/iframe_api", headers={"User-Agent": "Mozilla/5.0"}
)
with urllib.request.urlopen(request, timeout=30) as reply:
    player_id = re.search(r"player\\?/([0-9a-fA-F]{8})\\?/", reply.read().decode())[1]
# yt-dlp split its default variant by STS length in late 2026; the TV
# player is in every version's map.
variant = getattr(YoutubeIE, "_DEFAULT_PLAYER_JS_VARIANT", None) or getattr(
    YoutubeIE, "_DEFAULT_PLAYER_JS_VARIANT_STS_V5", "tv"
)
path = YoutubeIE._PLAYER_JS_VARIANT_MAP[variant]
player = f"https://www.youtube.com/s/player/{player_id}/{path}"
print(f"Player {player_id} ({variant})")

rng = random.Random(7)
alphabet = string.ascii_letters + string.digits + "-_"


def challenges(length):
    return ["".join(rng.choice(alphabet) for _ in range(length)) for _ in range(3)]


requests = [
    JsChallengeRequest(JsChallengeType.N, NChallengeInput(player, challenges(16)), "check"),
    JsChallengeRequest(JsChallengeType.SIG, SigChallengeInput(player, challenges(108)), "check"),
]


def solve(name, provider_class, cache):
    """The provider's answers by challenge type, or why it gave none."""
    ydl = YoutubeDL({"cachedir": cache, "quiet": True, "js_runtimes": {"deno": {}}})
    provider = provider_class(ydl.get_info_extractor("Youtube"), Log(), {})
    if not provider.is_available():
        return None, f"{name} is not available"
    first = None
    for attempt in ("first", "second"):
        start = time.perf_counter()
        got = {}
        try:
            for response in provider.bulk_solve(requests):
                kind = response.request.type.value
                if response.error:
                    return None, f"{name} {attempt}: {kind} failed: {response.error}"
                got[kind] = response.response.output.results
        except Exception as error:  # noqa: BLE001 - any failure is the answer here
            return None, f"{name} {attempt}: {type(error).__name__}: {error}"
        print(f"{name:7} {attempt}: {time.perf_counter() - start:.2f} s")
        if first is None:
            first = got
        elif got != first:
            return None, f"{name} answered differently the second time"
    return first, None


deno, deno_failed = solve("deno", DenoJCP, f"{sys.argv[1]}/deno")
ours, ours_failed = solve("lumtub", lumtub.LumtubJCP, f"{sys.argv[1]}/lumtub")

if deno_failed:
    print(f"::warning::Deno, the reference, failed on player {player_id}: {deno_failed}")
    print(f"Lumtub: {ours_failed or 'answered'}")
    sys.exit(3)
if ours_failed:
    sys.exit(ours_failed)

for kind in ("n", "sig"):
    for challenge, expected in deno[kind].items():
        actual = ours[kind].get(challenge)
        print(f"{kind:3} {challenge[:16]}… deno {expected[:16]}… lumtub {str(actual)[:16]}…")
if deno != ours:
    sys.exit("Lumtub's answers differ from Deno's")
print("Lumtub's provider gives Deno's answers.")
