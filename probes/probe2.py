import json, urllib.request
def render(body):
    req=urllib.request.Request("http://127.0.0.1:19231/v1/render", data=json.dumps(body).encode(), headers={"Content-Type":"application/json"})
    try:
        return json.load(urllib.request.urlopen(req, timeout=60))
    except urllib.error.HTTPError as e:
        return {"httperror": e.code, "body": e.read().decode()[:300]}
base = {"url":"https://example.com","outputs":["data"],"wait_until":"load","settle_ms":200,"timeout_ms":20000,"json":True}
# A: script sets and reads its own window var
b = dict(base); b["session"]="pa"; b["script"]="window.__bbFind={count:7,index:0}; JSON.stringify(window.__bbFind||null)"
d = render(b); print("A script-only window var:", (d.get("data") or {}).get("data"), "| err:", d.get("error") or d.get("httperror"))
# B: action mutates title, script reads title
b = dict(base); b["session"]="pb"; b["script"]="document.title"; b["actions"]=[{"evaluate":"document.title='ZZZ'"}]
d = render(b); print("B action->title visible to script:", (d.get("data") or {}).get("data"), "| err:", d.get("error") or d.get("httperror"))
# C: action sets window var, script reads it
b = dict(base); b["session"]="pc"; b["script"]="JSON.stringify(window.__bbFind||null)"; b["actions"]=[{"evaluate":"window.__bbFind={count:9,index:1}"}]
d = render(b); print("C action->window var visible:", (d.get("data") or {}).get("data"), "| err:", d.get("error") or d.get("httperror"))
# D: script as function of load order: script reads body text length; action appends a text node first
b = dict(base); b["session"]="pd"; b["script"]="String(document.body.innerText.length)"; b["actions"]=[{"evaluate":"document.body.appendChild(document.createTextNode(' EXTRA'))"}]
d = render(b); print("D body len after action append:", (d.get("data") or {}).get("data"), "| err:", d.get("error") or d.get("httperror"))
