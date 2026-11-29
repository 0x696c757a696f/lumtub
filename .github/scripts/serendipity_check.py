"""Checks the serendipity lists (serendipity/*.txt) against YouTube.

Every @handle must open a channel; its id and name are reported, with the
newest upload. On a `kind: live` list the channel must also be live now,
and the live video is reported. On the `poem` list a few videos are read
for their written (not automatic) subtitle languages. Every `v:` line must
open a public video.

With --discover, searches a few phrases instead and reports the channels
they find, and old, rarely watched videos for the time capsule, for a
person to look at before anything goes on a list.

Usage: serendipity_check.py DIR [--discover]
"""

import random
import sys
import time
from collections import defaultdict
from pathlib import Path

import yt_dlp

BASE = {
    'quiet': True,
    'no_warnings': True,
    'skip_download': True,
    'extractor_retries': 2,
    'socket_timeout': 30,
    'extractor_args': {'youtube': {'skip': ['dash', 'hls', 'translated_subs']}},
}
FLAT = {**BASE, 'extract_flat': 'in_playlist'}


def read_list(path):
    header, records = {}, []
    for line in path.read_text(encoding='utf-8').splitlines():
        line = line.strip()
        if not line or line.startswith('#'):
            continue
        if line.startswith('!'):
            key, _, value = line[1:].partition(':')
            header[key.strip()] = value.strip()
            continue
        entry, _, note = line.partition('#')
        records.append((entry.strip(), note.strip()))
    return header, records


def cell(text):
    return str(text or '').replace('|', '/').replace('\n', ' ')[:70]


def flat(url, end):
    with yt_dlp.YoutubeDL({**FLAT, 'playlistend': end}) as ydl:
        return ydl.extract_info(url, download=False)


def full(url):
    with yt_dlp.YoutubeDL(BASE) as ydl:
        return ydl.extract_info(url, download=False)


def written(info):
    return sorted(c for c in (info.get('subtitles') or {}) if c != 'live_chat')


def check_channel(handle, kind):
    try:
        page = flat(f'https://www.youtube.com/{handle}/videos', 12)
    except Exception as error:  # noqa: BLE001, reported per channel.
        return ['MISSING', '', '', '', cell(error)]
    entries = [e for e in page.get('entries') or [] if e and e.get('id')]
    ident = page.get('channel_id') or page.get('uploader_id') or ''
    name = page.get('channel') or page.get('uploader') or page.get('title') or ''
    row = ['ok', ident, cell(name), len(entries), '']
    if kind == 'live':
        try:
            info = full(f'https://www.youtube.com/{handle}/live')
            if info.get('live_status') == 'is_live':
                row[4] = f'LIVE {info.get("id")} {cell(info.get("title"))}'
            else:
                row[0], row[4] = 'not live', cell(info.get('title'))
        except Exception as error:  # noqa: BLE001, reported per channel.
            row[0], row[4] = 'not live', cell(error)
    elif kind == 'poem':
        langs = []
        for entry in random.sample(entries, min(4, len(entries))):
            try:
                info = full(f'https://www.youtube.com/watch?v={entry["id"]}')
                langs.append(','.join(written(info)) or '-')
            except Exception:  # noqa: BLE001, a failed video counts as none.
                langs.append('?')
            time.sleep(1)
        row[4] = 'written subs: ' + ' / '.join(langs)
    elif entries:
        row[4] = cell(entries[0].get('title'))
    return row


def check_video(video_id):
    try:
        info = full(f'https://www.youtube.com/watch?v={video_id}')
    except Exception as error:  # noqa: BLE001, reported per video.
        return ['MISSING', video_id, '', '', cell(error)]
    return [
        'ok',
        video_id,
        cell(info.get('title')),
        info.get('view_count'),
        f'{info.get("upload_date")} {cell(info.get("channel"))} subs {",".join(written(info))}',
    ]


def check(folder):
    bad = 0
    for path in sorted(Path(folder).glob('*.txt')):
        header, records = read_list(path)
        kind = 'poem' if header.get('id') == 'poem' else header.get('kind', 'channel')
        print(f'\n## {path.name} ({kind})\n')
        print('| entry | status | id | name | videos | note |')
        print('|---|---|---|---|---|---|')
        for entry, _ in records:
            if entry.startswith('v:'):
                row = check_video(entry[2:].strip())
            else:
                row = check_channel(entry, kind)
            if row[0] == 'MISSING':
                bad += 1
            print('| ' + ' | '.join(str(x) for x in [entry, *row]) + ' |', flush=True)
            time.sleep(random.uniform(0.8, 1.6))
    return bad


