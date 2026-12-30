"""Finds newer versions of the pieces the builds pin; see upstream.yml.

Pieces CI can judge on its own (libmpv for Linux, Windows and Android,
appimagetool, the yt-dlp the APK starts with) are moved to their newest
version in .github/pins.env, which build.yml reads (the workflow token
cannot push changes to workflow files);
MPVKit's libmpv for iOS and macOS is moved in its vendor/ copy. Each change is
described in $RUNNER_TEMP/upstream-commit.txt. Pieces that
need reading first (another Python for iOS) are listed in $RUNNER_TEMP/upstream-notes.md.

With the argument "daily" only the iOS and Windows libmpv are looked at:
lumtub-media-builds builds the iOS one once a day from main's recipe and
releases a Windows one most days, and upstream.yml
pins them the same day instead of at the next weekly run, so every release
ships the newest Windows libmpv. With "apple" only what the Apple packages are
linked from is (MPVKit, Python for iOS): it is built anew for hours, and a
failure there must not keep the other systems' updates back.

Whatever was moved is checked before anything is pushed: a pinned checksum
that is not the one GitHub lists for its file ends the run. "stuck" writes to
upstream-stuck.md what has waited too long to reach a release or a pin.
"""

import datetime
import glob
import hashlib
import json
import os
import re
import subprocess
import sys
import urllib.request

BUILD = ".github/pins.env"
TEMP = os.environ.get("RUNNER_TEMP", ".")


def get(url, raw=False):
    headers = {"User-Agent": "lumtub-upstream"}
    if url.startswith("https://api.github.com/") and os.environ.get("GH_TOKEN"):
        headers["Authorization"] = f"Bearer {os.environ['GH_TOKEN']}"
    with urllib.request.urlopen(
        urllib.request.Request(url, headers=headers), timeout=60
    ) as response:
        data = response.read()
    return data if raw else json.loads(data)


def version(text):
    return tuple(int(p) for p in re.findall(r"\d+", text))


def sha256(asset):
    digest = asset.get("digest") or ""
    if digest.startswith("sha256:"):
        return digest[7:]
    return hashlib.sha256(get(asset["browser_download_url"], raw=True)).hexdigest()


MEDIA_BUILDS = "0x696c757a696f/lumtub-media-builds"
LINUX_MPV = {"X86_64": "x86_64", "X86_64_V3": "x86_64-v3", "AARCH64": "aarch64"}


def mpv_prebuilt(text, changes):
    """Linux libmpv from lumtub-media-builds, pinned by release and checksums."""
    pinned = re.search(r"^MPV_RELEASE=(libmpv-\d{8}-[0-9a-f]+)$", text, re.M)
    if not pinned:
        return text
    releases = get(f"https://api.github.com/repos/{MEDIA_BUILDS}/releases?per_page=20")
    for release in releases:
        tag = release["tag_name"]
        if (
            release["draft"]
            or release["prerelease"]
            or not re.fullmatch(r"libmpv-\d{8}-[0-9a-f]+", tag)
        ):
            continue
        assets = {a["name"]: a for a in release["assets"]}
        names = {key: f"libmpv-linux-{flavor}-{tag}.tar.gz" for key, flavor in LINUX_MPV.items()}
        if all(name in assets for name in names.values()):
            break
    else:
        print("lumtub-media-builds has no release with every Linux libmpv; skipped.")
        return text
    if tag == pinned[1]:
        return text
    # The whole line alone: the names of the other systems' pins end the same.
    text = re.sub(r"^MPV_RELEASE=.*$", f"MPV_RELEASE={tag}", text, flags=re.M)
    for key, name in names.items():
        text = re.sub(
            rf"^(MPV_SHA256_{key}=)[0-9a-f]{{64}}$",
            rf"\g<1>{sha256(assets[name])}",
            text,
            flags=re.M,
        )
    changes.append(f"Linux libmpv {pinned[1]} -> {tag}")
    return text


