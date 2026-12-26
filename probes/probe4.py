import json, urllib.request
def render(body):
    req=urllib.request.Request("http://127.0.0.1:19231/v1/render", data=json.dumps(body).encode(), headers={"Content-Type":"application/json"})
    try:
        return json.load(urllib.request.urlopen(req, timeout=60))
    except urllib.error.HTTPError as e:
        return {"httperror": e.code, "body": e.read().decode()[:300]}
# 1: trivial action on blood-lang.org
b = {"url":"https://blood-lang.org","outputs":["data"],"session":"pf","wait_until":"load","settle_ms":300,"timeout_ms":20000,"json":True,
     "script":"document.title","actions":[{"evaluate":"document.title='ZZZ'"}]}
d = render(b); print("blood-lang title action:", (d.get("data") or {}).get("data"), "| err:", d.get("error") or d.get("httperror"), d.get("body",""))
# 2: window var action on blood-lang.org
b = {"url":"https://blood-lang.org","outputs":["data"],"session":"pg","wait_until":"load","settle_ms":300,"timeout_ms":20000,"json":True,
     "script":"JSON.stringify(window.__bbFind||null)","actions":[{"evaluate":"window.__bbFind={count:9,index:1}"}]}
d = render(b); print("blood-lang window var:", (d.get("data") or {}).get("data"), "| err:", d.get("error") or d.get("httperror"), d.get("body",""))
# 3: recursive find on example.com
find2 = """(()=>{try{
const q="example";const ql=q.toLowerCase();
const nodes=[];const stack=[document.body];
while(stack.length){const n=stack.pop();if(!n)continue;if(n.nodeType===3){if(n.nodeValue&&n.nodeValue.toLowerCase().includes(ql))nodes.push(n);}else{const ch=n.childNodes||[];for(let i=ch.length-1;i>=0;i--)stack.push(ch[i]);}}
let count=0;for(const node of nodes){count+=node.nodeValue.toLowerCase().split(ql).length-1;}
window.__bbFind={count:count,index:0};
}catch(e){window.__bbFind={count:-1,error:String(e)};}})()"""
b = {"url":"https://example.com","outputs":["data"],"session":"ph","wait_until":"load","settle_ms":200,"timeout_ms":20000,"json":True,
     "script":"JSON.stringify(window.__bbFind||null)","actions":[{"evaluate":find2}]}
d = render(b); print("example recursive find:", (d.get("data") or {}).get("data"), "| err:", d.get("error") or d.get("httperror"), d.get("body",""))
