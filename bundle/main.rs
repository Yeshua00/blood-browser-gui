// Blood Browser GUI — independent binary bundle.
//
// One self-contained executable: it embeds the blood-browser engine,
// extracts it on first run, keeps it alive as a warm local service, and
// serves the GUI. No Python, no separate install, no Chromium.
//
// Speed design: renders go to the engine's warm HTTP service with a
// named session (cookie jar + HTTP cache + connection reuse server-side)
// and wait_until=load with a short settle, instead of spawning a cold
// CLI process per click and waiting for full network settle.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::sync::Mutex;
use std::time::{Duration, Instant};

// ---------- embedded assets ----------
static ENGINE: &[u8] = include_bytes!("blood-browser");
static GUI_HTML: &str = include_str!("gui.html");

const DATA_SCRIPT: &str = r#"JSON.stringify({url: location.href, find: __FIND_EXPR__, active: (() => {
  const el = document.activeElement;
  if (!el || el === document.body) return null;
  if (!(el instanceof HTMLInputElement || el instanceof HTMLTextAreaElement)) return null;
  if (el.id) return '#' + CSS.escape(el.id);
  if (el.name) return el.tagName.toLowerCase() + '[name="' + el.name + '"]';
  const all = document.querySelectorAll(el.tagName.toLowerCase());
  return el.tagName.toLowerCase() + ':nth-of-type(' + (Array.from(all).indexOf(el) + 1) + ')';
})()})"#;

// ---------- minimal JSON ----------
#[derive(Clone, Debug)]
enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    fn get(&self, key: &str) -> Option<&Json> {
        if let Json::Obj(m) = self {
            m.iter().find(|(k, _)| k == key).map(|(_, v)| v)
        } else { None }
    }
    fn as_str(&self) -> Option<&str> {
        if let Json::Str(s) = self { Some(s) } else { None }
    }
    fn parse(s: &str) -> Result<Json, String> {
        let b = s.as_bytes();
        let mut p = P { b, i: 0 };
        p.ws();
        let v = p.value()?;
        Ok(v)
    }
    fn stringify(&self) -> String {
        let mut out = String::new();
        self.write(&mut out);
        out
    }
    fn write(&self, out: &mut String) {
        match self {
            Json::Null => out.push_str("null"),
            Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Json::Num(n) => {
                if n.fract() == 0.0 && n.abs() < 1e15 { out.push_str(&format!("{}", *n as i64)); }
                else { out.push_str(&format!("{}", n)); }
            }
            Json::Str(s) => write_json_str(out, s),
            Json::Arr(a) => {
                out.push('[');
                for (i, v) in a.iter().enumerate() { if i > 0 { out.push(','); } v.write(out); }
                out.push(']');
            }
            Json::Obj(m) => {
                out.push('{');
                for (i, (k, v)) in m.iter().enumerate() {
                    if i > 0 { out.push(','); }
                    write_json_str(out, k);
                    out.push(':');
                    v.write(out);
                }
                out.push('}');
            }
        }
    }
}

fn write_json_str(out: &mut String, s: &str) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

