"""Finds what yt-dlp's challenge solver and today's YouTube player use that
the core's QuickJS lacks, and writes core-js polyfills for exactly that into
crates/lumtub-extractor/src/js_polyfills.js (see quickjs-gaps.yml).

1. The script the phones run is built as yt-dlp builds it (the solver's
   library and core scripts around the player, through Lumtub's provider),
   and run in Node once to get the preprocessed player the phones keep.
2. .github/quickjs/gaps.mjs reads both programs with the solver's own parser
   and lists the free names they read, through real scopes (a name only
   tested with typeof does not count), the properties read from them, and
   every property name used anywhere.
3. The same probe runs in Node and in the core's QuickJS. What Node has
   and QuickJS lacks (globals, statics like `Object.groupBy`, built-in
   methods whose names the code uses) stays a candidate only if the
   solver, answering real challenges in Node, reads it (gaps.mjs trace):
   the player holds much it never runs.
4. QuickJS decides: when the core answers as Node does, nothing is
   missing. Otherwise all candidates are filled in from the pinned core-js
   (polyfill.mjs), QuickJS must then answer right, and each fill it
   answers right without is dropped again. What is left is added to the
   fills already there; when filling in everything does not help, the run
   fails.

Writes $GITHUB_OUTPUT changed=true when the polyfill file changed and
$GITHUB_STEP_SUMMARY a report. With --verify, only checks that QuickJS
(a core built with the file) answers as Node does.

With --pretend-missing=NAME,... the names are taken out of QuickJS first,
and the polyfills go to <work folder>/polyfills.js instead: they must be
found, filled, and make QuickJS give Node's answers again (the self-test
that proves the run would catch the structuredClone break of 2026-12-06).

    python quickjs_gaps.py <work folder> <lumtub_jsc.py> [--verify | --pretend-missing=NAMES]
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
POLYFILLS = os.path.join(ROOT, "crates", "lumtub-extractor", "src", "js_polyfills.js")
if any(a.startswith("--pretend-missing=") for a in sys.argv[3:]):
    POLYFILLS = os.path.join(sys.argv[1], "polyfills.js")
    os.makedirs(sys.argv[1], exist_ok=True)
    with open(POLYFILLS, "w", encoding="utf-8") as f:
        f.write("// Self-test.\n")

work, plugin = sys.argv[1], sys.argv[2]
verify = "--verify" in sys.argv[3:]
pretend = next(
    (a.split("=", 1)[1].split(",") for a in sys.argv[3:] if a.startswith("--pretend-missing=")),
    [],
)
TAKE_AWAY = "".join(f"delete globalThis.{name};\n" for name in pretend)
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


def quickjs(source, fail=True):
    """What the core's QuickJS, polyfills and prelude included, printed; with
    fail=False, ("", error) instead of stopping when the script throws."""
    core = ctypes.CDLL(os.environ["LUMTUB_CORE"])
    core.lumtub_js_run.argtypes = [ctypes.c_char_p, ctypes.c_size_t]
    core.lumtub_js_run.restype = ctypes.c_void_p
    core.lumtub_string_free.argtypes = [ctypes.c_void_p]
    data = (TAKE_AWAY + source).encode()
    pointer = core.lumtub_js_run(data, len(data))
    try:
        answer = json.loads(ctypes.string_at(pointer).decode())
    finally:
        core.lumtub_string_free(pointer)
    if answer.get("error"):
        if fail:
            sys.exit(f"QuickJS could not run the probe: {answer['error']}")
        return "", answer["error"]
    return (answer["out"], None) if not fail else answer["out"]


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
first_answer = json.loads(first.stdout)["answer"]
preprocessed = write("preprocessed.js", first_answer["preprocessed_player"])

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
# while answering (fetch, URL, timers). A candidate counts only once the
# solver, answering real challenges in Node, is seen reading it.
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


baseline = first_answer["responses"]
with open(solver, encoding="utf-8") as f:
    solver_code = f.read()


def answers_in_quickjs(polyfills=""):
    """The responses QuickJS gives with [polyfills] run first, or its error."""
    out, error = quickjs(f"{polyfills}\n{solver_code}", fail=False)
    if error:
        return {"error": error[:300]}
    try:
        return {"responses": last_json(out).get("responses")}
    except (IndexError, ValueError):
        return {"error": out[:300] or "no answer"}


def polyfills_for(items, name):
    """core-js polyfills for [items], and the items core-js has nothing for."""
    gaps = {"globals": [], "statics": [], "prototypes": []}
    for item in items:
        kind = "prototypes" if ".prototype." in item else "statics" if "." in item else "globals"
        gaps[kind].append(item)
    path = os.path.join(work, name)
    built = node("polyfill.mjs", write(f"{name}.json", json.dumps(gaps)), path)
    with open(path, encoding="utf-8") as f:
        return f.read(), json.loads(built.stdout)["unknown"]


def right(answer):
    return answer.get("responses") == baseline


report = [f"## QuickJS gaps on player {player_id}", ""]


def finish(lines):
    print("\n".join(lines))
    if os.environ.get("GITHUB_STEP_SUMMARY"):
        with open(os.environ["GITHUB_STEP_SUMMARY"], "a", encoding="utf-8") as f:
            f.write("\n".join(lines) + "\n")


# 4. QuickJS itself decides: when it answers as Node does, nothing is
# missing. Otherwise every candidate the solver read is filled in at once,
# QuickJS must then answer right, and each fill is dropped again where
# QuickJS answers right without it; what is left is needed.
plain = answers_in_quickjs()
report.append(
    f"- QuickJS lacks, and the solver reads: {', '.join(f'`{i}`' for i in read) or 'none'}"
)
if right(plain):
    report.append("- QuickJS answers as Node does: nothing is missing.")
    finish(report)
    if pretend:
        print(f"::warning::Self-test inconclusive: QuickJS answers without {', '.join(pretend)}")
    sys.exit(0)
report.append(f"- QuickJS answers otherwise: {json.dumps(plain)[:300]}")
if verify:
    finish(report)
    sys.exit("QuickJS still answers otherwise with the polyfills")
everything, unknown = polyfills_for(read, "all.js")
if not right(answers_in_quickjs(everything)):
    finish(
        [
            *report,
            "",
            "Filling in all of it does not help; core-js has nothing for "
            f"{', '.join(unknown) or 'none of them missing'}. The core needs a fix of its own.",
        ]
    )
    sys.exit(1)
needed = list(read)
for item in read:
    if item in unknown:
        needed.remove(item)
        continue
    trial = [i for i in needed if i != item]
    if right(answers_in_quickjs(polyfills_for(trial, "trial.js")[0])):
        needed = trial
report.append(f"- Needed, filled from core-js: {', '.join(f'`{i}`' for i in needed)}")

if pretend:
    ok = set(pretend) <= set(needed)
    finish(
        [
            *report,
            "",
            f"Self-test {'passed' if ok else 'failed'}: took away "
            f"{', '.join(pretend)}; QuickJS answers as Node with the polyfills.",
        ]
    )
    sys.exit(0 if ok else 1)

# 5. The polyfill file: the ones already there and the new ones.
with open(POLYFILLS, encoding="utf-8") as f:
    before = f.read()
kept = re.findall(r"^// (\S+): core-js/actual/", before, re.M)
gaps = {"globals": [], "statics": [], "prototypes": []}
for item in sorted(set(kept) | set(needed)):
    kind = "prototypes" if ".prototype." in item else "statics" if "." in item else "globals"
    gaps[kind].append(item)
node("polyfill.mjs", write("gaps.json", json.dumps(gaps)), POLYFILLS)
with open(POLYFILLS, encoding="utf-8") as f:
    changed = f.read() != before
finish(report)
if changed and os.environ.get("GITHUB_OUTPUT"):
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as f:
        f.write("changed=true\n")
with open(os.path.join(work, "commit.txt"), "w", encoding="utf-8") as f:
    f.write(f"QuickJS: polyfill {', '.join(needed)} for the challenge solver\n")
