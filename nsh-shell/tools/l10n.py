"""Writes src/app/l10n-files.ts: the asset URL of each translation in
assets/l10n (copied into l10n/ by fetch-nsh.sh), by language tag.

Run from nsh-shell/: python3 tools/l10n.py
"""

import pathlib
import re

HERE = pathlib.Path(__file__).resolve().parent.parent
SOURCE = HERE.parent / "assets" / "l10n"
OUT = HERE / "src" / "app" / "l10n-files.ts"

tags = sorted(p.stem for p in SOURCE.glob("*.json") if re.fullmatch(r"[A-Za-z]{2,3}(-[A-Za-z0-9]{2,8})*", p.stem))
lines = [
    "// Written by tools/l10n.py from assets/l10n: do not edit.",
    "// The translation of each interface language, by tag, as asset URLs.",
    "",
]
for i, tag in enumerate(tags):
    lines.append(f'import t{i} from "../../l10n/{tag}.json?url";')
lines += ["", "export const translationFiles: Record<string, string> = {"]
for i, tag in enumerate(tags):
    lines.append(f'  "{tag}": t{i},')
lines += ["};", ""]
OUT.write_text("\n".join(lines), encoding="utf-8")
print(f"{len(tags)} languages")
