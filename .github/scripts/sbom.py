#!/usr/bin/env python3
"""Writes a CycloneDX 1.6 SBOM of a Lumtub release: NSH at the commit it is
built from, the Rust crates in the Cargo.lock of the app's extension and of
NSH (in nsh-shell/.nsh-src), the TypeScript packages in nsh.lock and
the libmpv build the Linux packages carry. yt-dlp, Deno and FFmpeg are not
in it: the app downloads them on first use, verified by checksum.

Usage: sbom.py <version> <output.json>
"""

import datetime
import json
import sys
import tomllib
import uuid


def cargo(path):
    with open(path, "rb") as file:
        packages = tomllib.load(file).get("package", [])
    for package in packages:
        if not package.get("source", "").startswith("registry+"):
            continue
        name, version = package["name"], package["version"]
        component = {
            "type": "library",
            "name": name,
            "version": version,
            "purl": f"pkg:cargo/{name}@{version}",
        }
        if checksum := package.get("checksum"):
            component["hashes"] = [{"alg": "SHA-256", "content": checksum}]
        yield component


def nsh_lock(path):
    with open(path, encoding="utf-8") as file:
        packages = json.load(file)["packages"]
    for package in packages:
        if package.get("source") != "crates.io":
            continue
        name, version = package["name"], package["version"]
        yield {
            "type": "library",
            "name": name,
            "version": version,
            "purl": f"pkg:cargo/{name}@{version}",
            "hashes": [{"alg": "SHA-256", "content": package["checksum"].removeprefix("sha256-")}],
        }


def pins(path):
    values = {}
    with open(path, encoding="utf-8") as f:
        for line in f:
            if "=" in line and not line.startswith("#"):
                key, value = line.strip().split("=", 1)
                values[key] = value
    return values


def main(version, output):
    with open("nsh-shell/NSH_COMMIT", encoding="utf-8") as f:
        nsh = f.read().strip()
    pinned = pins(".github/pins.env")
    components = [
        {
            "type": "framework",
            "name": "nsh",
            "version": nsh,
            "purl": f"pkg:github/longbridge/nsh@{nsh}",
        }
    ]
    if mpv := pinned.get("MPV_RELEASE"):
        components.append(
            {
                "type": "library",
                "name": "libmpv",
                "version": mpv,
                "description": "libmpv with FFmpeg and libplacebo inside, in the Linux packages",
                "purl": f"pkg:github/0x696c757a696f/lumtub-media-builds@{mpv}",
                "hashes": [
                    {"alg": "SHA-256", "content": pinned[key]}
                    for key in ("MPV_SHA256_X86_64", "MPV_SHA256_X86_64_V3", "MPV_SHA256_AARCH64")
                    if key in pinned
                ],
            }
        )
    found = [
        *cargo("nsh-shell/ext/lumtub-native/Cargo.lock"),
        *cargo("nsh-shell/.nsh-src/Cargo.lock"),
        *nsh_lock("nsh-shell/nsh.lock"),
    ]
    components += {component["purl"]: component for component in found}.values()
    bom = {
        "bomFormat": "CycloneDX",
        "specVersion": "1.6",
        "serialNumber": f"urn:uuid:{uuid.uuid4()}",
        "version": 1,
        "metadata": {
            "timestamp": datetime.datetime.now(datetime.UTC).strftime("%Y-%m-%dT%H:%M:%SZ"),
            "component": {
                "type": "application",
                "name": "Lumtub",
                "version": version,
                "licenses": [{"license": {"id": "AGPL-3.0-or-later"}}],
                "purl": f"pkg:github/0x696c757a696f/lumtub@v{version}",
            },
        },
        "components": components,
    }
    with open(output, "w", encoding="utf-8") as file:
        json.dump(bom, file, indent=1)
        file.write("\n")
    print(f"{output}: {len(components)} components")


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