struct P<'a> { b: &'a [u8], i: usize }
impl<'a> P<'a> {
    fn ws(&mut self) { while self.i < self.b.len() && (self.b[self.i] as char).is_whitespace() { self.i += 1; } }
    fn value(&mut self) -> Result<Json, String> {
        if self.i >= self.b.len() { return Err("eof".into()); }
        match self.b[self.i] {
            b'{' => {
                self.i += 1; let mut m = Vec::new(); self.ws();
                if self.i < self.b.len() && self.b[self.i] == b'}' { self.i += 1; return Ok(Json::Obj(m)); }
                loop {
                    self.ws(); let k = match self.value()? { Json::Str(s) => s, _ => return Err("key".into()) };
                    self.ws(); if self.i >= self.b.len() || self.b[self.i] != b':' { return Err(":".into()); }
                    self.i += 1; self.ws(); let v = self.value()?; m.push((k, v)); self.ws();
                    match self.b.get(self.i) { Some(b',') => { self.i += 1; } Some(b'}') => { self.i += 1; break; } _ => return Err("}".into()) }
                }
                Ok(Json::Obj(m))
            }
            b'[' => {
                self.i += 1; let mut a = Vec::new(); self.ws();
                if self.i < self.b.len() && self.b[self.i] == b']' { self.i += 1; return Ok(Json::Arr(a)); }
                loop {
                    self.ws(); let v = self.value()?; a.push(v); self.ws();
                    match self.b.get(self.i) { Some(b',') => { self.i += 1; } Some(b']') => { self.i += 1; break; } _ => return Err("]".into()) }
                }
                Ok(Json::Arr(a))
            }
            b'"' => Ok(Json::Str(self.string()?)),
            b't' => { self.lit("true")?; Ok(Json::Bool(true)) }
            b'f' => { self.lit("false")?; Ok(Json::Bool(false)) }
            b'n' => { self.lit("null")?; Ok(Json::Null) }
            _ => self.number(),
        }
    }
    fn lit(&mut self, s: &str) -> Result<(), String> {
        if self.b.len() >= self.i + s.len() && &self.b[self.i..self.i + s.len()] == s.as_bytes() { self.i += s.len(); Ok(()) } else { Err("lit".into()) }
    }
    fn number(&mut self) -> Result<Json, String> {
        let start = self.i;
        while self.i < self.b.len() && matches!(self.b[self.i], b'0'..=b'9' | b'-' | b'+' | b'.' | b'e' | b'E') { self.i += 1; }
        std::str::from_utf8(&self.b[start..self.i]).unwrap_or("0").parse::<f64>().map(Json::Num).map_err(|_| "num".to_string())
    }
    fn string(&mut self) -> Result<String, String> {
        // assumes current char is opening quote
        self.i += 1;
        let mut out = String::new();
        while self.i < self.b.len() {
            let c = self.b[self.i];
            match c {
                b'"' => { self.i += 1; return Ok(out); }
                b'\\' => {
                    self.i += 1;
                    if self.i >= self.b.len() { break; }
                    match self.b[self.i] {
                        b'n' => out.push('\n'),
                        b't' => out.push('\t'),
                        b'r' => out.push('\r'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000C}'),
                        b'/' => out.push('/'),
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'u' => {
                            let hex = std::str::from_utf8(&self.b[self.i + 1..self.i + 5]).map_err(|_| "u")?;
                            let mut cp = u32::from_str_radix(hex, 16).map_err(|_| "u")?;
                            self.i += 4;
                            if (0xD800..0xDC00).contains(&cp) {
                                // surrogate pair
                                if self.b.get(self.i + 1) == Some(&b'\\') && self.b.get(self.i + 2) == Some(&b'u') {
                                    let hex2 = std::str::from_utf8(&self.b[self.i + 3..self.i + 7]).map_err(|_| "u2")?;
                                    let lo = u32::from_str_radix(hex2, 16).map_err(|_| "u2")?;
                                    cp = 0x10000 + ((cp - 0xD800) << 10) + (lo - 0xDC00);
                                    self.i += 6;
                                }
                            }
                            out.push(char::from_u32(cp).unwrap_or('\u{FFFD}'));
                        }
                        _ => return Err("esc".into()),
                    }
                    self.i += 1;
                }
                _ => {
                    // copy one UTF-8 char
                    let s = &self.b[self.i..];
                    let ch_len = utf8_len(s[0]);
                    out.push_str(std::str::from_utf8(&s[..ch_len.min(s.len())]).unwrap_or("\u{FFFD}"));
                    self.i += ch_len;
                }
            }
        }
        Err("unterminated".into())
    }
}

fn utf8_len(b: u8) -> usize {
    if b < 0x80 { 1 } else if b >> 5 == 0b110 { 2 } else if b >> 4 == 0b1110 { 3 } else { 4 }
}

// ---------- base64 decode ----------
fn b64_decode(s: &str) -> Vec<u8> {
    fn val(c: u8) -> i32 {
        match c {
            b'A'..=b'Z' => (c - b'A') as i32,
            b'a'..=b'z' => (c - b'a' + 26) as i32,
            b'0'..=b'9' => (c - b'0' + 52) as i32,
            b'+' => 62, b'/' => 63, _ => -1,
        }
    }
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let mut buf = 0i32; let mut bits = 0;
    for &c in s.as_bytes() {
        if c == b'=' { break; }
        let v = val(c); if v < 0 { continue; }
        buf = (buf << 6) | v; bits += 6;
        if bits >= 8 { bits -= 8; out.push((buf >> bits) as u8); }
    }
    out
}

