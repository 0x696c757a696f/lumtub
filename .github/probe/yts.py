import json,sys,urllib.request,re
q=sys.argv[1]; sp=sys.argv[2] if len(sys.argv)>2 else None
body={"context":{"client":{"clientName":"WEB","clientVersion":"2.20251201.00.00","hl":"en","gl":"US"}},"query":q}
if sp: body["params"]=sp
r=urllib.request.urlopen(urllib.request.Request("https://www.youtube.com/youtubei/v1/search?prettyPrint=false",json.dumps(body).encode(),{"Content-Type":"application/json"}),timeout=30)
d=json.load(r); s=json.dumps(d)
for m in re.finditer(r'"videoRenderer":\{"videoId":"([^"]+)"',s):
    i=m.start(); chunk=s[i:i+20000]
    t=re.search(r'"publishedTimeText":\{"simpleText":"([^"]+)"',chunk); v=re.search(r'"viewCountText":\{"simpleText":"([^"]+)"',chunk); ti=re.search(r'"title":\{"runs":\[\{"text":"([^"]+)"',chunk)
    print(m.group(1), t and t.group(1), v and v.group(1), ti and ti.group(1)[:50])
