"""Today's YouTube player file, in the variant yt-dlp itself asks for; read
without signing in, so it works where YouTube asks CI to sign in."""

import re
import urllib.request

from yt_dlp.extractor.youtube import YoutubeIE


def player_url():
    """The player's id, the variant asked for and the player's URL."""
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
    return player_id, variant, f"https://www.youtube.com/s/player/{player_id}/{path}"
