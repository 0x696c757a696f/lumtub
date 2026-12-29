"""Writes the Flutter app's fonts into fonts/ as WOFF2, about a third of
their TrueType size. Run again when a font in assets/fonts, its phosphor
folder or skins/fonts changes; needs fontTools and brotli."""

import pathlib

from fontTools.ttLib import TTFont

HERE = pathlib.Path(__file__).resolve().parent.parent
ROOT = HERE.parent
SOURCES = [ROOT / "assets/fonts", ROOT / "assets/fonts/phosphor", ROOT / "skins/fonts"]
# The system's own face draws Chinese, which saves 10 MiB.
LEFT_OUT = {"NotoSansSC-Regular.ttf"}


def main() -> None:
    out = HERE / "fonts"
    out.mkdir(exist_ok=True)
    for old in out.glob("*.woff2"):
        old.unlink()
    for folder in SOURCES:
        for source in sorted(folder.glob("*.ttf")):
            if source.name in LEFT_OUT:
                continue
            font = TTFont(source)
            font.flavor = "woff2"
            font.save(out / f"{source.stem}.woff2")


if __name__ == "__main__":
    main()