// ---------- tiny HTTP client (to engine) ----------
fn http_request(port: u16, method: &str, path: &str, body: Option<&str>) -> Result<String, String> {
    let mut st = TcpStream::connect(("127.0.0.1", port)).map_err(|e| e.to_string())?;
    st.set_read_timeout(Some(Duration::from_secs(45))).ok();
    st.set_write_timeout(Some(Duration::from_secs(10))).ok();
    let mut req = format!("{} {} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n", method, path);
    if let Some(b) = body {
        req.push_str(&format!("Content-Type: application/json\r\nContent-Length: {}\r\n", b.len()));
    }
    req.push_str("\r\n");
    if let Some(b) = body { req.push_str(b); }
    st.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut raw = Vec::new();
    st.read_to_end(&mut raw).map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&raw).into_owned();
    let split = text.find("\r\n\r\n").ok_or("bad http")?;
    let (head, rest) = (&text[..split], &text[split + 4..]);
    if head.to_lowercase().contains("transfer-encoding: chunked") {
        Ok(dechunk(rest))
    } else {
        Ok(rest.to_string())
    }
}

fn dechunk(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    loop {
        let nl = match rest.find("\r\n") { Some(n) => n, None => break };
        let size = match usize::from_str_radix(rest[..nl].trim(), 16) { Ok(v) => v, Err(_) => break };
        if size == 0 { break; }
        let start = nl + 2;
        if rest.len() < start + size { break; }
        out.push_str(&rest[start..start + size]);
        rest = &rest[start + size + 2..];
    }
    out
}

// ---------- app state ----------
#[derive(Clone)]
struct Snap { url: String, actions: Vec<Json> }

struct Tab {
    history: Vec<Snap>,
    hindex: i32,
    url: String,
    title: String,
    text: String,
    active: Option<String>,
    shot: Vec<u8>,
    error: String,
    ms: u128,
    session: String,
    find_query: String,
    find_index: i32,
    find_count: i32,
}

impl Tab {
    fn new(session: String) -> Tab {
        Tab { history: Vec::new(), hindex: -1, url: String::new(), title: String::new(),
              text: String::new(), active: None, shot: Vec::new(), error: String::new(),
              ms: 0, session, find_query: String::new(), find_index: 0, find_count: 0 }
    }
}

struct State {
    tabs: Vec<Tab>,
    active_tab: usize,
    next_session: u32,
    engine_port: u16,
    bookmarks: Vec<Json>,
    history_log: Vec<Json>,
}

fn find_script(query: &str, index: i32) -> String {
    let q = Json::Str(query.to_string()).stringify();
    format!(r#"(()=>{{const q={};const want={};
document.querySelectorAll('mark.__bbf').forEach(m=>{{m.replaceWith(document.createTextNode(m.textContent))}});
if(document.body)document.body.normalize();
if(!q||!document.body){{window.__bbFind={{count:0,index:-1}};return;}}
const ql=q.toLowerCase();
const walker=document.createTreeWalker(document.body,NodeFilter.SHOW_TEXT,{{acceptNode:n=>n.nodeValue&&n.nodeValue.toLowerCase().includes(ql)?NodeFilter.FILTER_ACCEPT:NodeFilter.FILTER_REJECT}});
const nodes=[];while(walker.nextNode())nodes.push(walker.currentNode);
let count=0;const marks=[];
for(const node of nodes){{const text=node.nodeValue;const lower=text.toLowerCase();let last=0,idx;const frag=document.createDocumentFragment();
while((idx=lower.indexOf(ql,last))>=0){{frag.appendChild(document.createTextNode(text.slice(last,idx)));const m=document.createElement('mark');m.className='__bbf';m.textContent=text.slice(idx,idx+q.length);m.style.background='#fcee0a';m.style.color='#000';frag.appendChild(m);marks.push(m);count++;last=idx+q.length;}}
frag.appendChild(document.createTextNode(text.slice(last)));node.parentNode.replaceChild(frag,node);}}
const index=count?((want%count)+count)%count:-1;
window.__bbFind={{count:count,index:index}};
marks.forEach((m,i)=>{{if(i===index){{m.style.background='#ff003c';m.style.color='#fff';m.scrollIntoView({{block:'center'}});}}}});
}})()"#, q, index)
}

fn find_count_expr(query: &str, index: i32) -> String {
    let q = Json::Str(query.to_string()).stringify();
    format!(r#"(()=>{{try{{const q={};const ql=q.toLowerCase();let count=0;const stack=[document.body];while(stack.length){{const n=stack.pop();if(!n)continue;if(n.nodeType===3){{if(n.nodeValue)count+=n.nodeValue.toLowerCase().split(ql).length-1;}}else{{const ch=n.childNodes||[];for(let k=ch.length-1;k>=0;k--)stack.push(ch[k]);}}}}const index=count?(({}%count)+count)%count:-1;return{{count:count,index:index}};}}catch(e){{return{{count:0,index:-1}};}}}})()"#, q, index)
}

fn now_secs() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as f64).unwrap_or(0.0)
}
fn cache_path(name: &str) -> String {
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    format!("{}/.cache/blood-gui/{}", home, name)
}
fn load_json_file(name: &str) -> Option<Json> {
    std::fs::read_to_string(cache_path(name)).ok().and_then(|r| Json::parse(&r).ok())
}

