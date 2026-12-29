"""Packs assets/l10n into l10n/ and writes src/app/l10n-files.ts.

The English strings, the keys every translation shares, go once into
l10n/keys.json.gz (a JSON array); each language's l10n/<tag>.json.gz holds
its strings in the same order (empty where it has none). Shipping the keys
once and gzipping takes the 82 translations from 36 MiB to about 6.
l10n-files.ts names each file's asset URL by language tag.

Run from nsh-shell/ (fetch-nsh.sh does): python3 -I tools/l10n.py
"""

import gzip
import json
import pathlib
import re
import shutil

HERE = pathlib.Path(__file__).resolve().parent.parent
SOURCE = HERE.parent / "assets" / "l10n"
PACKED = HERE / "l10n"
OUT = HERE / "src" / "app" / "l10n-files.ts"


def write(path, value):
    data = json.dumps(value, ensure_ascii=False, separators=(",", ":")).encode("utf-8")
    # mtime 0: the same translations always pack to the same bytes.
    path.write_bytes(gzip.compress(data, compresslevel=9, mtime=0))


tags = sorted(
    p.stem
    for p in SOURCE.glob("*.json")
    if re.fullmatch(r"[A-Za-z]{2,3}(-[A-Za-z0-9]{2,8})*", p.stem)
)
translations = {
    tag: json.loads((SOURCE / f"{tag}.json").read_text(encoding="utf-8")) for tag in tags
}
keys = sorted({key for strings in translations.values() for key in strings})
shutil.rmtree(PACKED, ignore_errors=True)
PACKED.mkdir()
write(PACKED / "keys.json.gz", keys)
for tag, strings in translations.items():
    write(
        PACKED / f"{tag}.json.gz",
        [s if isinstance(s := strings.get(key), str) else "" for key in keys],
    )

lines = [
    "// Written by tools/l10n.py from assets/l10n: do not edit.",
    "// The English keys and each interface language's strings in their order,",
    "// by tag, as asset URLs of gzipped JSON arrays.",
    "",
    'import keys from "../../l10n/keys.json.gz?url";',
]
for i, tag in enumerate(tags):
    lines.append(f'import t{i} from "../../l10n/{tag}.json.gz?url";')
lines += [
    "",
    "export const keysFile: string = keys;",
    "",
    "export const translationFiles: Record<string, string> = {",
]
for i, tag in enumerate(tags):
    lines.append(f'  "{tag}": t{i},')
lines += ["};", ""]
OUT.write_text("\n".join(lines), encoding="utf-8")
print(f"{len(tags)} languages, {len(keys)} strings")
