"""yt-dlp plugin: yt-dlp's own HTTPS follows Lumtub's certificate authority
and post-quantum encryption settings.

LUMTUB_CA_FILE names a PEM file of the authorities to trust. With
LUMTUB_CA_ONLY=1 they are the only ones (Mozilla's or Google's list);
otherwise they are trusted besides yt-dlp's own (the system's store).

LUMTUB_PQ is prefer, off or require. Python 3.15 sets the key exchange
groups of each connection itself; before it, they come from the OpenSSL
configuration Lumtub points OPENSSL_CONF at. With prefer X25519MLKEM768
goes first with a P-384 key share beside it, and X25519 and P-256 come
last (256-bit curves alone are a last resort since the December 2026
NSA/CISA advisory). OpenSSL before 3.5 cannot offer the hybrid at all, so
with require every HTTPS connection is refused there instead of going out
without it.

LUMTUB_PINS names the core's chain checks (JSON: hosts, keys, bad,
distrust, restricted). For the hosts and their subdomains the verified
chain must hold one of the keys and none of the bad ones; no certificate
of any chain may hold a distrusted key (the signed trust policy's), and no
authority one of the restricted keys (the roots of the restricted
countries). LUMTUB_RESTRICT lists countries (CN,HK,...) none of whose
certificate authorities may be anywhere in the verified chain, cross-signed
copies included. A chain that fails is refused; nothing falls back to a
looser check.

The settings are read for every connection: on iOS every yt-dlp run
shares the app's one Python, and the settings may change between runs.
There they come from the runner's SETTINGS, not the environment.
"""

from __future__ import annotations

import hashlib
import json
import os
import ssl
import sys

from yt_dlp.networking import _helper

# The same lists as YtDlpTls.groups in lib/yt_dlp_tls.dart. A '*' marks a
# group that gets a key share in the first hello (OpenSSL 3.5 syntax).
_GROUPS = {
    'prefer': '*X25519MLKEM768:*secp384r1:secp521r1:X448:X25519:secp256r1:ffdhe3072',
    'off': 'secp384r1:secp521r1:X448:X25519:secp256r1:ffdhe3072',
    'require': 'X25519MLKEM768:SecP256r1MLKEM768',
}
_own = getattr(_helper, 'ssl_load_certs', None)


def _setting(name, default=None):
    """A setting of Lumtub's: from the app's own Python (iOS, where the
    runner holds them) or else from the environment yt-dlp was started
    with."""
    runner = sys.modules.get('_lumtub_runner')
    settings = getattr(runner, 'SETTINGS', None) or {}
    return settings.get(name, os.environ.get(name, default))


def _quantum(context):
    mode = _setting('LUMTUB_PQ', 'prefer')
    if mode == 'require' and ssl.OPENSSL_VERSION_INFO < (3, 5):
        raise ssl.SSLError(
            f'{ssl.OPENSSL_VERSION} cannot offer X25519MLKEM768, which Lumtub is set to require'
        )
    groups = _GROUPS.get(mode)
    if '*' in (groups or '') and ssl.OPENSSL_VERSION_INFO < (3, 5):
        # An older OpenSSL reads no '*': its own defaults stay.
        groups = None
    if groups and hasattr(context, 'set_groups'):
        context.set_groups(groups)
    if mode == 'require':
        context.minimum_version = ssl.TLSVersion.TLSv1_3


def _tlv(der, at):
    """The tag, start, content start and end of the DER element at [at]."""
    tag = der[at]
    length = der[at + 1]
    content = at + 2
    if length & 0x80:
        count = length & 0x7F
        length = int.from_bytes(der[content : content + count], 'big')
        content += count
    return tag, at, content, content + length


def _subject_and_key(der):
    """A certificate's subject (DER contents) and subjectPublicKeyInfo
    (whole DER element)."""
    _, _, certificate, _ = _tlv(der, 0)
    _, _, at, end = _tlv(der, certificate)
    fields = []
    while at < end:
        field = _tlv(der, at)
        fields.append(field)
        at = field[3]
    if fields and fields[0][0] == 0xA0:
        fields = fields[1:]
    # serialNumber, signature, issuer, validity, subject, subjectPublicKeyInfo
    _, _, subject_start, subject_end = fields[4]
    _, key_start, _, key_end = fields[5]
    return der[subject_start:subject_end], der[key_start:key_end]


