"""Writes ext/lumtub-native/src/explore_topics.json from lib/explore_topics.dart,
lib/faith_topics.dart and lib/academic_topics.dart: every section of the
Explore page with its zones and their sub-categories (labels, search words,
which interfaces show them, the faith tradition they keep to), as the
Flutter app has them; and crates/lumtub-discover/src/search_pivots.json from
lib/explore_pivots.dart: the zones' Chinese keywords in English.
Run from nsh-shell/: python3 -I tools/explore.py"""

import json
import re
import sys
from pathlib import Path

here = Path(__file__).resolve().parent.parent
source = "\n".join(
    (here.parent / "lib" / name).read_text(encoding="utf-8")
    for name in ("explore_topics.dart", "faith_topics.dart", "academic_topics.dart")
)

TOKEN = re.compile(r"""\s*(?:(?P<string>'(?:[^'\\]|\\.)*'|"(?:[^"\\]|\\.)*")|(?P<word>[A-Za-z_][\w.]*)|(?P<mark>[()\[\],:]))""")


def tokens(text):
    at = 0
    out = []
    while at < len(text):
        match = TOKEN.match(text, at)
        if not match:
            if text[at:].strip() == "":
                break
            sys.exit(f"cannot read explore_topics.dart near: {text[at:at + 40]!r}")
        at = match.end()
        if match["string"]:
            out.append(("s", match["string"][1:-1].replace("\\'", "'").replace('\\"', '"')))
        elif match["word"]:
            out.append(("w", match["word"]))
        else:
            out.append(("m", match["mark"]))
    return out


def parse_list(ts, i):
    assert ts[i] == ("m", "["), ts[i]
    i += 1
    items = []
    while ts[i] != ("m", "]"):
        item, i = parse_entry(ts, i)
        items.append(item)
        if ts[i] == ("m", ","):
            i += 1
    return items, i + 1


def parse_entry(ts, i):
    if ts[i] == ("w", "const"):
        i += 1
    kind = ts[i][1]
    assert kind in ("ExploreTopic", "ExploreSub"), ts[i]
    i += 1
    assert ts[i] == ("m", "(")
    i += 1
    args, named = [], {}
    while ts[i] != ("m", ")"):
        if ts[i][0] == "w" and ts[i + 1] == ("m", ":"):
            name = ts[i][1]
            i += 2
            if ts[i] == ("m", "["):
                value, i = parse_list(ts, i)
            else:
                value = ts[i][1]
                i += 1
            named[name] = value
        else:
            args.append(ts[i][1])
            i += 1
        if ts[i] == ("m", ","):
            i += 1
    i += 1
    if kind == "ExploreTopic":
        icon = args[1].removeprefix("AppIcons.")
        # The Flutter app's "<name>Fill" is the same glyph drawn filled.
        entry = {"label": args[0], "icon": icon.removesuffix("Fill"), "query": args[2]}
        if icon.endswith("Fill"):
            entry["fill"] = True
    else:
        entry = {"label": args[0], "query": args[1]}
    audience = named.get("audience", "SubAudience.all").removeprefix("SubAudience.")
    if audience != "all":
        entry["audience"] = audience
    if named.get("opens"):
        entry["opens"] = named["opens"].removeprefix("ExploreSection.")
    if named.get("mix") == "true":
        entry["mix"] = True
    if named.get("tradition"):
        entry["tradition"] = named["tradition"].removeprefix("FaithTradition.")
    if named.get("opensLearning") == "true":
        entry["opensLearning"] = True
    if named.get("subs"):
        entry["subs"] = named["subs"]
    return entry, i


def zones(name):
    start = source.index(f"final {name} = <ExploreTopic>[")
    text = source[source.index("[", start):]
    # Line comments are not part of the data.
    text = re.sub(r"//[^\n]*", "", text)
    items, _ = parse_list(tokens(text[: text.index("\n];") + 2]), 0)
    return items


SECTIONS = {
    "popular": "popularTopics",
    "live": "liveTopics",
    "faith": "faithTraditionTopics",
    "faithStudy": "faithStudyTopics",
    "faithArts": "faithArtsTopics",
    "faithLive": "faithLiveTopics",
    "humanities": "humanitiesTopics",
    "socialSciences": "socialScienceTopics",
    "naturalSciences": "naturalScienceTopics",
    "engineering": "engineeringTopics",
    "medicine": "medicineTopics",
    "frontier": "frontierTopics",
    "academicLive": "academicLiveTopics",
}
read = {section: zones(name) for section, name in SECTIONS.items()}
if len(read["popular"]) < 15 or len(read["live"]) < 10 or any(not z for z in read.values()):
    sys.exit("too few zones read: " + ", ".join(f"{k} {len(v)}" for k, v in read.items()))
out = here / "ext/lumtub-native/src/explore_topics.json"
out.write_text(json.dumps(read, ensure_ascii=False, separators=(",", ":")) + "\n", encoding="utf-8")
print(", ".join(f"{k} {len(v)}" for k, v in read.items()))

PIVOT = re.compile(r"""^\s*'((?:[^'\\]|\\.)*)'\s*:\s*'((?:[^'\\]|\\.)*)'\s*,\s*$""", re.M)
pivots_source = (here.parent / "lib" / "explore_pivots.dart").read_text(encoding="utf-8")
pivots_body = pivots_source[pivots_source.index("{") + 1 : pivots_source.rindex("}")]
pivots = dict(PIVOT.findall(pivots_body))
written = [line for line in pivots_body.splitlines() if line.strip() and not line.strip().startswith("//")]
if len(pivots) != len(written) or len(pivots) < 600:
    sys.exit(f"cannot read explore_pivots.dart: {len(pivots)} keywords of {len(written)} lines")
pivots_out = here.parent / "crates/lumtub-discover/src/search_pivots.json"
pivots_out.write_text(
    json.dumps(pivots, ensure_ascii=False, sort_keys=True, separators=(",", ":")) + "\n", encoding="utf-8"
)
print(f"pivots {len(pivots)}")
