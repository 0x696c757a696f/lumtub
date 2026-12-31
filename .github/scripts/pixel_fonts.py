"""Cuts the Fusion Pixel faces down to what each language writes.

    python3 pixel_fonts.py <folder of the release's 12px proportional TTFs> packs/files

Its release is one archive of 50 MB with 7 MB a face; a data pack holds one
face of the characters its language's standard names. Needs fontTools 4.69.
"""

import pathlib
import sys

from fontTools import subset

HAN = range(0x4E00, 0xA000)
# Punctuation, kana and full-width forms, which every language's text holds.
COMMON = {
    *range(0x2010, 0x2028),
    *range(0x3000, 0x3100),
    *range(0xFF00, 0xFFF0),
    *map(ord, "·×←↑→↓★☆♪"),
}


def written_in(codec: str) -> set[int]:
    """The Han characters the standard behind [codec] has."""
    return {c for c in HAN if chr(c).encode(codec, "ignore")}


def main(source: pathlib.Path, out: pathlib.Path) -> None:
    faces = {
        "zh_hans": ("ZhHans", written_in("gb2312")),
        "zh_hant": ("ZhHant", written_in("big5")),
        "ja": ("Ja", written_in("shift_jis")),
        "ko": ("Ko", {*range(0xAC00, 0xD7A4), *range(0x3130, 0x3190)}),
    }
    options = subset.Options(
        hinting=False,
        layout_features=[],
        name_IDs=["*"],
        notdef_outline=True,
        recalc_timestamp=False,
    )
    options.drop_tables += ["GPOS", "GSUB", "vhea", "vmtx"]
    for face, (name, characters) in faces.items():
        path = source / f"fusion-pixel-12px-proportional-{face}.ttf"
        font = subset.load_font(path, options)
        cutter = subset.Subsetter(options)
        cutter.populate(unicodes=characters | COMMON)
        cutter.subset(font)
        subset.save_font(font, out / f"FusionPixel12-{name}.ttf", options)


if __name__ == "__main__":
    main(pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2]))
