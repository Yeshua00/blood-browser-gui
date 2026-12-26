import json, urllib.request, base64, hashlib
def render(body):
    req=urllib.request.Request("http://127.0.0.1:19231/v1/render", data=json.dumps(body).encode(), headers={"Content-Type":"application/json"})
    try:
        return json.load(urllib.request.urlopen(req, timeout=60))
    except urllib.error.HTTPError as e:
        return {"httperror": e.code, "body": e.read().decode()[:300]}
base = {"url":"https://blood-lang.org","outputs":["screenshot"],"wait_until":"load","settle_ms":300,"timeout_ms":20000,"json":True}
def shot_hash(d):
    s = (d.get("data") or {}).get("screenshot",{}).get("base64","")
    return (hashlib.md5(base64.b64decode(s)).hexdigest()[:10], len(s)) if s else ("none",0)
b = dict(base); b["session"]="pk"
d1 = render(b); print("no action:", shot_hash(d1), "| err:", d1.get("error"))
b = dict(base); b["session"]="pl"; b["actions"]=[{"scroll":{"x":0,"y":800}}]
d2 = render(b); print("scroll 800:", shot_hash(d2), "| err:", d2.get("error"))
b = dict(base); b["session"]="pm"; b["actions"]=[{"evaluate":"window.scrollTo(0,800)"}]
d3 = render(b); print("eval scrollTo:", shot_hash(d3), "| err:", d3.get("error"))
