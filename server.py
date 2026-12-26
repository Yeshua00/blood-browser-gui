#!/usr/bin/env python3
"""Blood Browser GUI — a window on the headless Blood Browser engine.

Stdlib only. Binds 127.0.0.1 only. Drives `blood-browser render --json`
with a replayed action list + a persistent cookie jar, so clicks, typing
and scrolls behave like a (slow, honest) browser session.
"""
import base64, json, os, subprocess, sys, threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

HERE = Path(__file__).resolve().parent
BB = os.environ.get("BLOOD_BROWSER", str(Path.home() / ".local" / "bin" / "blood-browser"))
PORT = int(os.environ.get("BB_GUI_PORT", "18710"))
PROXY = os.environ.get("BB_PROXY", "")
COOKIES = HERE / "cookies.json"
VIEW_W, VIEW_H = 1280, 720

DATA_SCRIPT = r"""
JSON.stringify({url: location.href, active: (() => {
  const el = document.activeElement;
  if (!el || el === document.body) return null;
  if (!(el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement)) return null;
  if (el.id) return '#' + CSS.escape(el.id);
  if (el.name) return el.tagName.toLowerCase() + '[name="' + el.name + '"]';
  const all = document.querySelectorAll(el.tagName.toLowerCase());
  return el.tagName.toLowerCase() + ':nth-of-type(' + (Array.from(all).indexOf(el) + 1) + ')';
})()})
"""

lock = threading.Lock()
state = {
    "history": [],   # [{url, actions:[...]}]
    "hindex": -1,
    "url": "", "title": "", "text": "", "active": None,
    "shot": b"", "error": "", "ms": 0,
}

def current():
    if 0 <= state["hindex"] < len(state["history"]):
        return state["history"][state["hindex"]]
    return None

def render():
    """Replay current snapshot through blood-browser, refresh state."""
    snap = current()
    if not snap:
        return
    import time
    t0 = time.time()
    out = HERE / "render.json"
    cmd = [BB, "render", snap["url"], "--outputs", "screenshot,text,data",
           "--script", DATA_SCRIPT, "--cookie-jar", str(COOKIES),
           "--timeout", "25000", "--json", "-o", str(out)]
    if snap["actions"]:
        cmd += ["--actions", json.dumps(snap["actions"])]
    if PROXY:
        cmd += ["--proxy", PROXY]
    try:
        r = subprocess.run(cmd, capture_output=True, text=True, timeout=40)
        d = json.loads(out.read_text())
        if "error" in d:
            state["error"] = d["error"].get("message", "load failed")
            state["shot"], state["text"] = b"", ""
            return
        data = d.get("data", {})
        state["shot"] = base64.b64decode(data["screenshot"]["base64"])
        state["text"] = data.get("text", "")
        state["title"] = d.get("title", "")
        state["error"] = ""
        try:
            extra = json.loads(data.get("data") or "{}")
        except Exception:
            extra = {}
        state["active"] = extra.get("active")
        final = d.get("url") or snap["url"]
        if final != snap["url"]:
            # A click navigated: the landed page becomes a fresh snapshot,
            # and the action that caused the jump leaves the source page —
            # otherwise Back would replay it and bounce forward again.
            if snap["actions"]:
                snap["actions"].pop()
            del state["history"][state["hindex"] + 1:]
            state["history"].append({"url": final, "actions": []})
            state["hindex"] += 1
        state["url"] = final
    except Exception as e:
        state["error"] = str(e)[:200]
    finally:
        state["ms"] = int((time.time() - t0) * 1000)

def push(url, actions=None):
    del state["history"][state["hindex"] + 1:]
    state["history"].append({"url": url, "actions": actions or []})
    state["hindex"] += 1