def macos_mpv(text, changes):
    """macOS libmpv and libplacebo from lumtub-media-builds, the newest release that has them."""
    pinned = re.search(r"^MACOS_MPV_RELEASE=(\S+)$", text, re.M)
    if not pinned or pinned[1] == "none":
        return text
    for release in get(f"https://api.github.com/repos/{MEDIA_BUILDS}/releases?per_page=20"):
        tag = release["tag_name"]
        if (
            release["draft"]
            or release["prerelease"]
            or not re.fullmatch(r"libmpv-\d{8}-[0-9a-f]+", tag)
        ):
            continue
        assets = {a["name"]: a for a in release["assets"]}
        name = f"libmpv-macos-universal-{tag}.tar.gz"
        if name in assets:
            break
    else:
        print("lumtub-media-builds has no release with a macOS libmpv; skipped.")
        return text
    if tag == pinned[1]:
        return text
    text = text.replace(pinned[0], f"MACOS_MPV_RELEASE={tag}")
    text = re.sub(
        r"^(MACOS_MPV_SHA256=)[0-9a-f]{64}$",
        rf"\g<1>{sha256(assets[name])}",
        text,
        flags=re.M,
    )
    changes.append(f"macOS libmpv {pinned[1]} -> {tag}")
    return text


def windows_mpv(text, changes):
    """Windows libmpv from lumtub-media-builds, pinned by release and checksums."""
    pinned = re.search(r"^WINDOWS_MPV_RELEASE=(\S+)$", text, re.M)
    if not pinned:
        return text
    for release in get(f"https://api.github.com/repos/{MEDIA_BUILDS}/releases?per_page=20"):
        tag = release["tag_name"]
        if (
            release["draft"]
            or release["prerelease"]
            or not re.fullmatch(r"libmpv-\d{8}-[0-9a-f]+", tag)
        ):
            continue
        assets = {a["name"]: a for a in release["assets"] if a.get("state") == "uploaded"}
        names = {key: f"libmpv-windows-{flavor}-{tag}.7z" for key, flavor in LINUX_MPV.items()}
        if all(name in assets for name in names.values()):
            break
    else:
        print("lumtub-media-builds has no release with every Windows libmpv; skipped.")
        return text
    if tag == pinned[1]:
        return text
    text = text.replace(pinned[0], f"WINDOWS_MPV_RELEASE={tag}")
    for key, name in names.items():
        text = re.sub(
            rf"^(WINDOWS_MPV_SHA256_{key}=)(none|[0-9a-f]{{64}})$",
            rf"\g<1>{sha256(assets[name])}",
            text,
            flags=re.M,
        )
    changes.append(f"Windows libmpv {pinned[1]} -> {tag}")
    return text


IOS_RECIPE = "vendor/media_kit_libs_ios_video/ios"


def ios_libmpv_tag():
    """The release name lumtub-media-builds gives the iOS libmpv of this recipe."""
    with open(os.path.join(IOS_RECIPE, "mpvkit.lock"), encoding="utf-8") as f:
        lock = f.read()
    release = re.search(r"^Libmpv \S+ \S*/releases/download/([^/]+)/", lock, re.M)
    digest = hashlib.sha256()
    patches = sorted(glob.glob(os.path.join(IOS_RECIPE, "patch", "*.patch")))
    for path in [
        os.path.join(IOS_RECIPE, "mpvkit.lock"),
        os.path.join(IOS_RECIPE, "build_libmpv.sh"),
        *patches,
    ]:
        with open(path, "rb") as f:
            digest.update(f.read())
    return f"libmpv-ios-{release[1]}-{digest.hexdigest()[:10]}"


