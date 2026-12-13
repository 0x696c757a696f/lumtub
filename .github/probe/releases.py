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
    h = call({'browseId': cid})
    tabs = [t.get('tabRenderer', {}).get('title') for t in h['contents']['twoColumnBrowseResultsRenderer']['tabs']]
    print('=====', cid, tabs)
    for sec in selected(h)['content']['sectionListRenderer']['contents']:
        for c in sec.get('itemSectionRenderer', {}).get('contents', []):
            sh = c.get('shelfRenderer')
            if not sh:
                continue
            title = json.dumps(sh.get('title'))[:80]
            items = sh['content'].get('horizontalListRenderer', {}).get('items', [])
            kinds = [list(i.keys())[0] + ':' + i.get('lockupViewModel', {}).get('contentType', '') for i in items[:3]]
            print('SHELF', title, 'n', len(items), kinds)
            print('  endpoint', json.dumps(strip(sh.get('endpoint')))[:500])
            print('  title runs', json.dumps(strip(sh.get('title')))[:600])
            text = json.dumps(sh)
            print('  rows', re.findall(r'"content": "(Album|Single|EP|Single & EP|Compilation)"', text)[:10])
            if 'Albums' in title or 'Singles' in title:
                print(json.dumps(strip(sh))[:3000])
