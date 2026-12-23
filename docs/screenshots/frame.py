#!/usr/bin/env python3
"""Puts the README pictures on a stage.

The pictures that the "README pictures" job of the build pushes to the
`readme-shots` branch are bare windows. This script gives each one rounded
corners, a hairline and a soft shadow, and sets it on a stage in the colours
of the default skin, so that the README shows the app the way a new user
first sees it.

  git fetch origin readme-shots
  git worktree add /tmp/shots FETCH_HEAD
  python3 docs/screenshots/frame.py /tmp/shots/linux

The framed pictures are written to docs/screenshots/framed, and the bare
ones that the website shows on its own stage to docs/screenshots/app. The
pictures of subtitles and live chat in docs/screenshots/app are taken by
hand and only framed here.
"""

import argparse
import pathlib
import sys

from PIL import Image, ImageChops, ImageDraw, ImageFilter

HERE = pathlib.Path(__file__).resolve().parent

# The stage: the mint of the default skin's main button, from pale to full.
STAGE_FROM = (223, 246, 236)
STAGE_TO = (142, 232, 203)
# The ink of the default skin, for the shadow and the hairline.
INK = (11, 19, 17)

SIDE = 72
TOP = 64
BOTTOM = 88
RADIUS = 14
SHADOW_DROP = 28
SHADOW_BLUR = 36
SHADOW_ALPHA = 82
CONTACT_DROP = 3
CONTACT_BLUR = 5
CONTACT_ALPHA = 46
HAIRLINE_ALPHA = 46

# The oversampling of the corners, so that they come out smooth.
SMOOTH = 4

# Framed picture -> the pictures of the showcase it may be made from, the
# first that exists in the language. Every one is made in each of LANGUAGES.
FRAMED = {
    "home": ("home-light", "home-reasons"),
    "watch": ("watch-dark", "watch-light"),
    "reasons": ("home-reasons",),
    "explore": ("explore-light",),
    "search": ("search-light",),
    "channel": ("channel-light",),
    "dark": ("home-dark",),
}

# Framed picture -> the picture of docs/screenshots/app it is made from.
# YouTube's bot check refuses the build's computers, so the showcase plays
# open films from files: a live chat and a film with large subtitles are
# taken by hand.
BY_HAND = {
    "subtitles": "subtitles",
    "danmaku": "danmaku",
}

# Picture of the website -> the pictures of the showcase it may be made from.
WEBSITE = {
    "hero": ("home-light", "home-reasons"),
    "home": ("home-reasons",),
    "playing": ("watch-light",),
    "watch": ("watch-dark", "watch-light"),
}

# Language of the README -> the ending of the showcase's file names.
LANGUAGES = {"en": "", "zh": "-zh-Hans"}


def stage(width: int, height: int) -> Image.Image:
    """A stage of the given size: the mint, pale at the top left."""
    # Drawn small and stretched: a gradient has no detail to lose.
    small = Image.new("RGB", (2, 2))
    middle = tuple((a + b) // 2 for a, b in zip(STAGE_FROM, STAGE_TO, strict=True))
    small.putdata([STAGE_FROM, middle, middle, STAGE_TO])
    return small.resize((width, height), Image.Resampling.BILINEAR)


def window_mask(width: int, height: int) -> Image.Image:
    """The shape of the window: a rectangle with rounded corners."""
    big = Image.new("L", (width * SMOOTH, height * SMOOTH), 0)
    ImageDraw.Draw(big).rounded_rectangle(
        (0, 0, width * SMOOTH - 1, height * SMOOTH - 1), RADIUS * SMOOTH, fill=255
    )
    return big.resize((width, height), Image.Resampling.LANCZOS)


def shadow(size: tuple[int, int], mask: Image.Image, drop: int, blur: int, alpha: int):
    """The window's shadow as a layer of the stage's size."""
    layer = Image.new("L", size, 0)
    layer.paste(mask.point(lambda value: value * alpha // 255), (SIDE, TOP + drop))
    return layer.filter(ImageFilter.GaussianBlur(blur))


def frame(shot: Image.Image) -> Image.Image:
    """The picture on its stage."""
    shot = shot.convert("RGB")
    width, height = shot.size
    size = (width + 2 * SIDE, height + TOP + BOTTOM)
    mask = window_mask(width, height)

    shade = ImageChops.lighter(
        shadow(size, mask, SHADOW_DROP, SHADOW_BLUR, SHADOW_ALPHA),
        shadow(size, mask, CONTACT_DROP, CONTACT_BLUR, CONTACT_ALPHA),
    )
    result = Image.composite(Image.new("RGB", size, INK), stage(*size), shade)

    # The hairline: a window one pixel larger, under the picture.
    rim = Image.new("L", size, 0)
    rim.paste(window_mask(width + 2, height + 2), (SIDE - 1, TOP - 1))
    rim = rim.point(lambda value: value * HAIRLINE_ALPHA // 255)
    result = Image.composite(Image.new("RGB", size, INK), result, rim)

    result.paste(shot, (SIDE, TOP), mask)
    return result


def source(shots: pathlib.Path, names: tuple[str, ...], ending: str) -> pathlib.Path | None:
    """The first of the showcase's pictures in a language, or else in English."""
    for last in dict.fromkeys((ending, "")):
        for name in names:
            candidate = shots / f"{name}{last}.png"
            if candidate.is_file():
                return candidate
    return None


def by_hand(out: pathlib.Path, name: str, language: str) -> pathlib.Path | None:
    """A picture taken by hand in a language, or else in English."""
    for folder in dict.fromkeys((out / language / "app", out / "app")):
        candidate = folder / f"{name}.jpg"
        if candidate.is_file():
            return candidate
    return None


def save_framed(path: pathlib.Path, target: pathlib.Path) -> None:
    """Writes the picture at `path`, on its stage, to `target`."""
    target.parent.mkdir(parents=True, exist_ok=True)
    with Image.open(path) as picture:
        frame(picture).save(target, "WEBP", quality=88, method=6)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("shots", type=pathlib.Path, help="the folder of the showcase's pictures")
    parser.add_argument("--out", type=pathlib.Path, default=HERE, help="docs/screenshots")
    args = parser.parse_args()

    missing = []
    for language, ending in LANGUAGES.items():
        for name, shots in FRAMED.items():
            path = source(args.shots, shots, ending)
            if path is None:
                missing.append(shots[0])
                continue
            save_framed(path, args.out / "framed" / f"{name}-{language}.webp")
        for name, shot in BY_HAND.items():
            path = by_hand(args.out, shot, language)
            if path is None:
                missing.append(f"app/{shot}")
                continue
            save_framed(path, args.out / "framed" / f"{name}-{language}.webp")
        folder = args.out / "app" if language == "en" else args.out / language / "app"
        for name, shots in WEBSITE.items():
            path = source(args.shots, shots, ending)
            if path is None:
                missing.append(shots[0])
                continue
            folder.mkdir(parents=True, exist_ok=True)
            with Image.open(path) as picture:
                picture.convert("RGB").save(
                    folder / f"{name}.jpg", "JPEG", quality=88, optimize=True, progressive=True
                )
    for shot in sorted(set(missing)):
        print(f"no picture named {shot}", file=sys.stderr)
    return 1 if missing else 0


if __name__ == "__main__":
    sys.exit(main())
