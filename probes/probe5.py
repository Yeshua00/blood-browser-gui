import json, urllib.request, base64, hashlib
def render(body):
    req=urllib.request.Request("http://127.0.0.1:19231/v1/render", data=json.dumps(body).encode(), headers={"Content-Type":"application/json"})
    try:
        return json.load(urllib.request.urlopen(req, timeout=60))
    except urllib.error.HTTPError as e:
        return {"httperror": e.code, "body": e.read().decode()[:300]}
findscript = """(()=>{try{
const q="blood";const want=0;const ql=q.toLowerCase();
const nodes=[];const stack=[document.body];
while(stack.length){const n=stack.pop();if(!n)continue;if(n.nodeType===3){if(n.nodeValue&&n.nodeValue.toLowerCase().includes(ql))nodes.push(n);}else{const ch=n.childNodes||[];for(let i=ch.length-1;i>=0;i--)stack.push(ch[i]);}}
let count=0;const marks=[];
for(const node of nodes){const text=node.nodeValue;const lower=text.toLowerCase();let last=0,idx;const frag=document.createDocumentFragment();
while((idx=lower.indexOf(ql,last))>=0){frag.appendChild(document.createTextNode(text.slice(last,idx)));const m=document.createElement('mark');m.className='__bbf';m.textContent=text.slice(idx,idx+q.length);m.style.background='#fcee0a';m.style.color='#000';frag.appendChild(m);marks.push(m);count++;last=idx+q.length;}
frag.appendChild(document.createTextNode(text.slice(last)));node.parentNode.replaceChild(frag,node);}
const index=count?((want%count)+count)%count:-1;
marks.forEach((m,i)=>{if(i===index){m.style.background='#ff003c';m.style.color='#fff';m.scrollIntoView({block:'center'});}});
return JSON.stringify({count:count,index:index});
}catch(e){return JSON.stringify({count:-1,error:String(e)});}})()"""
base = {"url":"https://blood-lang.org","outputs":["screenshot","data"],"wait_until":"load","settle_ms":300,"timeout_ms":20000,"json":True}
b = dict(base); b["session"]="pi"; b["script"]=findscript
d = render(b)
print("script-find data:", (d.get("data") or {}).get("data"), "| err:", d.get("error") or d.get("httperror"))
shot1 = (d.get("data") or {}).get("screenshot",{}).get("base64","")
b = dict(base); b["session"]="pj"; b["script"]="JSON.stringify({count:0})"
d = render(b)
shot2 = (d.get("data") or {}).get("screenshot",{}).get("base64","")
h = lambda s: hashlib.md5(base64.b64decode(s)).hexdigest()[:10] if s else "none"
print("shot with marks:", h(shot1), len(shot1), "| shot plain:", h(shot2), len(shot2), "| differ:", shot1 != shot2)