def ios_libmpv(changes):
    """iOS libmpv (picture in picture), built by lumtub-media-builds from this
    repository's recipe; pinned once that build is released."""
    with open(BUILD, encoding="utf-8") as f:
        text = f.read()
    pinned = re.search(r"^IOS_LIBMPV_RELEASE=(\S+)$", text, re.M)
    if not pinned:
        return
    tag = ios_libmpv_tag()
    if tag == pinned[1]:
        return
    try:
        release = get(f"https://api.github.com/repos/{MEDIA_BUILDS}/releases/tags/{tag}")
    except Exception:  # noqa: BLE001, a missing release skips this check.
        print(f"lumtub-media-builds has not released {tag} yet; skipped.")
        return
    assets = {a["name"]: a for a in release["assets"]}
    if f"{tag}.tar.gz" not in assets:
        print(f"{tag} has no {tag}.tar.gz; skipped.")
        return
    text = text.replace(pinned[0], f"IOS_LIBMPV_RELEASE={tag}")
    text = re.sub(
        r"^(IOS_LIBMPV_SHA256=)[0-9a-f]{64}$",
        rf"\g<1>{sha256(assets[f'{tag}.tar.gz'])}",
        text,
        flags=re.M,
    )
    with open(BUILD, "w", encoding="utf-8") as f:
        f.write(text)
    changes.append(f"iOS libmpv {pinned[1]} -> {tag}")


def appimagetool(text, changes):
    """appimagetool, pinned by release and checksums."""
    pinned = re.search(r"^APPIMAGETOOL_VERSION=([\d.]+)$", text, re.M)
    if not pinned:
        return text
    releases = get("https://api.github.com/repos/AppImage/appimagetool/releases?per_page=30")
    stable = [
        r
        for r in releases
        if re.fullmatch(r"\d+\.\d+(\.\d+)?", r["tag_name"]) and not r["prerelease"]
    ]
    if not stable:
        return text
    newest = max(stable, key=lambda r: version(r["tag_name"]))
    if version(newest["tag_name"]) <= version(pinned[1]):
        return text
    sums = {}
    for asset in newest["assets"]:
        m = re.fullmatch(r"appimagetool-(x86_64|aarch64)\.AppImage", asset["name"])
        if m:
            sums[m[1]] = sha256(asset)
    if set(sums) != {"x86_64", "aarch64"}:
        print(f"appimagetool {newest['tag_name']} lacks x86_64 and aarch64 builds; skipped.")
        return text
    text = text.replace(pinned[0], f"APPIMAGETOOL_VERSION={newest['tag_name']}")
    for arch, digest in sums.items():
        text = re.sub(
            rf"^(APPIMAGETOOL_SHA256_{arch.upper()}=)[0-9a-f]{{64}}$",
            rf"\g<1>{digest}",
            text,
            flags=re.M,
        )
    changes.append(f"appimagetool {pinned[1]} -> {newest['tag_name']}")
    return text


def ytdlp(text, changes):
    """The yt-dlp zip app the APK starts with: the nightly the Stream settings
    workflow last found the released challenge solver to answer right with
    (streams.json `ytDlpPhone`), the newest one phones may update to. Its sum
    is the one the nightly's SHA2-256SUMS lists; android/packaging/python.sh checks that file's
    signature."""
    pinned = re.search(r"^YTDLP_VERSION=([\d.]+)$", text, re.M)
    if not pinned:
        return text
    repository = os.environ.get("GH_REPO", "0x696c757a696f/lumtub")
    streams = get(f"https://github.com/{repository}/releases/download/streams/streams.json")
    tag = streams.get("ytDlpPhone") or ""
    if not re.fullmatch(r"\d{4}\.\d{2}\.\d{2}(\.\d+)?", tag):
        return text
    if version(tag) <= version(pinned[1]):
        return text
    base = f"https://github.com/yt-dlp/yt-dlp-nightly-builds/releases/download/{tag}"
    listed = re.search(
        r"^([0-9a-f]{64})\s+yt-dlp$", get(f"{base}/SHA2-256SUMS", raw=True).decode(), re.M
    )
    if not listed:
        print(f"yt-dlp {tag}'s SHA2-256SUMS does not list yt-dlp; skipped.")
        return text
    text = text.replace(pinned[0], f"YTDLP_VERSION={tag}")
    text = re.sub(r"^(YTDLP_SHA256=)[0-9a-f]{64}$", rf"\g<1>{listed[1]}", text, flags=re.M)
    changes.append(f"yt-dlp {pinned[1]} -> {tag}")
    return text


