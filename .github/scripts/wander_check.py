"""Checks the Wander collections (wander/*.json) against YouTube, and draws
candidates for them.

check DIR      every entry's video must still be public: oEmbed answers for
               it (an embedding refusal, 401, still means it exists). Its
               title, channel and upload date are read with /next and
               reported beside what the collection says. Exits 1 when a
               video is gone.
harvest FILE   for each channel group in FILE, lists a few videos of every
               channel (its oldest ones when asked) and reads each with
               /next, printing JSON lines a person picks entries from.
vet FILE       for each channel FILE suggests: finds its id, and passes it
               only when it has at least 20 uploads, uploaded in the last
               180 days, is on no AI list or Lumtub block list, is not
               followed already, and its newest videos carry no AI label.
               Prints a table and one JSON line per channel that passes.

Each ends at once, with exit code 1, when YouTube stops answering.

/next and oEmbed answer without the bot check the player page now puts in
front of GitHub's runners; the player is never asked.

Usage: wander_check.py check DIR | harvest FILE | vet FILE
"""

import json
import random
import re
import signal
import sys
import time
import urllib.error
import urllib.parse
import urllib.request
from datetime import datetime
from pathlib import Path

import yt_dlp

NEXT = 'https://www.youtube.com/youtubei/v1/next?prettyPrint=false'
CLIENT = {'clientName': 'WEB', 'clientVersion': '2.20251105.01.00', 'hl': 'en', 'gl': 'US'}
FLAT = {
    'quiet': True,
    'no_warnings': True,
    'skip_download': True,
    'extract_flat': 'in_playlist',
    'extractor_retries': 2,
    'socket_timeout': 30,
}
# YouTube stops answering a runner after some dozens of requests. This many
# requests in a row without an answer, each tried three times, end the run
# instead of waiting for its time limit.
SILENT = 4
DATE = re.compile(r'([A-Z][a-z]{2} \d{1,2}, \d{4})')


class SilentError(Exception):
    """YouTube no longer answers this machine."""


class Silence:
    """Counts the requests in a row that got no answer."""

    requests = 0

    def heard(self, got):
        self.requests = 0 if got else self.requests + 1
        if self.requests >= SILENT:
            raise SilentError


answered = Silence().heard


def post_json(url, body):
    request = urllib.request.Request(
        url,
        data=json.dumps(body).encode(),
        headers={'Content-Type': 'application/json', 'User-Agent': 'Mozilla/5.0'},
    )
    for attempt in range(3):
        try:
            with urllib.request.urlopen(request, timeout=30) as reply:
                answer = json.load(reply)
            answered(True)
            return answer
        except Exception:  # noqa: BLE001, retried, then None.
            time.sleep(4 * (attempt + 1))
    answered(False)
    return None


def runs(node):
    if not isinstance(node, dict):
        return ''
    if 'simpleText' in node:
        return node['simpleText']
    return ''.join(r.get('text', '') for r in node.get('runs', []))


def ai_badge(badge):
    """Whether a /next badge is YouTube's made-with-AI label, as the core's
    innertube::ai_label reads it."""
    style = badge.get('style', '')
    icon = badge.get('icon', {}).get('iconType', '')

    def said(value):
        return runs(value) if isinstance(value, dict) else str(value or '')

    words = ' '.join(
        [
            said(badge.get('label')),
            said(badge.get('tooltip')),
            said(badge.get('accessibilityData', {}).get('label')),
        ]
    ).lower()
    return (
        ('SIMPLE' in style and 'INFO' in icon)
        or 'made with ai' in words
        or 'synthetic' in words
        or words.startswith('ai:')
    )


AI_LISTS = [
    'https://api.killslop.app/api/v1/export/youtube-channels.json',
    'https://raw.githubusercontent.com/theSiegs/aislist-channel-ids/main/lists/aislist_blocklist_ids.txt',
    'https://raw.githubusercontent.com/theSiegs/aislist-channel-ids/main/lists/aislist_warnlist_ids.txt',
]


def ai_channels():
    """Channel ids and handles on the AI channel lists Lumtub's AI filter
    uses; empty for a list that does not answer."""
    found = set()
    for url in AI_LISTS:
        try:
            with urllib.request.urlopen(url, timeout=60) as reply:
                body = reply.read().decode('utf-8', 'replace')
        except Exception as error:  # noqa: BLE001, reported.
            print(f'The AI channel list {url} did not answer: {error}', file=sys.stderr)
            continue
        found.update(re.findall(r'UC[A-Za-z0-9_-]{22}', body))
        found.update(h.lower() for h in re.findall(r'@[A-Za-z0-9._-]{3,30}', body))
    return found


