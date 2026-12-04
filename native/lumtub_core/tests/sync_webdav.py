"""Two devices syncing through a real WebDAV server, through the core's C
exports as the app calls them (sync_folder.rs, learning_backup.rs).

Needs a built core, WsgiDAV and argon2-cffi:
    pip install wsgidav cheroot argon2-cffi
    cargo build --manifest-path native/lumtub_core/Cargo.toml
    python3 native/lumtub_core/tests/sync_webdav.py \
        native/lumtub_core/target/debug/liblumtub_core.so
"""

import ctypes
import hashlib
import hmac
import json
import os
import subprocess
import sys
import tempfile
import threading
import time

FOLDERS = ("vocabulary-frames", "vocabulary-sounds", "explanations")


class Core:
    def __init__(self, path):
        self.lib = ctypes.CDLL(path)
        for name in ("lumtub_learning_sync", "lumtub_learning_backup"):
            function = getattr(self.lib, name)
            function.restype = ctypes.c_void_p
            function.argtypes = [ctypes.c_char_p, ctypes.c_size_t]
        self.lib.lumtub_string_free.argtypes = [ctypes.c_void_p]

    def call(self, name, request):
        data = json.dumps(request).encode()
        answer = getattr(self.lib, name)(data, len(data))
        text = ctypes.string_at(answer).decode()
        self.lib.lumtub_string_free(answer)
        return json.loads(text)


def first_format_key(password, salt):
    """A key.json as the first format (AES-256-GCM, v1) wrote it."""
    from argon2.low_level import Type, hash_secret_raw

    master = hash_secret_raw(password.encode(), salt, 1, 8 * 1024, 1, 32, Type.ID)
    prk = hmac.new(bytes(32), master, hashlib.sha256).digest()
    name = hmac.new(prk, b"lumtub sync v1 name\x01", hashlib.sha256).digest()
    check = hmac.new(name, b"lumtub sync check", hashlib.sha256).digest()[:16]
    return {
        "v": 1,
        "kdf": "argon2id",
        "m": 8 * 1024,
        "t": 1,
        "p": 1,
        "salt": salt.hex(),
        "check": check.hex(),
    }


def stem(key):
    return hashlib.sha1(key.encode()).hexdigest()[:16]  # noqa: S324 - a file name, as the app's


