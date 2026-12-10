"""Finds what yt-dlp's challenge solver and today's YouTube player use that
the core's QuickJS lacks, and writes core-js polyfills for exactly that into
native/lumtub_core/src/js_polyfills.js (see quickjs-gaps.yml).

1. The script the phones run is built as yt-dlp builds it (the solver's
   library and core scripts around the player, through Lumtub's provider),
   and run in Node once to get the preprocessed player the phones keep.
2. .github/quickjs/gaps.mjs reads both programs with the solver's own parser
   and lists the free names they read, through real scopes (a name only
   tested with typeof does not count), the properties read from them, and
   every property name used anywhere.
3. The same probe runs in Node and in the core's QuickJS. What Node has
   and QuickJS lacks (globals, statics like `Object.groupBy`, built-in
   methods whose names the code uses) is a gap only if the solver,
   answering real challenges in Node, reads it (gaps.mjs trace) and gives
   other answers or fails once it is taken away (gaps.mjs without): the
   player holds much it never runs or only tests for.
4. Gaps already filled are kept; new ones go to polyfill.mjs, which builds
   them from the pinned core-js. A gap core-js has nothing for fails the run.

Writes $GITHUB_OUTPUT changed=true when the polyfill file changed and
$GITHUB_STEP_SUMMARY a report. With --verify, only checks that QuickJS
(a core built with the file) lacks nothing the solver reads.

    python quickjs_gaps.py <work folder> <lumtub_jsc.py> [--verify]
"""

import ctypes
import importlib.util
import json
import os
import random
import re
import string
import subprocess
import sys
import urllib.request

from yt_dlp import YoutubeDL
from yt_dlp.extractor.youtube.jsc.provider import (
    JsChallengeRequest,
    JsChallengeType,
    NChallengeInput,
    SigChallengeInput,
)

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from youtube_player import player_url

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), "..", ".."))
TOOLS = os.path.join(ROOT, ".github", "quickjs")
POLYFILLS = os.path.join(ROOT, "native", "lumtub_core", "src", "js_polyfills.js")

work, plugin = sys.argv[1], sys.argv[2]
verify = "--verify" in sys.argv[3:]
os.makedirs(work, exist_ok=True)


def node(*args):
    result = subprocess.run(
        ["node", os.path.join(TOOLS, args[0]), *args[1:]],
        capture_output=True,
        text=True,
        check=False,
    )
    # polyfill.mjs exits 1 when core-js has nothing for a gap; anything else
    # that fails is a broken run.
    allowed = (0, 1) if args[0] == "polyfill.mjs" else (0,)
    if result.returncode not in allowed:
        sys.exit(f"{args[0]} {args[1]} failed: {result.stderr.strip()[-2000:]}")
    return result


def write(name, text):
    path = os.path.join(work, name)
    with open(path, "w", encoding="utf-8") as f:
        f.write(text)
    return path


def quickjs(source):
    """What the core's QuickJS, polyfills and prelude included, printed."""
    core = ctypes.CDLL(os.environ["LUMTUB_CORE"])
    core.lumtub_js_run.argtypes = [ctypes.c_char_p, ctypes.c_size_t]
    core.lumtub_js_run.restype = ctypes.c_void_p
    core.lumtub_string_free.argtypes = [ctypes.c_void_p]
    data = source.encode()
    pointer = core.lumtub_js_run(data, len(data))
    try:
        answer = json.loads(ctypes.string_at(pointer).decode())
    finally:
        core.lumtub_string_free(pointer)
    if answer.get("error"):
        sys.exit(f"QuickJS could not run the probe: {answer['error']}")
    return answer["out"]


def last_json(text):
    return json.loads([line for line in text.splitlines() if line.startswith("{")][-1])


# 1. The scripts, as the phones run them.
spec = importlib.util.spec_from_file_location("lumtub_jsc", plugin)
lumtub = importlib.util.module_from_spec(spec)
spec.loader.exec_module(lumtub)
ydl = YoutubeDL({"cachedir": os.path.join(work, "cache"), "quiet": True})


class Log:
    def __getattr__(self, name):
        return lambda *args, **kwargs: None


provider = lumtub.LumtubJCP(ydl.get_info_extractor("Youtube"), Log(), {})
player_id, variant, url = player_url()
with urllib.request.urlopen(
    urllib.request.Request(url, headers={"User-Agent": "Mozilla/5.0"}), timeout=60
) as reply:
    player = reply.read().decode()
rng = random.Random(7)
alphabet = string.ascii_letters + string.digits + "-_"
requests = [
    JsChallengeRequest(
        kind,
        cls(url, ["".join(rng.choice(alphabet) for _ in range(n)) for _ in range(2)]),
        "gaps",
    )
    for kind, cls, n in (
        (JsChallengeType.N, NChallengeInput, 16),
        (JsChallengeType.SIG, SigChallengeInput, 108),
    )
]
solver = write("solver.js", provider._construct_stdin(player, False, requests))
lib = write("lib.js", provider._lib_script.code)
print(f"Player {player_id} ({variant}), solver scripts {provider._core_script.version}")