def facts(video_id):
    """Title, channel, channel id, upload date, views and live state from /next."""
    answer = post_json(NEXT, {'context': {'client': CLIENT}, 'videoId': video_id})
    if not answer:
        return None
    contents = (
        answer.get('contents', {})
        .get('twoColumnWatchNextResults', {})
        .get('results', {})
        .get('results', {})
        .get('contents', [])
    )
    found = {'id': video_id}
    for part in contents:
        primary = part.get('videoPrimaryInfoRenderer')
        if primary:
            found['title'] = runs(primary.get('title'))
            date_text = runs(primary.get('dateText'))
            match = DATE.search(date_text)
            if match:
                when = datetime.strptime(match.group(1), '%b %d, %Y')
                found['published'] = when.strftime('%Y-%m-%d')
            views = primary.get('viewCount', {}).get('videoViewCountRenderer', {})
            found['live'] = bool(views.get('isLive'))
            digits = re.sub(r'\D', '', runs(views.get('viewCount')))
            if digits and not found['live']:
                found['views'] = int(digits)
            badges = primary.get('badges', [])
            found['ai'] = any(ai_badge(b.get('metadataBadgeRenderer', {})) for b in badges)
        secondary = part.get('videoSecondaryInfoRenderer')
        if secondary:
            owner = secondary.get('owner', {}).get('videoOwnerRenderer', {})
            found['channel'] = runs(owner.get('title'))
            browse = owner.get('navigationEndpoint', {}).get('browseEndpoint', {})
            found['channel_id'] = browse.get('browseId', '')
    return found if 'title' in found else None


def exists(video_id):
    """True when the video is public, False when gone, None when not answered."""
    target = urllib.parse.quote(f'https://www.youtube.com/watch?v={video_id}', safe='')
    url = f'https://www.youtube.com/oembed?format=json&url={target}'
    for attempt in range(3):
        try:
            with urllib.request.urlopen(url, timeout=30):
                pass
            answered(True)
            return True
        except urllib.error.HTTPError as error:
            if error.code in (400, 401, 403, 404):
                answered(True)
                return error.code == 401
        except Exception:  # noqa: BLE001, retried.
            pass
        time.sleep(4 * (attempt + 1))
    answered(False)
    return None


def check(folder):
    gone = 0
    made_with_ai = 0
    listed_ai = ai_channels()
    for path in sorted(Path(folder).glob('*.json')):
        if path.name == 'schema.json':
            continue
        collection = json.loads(path.read_text(encoding='utf-8'))
        print(f'\n## {path.name}: {collection.get("title")}\n')
        print(
            '| video | public | title (list) | title (YouTube) | channel '
            '| uploaded (list / YouTube) |'
        )
        print('|---|---|---|---|---|---|')
        for entry in collection.get('entries', []):
            video_id = entry['video_id']
            public = exists(video_id)
            seen = facts(video_id) or {}
            if public is False:
                gone += 1
            channel_id = entry.get('channel_id') or seen.get('channel_id', '')
            if seen.get('ai') or channel_id in listed_ai:
                made_with_ai += 1
                print(
                    f'{video_id}: labeled as made with AI, or its channel is on an AI list',
                    file=sys.stderr,
                )
            listed = (entry.get('published_at') or '')[:10]
            mark = '' if not listed or listed == seen.get('published', listed) else ' DIFFERENT'
            print(
                f'| {video_id} | {public} | {entry.get("title", "")[:60]} '
                f'| {seen.get("title", "")[:60]} '
                f'| {seen.get("channel", "")} | {listed} / {seen.get("published", "")}{mark} |',
                flush=True,
            )
            time.sleep(random.uniform(0.4, 0.9))
        channels_gone, channels_ai = check_channels(collection.get('channels', []), listed_ai)
        gone += channels_gone
        made_with_ai += channels_ai
    print(f'\n{gone} videos or channels are gone; {made_with_ai} are made with AI or listed.')
    return 1 if gone or made_with_ai else 0


FEED = 'https://www.youtube.com/feeds/videos.xml?channel_id='
FEED_ID = re.compile(r'<yt:videoId>([A-Za-z0-9_-]{11})</yt:videoId>')
FEED_SHORT = re.compile(r'href="https://www\.youtube\.com/shorts/([A-Za-z0-9_-]{11})"')


