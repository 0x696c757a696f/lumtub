"""Writes one table of language, script and region names per interface
language from CLDR's localenames (the cldr-localenames-full npm package),
for src/language_names.rs.

    npm pack cldr-localenames-full@49.0.0 && tar xzf cldr-localenames-full-49.0.0.tgz
    python3 make.py package/main

Each <tag>.tsv starts with the locale's display pattern and separator
(`@pattern`, `@separator`); then one `code<TAB>name` per line: languages in
lower case (`fr`, `es-419`), scripts in title case (`Latn`) and regions in
upper case or digits (`CA`, `419`). LICENSE is CLDR's licence.
"""

import json
import pathlib
import sys

HERE = pathlib.Path(__file__).resolve().parent
L10N = HERE.parent.parent.parent / "assets" / "l10n"

# Interface tags whose CLDR locale is named another way.
CLDR_LOCALE = {"zh-Hans": "zh", "zh-HK": "zh-Hant-HK"}


def names(main, locale, kind):
    data = json.loads((main / locale / f"{kind}.json").read_text("utf-8"))
    table = data["main"][locale]["localeDisplayNames"][kind]
    return {k: v for k, v in table.items() if "-alt-" not in k}


def write(main, tag):
    locale = CLDR_LOCALE.get(tag, tag)
    if not (main / locale).is_dir():
        return False
    shown = json.loads((main / locale / "localeDisplayNames.json").read_text("utf-8"))
    patterns = shown["main"][locale]["localeDisplayNames"]["localeDisplayPattern"]
    lines = [f"@pattern\t{patterns['localePattern']}", f"@separator\t{patterns['localeSeparator']}"]
    for code, name in sorted(names(main, locale, "languages").items()):
        lines.append(f"{code.lower()}\t{name}")
    for code, name in sorted(names(main, locale, "scripts").items()):
        lines.append(f"{code}\t{name}")
    for code, name in sorted(names(main, locale, "territories").items()):
        lines.append(f"{code}\t{name}")
    for line in lines:
        assert line.count("\t") == 1 and "\n" not in line, line
    (HERE / f"{tag}.tsv").write_text("\n".join(lines) + "\n", "utf-8")
    return True


def main():
    cldr = pathlib.Path(sys.argv[1])
    tags = ["en", *sorted(p.stem for p in L10N.glob("*.json"))]
    for old in HERE.glob("*.tsv"):
        old.unlink()
    missing = [tag for tag in tags if not write(cldr, tag)]
    print("no CLDR names for:", " ".join(missing) or "none")


if __name__ == "__main__":
    main()