_COUNTRY = bytes([0x06, 0x03, 0x55, 0x04, 0x06])


def _country(subject):
    at = subject.find(_COUNTRY)
    if at < 0:
        return None
    rest = subject[at + len(_COUNTRY) : at + len(_COUNTRY) + 4]
    if len(rest) == 4 and rest[0] in (0x13, 0x0C) and rest[1] == 2:
        return rest[2:4].decode('ascii', 'replace').upper()
    return None


_pins_cache = {}


def _pins():
    path = _setting('LUMTUB_PINS') or None
    if path is None:
        return None
    try:
        # The file is written again when the trust policy changes.
        stat = os.stat(path)
        stamp = (stat.st_mtime_ns, stat.st_size)
        cached = _pins_cache.get(path)
        if cached is None or cached[0] != stamp:
            with open(path, encoding='utf-8') as file:
                _pins_cache[path] = (stamp, json.load(file))
    except (OSError, ValueError) as e:
        raise ssl.SSLError(f'the certificate checks could not be read from {path}: {e}') from e
    return _pins_cache[path][1]


def _covered(host, hosts):
    host = (host or '').rstrip('.').lower()
    return any(host == h or host.endswith('.' + h) for h in hosts)


def check_chain(host, chain, pins, restrict):
    """Why [chain] (DER certificates, the server's first, the root last) may
    not be used for [host], or None when it may."""
    parsed = [_subject_and_key(der) for der in chain]
    hashes = [hashlib.sha256(key).hexdigest() for _, key in parsed]
    pins = pins or {}
    if set(hashes) & set(pins.get('distrust') or []):
        return 'distrusted key: a key the trust policy distrusts is in the chain'
    for subject, _ in parsed[1:]:
        country = _country(subject)
        if country and country in restrict:
            return f'restricted CA trust: a certificate authority from {country} is in the chain'
    if restrict and set(hashes[1:]) & set(pins.get('restricted') or []):
        return 'restricted CA trust: the key of a restricted certificate authority is in the chain'
    keys = set(pins.get('keys') or [])
    pinned = keys and _covered(host, pins.get('hosts') or [])
    if pinned and (set(hashes) & set(pins.get('bad') or []) or not set(hashes) & keys):
        return (
            'certificate pinning: not issued by Google\'s own certificate '
            'authorities; the connection may be intercepted'
        )
    return None


def _check(sock):
    pins = _pins()
    restrict = {c for c in (_setting('LUMTUB_RESTRICT') or '').split(',') if c}
    host = sock.server_hostname
    pinned = pins and pins.get('keys') and _covered(host, pins.get('hosts') or [])
    if not restrict and not pinned and not (pins and pins.get('distrust')):
        return
    verified = getattr(sock, 'get_verified_chain', None)
    if verified is None:
        raise ssl.SSLCertVerificationError(
            f'{ssl.OPENSSL_VERSION} cannot give the verified chain Lumtub checks for {host}'
        )
    chain = []
    for cert in verified() or []:
        der = cert.public_bytes(ssl._ssl.ENCODING_DER) if hasattr(cert, 'public_bytes') else cert
        chain.append(bytes(der))
    reason = check_chain(host, chain, pins, restrict) if chain else 'no verified chain'
    if reason:
        raise ssl.SSLCertVerificationError(f'{host}: {reason}')


class _CheckedSocket(ssl.SSLSocket):
    def do_handshake(self, *args, **kwargs):
        super().do_handshake(*args, **kwargs)
        _check(self)


class _CheckedObject(ssl.SSLObject):
    def do_handshake(self):
        super().do_handshake()
        _check(self)


def ssl_load_certs(context, use_certifi=True):
    _quantum(context)
    context.sslsocket_class = _CheckedSocket
    context.sslobject_class = _CheckedObject
    path = _setting('LUMTUB_CA_FILE') or None
    only = _setting('LUMTUB_CA_ONLY') == '1'
    if path is None or not only:
        _own(context, use_certifi)
    if path is None:
        return
    if not os.path.isfile(path):
        if only:
            raise ssl.SSLError(f'The certificate list {path} is missing')
        return
    context.load_verify_locations(cafile=path)


if _own is not None:
    _helper.ssl_load_certs = ssl_load_certs