def feed_videos(channel_id):
    """The newest uploads in a channel's public feed, Shorts left out; None
    when the feed is gone, empty when it did not answer."""
    request = urllib.request.Request(FEED + channel_id, headers={'User-Agent': 'Mozilla/5.0'})
    for attempt in range(3):
        try:
            with urllib.request.urlopen(request, timeout=30) as reply:
                text = reply.read(2 * 1024 * 1024).decode('utf-8', 'replace')
            answered(True)
            shorts = set(FEED_SHORT.findall(text))
            return [v for v in FEED_ID.findall(text) if v not in shorts]
        except urllib.error.HTTPError as e:
            if e.code == 404:
                answered(True)
                return None
        except Exception:  # noqa: BLE001, retried, then empty.
            pass
        time.sleep(4 * (attempt + 1))
    answered(False)
    return []


def check_channels(channels, listed_ai, sample=3):
    """Checks the channels a collection follows: each must still have a
    feed, must not be on an AI list, and its newest few videos must not
    carry YouTube's made-with-AI label. Answers (gone, made with AI)."""
    if not channels:
        return 0, 0
    gone = 0
    made_with_ai = 0
    print('\n| followed channel | name | newest videos | AI |')
    print('|---|---|---|---|')
    for channel in channels:
        channel_id = channel['channel_id']
        videos = feed_videos(channel_id)
        ai = channel_id in listed_ai
        if videos is None:
            gone += 1
            print(f'{channel_id}: the channel has no feed', file=sys.stderr)
        for video_id in (videos or [])[:sample]:
            if (facts(video_id) or {}).get('ai'):
                ai = True
            time.sleep(random.uniform(0.4, 0.9))
        if ai:
            made_with_ai += 1
            print(f'{channel_id}: on an AI list, or its videos are made with AI', file=sys.stderr)
        count = 'gone' if videos is None else len(videos)
        print(f'| {channel_id} | {channel.get("channel", "")} | {count} | {ai} |', flush=True)
    return gone, made_with_ai


class LateError(Exception):
    """A listing that took longer than its share of the run."""


def _late(_signum, _frame):
    raise LateError


def listed(channel, tab, end, oldest):
    base = (
        f'https://www.youtube.com/channel/{channel}'
        if channel.startswith('UC')
        else f'https://www.youtube.com/{channel}'
    )
    options = {**FLAT}
    if not oldest:
        options['playlistend'] = end
    for attempt in range(3):
        print(f'listing {channel}/{tab}', file=sys.stderr, flush=True)
        signal.signal(signal.SIGALRM, _late)
        signal.alarm(90)
        try:
            with yt_dlp.YoutubeDL(options) as ydl:
                page = ydl.extract_info(f'{base}/{tab}', download=False)
            entries = [e for e in page.get('entries') or [] if e and e.get('id')]
            return entries[-end:] if oldest else entries
        except LateError:
            print(json.dumps({'channel': channel, 'error': 'took too long'}), flush=True)
            return []
        except Exception as error:  # noqa: BLE001, retried, then reported.
            text = str(error)
            if 'does not have a' in text or 'does not exist' in text:
                print(json.dumps({'channel': channel, 'error': text[:200]}), flush=True)
                return []
            time.sleep(6 * (attempt + 1))
        finally:
            signal.alarm(0)
    print(json.dumps({'channel': channel, 'error': 'not answered'}), flush=True)
    return []


def harvest(file):
    plan = json.loads(Path(file).read_text(encoding='utf-8'))
    for group in plan['groups']:
        for channel in group['channels']:
            oldest = group.get('oldest', False)
            entries = listed(channel, group['tab'], 40 if oldest else 30, oldest)
            if group.get('live'):
                live = [e for e in entries if e.get('live_status') == 'is_live']
                entries = live or entries[:6]
            random.shuffle(entries)
            taken = 0
            for entry in entries:
                if taken >= group['take']:
                    break
                found = facts(entry['id'])
                if not found:
                    continue
                if group.get('live') and not found.get('live'):
                    continue
                found['collection'] = group['collection']
                found['from'] = channel
                print(json.dumps(found, ensure_ascii=False), flush=True)
                taken += 1
                time.sleep(random.uniform(0.4, 0.9))
    for query in plan.get('searches', []):
        try:
            with yt_dlp.YoutubeDL({**FLAT, 'playlistend': 6}) as ydl:
                page = ydl.extract_info(f'ytsearch6:{query}', download=False)
        except Exception as error:  # noqa: BLE001, reported.
            print(json.dumps({'search': query, 'error': str(error)[:200]}), flush=True)
            continue
        for entry in page.get('entries') or []:
            if not entry or not entry.get('id'):
                continue
            found = facts(entry['id'])
            if found:
                found['collection'] = 'search'
                found['from'] = query
                print(json.dumps(found, ensure_ascii=False), flush=True)
            time.sleep(random.uniform(0.4, 0.9))