MPVKIT_LOCKS = (
    "vendor/media_kit_libs_macos_video/macos/mpvkit.lock",
    "vendor/media_kit_libs_ios_video/ios/mpvkit.lock",
)


def rewrite(path, update):
    with open(path, encoding="utf-8") as f:
        text = f.read()
    new = update(text)
    if new != text:
        with open(path, "w", encoding="utf-8", newline="\n") as f:
            f.write(new)


def android_libmpv(text, changes):
    """Android libmpv jars from lumtub-media-builds, pinned by release and SHA-256."""
    pinned = re.search(r"^ANDROID_MPV_RELEASE=(\S+)$", text, re.M)
    keys = re.findall(r"^ANDROID_MPV_SHA256_(\w+)=", text, re.M)
    if not pinned or not keys:
        return text
    abis = {key: "x86_64" if key == "X86_64" else key.lower().replace("_", "-") for key in keys}
    releases = get(f"https://api.github.com/repos/{MEDIA_BUILDS}/releases?per_page=20")
    for release in releases:
        tag = release["tag_name"]
        if (
            release["draft"]
            or release["prerelease"]
            or not re.fullmatch(r"libmpv-\d{8}-[0-9a-f]+", tag)
        ):
            continue
        assets = {a["name"]: a for a in release["assets"]}
        names = {key: f"libmpv-android-{abi}-{tag}.jar" for key, abi in abis.items()}
        if all(name in assets for name in names.values()):
            break
    else:
        print("lumtub-media-builds has no release with every Android libmpv; skipped.")
        return text
    if tag == pinned[1]:
        return text
    for key, name in names.items():
        text = re.sub(
            rf"^(ANDROID_MPV_SHA256_{key}=)[0-9a-f]{{64}}$",
            rf"\g<1>{sha256(assets[name])}",
            text,
            flags=re.M,
        )
    changes.append(f"Android libmpv {pinned[1]} -> {tag}")
    return text.replace(pinned[0], f"ANDROID_MPV_RELEASE={tag}")


def mpvkit(changes):
    """macOS and iOS libmpv linked from MPVKit's static libraries, pinned by the checksums in
    its Package.swift."""

    def update(text, platform):
        pinned = re.search(r"^# MPVKit release (\S+):", text, re.M)
        tags = subprocess.run(
            ["git", "ls-remote", "--tags", "--refs", "https://github.com/mpvkit/MPVKit.git"],
            check=True,
            capture_output=True,
            text=True,
        ).stdout
        releases = re.findall(r"refs/tags/(\d+\.\d+\.\d+(?:-n[\d.]+)?)$", tags, re.M)
        newest = max(releases, key=lambda t: version(t.split("-")[0]))
        if version(newest.split("-")[0]) <= version(pinned[1].split("-")[0]):
            return text
        package = get(
            f"https://raw.githubusercontent.com/mpvkit/MPVKit/{newest}/Package.swift", raw=True
        ).decode()
        targets = dict(
            re.findall(
                r'\.binaryTarget\(\s*name: "([^"]+)",\s*url: "([^"]+)",\s*checksum: "[0-9a-f]{64}"',
                package,
            )
        )
        sums = dict(
            re.findall(r'name: "([^"]+)",\s*url: "[^"]+",\s*checksum: "([0-9a-f]{64})"', package)
        )
        lines = []
        for line in text.splitlines():
            m = re.fullmatch(r"(\S+) [0-9a-f]{64} \S+", line)
            if not m:
                lines.append(
                    line.replace(pinned[1], newest) if line.startswith("# MPVKit release") else line
                )
                continue
            if m[1] not in targets:
                print(f"MPVKit {newest} has no {m[1]}; skipped.")
                return text
            lines.append(f"{m[1]} {sums[m[1]]} {targets[m[1]]}")
        changes.append(f"{platform} libmpv (MPVKit) {pinned[1]} -> {newest}")
        return "\n".join(lines) + "\n"

    for lock, platform in zip(MPVKIT_LOCKS, ("macOS", "iOS"), strict=True):
        rewrite(lock, lambda text, platform=platform: update(text, platform))


