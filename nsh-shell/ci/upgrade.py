"""What the tests of the update from the released Flutter app (upgrade.sh,
windows-upgrade.ps1, macos-upgrade.sh, android-upgrade.sh) put into that
app's data folder and look for afterwards.

  upgrade.py seed <data folder>     puts review/upgrade-data.json into it
  upgrade.py lists <data folder>    prints what the released app's lists hold
  upgrade.py check <storage folder> fails unless this app's storage there
                                    has the library and the settings
"""

import json
import pathlib
import sqlite3
import sys

GIVEN = json.loads(
    (pathlib.Path(__file__).resolve().parent.parent / "review/upgrade-data.json").read_text(
        encoding="utf-8"
    )
)


def seed(root):
    database = sqlite3.connect(root / "data/lumtub.db")
    with database:
        database.executemany(
            "INSERT INTO entry(list, key, pos, body) VALUES (?, ?, ?, ?)",
            [
                (name, key, at, json.dumps(body))
                for at, (name, key, body) in enumerate(GIVEN["entry"])
            ],
        )
    database.close()
    for name, body in GIVEN["files"].items():
        (root / name).write_text(json.dumps(body), encoding="utf-8")


def lists(root):
    database = sqlite3.connect(root / "data/lumtub.db")
    for row in database.execute("SELECT list, key, body FROM entry ORDER BY list, pos"):
        print(json.dumps(row))
    database.close()


def storage(folder):
    """NSH's storage: `storage.json`, then the changes in `storage.log`."""
    entries = {}
    whole, log = folder / "storage.json", folder / "storage.log"
    if whole.exists():
        entries = json.loads(whole.read_text(encoding="utf-8"))
    for line in log.read_text(encoding="utf-8").splitlines() if log.exists() else []:
        kind, *change = json.loads(line)
        if kind == "set":
            entries[change[0]] = change[1]
        elif kind == "remove":
            entries.pop(change[0], None)
        else:
            entries.clear()
    return entries


def check(folder):
    entries = storage(folder)

    def kept(key):
        return json.loads(entries.get(key, "null"))

    def ids(found):
        return [entry["id"] for entry in found or []]

    found = {
        "history": [entry["video"]["id"] for entry in kept("history") or []],
        "progress": kept("progress"),
        "follows": ids(kept("follows")),
        "playlists": [[one["id"], *ids(one["items"])] for one in kept("playlists") or []],
        "searches": kept("searches"),
        "skin": entries.get("skin"),
        "language": entries.get("language"),
        "seekSeconds": (kept("preferences") or {}).get("seekSeconds"),
    }
    expected = {
        "history": ["aaaaaaaaaaa", "bbbbbbbbbbb"],
        "progress": [["aaaaaaaaaaa", [120, 600]]],
        "follows": ["UC0000000000000000000000"],
        "playlists": [
            ["favorites", "ccccccccccc"],
            ["watch-later", "ddddddddddd"],
            ["list-1", "eeeeeeeeeee"],
        ],
        "searches": ["one", "two"],
        "skin": "aero",
        "language": "en",
        "seekSeconds": 15,
    }
    wrong = [key for key in expected if found[key] != expected[key]]
    for key in wrong:
        print(f"::error::{key} is {found[key]}, not {expected[key]}")
    if wrong:
        sys.exit(1)
    print("The library and the settings of the released app are here")


{"seed": seed, "lists": lists, "check": check}[sys.argv[1]](pathlib.Path(sys.argv[2]))