def main():
    core = Core(sys.argv[1])
    root = tempfile.mkdtemp(prefix="lumtub-sync-")
    os.makedirs(f"{root}/dav")
    command = ["wsgidav", "--host", "127.0.0.1", "--port", "18080", "--root", f"{root}/dav"]
    server = subprocess.Popen(
        [*command, "--auth", "anonymous", "-q"],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    time.sleep(2)
    remote = {"kind": "webdav", "url": "http://127.0.0.1:18080/", "user": "u", "password": "p"}

    def folders(device):
        return {f: f"{root}/{device}/{f}" for f in FOLDERS}

    def put(device, relative, data, at):
        path = f"{root}/{device}/{relative}"
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "wb") as f:
            f.write(data)
        os.utime(path, (at, at))

    def key(password):
        return core.call(
            "lumtub_learning_sync", {"op": "key", "remote": remote, "password": password}
        )

    try:
        assert key("short")["code"] == "short-password"
        first = key("correct horse battery")
        assert first["master"] == key("correct horse battery")["master"]
        assert key("wrong horse battery")["code"] == "wrong-password"
        master = first["master"]

        def sync(device, stores, tidy=False):
            answer = core.call(
                "lumtub_learning_sync",
                {
                    "op": "sync",
                    "remote": remote,
                    "master": master,
                    "stores": stores,
                    "tidy": tidy,
                    "folders": folders(device),
                    "index": f"{root}/{device}/sync-index.json",
                },
            )
            assert "error" not in answer, answer
            return answer, {k: v["doc"] for k, v in answer["stores"].items()}

        def words(stores):
            return sorted(w["word"] for w in stores["vocabulary"]["words"])

        put("pc", f"vocabulary-frames/{stem('zh:猫')}.jpg", b"JPEG-cat" * 1000, 1_700_000_000)
        put("pc", "explanations/aaaa.json", b'{"x":1}', 1_700_000_000)
        pc = {
            "vocabulary": {
                "version": 2,
                "words": [
                    {"word": "猫", "language": "zh", "added": "2026-11-01T00:00:00.000Z"},
                    {"word": "狗", "language": "zh", "added": "2026-11-01T00:00:00.000Z"},
                ],
            },
            "review": {"words": {}, "dayCounts": {"pc": {"2026-11-02": 4}}, "pace": 9},
        }
        phone = {
            "vocabulary": {
                "version": 2,
                "words": [{"word": "chat", "language": "fr", "added": "2026-11-03T00:00:00Z"}],
            },
            "review": {"words": {}, "dayCounts": {"phone": {"2026-11-03": 2}}, "pace": 20},
        }
        answer, pc = sync("pc", pc)
        assert answer["sent"] == 2 and answer["wrote"]
        answer, phone = sync("phone", phone)
        assert answer["fetched"] == 2, answer
        with open(f"{root}/phone/vocabulary-frames/{stem('zh:猫')}.jpg", "rb") as f:
            assert f.read() == b"JPEG-cat" * 1000
        assert words(phone) == ["chat", "狗", "猫"], words(phone)
        assert phone["review"]["pace"] == 20, "pace stays each device's"
        assert phone["review"]["dayCounts"] == {
            "pc": {"2026-11-02": 4},
            "phone": {"2026-11-03": 2},
        }
        answer, pc = sync("pc", pc)
        answer, pc = sync("pc", pc)
        assert not answer["wrote"], "a sync with nothing new writes nothing"

        # Removed on the phone: gone on the PC too, with its picture.
        phone["vocabulary"]["words"] = [
            w for w in phone["vocabulary"]["words"] if w["word"] != "猫"
        ]
        phone["vocabulary"]["removed"] = {"zh:猫": int(time.time() * 1000)}
        os.remove(f"{root}/phone/vocabulary-frames/{stem('zh:猫')}.jpg")
        sync("phone", phone)
        answer, pc = sync("pc", pc)
        assert answer["removed"] == 1 and words(pc) == ["chat", "狗"], answer
        answer, pc = sync("pc", pc, tidy=True)
        assert answer["removed"] == 0, "an unlisted blob waits a day before it goes"

        # Both write at once: neither loses its word.
        pc["vocabulary"]["words"].append({"word": "dog", "language": "en", "added": 2})
        phone["vocabulary"]["words"].append({"word": "sun", "language": "en", "added": 3})
        done = {}
        threads = [
            threading.Thread(target=lambda d, s: done.__setitem__(d, sync(d, s)), args=pair)
            for pair in (("pc", pc), ("phone", phone))
        ]
        for t in threads:
            t.start()
        for t in threads:
            t.join()
        _, pc = sync("pc", done["pc"][1])
        _, phone = sync("phone", done["phone"][1])
        assert words(pc) == words(phone) == ["chat", "dog", "sun", "狗"], (words(pc), words(phone))

        # The server holds only ciphertext.
        for folder, _, files in os.walk(f"{root}/dav"):
            for name in files:
                with open(os.path.join(folder, name), "rb") as f:
                    data = f.read()
                assert b"chat" not in data and "狗".encode() not in data and b"JPEG" not in data

        backup = f"{root}/backup.zip"
        answer = core.call(
            "lumtub_learning_backup",
            {
                "op": "export",
                "out": backup,
                "settings": {"app": "Lumtub"},
                "stores": pc,
                "folders": folders("pc"),
            },
        )
        assert "error" not in answer, answer
        answer = core.call(
            "lumtub_learning_backup",
            {"op": "import", "path": backup, "stores": {}, "folders": folders("tablet")},
        )
        assert answer["settings"] == {"app": "Lumtub"}, answer
        assert words({"vocabulary": answer["stores"]["vocabulary"]["doc"]}) == words(pc)
        assert core.call("lumtub_learning_sync", {"op": "forget", "remote": remote}) == {}

        # A folder of the first format is never read: syncing asks to set
        # up again, a wrong password leaves it, the right one replaces it.
        os.makedirs(f"{root}/dav/Lumtub/blobs", exist_ok=True)
        with open(f"{root}/dav/Lumtub/key.json", "w") as f:
            json.dump(first_format_key("correct horse battery", b"s" * 16), f)
        with open(f"{root}/dav/Lumtub/state.bin", "wb") as f:
            f.write(b"LTS1" + bytes(64))
        with open(f"{root}/dav/Lumtub/blobs/00", "wb") as f:
            f.write(b"LTS1" + bytes(64))
        answer = core.call(
            "lumtub_learning_sync",
            {"op": "sync", "remote": remote, "master": master, "stores": {}, "folders": {}},
        )
        assert answer["code"] == "no-key", answer
        assert key("wrong horse battery")["code"] == "wrong-password"
        assert os.path.exists(f"{root}/dav/Lumtub/state.bin")
        renewed = key("correct horse battery")
        assert "master" in renewed and renewed["master"] != master, renewed
        with open(f"{root}/dav/Lumtub/key.json") as f:
            assert json.load(f)["v"] == 2
        assert not os.path.exists(f"{root}/dav/Lumtub/state.bin")
        assert not os.listdir(f"{root}/dav/Lumtub/blobs")
        assert core.call("lumtub_learning_sync", {"op": "forget", "remote": remote}) == {}
        print("sync through WebDAV: all checks passed")
    finally:
        server.terminate()


if __name__ == "__main__":
    main()
