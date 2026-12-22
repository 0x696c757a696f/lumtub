#!/bin/sh
# Writes google-pins.txt from Chromium's static key pins: the SHA-256 of
# each public key in the "google" pin set, the keys it refuses, and when
# Chromium last changed the list. Lumtub enforces them for YouTube's and
# Google's own hosts (src/pins.rs).
set -eu
base=https://raw.githubusercontent.com/chromium/chromium/main/net/http
here=$(dirname "$0")
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
curl -sSfL "$base/transport_security_state_static.pins" -o "$tmp/pins"
curl -sSfL "$base/transport_security_state_static_pins.json" -o "$tmp/json"
# The JSON file has // comments.
grep -v '^[[:space:]]*//' "$tmp/json" > "$tmp/clean.json"
python3 -I - "$tmp/pins" "$tmp/clean.json" "$tmp/out" <<'PY'
import base64, hashlib, json, re, subprocess, sys

pins_file, json_file, out = sys.argv[1:4]
text = open(pins_file, encoding='utf-8').read()
stamp = int(re.search(r'^PinsListTimestamp\s*\n(\d+)', text, re.M).group(1))
blocks = dict(re.findall(
    r'^([A-Za-z0-9_]+)\s*\n(-----BEGIN (?:CERTIFICATE|PUBLIC KEY)-----.*?-----END (?:CERTIFICATE|PUBLIC KEY)-----)',
    text, re.M | re.S))


def spki(pem):
    if 'PUBLIC KEY' in pem.splitlines()[0]:
        body = ''.join(pem.splitlines()[1:-1])
        return base64.b64decode(body)
    key = subprocess.run(['openssl', 'x509', '-pubkey', '-noout'], input=pem.encode(),
                         capture_output=True, check=True).stdout
    return subprocess.run(['openssl', 'pkey', '-pubin', '-outform', 'DER'], input=key,
                          capture_output=True, check=True).stdout


data = json.load(open(json_file, encoding='utf-8'))
google = next(p for p in data['pinsets'] if p['name'] == 'google')
pinned = {e['name']: e.get('include_subdomains', False)
          for e in data['entries'] if e.get('pins') == 'google'}
wanted = ['youtube.com', 'youtu.be', 'youtube-nocookie.com', 'googlevideo.com', 'ytimg.com',
          'ggpht.com', 'googleapis.com', 'googleusercontent.com', 'gstatic.com', 'google.com']
missing = [d for d in wanted if not pinned.get(d)]
if missing:
    sys.exit(f'No longer pinned with subdomains in Chromium: {missing}')
lines = [
    '# Chromium\'s "google" key pins (net/http/transport_security_state_static.pins),',
    '# written by update-pins.sh. "pin" keys: one must be in a host\'s verified chain;',
    '# "bad" keys: none may be.',
    f'updated {stamp}',
]
for kind, names in (('pin', google['static_spki_hashes']),
                    ('bad', google.get('bad_static_spki_hashes', []))):
    for name in names:
        lines.append(f'{kind} {hashlib.sha256(spki(blocks[name])).hexdigest()} {name}')
for domain in wanted:
    lines.append(f'host {domain}')
if sum(l.startswith('pin ') for l in lines) < 4:
    sys.exit('Too few pins')
open(out, 'w', encoding='utf-8').write('\n'.join(lines) + '\n')
PY
mv "$tmp/out" "$here/google-pins.txt"
echo "Google key pins: $(grep -c '^pin ' "$here/google-pins.txt")"
