"""Checks the seed channels graded listening reads (assets/learning/seed_channels.json).

For each channel: its uploads page by handle gives the channel id and the
newest few videos; each of those is read for its upload date and its
subtitle tracks. A channel then gets a status:

  ok            uploaded in the last ACTIVE_DAYS days and at least
                MIN_WRITTEN of the videos read have written (not
                automatic) subtitles in the channel's language
  inactive      nothing newer than ACTIVE_DAYS days
  fewSubtitles  too few written subtitles in its language (subtitles
                burnt into the picture, or automatic ones only)
  missing       the handle does not open

A channel YouTube would not answer for (bot checks, rate limits) keeps
the status it had, so a blocked run never turns the list down. Only the
`subtitles` field counts, never `automatic_captions`, and live chat is
not a subtitle. A language matches its regional forms (pt-BR, zh-Hans).

Usage: seed_channels.py FILE REPORT [--limit N]
"""

import json
import random
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from datetime import UTC, datetime, timedelta

import yt_dlp

SAMPLE = 5
ACTIVE_DAYS = 180
MIN_WRITTEN = 0.6
WORKERS = 3

BASE = {
    'quiet': True,
    'no_warnings': True,
    'skip_download': True,
    'extractor_retries': 2,
    'socket_timeout': 30,
}


def written_in(subtitles, language):
    for code in subtitles or {}:
        c = code.lower()
        if c == 'live_chat':
            continue
        if c == language or c.startswith(language + '-') or c.startswith(language + '_'):
            return True
    return False


def check(channel):
    handle, language = channel['handle'], channel['language']
    time.sleep(random.uniform(0.5, 1.5))
    url = f'https://www.youtube.com/@{handle}/videos'
    try:
        with yt_dlp.YoutubeDL(
            {**BASE, 'extract_flat': 'in_playlist', 'playlistend': SAMPLE}
        ) as ydl:
            page = ydl.extract_info(url, download=False)
    except yt_dlp.utils.DownloadError as e:
        text = str(e)
        if '404' in text or 'does not exist' in text or 'This channel' in text:
            return {'status': 'missing', 'note': text[:160]}
        return {'note': 'not answered: ' + text[:160]}
    if not page:
        return {'note': 'not answered'}
    result = {'id': page.get('channel_id') or page.get('uploader_id'), 'name': page.get('channel')}
    entries = [e for e in page.get('entries') or [] if e and e.get('id')]
    if not entries:
        return {**result, 'note': 'no videos listed'}
    dates, written, read = [], 0, 0
    with yt_dlp.YoutubeDL(
        {**BASE, 'extractor_args': {'youtube': {'skip': ['dash', 'hls', 'translated_subs']}}}
    ) as ydl:
        for entry in entries:
            time.sleep(random.uniform(0.3, 1.0))
            try:
                info = ydl.extract_info(
                    f'https://www.youtube.com/watch?v={entry["id"]}', download=False
                )
            except yt_dlp.utils.DownloadError:
                continue
            if not info:
                continue
            read += 1
            if info.get('upload_date'):
                dates.append(info['upload_date'])
            if written_in(info.get('subtitles'), language):
                written += 1
    if read == 0:
        return {**result, 'note': 'no video answered'}
    newest = max(dates) if dates else None
    share = written / read
    result.update({'newest': newest, 'written': round(share, 2), 'read': read})
    if newest:
        age = datetime.now(UTC) - datetime.strptime(newest, '%Y%m%d').replace(tzinfo=UTC)
        if age > timedelta(days=ACTIVE_DAYS):
            return {**result, 'status': 'inactive'}
    return {**result, 'status': 'ok' if share >= MIN_WRITTEN else 'fewSubtitles'}


def main():
    args = sys.argv[1:]
    limit = None
    if '--limit' in args:
        i = args.index('--limit')
        limit = int(args[i + 1])
        del args[i : i + 2]
    path, report_path = args
    with open(path, encoding='utf-8') as f:
        doc = json.load(f)
    channels = doc['channels'][:limit] if limit else doc['channels']
    with ThreadPoolExecutor(WORKERS) as pool:
        results = list(pool.map(check, channels))
    lines = [
        '# Seed channels',
        '',
        '| Language | Tier | Handle | Status | Id | Newest | Written | Note |',
        '|---|---|---|---|---|---|---|---|',
    ]
    counts = {}
    for channel, result in zip(channels, results, strict=True):
        if result.get('status'):
            channel['status'] = result['status']
        if (result.get('id') or '').startswith('UC'):
            channel['id'] = result['id']
        counts[channel['status']] = counts.get(channel['status'], 0) + 1
        cells = [
            channel['language'],
            channel['tier'],
            '@' + channel['handle'],
            channel['status'],
            channel.get('id') or '',
            result.get('newest') or '',
            result.get('written', ''),
            result.get('note', ''),
        ]
        lines.append('| ' + ' | '.join(str(c) for c in cells) + ' |')
    answered = sum(1 for r in results if r.get('status'))
    doc['checked'] = datetime.now(UTC).strftime('%Y-%m-%d')
    summary = f"Checked {answered} of {len(channels)} channels: " + ', '.join(
        f'{k} {v}' for k, v in sorted(counts.items())
    )
    lines.insert(2, summary)
    lines.insert(3, '')
    with open(path, 'w', encoding='utf-8') as f:
        f.write(json.dumps(doc, ensure_ascii=False, indent=1) + '\n')
    with open(report_path, 'w', encoding='utf-8') as f:
        f.write('\n'.join(lines) + '\n')
    print(summary)
    # A run YouTube answered for almost nothing changes nothing worth a
    # pull request: say so plainly.
    if answered < len(channels) // 4:
        print('YouTube answered for too few channels; the list is left as it was.')
        sys.exit(2)


if __name__ == '__main__':
    main()