impl State {
    fn tab(&self) -> &Tab { &self.tabs[self.active_tab] }
    fn tab_mut(&mut self) -> &mut Tab { let i = self.active_tab; &mut self.tabs[i] }
    fn current(&self) -> Option<Snap> {
        let t = self.tab();
        if t.hindex >= 0 && (t.hindex as usize) < t.history.len() {
            Some(t.history[t.hindex as usize].clone())
        } else { None }
    }
    fn public(&self) -> Json {
        let t = self.tab();
        let tabs_json: Vec<Json> = self.tabs.iter().map(|tb| Json::Obj(vec![
            ("title".into(), Json::Str(if tb.title.is_empty() { tb.url.clone() } else { tb.title.clone() })),
            ("url".into(), Json::Str(tb.url.clone())),
        ])).collect();
        Json::Obj(vec![
            ("url".into(), Json::Str(t.url.clone())),
            ("title".into(), Json::Str(t.title.clone())),
            ("text".into(), Json::Str(t.text.clone())),
            ("active".into(), t.active.clone().map(Json::Str).unwrap_or(Json::Null)),
            ("error".into(), Json::Str(t.error.clone())),
            ("ms".into(), Json::Num(t.ms as f64)),
            ("hasShot".into(), Json::Bool(!t.shot.is_empty())),
            ("canBack".into(), Json::Bool(t.hindex > 0)),
            ("canFwd".into(), Json::Bool((t.hindex as usize) + 1 < t.history.len())),
            ("tabs".into(), Json::Arr(tabs_json)),
            ("activeTab".into(), Json::Num(self.active_tab as f64)),
            ("bookmarks".into(), Json::Arr(self.bookmarks.clone())),
            ("bookmarked".into(), Json::Bool(self.bookmarks.iter().any(|b| b.get("url").and_then(|u| u.as_str()) == Some(t.url.as_str()) && !t.url.is_empty()))),
            ("history".into(), Json::Arr(self.history_log.iter().rev().take(50).cloned().collect())),
            ("find".into(), Json::Obj(vec![
                ("query".into(), Json::Str(t.find_query.clone())),
                ("count".into(), Json::Num(t.find_count as f64)),
                ("index".into(), Json::Num(t.find_index as f64)),
            ])),
        ])
    }
    fn persist_bookmarks(&self) {
        std::fs::create_dir_all(cache_path("")).ok();
        std::fs::write(cache_path("bookmarks.json"), Json::Arr(self.bookmarks.clone()).stringify()).ok();
    }
    fn persist_history(&self) {
        std::fs::create_dir_all(cache_path("")).ok();
        std::fs::write(cache_path("history.json"), Json::Arr(self.history_log.clone()).stringify()).ok();
    }
    fn log_history(&mut self) {
        let (url, title) = { let t = self.tab(); (t.url.clone(), t.title.clone()) };
        if url.is_empty() { return; }
        if let Some(last) = self.history_log.last() {
            if last.get("url").and_then(|u| u.as_str()) == Some(url.as_str()) { return; }
        }
        self.history_log.push(Json::Obj(vec![
            ("title".into(), Json::Str(title)),
            ("url".into(), Json::Str(url)),
            ("ts".into(), Json::Num(now_secs())),
        ]));
        if self.history_log.len() > 500 {
            let drop_n = self.history_log.len() - 500;
            self.history_log.drain(0..drop_n);
        }
        self.persist_history();
    }
    fn persist(&self) {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
        let dir = format!("{}/.cache/blood-gui", home);
        std::fs::create_dir_all(&dir).ok();
        let tabs_json: Vec<Json> = self.tabs.iter().map(|tb| Json::Obj(vec![
            ("session".into(), Json::Str(tb.session.clone())),
            ("hindex".into(), Json::Num(tb.hindex as f64)),
            ("history".into(), Json::Arr(tb.history.iter().map(|sn| Json::Obj(vec![
                ("url".into(), Json::Str(sn.url.clone())),
                ("actions".into(), Json::Arr(sn.actions.clone())),
            ])).collect())),
        ])).collect();
        let doc = Json::Obj(vec![
            ("activeTab".into(), Json::Num(self.active_tab as f64)),
            ("nextSession".into(), Json::Num(self.next_session as f64)),
            ("tabs".into(), Json::Arr(tabs_json)),
        ]);
        std::fs::write(format!("{}/tabs.json", dir), doc.stringify()).ok();
    }
    fn restore(engine_port: u16) -> State {
        let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
        let path = format!("{}/.cache/blood-gui/tabs.json", home);
        let mut st = State { tabs: vec![Tab::new("gui-t0".into())], active_tab: 0, next_session: 1, engine_port, bookmarks: Vec::new(), history_log: Vec::new() };
        if let Some(Json::Arr(items)) = load_json_file("bookmarks.json") { st.bookmarks = items; }
        if let Some(Json::Arr(items)) = load_json_file("history.json") { st.history_log = items; }
        if let Ok(raw) = std::fs::read_to_string(&path) {
            if let Ok(doc) = Json::parse(&raw) {
                if let Some(Json::Arr(items)) = doc.get("tabs") {
                    let mut tabs: Vec<Tab> = Vec::new();
                    for it in items {
                        let mut tb = Tab::new(it.get("session").and_then(|v| v.as_str()).unwrap_or("gui-t0").to_string());
                        tb.hindex = it.get("hindex").and_then(|v| if let Json::Num(n) = v { Some(*n as i32) } else { None }).unwrap_or(-1);
                        if let Some(Json::Arr(hist)) = it.get("history") {
                            for h in hist {
                                let url = h.get("url").and_then(|v| v.as_str()).unwrap_or("").to_string();
                                let actions = match h.get("actions") { Some(Json::Arr(a)) => a.clone(), _ => Vec::new() };
                                if !url.is_empty() { tb.history.push(Snap { url, actions }); }
                            }
                        }
                        if tb.hindex >= tb.history.len() as i32 { tb.hindex = tb.history.len() as i32 - 1; }
                        if !tb.history.is_empty() { tabs.push(tb); }
                    }
                    if !tabs.is_empty() {
                        st.tabs = tabs;
                        st.active_tab = doc.get("activeTab").and_then(|v| if let Json::Num(n) = v { Some(*n as usize) } else { None }).unwrap_or(0).min(st.tabs.len() - 1);
                        st.next_session = doc.get("nextSession").and_then(|v| if let Json::Num(n) = v { Some(*n as u32) } else { None }).unwrap_or(st.tabs.len() as u32);
                    }
                }
            }
        }
        st
    }
    fn render(&mut self) {
        let snap = match self.current() { Some(s) => s, None => return };
        let port = self.engine_port;
        let session = self.tab().session.clone();
        let t0 = Instant::now();
        let find_expr = {
            let tb = self.tab();
            if tb.find_query.is_empty() { "null".to_string() } else { find_count_expr(&tb.find_query, tb.find_index) }
        };
        let mut req_map = vec![
            ("url".to_string(), Json::Str(snap.url.clone())),
            ("outputs".to_string(), Json::Arr(vec![Json::Str("screenshot".into()), Json::Str("text".into()), Json::Str("data".into())])),
            ("script".to_string(), Json::Str(DATA_SCRIPT.replace("__FIND_EXPR__", &find_expr))),
            ("session".to_string(), Json::Str(session)),
            ("wait_until".to_string(), Json::Str("load".into())),
            ("settle_ms".to_string(), Json::Num(300.0)),
            ("timeout_ms".to_string(), Json::Num(20000.0)),
            ("json".to_string(), Json::Bool(true)),
        ];
        let mut actions = snap.actions.clone();
        {
            let tb = self.tab();
            if !tb.find_query.is_empty() {
                actions.push(Json::Obj(vec![("evaluate".into(), Json::Str(find_script(&tb.find_query, tb.find_index)))]));
            }
        }
        if !actions.is_empty() {
            req_map.push(("actions".to_string(), Json::Arr(actions)));
        }
        let body = Json::Obj(req_map).stringify();
        let result = http_request(port, "POST", "/v1/render", Some(&body));
        let t = self.tab_mut();
        t.ms = t0.elapsed().as_millis();
        match result {
            Err(e) => { t.error = format!("engine: {}", e); }
            Ok(resp) => {
                match Json::parse(&resp) {
                    Err(e) => { t.error = format!("parse: {}", e); }
                    Ok(d) => {
                        if let Some(err) = d.get("error") {
                            t.error = err.get("message").and_then(|m| m.as_str()).unwrap_or("load failed").to_string();
                            t.shot = Vec::new(); t.text = String::new();
                            return;
                        }
                        t.error = String::new();
                        t.title = d.get("title").and_then(|x| x.as_str()).unwrap_or("").to_string();
                        let data = d.get("data").cloned().unwrap_or(Json::Null);
                        if let Some(shot) = data.get("screenshot") {
                            if let Some(b64) = shot.get("base64").and_then(|b| b.as_str()) {
                                t.shot = b64_decode(b64);
                            }
                        }
                        t.text = data.get("text").and_then(|x| x.as_str()).unwrap_or("").to_string();
                        t.active = None;
                        if let Some(inner) = data.get("data").and_then(|x| x.as_str()) {
                            if let Ok(ij) = Json::parse(inner) {
                                t.active = ij.get("active").and_then(|a| a.as_str()).map(|x| x.to_string());
                                if let Some(f) = ij.get("find") {
                                    t.find_count = f.get("count").and_then(|v| if let Json::Num(n) = v { Some(*n as i32) } else { None }).unwrap_or(0);
                                    let fi = f.get("index").and_then(|v| if let Json::Num(n) = v { Some(*n as i32) } else { None }).unwrap_or(-1);
                                    if fi >= 0 { t.find_index = fi; }
                                }
                            }
                        }
                        let final_url = d.get("url").and_then(|u| u.as_str()).unwrap_or(&snap.url).to_string();
                        if final_url != snap.url {
                            if snap.actions.is_empty() {
                                // Plain load redirect (e.g. example.com ->
                                // example.com/): canonicalize this snap in
                                // place. NOT a navigation — pushing a new
                                // snap here duplicates the page in history
                                // and Back appears to do nothing.
                                if let Some(cur) = t.history.get_mut(t.hindex as usize) {
                                    cur.url = final_url.clone();
                                }
                            } else {
                                // Navigation: fresh snapshot for the landed
                                // page, and the causing action leaves the
                                // source page so Back does not replay it.
                                if let Some(src) = t.history.get_mut(t.hindex as usize) {
                                    src.actions.pop();
                                }
                                let hi = t.hindex as usize;
                                t.history.truncate(hi + 1);
                                t.history.push(Snap { url: final_url.clone(), actions: Vec::new() });
                                t.hindex += 1;
                            }
                        }
                        t.url = final_url;
                    }
                }
            }
        }
        self.log_history();
    }
}

