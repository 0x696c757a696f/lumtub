import json, sys, urllib.request
q = sys.argv[1]
sp = sys.argv[2] if len(sys.argv) > 2 else None
body = {"context": {"client": {"clientName": "WEB", "clientVersion": "2.20251201.00.00", "hl": "en", "gl": "US"}}, "query": q}
if sp:
    body["params"] = sp
req = urllib.request.Request("https://www.youtube.com/youtubei/v1/search?prettyPrint=false", json.dumps(body).encode(),
                             {"Content-Type": "application/json", "User-Agent": "Mozilla/5.0"})
d = json.load(urllib.request.urlopen(req, timeout=30))
def text(n):
    if not isinstance(n, dict): return None
    return n.get("simpleText") or "".join(r.get("text", "") for r in n.get("runs", []))
found = 0
def walk(n):
    global found
    if isinstance(n, dict):
        if "videoRenderer" in n:
            v = n["videoRenderer"]; found += 1
            print(v.get("videoId"), "|", text(v.get("publishedTimeText")), "|", text(v.get("viewCountText")), "|", (text(v.get("title")) or "")[:50])
        for x in n.values(): walk(x)
    elif isinstance(n, list):
        for x in n: walk(x)
walk(d)
if not found:
    s = json.dumps(d); print("no videoRenderer; size", len(s), list(d.keys())); print(s[:1500])