WALKS = [
    'walking tour Lagos', 'walking tour Nairobi', 'walking tour Addis Ababa', 'walking tour Accra',
    'walk Dakar', 'walking tour Tbilisi', 'walking tour Almaty', 'walk Ulaanbaatar',
    'walking tour Dhaka', 'walking tour Kathmandu', 'walking tour Hanoi', 'walking tour Jakarta',
    'walking tour La Paz', 'walking tour Lima', 'caminata Ciudad de Mexico', 'walking tour Havana',
    'walking tour Tehran', 'walking tour Istanbul', 'walking tour Marrakech', 'walking tour Reykjavik',
    'Kyiv walk 4K', 'walking tour Yerevan', 'walking tour Tashkent', 'walking tour Manila',
]
POEMS = [
    'poème lu sous-titres', 'Gedicht gelesen Rilke', 'poesía recitada Neruda', 'poesia recitata Montale',
    'стихи читает Бродский', '詩 朗読 中原中也', '시 낭송 윤동주', 'poema dito Fernando Pessoa',
    'wiersz czyta Szymborska', 'شعر محمود درويش بصوته',
]
CAPSULE = [
    'IMG 0001', 'MVI 0012', 'DSC 0045', 'MOV00023', 'IMG 1234 2009', 'VID 2010',
    '100_0123', 'P1000123', 'CIMG0042', 'MAH00012',
]


def discover():
    print('\n## Walks: channels found\n')
    found = defaultdict(list)
    for query in WALKS:
        try:
            page = flat(f'ytsearch12:{query}', 12)
        except Exception as error:  # noqa: BLE001, reported per query.
            print(f'- {query}: failed {cell(error)}')
            continue
        for e in page.get('entries') or []:
            if e and e.get('channel_id'):
                found[(e['channel_id'], e.get('channel') or '')].append(
                    f'{query} / {cell(e.get("title"))} / {e.get("view_count")}'
                )
        time.sleep(1)
    print('| channel id | name | hits | sample |')
    print('|---|---|---|---|')
    for (ident, name), hits in sorted(found.items(), key=lambda x: -len(x[1])):
        if len(hits) >= 2:
            print(f'| {ident} | {cell(name)} | {len(hits)} | {cell(hits[0])} |')

    print('\n## Poems in other languages\n')
    print('| query | video | channel | channel id | title | written subs |')
    print('|---|---|---|---|---|---|')
    for query in POEMS:
        try:
            page = flat(f'ytsearch5:{query}', 5)
        except Exception as error:  # noqa: BLE001, reported per query.
            print(f'| {query} | failed {cell(error)} | | | | |')
            continue
        for e in (page.get('entries') or [])[:5]:
            if not e or not e.get('id'):
                continue
            try:
                info = full(f'https://www.youtube.com/watch?v={e["id"]}')
            except Exception:  # noqa: BLE001, skipped.
                continue
            print(
                f'| {query} | {e["id"]} | {cell(info.get("channel"))} | {info.get("channel_id")} | '
                f'{cell(info.get("title"))} | {",".join(written(info))} |',
                flush=True,
            )
            time.sleep(1)

    print('\n## Time capsule: old, rarely watched\n')
    print('| query | video | uploaded | views | title | channel |')
    print('|---|---|---|---|---|---|')
    for query in CAPSULE:
        try:
            page = flat(f'ytsearch30:{query}', 30)
        except Exception as error:  # noqa: BLE001, reported per query.
            print(f'| {query} | failed {cell(error)} | | | | |')
            continue
        quiet = [e for e in page.get('entries') or [] if e and (e.get('view_count') or 0) < 2000]
        for e in quiet[:6]:
            try:
                info = full(f'https://www.youtube.com/watch?v={e["id"]}')
            except Exception:  # noqa: BLE001, skipped.
                continue
            print(
                f'| {query} | {e["id"]} | {info.get("upload_date")} | {info.get("view_count")} | '
                f'{cell(info.get("title"))} | {cell(info.get("channel"))} |',
                flush=True,
            )
            time.sleep(1)


def main():
    if '--discover' in sys.argv:
        discover()
        return
    bad = check(sys.argv[1])
    print(f'\n{bad} entries do not open.')


if __name__ == '__main__':
    main()