HTML = r"""<!DOCTYPE html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Blood Browser GUI</title>
<style>
  :root { color-scheme: dark; }
  * { box-sizing: border-box; }
  body { margin:0; font-family: ui-rounded, system-ui, sans-serif; background:#0b0e14; color:#e6e9ef; }
  header { display:flex; gap:8px; align-items:center; padding:8px; background:#11151f; position:sticky; top:0; z-index:2; flex-wrap:wrap; }
  button { min-height:44px; min-width:44px; padding:0 14px; border-radius:10px; border:1px solid #2a3040; background:#1a1f2c; color:#e6e9ef; font-size:15px; cursor:pointer; }
  button:active { background:#262d40; }
  button.go { background:#8c1d18; border-color:#b03027; font-weight:600; }
  input[type=text] { min-height:44px; border-radius:10px; border:1px solid #2a3040; background:#0d1017; color:#e6e9ef; padding:0 12px; font-size:15px; }
  #url { flex:1 1 220px; }
  #status { padding:6px 12px; font-size:13px; color:#9aa3b2; background:#0d1017; border-bottom:1px solid #1c2230; word-break:break-all; }
  #status b { color:#e6e9ef; }
  .err { color:#ff7a6b !important; }
  #shotwrap { padding:8px; }
  #shot { width:100%; display:block; border-radius:8px; border:1px solid #2a3040; background:#fff; cursor:pointer; }
  #typebar { display:flex; gap:8px; padding:0 8px 8px; flex-wrap:wrap; align-items:center; }
  #typetext { flex:1 1 180px; }
  #typetarget { font-size:13px; color:#9aa3b2; }
  #textpanel { display:none; white-space:pre-wrap; padding:12px; font-size:14px; line-height:1.5; background:#0d1017; margin:0 8px 16px; border-radius:8px; border:1px solid #1c2230; max-height:50vh; overflow:auto; }
  .hint { font-size:12px; color:#68707f; padding:0 12px 12px; }
</style></head>
<body>
<header>
  <button id="back" title="Back">&#8592;</button>
  <button id="fwd" title="Forward">&#8594;</button>
  <button id="reload" title="Reload">&#8635;</button>
  <input type="text" id="url" placeholder="example.com" autocomplete="off" autocapitalize="off">
  <button class="go" id="go">Go</button>
  <button id="up" title="Scroll up">&#9650;</button>
  <button id="down" title="Scroll down">&#9660;</button>
  <button id="toggletext">Text</button>
</header>
<div id="status">Type an address and hit Go. Pages render in Blood Browser on this machine — no Chromium.</div>
<div id="shotwrap"><img id="shot" alt="Rendered page" style="display:none"></div>
<div id="typebar">
  <span id="typetarget">Click a text field in the page first, then type:</span>
  <input type="text" id="typetext" placeholder="text to type" autocomplete="off">
  <button id="typebtn">Type</button>
  <button id="enterbtn">Press Enter</button>
</div>
<div id="textpanel"></div>
<div class="hint">Clicks land where you tap the picture. Typing goes to the field you clicked. Cookies persist between pages. Pre-alpha engine: no logins, no secrets.</div>
<script>
const $ = id => document.getElementById(id);
let activeSel = null, busy = false;
async function api(path, body) {
  const r = await fetch(path, {method:'POST', headers:{'Content-Type':'application/json'}, body: JSON.stringify(body||{})});
  return r.json();
}
function show(st) {
  busy = false;
  const s = $('status');
  if (st.error) { s.innerHTML = '<span class="err">' + st.error.replace(/</g,'&lt;') + '</span>'; }
  else if (st.url) { s.innerHTML = '<b>' + (st.title||'').replace(/</g,'&lt;') + '</b> &middot; ' + st.url.replace(/</g,'&lt;') + ' &middot; ' + st.ms + ' ms'; }
  if (st.hasShot) { $('shot').src = '/shot.png?t=' + Date.now(); $('shot').style.display = 'block'; }
  $('textpanel').textContent = st.text || '';
  activeSel = st.active;
  $('typetarget').textContent = activeSel ? ('Typing into: ' + activeSel) : 'Click a text field in the page first, then type:';
  if (st.url && document.activeElement !== $('url')) $('url').value = st.url;
  $('back').disabled = !st.canBack; $('fwd').disabled = !st.canFwd;
}
async function act(path, body) { if (busy) return; busy = true; $('status').textContent = 'Rendering…'; show2(await api(path, body)); }
function show2(st){ show(st); }
$('go').onclick = () => { let u = $('url').value.trim(); if (!u) return; if (!/^[a-z]+:\/\//i.test(u) && !u.startsWith('file:')) u = 'https://' + u; act('/api/go', {url: u}); };
$('url').addEventListener('keydown', e => { if (e.key === 'Enter') $('go').click(); });
$('back').onclick = () => act('/api/nav', {dir: -1});
$('fwd').onclick = () => act('/api/nav', {dir: 1});
$('reload').onclick = () => act('/api/reload', {});
$('down').onclick = () => act('/api/action', {kind:'scroll', dy: 600});
$('up').onclick = () => act('/api/action', {kind:'scroll', dy: -600});
$('typebtn').onclick = () => { if (!activeSel) { $('status').textContent = 'Click a text field in the picture first.'; return; } act('/api/action', {kind:'type', selector: activeSel, text: $('typetext').value}); };
$('enterbtn').onclick = () => act('/api/action', {kind:'press', key:'Enter'});
$('toggletext').onclick = () => { const p = $('textpanel'); p.style.display = p.style.display === 'block' ? 'none' : 'block'; };
$('shot').addEventListener('click', e => {
  const r = e.target.getBoundingClientRect();
  const x = Math.round((e.clientX - r.left) / r.width * 1280);
  const y = Math.round((e.clientY - r.top) / r.height * 720);
  act('/api/action', {kind:'click_xy', x, y});
});
fetch('/api/state').then(r => r.json()).then(show);
</script>
</body></html>
"""

