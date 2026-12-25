#!/usr/bin/env python3
"""Finds the breaking updates in a Dependabot pull request.

Reads the pull request on standard input, its title on the first line and
its body after it, and prints one line for each reason to leave it for
review: an update to a new major version, or to a new minor one before 1.0.
Prints nothing when every update can be merged.

Only what Dependabot writes about its own updates is read: the title,
"Bumps [name](address) from A to B.", the table of a group and its
"Updates `name` from A to B" lines. The release notes and commits quoted
under them name other packages' versions; a "Bump actions/download-artifact
from 4 to 8" in a changelog once held a patch update back.

A pull request is also left for review when it cannot be read in full: no
update found, a version that is not a number, or fewer updates than its
title counts (GitHub cuts a long body short, and the last lines of a group
go first).
"""

import re
import sys

VERSIONS = r'from (\S+) to (\S+)'
TITLE = re.compile(rf'\b{VERSIONS}')
ALONE = re.compile(rf'Bumps (?:\[[^\]]*\]\([^)]*\)|\S+) {VERSIONS}')
LISTED = re.compile(rf'Updates `([^`]+)` {VERSIONS}')
ROW = re.compile(r'\| (?:\[([^\]]*)\]\([^)]*\)|([^|\[]+?)) \| `([^`]+)` \| `([^`]+)` \|')
COUNT = re.compile(r'\bwith (\d+) updates?\b')
VERSION = re.compile(r'v?(\d+)(?:\.(\d+))?')


def updates(title, body):
    """The updates the pull request itself names, as (old, new) by package.

    One pass over the lines, each matched from its start with no nested
    repeats: linear in the length of the text. A package named twice (a
    group's table and its own line) is counted once.
    """
    found = {}
    match = TITLE.search(title)
    if match:
        found[''] = match.groups()
    for line in map(str.strip, body.splitlines()):
        if match := ALONE.fullmatch(line.removesuffix('.')):
            found[''] = match.groups()
        elif match := LISTED.fullmatch(line):
            found[match[1]] = match.group(2, 3)
        elif match := ROW.fullmatch(line):
            found[match[1] or match[2]] = match.group(3, 4)
    return found


def breaks(old, new):
    """Whether old to new is a breaking update; None when a version is no number."""
    before, after = VERSION.match(old), VERSION.match(new)
    if not before or not after:
        return None
    if before[1] != after[1]:
        return True
    return before[1] == '0' and before[2] != after[2]


def held(title, body):
    """The reasons to leave the pull request for review, an empty list for none."""
    found = updates(title, body)
    if not found:
        return ['no update could be read']
    reasons = []
    counted = COUNT.search(title)
    named = len(found) - ('' in found)
    if counted and named < int(counted[1]):
        reasons.append(f'only {named} of {counted[1]} updates could be read')
    for old, new in found.values():
        verdict = breaks(old, new)
        if verdict is None:
            reasons.append(f'{old} to {new} could not be read')
        elif verdict:
            reasons.append(f'{old} to {new}')
    return list(dict.fromkeys(reasons))


def main():
    title, _, body = sys.stdin.read().partition('\n')
    for reason in held(title, body):
        print(reason)


if __name__ == '__main__':
    main()
