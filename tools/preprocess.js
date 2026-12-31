// node preprocess.js <main .ssl> <out.ssw> [-DNAME ...] : small C preprocessor for mission source. -D__DEBUG keeps the log lines. -fixes=k04 puts in the fixes from fixes/k04.js.
const fs=require('fs'),path=require('path');const [,,main,out,...fl]=process.argv;const M=new Map();
const F=require('./fixes.js');let fixes=[];
for(const f of fl){if(f.startsWith('-fixes=')){fixes=F.load(f.slice(7));continue}const [k,v='1']=f.slice(2).split('=');M.set(k,{b:v})}
const res=[];const warn=new Set();
const TK=/"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|[A-Za-z_]\w*|\d[\w.]*|\s+|##|[^\s\w]/g;const tok=s=>s.match(TK)||[];
function strip(t){return t.replace(/"(?:\\.|[^"\\\n])*"|\/\*[\s\S]*?\*\/|\/\/[^\n]*/g,m=>m[0]==='"'?m:m.startsWith('/*')?' '+'\n'.repeat((m.match(/\n/g)||[]).length):'')}
function args(t,i){let j=i;while(j<t.length&&/^\s+$/.test(t[j]))j++;if(t[j]!=='(')return null;let d=0,a=[[]];for(;j<t.length;j++){const x=t[j];if(x==='('){if(d++)a.at(-1).push(x)}else if(x===')'){if(--d===0)return [a.map(z=>z.join('').trim()),j+1];a.at(-1).push(x)}else if(x===','&&d===1)a.push([]);else a.at(-1).push(x)}return 'open'}
function exp(s,hide=new Set()){const t=tok(s);let o='';for(let i=0;i<t.length;i++){const x=t[i];const m=/^[A-Za-z_]/.test(x)&&!hide.has(x)&&M.get(x);if(!m){o+=x;continue}
 const h=new Set(hide).add(x);if(!m.p){o+=exp(m.b,h);continue}const a=args(t,i+1);if(!a||a==='open'){o+=x;continue}
 const raw=a[0],ex=raw.map(z=>exp(z,hide));const bt=tok(m.b);let r='';for(let k=0;k<bt.length;k++){const y=bt[k];const pi=m.p.indexOf(y);let n=k+1;while(/^\s+$/.test(bt[n]||''))n++;let q=k-1;while(q>=0&&/^\s+$/.test(bt[q]))q--;
  if(y==='##'){r=r.trimEnd();while(/^\s+$/.test(bt[k+1]||''))k++;continue}
  if(y==='#'&&m.p.includes(bt[n])){r+='"'+(raw[m.p.indexOf(bt[n])]||'').replace(/[\\"]/g,'\\$&')+'"';k=n;continue}
  r+=pi<0?y:(bt[n]==='##'||bt[q]==='##')?(raw[pi]??''):(ex[pi]??'')}
 o+=exp(r,h);i=a[1]-1}return o}
const cond=e=>{e=e.replace(/defined\s*\(?\s*(\w+)\s*\)?/g,(_,n)=>M.has(n)?'1':'0');e=exp(e).replace(/[A-Za-z_]\w*/g,'0');try{return !!eval(e)}catch{warn.add('cond '+e);return false}};
const mainDir=path.dirname(main);const stackDirs=[];function find(d,f){for(const c of [d,...stackDirs.slice().reverse(),mainDir]){try{return find1(c,f)}catch(e){}}throw Error("missing "+f+" from "+d)}
function find1(d,f){let p=d;for(const s of f.replace(/\\/g,'/').split('/')){if(s==='..'||s==='.'){p=path.join(p,s);continue}const h=fs.readdirSync(p).find(z=>z.toLowerCase()===s.toLowerCase());if(!h)throw Error('missing '+f+' in '+d);p=path.join(p,h)}return p}
let pend='';function flush(){if(pend){res.push(exp(pend));pend=''}}
const bal=s=>{let d=0;for(const x of tok(s)){if(x==='(')d++;else if(x===')')d--}return d};
function run(f){stackDirs.push(path.dirname(f));try{run1(f)}finally{stackDirs.pop()}}
function run1(f){const L=strip(F.applyTo(path.basename(f),fs.readFileSync(f,'latin1'),fixes).replace(/\r/g,'').replace(/\\[ \t]*\n/g,' ')).split('\n');const st=[];const on=()=>st.every(z=>z.a);
 let ln=0;for(const l of L){ln++;M.set("__FILE__",{b:JSON.stringify(path.basename(f))});M.set("__LINE__",{b:String(ln)});const m=l.match(/^\s*#\s*(\w+)\s*(.*?)\s*$/);if(m){const [,d,r]=m;
  if(d==='ifdef'||d==='ifndef'||d==='if'){const v=on()&&(d==='if'?cond(r):M.has(r.split(/\s/)[0])===(d==='ifdef'));st.push({a:v,t:v,p:on()});continue}
  if(d==='elif'){const s=st.at(-1);s.a=false;const ok=st.slice(0,-1).every(z=>z.a);s.a=ok&&!s.t&&cond(r);s.t=s.t||s.a;continue}
  if(d==='else'){const s=st.at(-1);s.a=!s.t;s.t=true;continue}if(d==='endif'){st.pop();continue}
  if(!on())continue;flush();
  if(d==='include'){const n=r.match(/["<](.*?)[">]/)[1];run(find(path.dirname(f),n));continue}
  if(d==='define'){const z=r.match(/^(\w+)(\(([^)]*)\))?\s*([\s\S]*)$/);M.set(z[1],{p:z[2]!==undefined?z[3].split(',').map(q=>q.trim()).filter(Boolean):null,b:z[4].trim()});continue}
  if(d==='undef'){M.delete(r.trim());continue}if(d==='error')throw Error('#error '+r);continue}
  if(!on())continue;pend+=(pend?' ':'')+l;if(bal(pend)<=0)flush()}}
run(main);flush();fs.writeFileSync(out,res.filter(x=>x.trim()).join('\r\n')+'\r\n','latin1');if(warn.size)console.log([...warn].slice(0,5));