IOS_PYTHON_LOCK = "ios/packaging/python.lock"


def ios_python(changes, notes):
    """Python for iOS (BeeWare Python-Apple-support): newer builds of the same
    Python are taken; a newer Python is noted, since yt-dlp runs in it."""

    def update(text):
        line = re.search(r"^(\d+)\.(\d+)-b(\d+) [0-9a-f]{64} \S+$", text, re.M)
        if not line:
            return text
        major, minor, build = map(int, line.groups())
        tags = subprocess.run(
            [
                "git",
                "ls-remote",
                "--tags",
                "--refs",
                "https://github.com/beeware/Python-Apple-support.git",
            ],
            check=True,
            capture_output=True,
            text=True,
        ).stdout
        stable = [
            tuple(map(int, t)) for t in re.findall(r"refs/tags/(\d+)\.(\d+)-b(\d+)$", tags, re.M)
        ]
        newer_python = sorted({(a, b) for a, b, _ in stable if (a, b) > (major, minor)})
        if newer_python:
            a, b = newer_python[-1]
            notes.append(
                f"- Python for iOS: BeeWare has Python {a}.{b} (ios/packaging/python.lock pins "
                f"{major}.{minor}). "
                "Move to it once yt-dlp supports it, and test on an iPhone."
            )
        same = max(n for a, b, n in stable if (a, b) == (major, minor))
        if same <= build:
            return text
        tag = f"{major}.{minor}-b{same}"
        name = f"Python-{major}.{minor}-iOS-support.b{same}.tar.gz"
        release = get(
            f"https://api.github.com/repos/beeware/Python-Apple-support/releases/tags/{tag}"
        )
        asset = next((a for a in release["assets"] if a["name"] == name), None)
        if asset is None:
            print(f"Python-Apple-support {tag} has no {name}; skipped.")
            return text
        changes.append(f"iOS Python {major}.{minor}-b{build} -> {tag}")
        return text.replace(line[0], f"{tag} {sha256(asset)} {asset['browser_download_url']}")

    rewrite(IOS_PYTHON_LOCK, update)


# Each release pin, its checksums and the files they are of.
FILES = {
    "MPV_RELEASE": {
        f"MPV_SHA256_{key}": f"libmpv-linux-{flavor}-{{}}.tar.gz"
        for key, flavor in LINUX_MPV.items()
    },
    "MACOS_MPV_RELEASE": {"MACOS_MPV_SHA256": "libmpv-macos-universal-{}.tar.gz"},
    "WINDOWS_MPV_RELEASE": {
        f"WINDOWS_MPV_SHA256_{key}": f"libmpv-windows-{flavor}-{{}}.7z"
        for key, flavor in LINUX_MPV.items()
    },
    "ANDROID_MPV_RELEASE": {
        "ANDROID_MPV_SHA256_ARM64_V8A": "libmpv-android-arm64-v8a-{}.jar",
        "ANDROID_MPV_SHA256_ARMEABI_V7A": "libmpv-android-armeabi-v7a-{}.jar",
        "ANDROID_MPV_SHA256_X86_64": "libmpv-android-x86_64-{}.jar",
    },
    "IOS_LIBMPV_RELEASE": {"IOS_LIBMPV_SHA256": "{}.tar.gz"},
}


def wrong_pins(text):
    """The checksums of [text] that are not those of the files its releases have."""
    pins = dict(re.findall(r"^(\w+)=(\S+)$", text, re.M))
    releases, wrong = {}, []
    for release, files in FILES.items():
        tag = pins.get(release, "none")
        if tag == "none":
            continue
        if tag not in releases:
            releases[tag] = {
                asset["name"]: asset
                for asset in get(
                    f"https://api.github.com/repos/{MEDIA_BUILDS}/releases/tags/{tag}"
                )["assets"]
            }
        for key, file in files.items():
            asset = releases[tag].get(file.format(tag))
            if asset is None or pins.get(key) != sha256(asset):
                wrong.append(f"{key} is not the checksum of {file.format(tag)}")
    return wrong