def blocked_channels(folder='lists'):
    """Channel ids and handles on Lumtub's own block lists."""
    found = set()
    for path in Path(folder).rglob('*.txt'):
        body = path.read_text(encoding='utf-8', errors='replace')
        found.update(re.findall(r'UC[A-Za-z0-9_-]{22}', body))
        found.update(h.lower() for h in re.findall(r'@[A-Za-z0-9._-]{3,30}', body))
    return found


def followed_channels(folder='wander'):
    found = set()
    for path in Path(folder).glob('*.json'):
        data = json.loads(path.read_text(encoding='utf-8'))
        if isinstance(data, dict):
            found.update(c.get('channel_id', '') for c in data.get('channels', []))
    return found


def uploads(handle):
    """(channel id, name, how many uploads up to 25) of a handle, or None."""
    options = {**FLAT, 'playlistend': 25}
    for attempt in range(3):
        signal.signal(signal.SIGALRM, _late)
        signal.alarm(90)
        try:
            with yt_dlp.YoutubeDL(options) as ydl:
                page = ydl.extract_info(f'https://www.youtube.com/{handle}/videos', download=False)
            entries = [e for e in page.get('entries') or [] if e and e.get('id')]
            channel_id = page.get('channel_id') or page.get('id') or ''
            name = page.get('channel') or page.get('uploader') or page.get('title') or ''
            return channel_id, name.removesuffix(' - Videos'), len(entries)
        except LateError:
            return None
        except Exception as error:  # noqa: BLE001, retried, then reported.
            if 'does not exist' in str(error) or '404' in str(error):
                return None
            time.sleep(6 * (attempt + 1))
        finally:
            signal.alarm(0)
    return None


def vet(file, recent_days=180, least=20):
    plan = json.loads(Path(file).read_text(encoding='utf-8'))
    listed_ai = ai_channels()
    blocked = blocked_channels()
    followed = followed_channels()
    now = datetime.now()
    print('| handle | channel | uploads | newest | verdict |')
    print('|---|---|---|---|---|')
    passed = []
    for suggested in plan['channels']:
        handle = suggested['handle']
        found = uploads(handle)
        if not found or not found[0].startswith('UC'):
            print(f'| {handle} | | | | not found |', flush=True)
            continue
        channel_id, name, count = found
        why = []
        if channel_id in followed:
            why.append('followed already')
        if channel_id in blocked or handle.lower() in blocked:
            why.append('on a block list')
        if channel_id in listed_ai or handle.lower() in listed_ai:
            why.append('on an AI list')
        if count < least:
            why.append(f'fewer than {least} uploads')
        videos = feed_videos(channel_id) or []
        newest = ''
        for index, video_id in enumerate(videos[:3]):
            seen = facts(video_id) or {}
            if index == 0:
                newest = seen.get('published', '')
            if seen.get('ai'):
                why.append('videos made with AI')
                break
            time.sleep(random.uniform(0.4, 0.9))
        if not newest or (now - datetime.strptime(newest, '%Y-%m-%d')).days > recent_days:
            why.append(f'nothing in {recent_days} days')
        verdict = ', '.join(why) or 'passes'
        print(f'| {handle} | {name} | {count} | {newest} | {verdict} |', flush=True)
        if not why:
            channel = {'channel_id': channel_id, 'channel': name}
            for key in ('languages', 'topics', 'regions'):
                if suggested.get(key):
                    channel[key] = suggested[key]
            passed.append({'collection': suggested['collection'], 'channel': channel})
    print(f'\n{len(passed)} of {len(plan["channels"])} channels pass.\n')
    for row in passed:
        print('PASS ' + json.dumps(row, ensure_ascii=False), flush=True)


def main():
    if len(sys.argv) != 3 or sys.argv[1] not in ('check', 'harvest', 'vet'):
        print(__doc__)
        sys.exit(2)
    run = {'check': check, 'vet': vet, 'harvest': harvest}[sys.argv[1]]
    try:
        sys.exit(run(sys.argv[2]))
    except SilentError:
        print('::warning::YouTube stopped answering this runner; the rest was not checked.')
        sys.exit(1)


if __name__ == '__main__':
    main()
