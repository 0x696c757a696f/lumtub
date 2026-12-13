import json, re, sys, urllib.request

UA = 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/142.0.0.0 Safari/537.36'


def call(endpoint, body, client=('WEB', '2.20260708.00.00'), host='www.youtube.com'):
    ctx = {'client': {'clientName': client[0], 'clientVersion': client[1], 'hl': 'en', 'gl': 'US',
                      'timeZone': 'UTC', 'utcOffsetMinutes': 0}}
    req = urllib.request.Request(
        f'https://{host}/youtubei/v1/{endpoint}?prettyPrint=false',
        json.dumps({'context': ctx, **body}).encode(),
        {'User-Agent': UA, 'Content-Type': 'application/json', 'Origin': f'https://{host}',
         'Cookie': 'CONSENT=YES+cb; SOCS=CAI'})
    return json.load(urllib.request.urlopen(req, timeout=30))


out = {}
for cid in sys.argv[1:]:
    for name, params in [('releases', 'EghyZWxlYXNlc_IGBQoDsgEA'), ('home', None)]:
        body = {'browseId': cid}
        if params:
            body['params'] = params
        try:
            data = call('browse', body)
        except Exception as e:
            print(cid, name, 'failed', e)
            continue
        out[f'{cid}-{name}'] = data
        text = json.dumps(data)
        print(cid, name, len(text), 'empty' if 'No releases available' in text else '',
              'OLAK', text.count('OLAK5uy'))
        for m in re.finditer(r'"(\w+(?:Renderer|ViewModel))"', text):
            pass
    try:
        data = call('browse', {'browseId': cid}, ('WEB_REMIX', '1.20251201.01.00'), 'music.youtube.com')
        out[f'{cid}-music'] = data
        text = json.dumps(data)
        print(cid, 'music', [m.group(1) for m in re.finditer(
            r'"musicCarouselShelfBasicHeaderRenderer": \{"title": \{"runs": \[\{"text": "([^"]+)"', text)])
    except Exception as e:
        print(cid, 'music failed', e)
json.dump(out, open('probe.json', 'w'))
