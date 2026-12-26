import json, urllib.request, base64, hashlib
def render(body):
    req=urllib.request.Request("http://127.0.0.1:19231/v1/render", data=json.dumps(body).encode(), headers={"Content-Type":"application/json"})
    try:
        return json.load(urllib.request.urlopen(req, timeout=60))
    except urllib.error.HTTPError as e:
        return {"httperror": e.code, "body": e.read().decode()[:300]}
def shot_hash(d):
    s = (d.get("data") or {}).get("screenshot",{}).get("base64","")
    return (hashlib.md5(base64.b64decode(s)).hexdigest()[:10], len(s)) if s else ("none",0)
base = {"url":"https://en.wikipedia.org/wiki/Blood","outputs":["screenshot"],"wait_until":"load","settle_ms":300,"timeout_ms":20000,"json":True}
b = dict(base); b["session"]="pn"; d1 = render(b); print("wiki no action:", shot_hash(d1), "| err:", d1.get("error"))
b = dict(base); b["session"]="po"; b["actions"]=[{"scroll":{"x":0,"y":1200}}]
d2 = render(b); print("wiki scroll 1200:", shot_hash(d2), "| err:", d2.get("error"))
b = dict(base); b["session"]="pp"; b["actions"]=[{"evaluate":"window.scrollTo(0,1200)"}]
d3 = render(b); print("wiki eval scrollTo:", shot_hash(d3), "| err:", d3.get("error"))
