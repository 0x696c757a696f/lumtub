#!/bin/sh
# Writes ct-logs.txt from Chrome's Certificate Transparency log list: each
# log Chrome accepts SCTs from, with its operator, state and key. Lumtub
# checks the SCTs in site certificates against it (src/ct.rs).
set -eu
url=https://www.gstatic.com/ct/log_list/v3/log_list.json
here=$(dirname "$0")
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
curl -sSfL "$url" -o "$tmp/list.json"
python3 -I - "$tmp/list.json" "$tmp/out" "$url" <<'PY'
import base64, datetime, json, sys

source, out, url = sys.argv[1:4]
data = json.load(open(source, encoding='utf-8'))


def seconds(text):
    return int(datetime.datetime.fromisoformat(text.replace('Z', '+00:00')).timestamp())


lines = [
    f'# Chrome\'s Certificate Transparency logs, from {url}, written by update-ct-logs.sh.',
    '# log <log id> <operator> <state> <since> <key>, ids and keys in hex.',
    f'updated {seconds(data["log_list_timestamp"])}',
]
count = 0
for number, operator in enumerate(data['operators']):
    for log in operator.get('logs', []) + operator.get('tiled_logs', []):
        (state, detail), = log['state'].items()
        if state not in ('usable', 'qualified', 'readonly', 'retired'):
            continue
        log_id = base64.b64decode(log['log_id']).hex()
        key = base64.b64decode(log['key']).hex()
        lines.append(f'log {log_id} {number} {state} {seconds(detail["timestamp"])} {key}')
        count += 1
if count < 20 or len(data['operators']) < 3:
    sys.exit(f'Only {count} logs from {len(data["operators"])} operators')
open(out, 'w', encoding='utf-8').write('\n'.join(lines) + '\n')
PY
mv "$tmp/out" "$here/ct-logs.txt"
echo "CT logs: $(grep -c '^log ' "$here/ct-logs.txt")"
