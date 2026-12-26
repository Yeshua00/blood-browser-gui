import json, urllib.request
def render(body):
    req=urllib.request.Request("http://127.0.0.1:19231/v1/render", data=json.dumps(body).encode(), headers={"Content-Type":"application/json"})
    try:
        return json.load(urllib.request.urlopen(req, timeout=60))
    except urllib.error.HTTPError as e:
        return {"httperror": e.code, "body": e.read().decode()[:400]}
base = {"url":"https://blood-lang.org","outputs":["screenshot","text","data"],"session":"probe5","wait_until":"load","settle_ms":300,"timeout_ms":20000,"json":True}
find = """(()=>{const q="blood";const want=0;
document.querySelectorAll('mark.__bbf').forEach(m=>{m.replaceWith(document.createTextNode(m.textContent))});
if(document.body)document.body.normalize();
if(!q||!document.body){window.__bbFind={count:0,index:-1};return;}
const ql=q.toLowerCase();
const walker=document.createTreeWalker(document.body,NodeFilter.SHOW_TEXT,{acceptNode:n=>n.nodeValue&&n.nodeValue.toLowerCase().includes(ql)?NodeFilter.FILTER_ACCEPT:NodeFilter.FILTER_REJECT});
const nodes=[];while(walker.nextNode())nodes.push(walker.currentNode);
let count=0;const marks=[];
for(const node of nodes){const text=node.nodeValue;const lower=text.toLowerCase();let last=0,idx;const frag=document.createDocumentFragment();
while((idx=lower.indexOf(ql,last))>=0){frag.appendChild(document.createTextNode(text.slice(last,idx)));const m=document.createElement('mark');m.className='__bbf';m.textContent=text.slice(idx,idx+q.length);m.style.background='#fcee0a';m.style.color='#000';frag.appendChild(m);marks.push(m);count++;last=idx+q.length;}
frag.appendChild(document.createTextNode(text.slice(last)));node.parentNode.replaceChild(frag,node);}
const index=count?((want%count)+count)%count:-1;
window.__bbFind={count:count,index:index};
marks.forEach((m,i)=>{if(i===index){m.style.background='#ff003c';m.style.color='#fff';m.scrollIntoView({block:'center'});}});
})()"""
b = dict(base); b["script"] = "JSON.stringify(window.__bbFind||null)"; b["actions"] = [{"evaluate": find}]
d = render(b)
print("full find:", (d.get("data") or {}).get("data"), "| err:", d.get("error") or d.get("httperror"), d.get("body",""))
mini = """(()=>{const ql='blood';const walker=document.createTreeWalker(document.body,NodeFilter.SHOW_TEXT,{acceptNode:n=>n.nodeValue&&n.nodeValue.toLowerCase().includes(ql)?NodeFilter.FILTER_ACCEPT:NodeFilter.FILTER_REJECT});let c=0;while(walker.nextNode()){c+=walker.currentNode.nodeValue.toLowerCase().split(ql).length-1;}window.__bbFind={count:c,index:0};})()"""
b = dict(base); b["script"] = "JSON.stringify(window.__bbFind||null)"; b["actions"] = [{"evaluate": mini}]
d = render(b)
print("walker count:", (d.get("data") or {}).get("data"), "| err:", d.get("error") or d.get("httperror"), d.get("body",""))
