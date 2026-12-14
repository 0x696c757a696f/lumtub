"""Writes one table of language, script and region names per interface
language from CLDR's localenames (the cldr-localenames-full npm package),
for src/language_names.rs.

    npm pack cldr-localenames-full@49.0.0 && tar xzf cldr-localenames-full-49.0.0.tgz
    python3 make.py package/main

Each <tag>.tsv starts with the locale's display pattern and separator
(`@pattern`, `@separator`); then one `code<TAB>name` per line: languages in
lower case (`fr`, `es-419`), scripts in title case (`Latn`) and regions in
upper case or digits (`CA`, `419`). LICENSE is CLDR's licence.

extra/<tag>.tsv holds Lumtub's own names (same format) for what CLDR lacks:
every language Google Translate and YouTube translate into, in every
interface language, and whole tables for Latin and Sundanese. They fill
only codes CLDR has no name for.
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


def extra(tag):
    path = HERE / "extra" / f"{tag}.tsv"
    if not path.exists():
        return {}
    return dict(line.split("\t", 1) for line in path.read_text("utf-8").splitlines() if line)


def write(main, tag):
    locale = CLDR_LOCALE.get(tag, tag)
    known = {}
    patterns = {"localePattern": "{0} ({1})", "localeSeparator": "{0}, {1}"}
    if (main / locale).is_dir():
        shown = json.loads((main / locale / "localeDisplayNames.json").read_text("utf-8"))
        patterns = shown["main"][locale]["localeDisplayNames"]["localeDisplayPattern"]
        for kind in ("languages", "scripts", "territories"):
            for code, name in names(main, locale, kind).items():
                known[code.lower() if kind == "languages" else code] = name
    own = extra(tag)
    if not known and not own:
        return False
    for code, name in own.items():
        known.setdefault(code, name)
    lines = [f"@pattern\t{patterns['localePattern']}", f"@separator\t{patterns['localeSeparator']}"]
    lines += [f"{code}\t{name}" for code, name in sorted(known.items())]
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