# A week between two weekly runs and a few days for its build; mpv is
# released once a day.
PIN_DAYS = 10
RELEASE_DAYS = 3


def stuck(now):
    """What has waited too long, as list items: libmpv releases that no pin
    has taken, and mpv commits that no release has."""
    lines = []
    releases = [
        release
        for release in get(f"https://api.github.com/repos/{MEDIA_BUILDS}/releases?per_page=30")
        if re.fullmatch(r"libmpv-\d{8}-[0-9a-f]+", release["tag_name"])
        and not release["draft"]
        and not release["prerelease"]
    ]
    if not releases:
        return [f"- {MEDIA_BUILDS} has no libmpv release."]

    def age(release):
        made = datetime.datetime.fromisoformat(release["published_at"])
        return (now - made).days

    with open(BUILD, encoding="utf-8") as f:
        pins = dict(re.findall(r"^(\w+_RELEASE)=(\S+)$", "\n" + f.read(), re.M))
    for pin in ("MPV_RELEASE", "MACOS_MPV_RELEASE", "WINDOWS_MPV_RELEASE", "ANDROID_MPV_RELEASE"):
        waiting = []
        for release in releases:
            if release["tag_name"] == pins.get(pin):
                break
            waiting.append(release)
        if waiting and age(waiting[-1]) > PIN_DAYS:
            lines.append(
                f"- `{pin}` is still {pins.get(pin)}; {waiting[-1]['tag_name']} has waited "
                f"{age(waiting[-1])} days. See the last Build of `deps/upstream`."
            )

    built = releases[0]["tag_name"].rsplit("-", 1)[1]
    until = (now - datetime.timedelta(days=RELEASE_DAYS)).strftime("%Y-%m-%dT%H:%M:%SZ")
    mpv = "https://api.github.com/repos/mpv-player/mpv"
    due = get(f"{mpv}/commits?per_page=1&until={until}")[0]["sha"]
    if get(f"{mpv}/compare/{built}...{due}")["ahead_by"] > 0:
        lines.append(
            f"- {MEDIA_BUILDS} has released nothing newer than mpv {built}, and mpv has had "
            f"commits for more than {RELEASE_DAYS} days. See its last libmpv run."
        )
    return lines


def attempt(check, *args):
    """[check]'s answer; none when it failed, which must not stop the others."""
    try:
        return check(*args)
    except Exception as e:  # noqa: BLE001
        print(f"::warning::{check.__name__}: {e}")
        return None


def move(checks, changes):
    """Runs [checks] over pins.env and writes what they moved."""
    with open(BUILD, encoding="utf-8") as f:
        text = f.read()
    updated = text
    for check in checks:
        updated = attempt(check, updated, changes) or updated
    if updated != text:
        with open(BUILD, "w", encoding="utf-8") as f:
            f.write(updated)


def write(name, text):
    with open(os.path.join(TEMP, name), "w", encoding="utf-8") as f:
        f.write(text)


def main(mode):
    if mode == "stuck":
        lines = stuck(datetime.datetime.now(datetime.UTC))
        write("upstream-stuck.md", "".join(f"{line}\n" for line in lines))
        print("\n".join(lines) or "Nothing is stuck.")
        return 0
    changes, notes = [], []
    if mode == "apple":
        attempt(mpvkit, changes)
        attempt(ios_python, changes, notes)
        write("upstream-notes.md", "".join(f"{note}\n" for note in notes))
    elif mode == "daily":
        move([windows_mpv], changes)
    else:
        move(
            [mpv_prebuilt, macos_mpv, android_libmpv, windows_mpv, appimagetool, ytdlp],
            changes,
        )
    attempt(ios_libmpv, changes)
    if changes:
        with open(BUILD, encoding="utf-8") as f:
            wrong = wrong_pins(f.read())
        if wrong:
            print("\n".join(f"::error::{line}" for line in wrong))
            return 1
        write("upstream-commit.txt", "Upstream updates: " + "; ".join(changes) + "\n")
    print("\n".join(changes + notes) or "Everything looked at is current.")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1] if sys.argv[1:] else "pins"))
