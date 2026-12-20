#!/usr/bin/env python3
"""Checks that the quickjs-jit version the core pins (native/lumtub_core/Cargo.toml)
is the one the NSH checkout pins (nsh-shell/.nsh-src/Cargo.toml): the two
engines must be one build, or the shell would link two QuickJS copies.
Standard library only.

Usage: quickjs_pin.py
"""

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
CORE = ROOT / "native" / "lumtub_core" / "Cargo.toml"
NSH = ROOT / "nsh-shell" / ".nsh-src" / "Cargo.toml"
PIN = re.compile(r'package = "quickjs-jit", version = "=([0-9][^"]*)"')


def pinned(path):
    found = PIN.search(path.read_text())
    if not found:
        sys.exit(f"{path.relative_to(ROOT)} does not pin quickjs-jit exactly")
    return found.group(1)


core, nsh = pinned(CORE), pinned(NSH)
if core != nsh:
    sys.exit(f"The core pins quickjs-jit {core}, NSH pins {nsh}")
print(f"quickjs-jit {core}")