first = node("gaps.mjs", "trace", write("none.json", "{}"), solver)
answer = json.loads(first.stdout)["answer"]
preprocessed = write("preprocessed.js", answer["preprocessed_player"])

# 2. What the code uses.
uses = node("gaps.mjs", "uses", lib, f"solver={solver}", f"player={preprocessed}")
uses_file = write("uses.json", uses.stdout)
used = json.loads(uses.stdout)
probe = node("gaps.mjs", "probe", uses_file).stdout

# 3. What Node has and QuickJS lacks of it.
reference = last_json(
    subprocess.run(
        ["node", write("probe.js", probe)], capture_output=True, text=True, check=True
    ).stdout
)
ours = last_json(quickjs(probe))
# Read anywhere in the code is not used: the player keeps much it never runs
# while answering (fetch, URL, timers). Every candidate is a gap only once
# the solver, answering real challenges in Node, is seen reading it.
read_globals = sorted(
    n
    for n, info in used["globals"].items()
    if not info["guarded"] and reference["globals"].get(n) and not ours["globals"].get(n)
)
read_statics = sorted(
    s
    for s, there in reference["statics"].items()
    if there and s.split(".")[0] not in read_globals and ours["statics"].get(s) is False
)
candidates = {
    owner: sorted(set(names) - set(ours["prototypes"].get(owner, [])))
    for owner, names in reference["prototypes"].items()
    if owner in ours["prototypes"]
}
candidates = {owner: names for owner, names in candidates.items() if names}
if read_globals:
    candidates["globalThis"] = read_globals
for item in read_statics:
    owner, name = item.split(".", 1)
    candidates.setdefault(owner, []).append(name)
read = []
if candidates:
    traced = node("gaps.mjs", "trace", write("candidates.json", json.dumps(candidates)), solver)
    read = json.loads(traced.stdout)["called"]


def owner_and_name(item):
    if ".prototype." in item:
        o, n = item.split(".prototype.", 1)
        return f"{o}.prototype", n
    return ("globalThis", item) if "." not in item else tuple(item.split(".", 1))


def answers_without(items):
    """The solver's answers in Node with [items] taken away, or its error."""
    remove = {}
    for item in items:
        o, n = owner_and_name(item)
        remove.setdefault(o, []).append(n)
    out = node("gaps.mjs", "without", write("without.json", json.dumps(remove)), solver)
    return json.loads(out.stdout)


# What is read is needed only if the answers change without it: first all
# together, then each alone; when only the whole set matters, all of it.
baseline = answers_without([])
if "error" in baseline:
    sys.exit(f"The solver failed in Node: {baseline['error']}")
needed = []
if read and answers_without(read) != baseline:
    needed = [item for item in read if answers_without([item]) != baseline] or read
idle = sorted(
    {n if o == "globalThis" else f"{o}.{n}" for o, names in candidates.items() for n in names}
    - set(needed)
)
globals_ = [c for c in needed if "." not in c]
statics = [c for c in needed if "." in c and ".prototype." not in c]
methods = [c for c in needed if ".prototype." in c]

report = [f"## QuickJS gaps on player {player_id}", ""]
for title, items in (
    ("Globals QuickJS lacks that the answers depend on", globals_),
    ("Static members QuickJS lacks that the answers depend on", statics),
    ("Built-in methods QuickJS lacks that the answers depend on", methods),
    ("QuickJS lacks these too, but the answers come out the same without them", idle),
):
    report.append(f"- {title}: {', '.join(f'`{i}`' for i in items) or 'none'}")
gaps = {"globals": globals_, "statics": statics, "prototypes": methods}
found = needed


def finish(lines):
    print("\n".join(lines))
    if os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as f:
            f.write("\n".join(lines) + "\n")


if verify:
    finish(report)
    sys.exit(f"QuickJS still lacks {', '.join(found)}" if found else 0)

# 4. Polyfills: the ones already there and the new ones.
with open(POLYFILLS, encoding="utf-8") as f:
    before = f.read()
for feature in re.findall(r"^// (\S+): core-js/actual/", before, re.M):
    kind = "prototypes" if ".prototype." in feature else "statics" if "." in feature else "globals"
    if feature not in gaps[kind]:
        gaps[kind].append(feature)
if not found:
    finish([*report, "", "Nothing new to fill in."])
    sys.exit(0)
built = node("polyfill.mjs", write("gaps.json", json.dumps(gaps)), POLYFILLS)
result = json.loads(built.stdout)
with open(POLYFILLS, encoding="utf-8") as f:
    changed = f.read() != before
report += ["", "core-js entries used:", *(f"- `{f}`" for f in result["features"])]
if result["unknown"]:
    missing = ", ".join(result["unknown"])
    finish([*report, "", f"core-js has nothing for {missing}: the core needs its own."])
    sys.exit(1)
finish(report)
if changed and os.environ.get("GITHUB_OUTPUT"):
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as f:
        f.write("changed=true\n")
with open(os.path.join(work, "commit.txt"), "w", encoding="utf-8") as f:
    f.write(f"QuickJS: polyfill {', '.join(found)} for the challenge solver\n")