// ---------- engine management ----------
fn ensure_engine(engine_port: u16) {
    if http_request(engine_port, "GET", "/health", None).is_ok() { return; }
    let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
    let dir = format!("{}/.cache/blood-gui", home);
    std::fs::create_dir_all(&dir).ok();
    let path = format!("{}/blood-browser", dir);
    let need = match std::fs::metadata(&path) { Ok(m) => m.len() as usize != ENGINE.len(), Err(_) => true };
    if need {
        let tmp = format!("{}.tmp", path);
        std::fs::write(&tmp, ENGINE).expect("extract engine");
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o755)).ok();
        std::fs::rename(&tmp, &path).expect("install engine");
    }
    let log = std::fs::File::create(format!("{}/engine.log", dir)).ok();
    let mut cmd = std::process::Command::new(&path);
    cmd.args(["serve", "--host", "127.0.0.1", "--port", &engine_port.to_string()]);
    if let Some(l) = log { cmd.stdout(l.try_clone().unwrap()); cmd.stderr(l); }
    cmd.spawn().expect("spawn engine");
    for _ in 0..50 {
        std::thread::sleep(Duration::from_millis(200));
        if http_request(engine_port, "GET", "/health", None).is_ok() { return; }
    }
    eprintln!("warning: engine did not answer /health in 10s");
}

