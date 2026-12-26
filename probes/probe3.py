import json, urllib.request
def render(body):
    req=urllib.request.Request("http://127.0.0.1:19231/v1/render", data=json.dumps(body).encode(), headers={"Content-Type":"application/json"})
    try:
        return json.load(urllib.request.urlopen(req, timeout=60))
    except urllib.error.HTTPError as e:
        return {"httperror": e.code, "body": e.read().decode()[:300]}
base = {"url":"https://blood-lang.org","outputs":["data"],"wait_until":"load","settle_ms":300,"timeout_ms":20000,"json":True}
find2 = """(()=>{try{
const q="blood";const want=0;const ql=q.toLowerCase();
document.querySelectorAll('mark.__bbf').forEach(m=>{m.replaceWith(document.createTextNode(m.textContent))});
if(document.body)document.body.normalize();
const nodes=[];const stack=[document.body];
while(stack.length){const n=stack.pop();if(!n)continue;if(n.nodeType===3){if(n.nodeValue&&n.nodeValue.toLowerCase().includes(ql))nodes.push(n);}else{const ch=n.childNodes||[];for(let i=ch.length-1;i>=0;i--)stack.push(ch[i]);}}
let count=0;const marks=[];
for(const node of nodes){const text=node.nodeValue;const lower=text.toLowerCase();let last=0,idx;const frag=document.createDocumentFragment();
while((idx=lower.indexOf(ql,last))>=0){frag.appendChild(document.createTextNode(text.slice(last,idx)));const m=document.createElement('mark');m.className='__bbf';m.textContent=text.slice(idx,idx+q.length);m.style.background='#fcee0a';m.style.color='#000';frag.appendChild(m);marks.push(m);count++;last=idx+q.length;}
frag.appendChild(document.createTextNode(text.slice(last)));node.parentNode.replaceChild(frag,node);}
const index=count?((want%count)+count)%count:-1;
window.__bbFind={count:count,index:index};
marks.forEach((m,i)=>{if(i===index){m.style.background='#ff003c';m.style.color='#fff';m.scrollIntoView({block:'center'});}});
}catch(e){window.__bbFind={count:-1,error:String(e)};}})()"""
b = dict(base); b["session"]="pe"; b["script"]="JSON.stringify(window.__bbFind||null)"; b["actions"]=[{"evaluate":find2}]
d = render(b); print("recursive find:", (d.get("data") or {}).get("data"), "| err:", d.get("error") or d.get("httperror"), d.get("body",""))
