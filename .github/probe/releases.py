import json, re, sys, urllib.request

UA = 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Safari/537.36'


def call(body):
    ctx = {'client': {'clientName': 'WEB', 'clientVersion': '2.20260708.00.00', 'hl': 'en',
                      'timeZone': 'UTC', 'utcOffsetMinutes': 0}}
    req = urllib.request.Request(
        'https://www.youtube.com/youtubei/v1/browse?prettyPrint=false',
        json.dumps({'context': ctx, **body}).encode(),
        {'User-Agent': UA, 'Content-Type': 'application/json', 'Origin': 'https://www.youtube.com',
         'Cookie': 'CONSENT=YES+cb; SOCS=CAI'})
    return json.load(urllib.request.urlopen(req, timeout=30))


def strip(node, depth=0):
    if isinstance(node, dict):
        return {k: strip(v, depth + 1) for k, v in node.items()
                if k not in ('trackingParams', 'clickTrackingParams', 'loggingDirectives', 'accessibility',
                             'rendererContext', 'menu', 'thumbnailOverlays', 'thumbnailRenderer')}
    if isinstance(node, list):
        return [strip(v, depth + 1) for v in node[:3]]
    if isinstance(node, str) and len(node) > 120:
        return node[:60] + '...'
    return node


def selected(d):
    for t in d['contents']['twoColumnBrowseResultsRenderer']['tabs']:
        r = t.get('tabRenderer')
        if r and r.get('selected'):
            return r


def walk_items(node, path, out):
    if isinstance(node, dict):
        for k, v in node.items():
            if k in ('richItemRenderer', 'gridPlaylistRenderer', 'lockupViewModel', 'playlistRenderer') and len(out) < 2:
                out.append((path, k, v))
            else:
                walk_items(v, path + '/' + k, out)
    elif isinstance(node, list):
        for v in node:
            walk_items(v, path, out)


for cid in sys.argv[1:]:
    print('=====', cid)
    d = call({'browseId': cid, 'params': 'EghyZWxlYXNlc_IGBQoDsgEA'})
    t = selected(d)
    text = json.dumps(t)
    print('selected', t.get('title'), 'content keys', list(t['content'].keys()))
    print('renderers', sorted(set(re.findall(r'"(\w+(?:Renderer|ViewModel))"', text)))[:80])
    print('chips', re.findall(r'"chipViewModel": \{"text": "([^"]+)"', text),
          re.findall(r'"subMenuItems": \[.{0,400}', text)[:1])
    print('continuation', text.count('continuationCommand'), 'items', text.count('richItemRenderer'))
    out = []
    walk_items(t['content'], '', out)
    for path, k, v in out:
        print('ITEM', path, k)
        print(json.dumps(strip(v))[:6000])
    if cid == sys.argv[1]:
        tok = re.findall(r'"continuationCommand": \{"token": "([^"]+)"', text)
        if tok:
            d2 = call({'continuation': tok[-1]})
            s2 = json.dumps(d2)
            print('PAGE2', len(s2), 'OLAK', s2.count('OLAK5uy'), sorted(set(re.findall(r'"(\w+(?:Renderer|ViewModel))"', s2)))[:40])
    h = call({'browseId': cid})
    for sh in re.finditer(r'"shelfRenderer": \{"title": \{"runs": \[\{"text": "([^"]+)"', json.dumps(h)):
        print('HOME SHELF', sh.group(1))