// ---------- HTTP server ----------
fn read_request(st: &mut TcpStream) -> Option<(String, String, HashMap<String, String>, String)> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 8192];
    let header_end;
    loop {
        let n = st.read(&mut chunk).ok()?;
        if n == 0 { return None; }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(pos) = find(&buf, b"\r\n\r\n") { header_end = pos + 4; break; }
        if buf.len() > 65536 { return None; }
    }
    let head = String::from_utf8_lossy(&buf[..header_end]).into_owned();
    let mut lines = head.lines();
    let first = lines.next()?;
    let mut parts = first.split_whitespace();
    let method = parts.next()?.to_string();
    let path = parts.next()?.to_string();
    let mut headers = HashMap::new();
    for line in lines {
        if let Some(c) = line.find(':') {
            headers.insert(line[..c].trim().to_lowercase(), line[c + 1..].trim().to_string());
        }
    }
    let len: usize = headers.get("content-length").and_then(|v| v.parse().ok()).unwrap_or(0);
    let mut body = buf[header_end..].to_vec();
    while body.len() < len {
        let n = st.read(&mut chunk).ok()?;
        if n == 0 { break; }
        body.extend_from_slice(&chunk[..n]);
    }
    body.truncate(len);
    Some((method, path, headers, String::from_utf8_lossy(&body).into_owned()))
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn respond(st: &mut TcpStream, code: &str, ctype: &str, body: &[u8]) {
    let head = format!("HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", code, ctype, body.len());
    st.write_all(head.as_bytes()).ok();
    st.write_all(body).ok();
}