def public_state():
    return {"url": state["url"], "title": state["title"], "text": state["text"],
            "active": state["active"], "error": state["error"], "ms": state["ms"],
            "hasShot": bool(state["shot"]),
            "canBack": state["hindex"] > 0,
            "canFwd": state["hindex"] < len(state["history"]) - 1}

class H(BaseHTTPRequestHandler):
    def log_message(self, *a): pass
    def _json(self, obj, code=200):
        b = json.dumps(obj).encode()
        self.send_response(code)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(b)))
        self.end_headers()
        self.wfile.write(b)
    def do_GET(self):
        if self.path == "/" or self.path.startswith("/?"):
            b = HTML.encode()
            self.send_response(200)
            self.send_header("Content-Type", "text/html; charset=utf-8")
            self.send_header("Content-Length", str(len(b)))
            self.end_headers()
            self.wfile.write(b)
        elif self.path.startswith("/shot.png"):
            self.send_response(200)
            self.send_header("Content-Type", "image/png")
            self.send_header("Content-Length", str(len(state["shot"])))
            self.end_headers()
            self.wfile.write(state["shot"])
        elif self.path.startswith("/api/state"):
            self._json(public_state())
        else:
            self.send_response(404); self.end_headers()
    def do_POST(self):
        n = int(self.headers.get("Content-Length") or 0)
        try:
            body = json.loads(self.rfile.read(n) or b"{}")
        except Exception:
            body = {}
        with lock:
            if self.path == "/api/go":
                url = (body.get("url") or "").strip()
                if url:
                    push(url)
                    render()
            elif self.path == "/api/nav":
                d = int(body.get("dir") or 0)
                ni = state["hindex"] + d
                if 0 <= ni < len(state["history"]):
                    state["hindex"] = ni
                    render()
            elif self.path == "/api/reload":
                render()
            elif self.path == "/api/action":
                snap = current()
                if snap:
                    k = body.get("kind")
                    if k == "click_xy":
                        js = ("(()=>{const e=document.elementFromPoint(%d,%d);"
                              "if(e){e.click();if(e.focus)try{e.focus()}catch(_){}}})()") % (int(body["x"]), int(body["y"]))
                        snap["actions"].append({"evaluate": js})
                    elif k == "type":
                        snap["actions"].append({"type": body.get("selector") or "input",
                                                "text": body.get("text") or ""})
                    elif k == "press":
                        snap["actions"].append({"press": body.get("key") or "Enter"})
                    elif k == "scroll":
                        snap["actions"].append({"scroll": {"x": 0, "y": int(body.get("dy") or 600)}})
                    render()
            self._json(public_state())

if __name__ == "__main__":
    if not Path(BB).exists():
        sys.exit(f"blood-browser not found at {BB}")
    ThreadingHTTPServer(("127.0.0.1", PORT), H).serve_forever()
