#!/usr/bin/env bash
set -euo pipefail
git config user.name 0x696c757a696f; git config user.email 39948247+0x696c757a696f@users.noreply.github.com
cp -r out /tmp/out-$1; b="$GITHUB_REF_NAME-$1"; git checkout -q --orphan "$b"; git rm -rfq . ; cp -r /tmp/out-$1 out; git add out; git commit -qm 'Pictures'
git push -q "https://x-access-token:$GH_TOKEN@github.com/$GITHUB_REPOSITORY" "$b"