fn handle(mut st: TcpStream, state: &Mutex<State>) {
    let (method, path, _headers, body) = match read_request(&mut st) { Some(r) => r, None => return };
    let path_only = path.split('?').next().unwrap_or("/").to_string();
    match (method.as_str(), path_only.as_str()) {
        ("GET", "/") => respond(&mut st, "200 OK", "text/html; charset=utf-8", GUI_HTML.as_bytes()),
        ("GET", "/shot.png") => {
            let s = state.lock().unwrap();
            respond(&mut st, "200 OK", "image/png", &s.tab().shot.clone());
        }
        ("GET", "/api/state") => {
            let s = state.lock().unwrap();
            respond(&mut st, "200 OK", "application/json", s.public().stringify().as_bytes());
        }
        ("POST", "/api/go") | ("POST", "/api/nav") | ("POST", "/api/reload") | ("POST", "/api/action")
        | ("POST", "/api/tab/new") | ("POST", "/api/tab/switch") | ("POST", "/api/tab/close")
        | ("POST", "/api/bookmarks/add") | ("POST", "/api/bookmarks/remove") | ("POST", "/api/history/clear")
        | ("POST", "/api/find") | ("POST", "/api/find/next") => {
            let parsed = Json::parse(&body).unwrap_or(Json::Obj(vec![]));
            let mut s = state.lock().unwrap();
            match path_only.as_str() {
                "/api/go" => {
                    let url = parsed.get("url").and_then(|u| u.as_str()).unwrap_or("").trim().to_string();
                    if !url.is_empty() {
                        let t = s.tab_mut();
                        let hi = t.hindex as usize;
                        t.history.truncate(hi + 1);
                        t.history.push(Snap { url, actions: Vec::new() });
                        t.hindex += 1;
                        s.render();
                    }
                }
                "/api/bookmarks/add" => {
                    let t = s.tab();
                    let url = parsed.get("url").and_then(|u| u.as_str()).unwrap_or(&t.url).to_string();
                    let title = parsed.get("title").and_then(|u| u.as_str()).unwrap_or(&t.title).to_string();
                    if !url.is_empty() && !s.bookmarks.iter().any(|b| b.get("url").and_then(|u| u.as_str()) == Some(url.as_str())) {
                        s.bookmarks.push(Json::Obj(vec![
                            ("title".into(), Json::Str(if title.is_empty() { url.clone() } else { title })),
                            ("url".into(), Json::Str(url)),
                            ("ts".into(), Json::Num(now_secs())),
                        ]));
                        s.persist_bookmarks();
                    }
                }
                "/api/bookmarks/remove" => {
                    let url = parsed.get("url").and_then(|u| u.as_str()).unwrap_or("").to_string();
                    s.bookmarks.retain(|b| b.get("url").and_then(|u| u.as_str()) != Some(url.as_str()));
                    s.persist_bookmarks();
                }
                "/api/history/clear" => {
                    s.history_log.clear();
                    s.persist_history();
                }
                "/api/find" => {
                    let q = parsed.get("query").and_then(|u| u.as_str()).unwrap_or("").to_string();
                    { let t = s.tab_mut(); t.find_query = q; t.find_index = 0; t.find_count = 0; }
                    s.render();
                }
                "/api/find/next" => {
                    let d = parsed.get("dir").and_then(|v| if let Json::Num(n) = v { Some(*n as i32) } else { None }).unwrap_or(1);
                    { let t = s.tab_mut(); if t.find_count > 0 { t.find_index += d; } }
                    s.render();
                }
                "/api/tab/new" => {
                    let url = parsed.get("url").and_then(|u| u.as_str()).unwrap_or("").trim().to_string();
                    let sess = format!("gui-t{}", s.next_session);
                    s.next_session += 1;
                    s.tabs.push(Tab::new(sess));
                    s.active_tab = s.tabs.len() - 1;
                    if !url.is_empty() {
                        let t = s.tab_mut();
                        t.history.push(Snap { url, actions: Vec::new() });
                        t.hindex = 0;
                        s.render();
                    }
                }
                "/api/tab/switch" => {
                    let idx = parsed.get("index").and_then(|v| if let Json::Num(n) = v { Some(*n as usize) } else { None }).unwrap_or(usize::MAX);
                    if idx < s.tabs.len() {
                        s.active_tab = idx;
                        s.render();
                    }
                }
                "/api/tab/close" => {
                    let idx = parsed.get("index").and_then(|v| if let Json::Num(n) = v { Some(*n as usize) } else { None }).unwrap_or(usize::MAX);
                    if idx < s.tabs.len() {
                        s.tabs.remove(idx);
                        if s.tabs.is_empty() {
                            let sess = format!("gui-t{}", s.next_session);
                            s.next_session += 1;
                            s.tabs.push(Tab::new(sess));
                            s.active_tab = 0;
                        } else {
                            if s.active_tab >= s.tabs.len() { s.active_tab = s.tabs.len() - 1; }
                            else if idx < s.active_tab { s.active_tab -= 1; }
                            s.render();
                        }
                    }
                }
                "/api/nav" => {
                    let d = parsed.get("dir").and_then(|v| if let Json::Num(n) = v { Some(*n as i32) } else { None }).unwrap_or(0);
                    let (ni, ok) = { let t = s.tab(); let ni = t.hindex + d; (ni, ni >= 0 && (ni as usize) < t.history.len()) };
                    if ok {
                        s.tab_mut().hindex = ni;
                        s.render();
                    }
                }
                "/api/reload" => s.render(),
                "/api/action" => {
                    let kind = parsed.get("kind").and_then(|k| k.as_str()).unwrap_or("").to_string();
                    let hi = s.tab().hindex;
                    if hi >= 0 {
                        let action: Option<Json> = match kind.as_str() {
                            "click_xy" => {
                                let x = parsed.get("x").and_then(|v| if let Json::Num(n) = v { Some(*n as i64) } else { None }).unwrap_or(0);
                                let y = parsed.get("y").and_then(|v| if let Json::Num(n) = v { Some(*n as i64) } else { None }).unwrap_or(0);
                                let js = format!("(()=>{{const e=document.elementFromPoint({},{});if(e){{e.click();if(e.focus)try{{e.focus()}}catch(_){{}}}}}})()", x, y);
                                Some(Json::Obj(vec![("evaluate".into(), Json::Str(js))]))
                            }
                            "type" => Some(Json::Obj(vec![
                                ("type".into(), Json::Str(parsed.get("selector").and_then(|v| v.as_str()).unwrap_or("input").to_string())),
                                ("text".into(), Json::Str(parsed.get("text").and_then(|v| v.as_str()).unwrap_or("").to_string())),
                            ])),
                            "press" => Some(Json::Obj(vec![("press".into(), Json::Str(parsed.get("key").and_then(|v| v.as_str()).unwrap_or("Enter").to_string()))])),
                            "evaluate" => Some(Json::Obj(vec![("evaluate".into(), Json::Str(parsed.get("script").and_then(|v| v.as_str()).unwrap_or("").to_string()))])),
                            "scroll" => {
                                let dy = parsed.get("dy").and_then(|v| if let Json::Num(n) = v { Some(*n) } else { None }).unwrap_or(600.0);
                                Some(Json::Obj(vec![("scroll".into(), Json::Obj(vec![("x".into(), Json::Num(0.0)), ("y".into(), Json::Num(dy))]))]))
                            }
                            _ => None,
                        };
                        if let Some(a) = action {
                            s.tab_mut().history[hi as usize].actions.push(a);
                            s.render();
                        }
                    }
                }
                _ => {}
            }
            s.persist();
            let out = s.public().stringify();
            respond(&mut st, "200 OK", "application/json", out.as_bytes());
        }
        _ => respond(&mut st, "404 Not Found", "text/plain", b"not found"),
    }
}

fn main() {
    let gui_port: u16 = std::env::var("BB_GUI_PORT").ok().and_then(|v| v.parse().ok()).unwrap_or(18731);
    let engine_port: u16 = std::env::var("BB_ENGINE_PORT").ok().and_then(|v| v.parse().ok()).unwrap_or(19231);
    ensure_engine(engine_port);
    let mut restored = State::restore(engine_port);
    restored.render();
    let state = std::sync::Arc::new(Mutex::new(restored));
    let listener = TcpListener::bind(("127.0.0.1", gui_port)).expect("bind gui port");
    println!("blood-gui on http://127.0.0.1:{} (engine :{})", gui_port, engine_port);
    for conn in listener.incoming() {
        if let Ok(st) = conn {
            let s = state.clone();
            std::thread::spawn(move || handle(st, &s));
        }
    }
}
