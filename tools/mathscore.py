"""Math tests with the official olmocr-bench comparison. Rendering reuses one browser page (same HTML, CSS and KaTeX calls as the official renderer) so it is quick.
args: candidate_dir list.txt [--fail N] [--verify N]"""
import sys,os,re,json,pathlib,pickle,hashlib,collections,random
os.environ.setdefault("PLAYWRIGHT_BROWSERS_PATH",os.path.expanduser("~/Library/Caches/ms-playwright" if sys.platform=="darwin" else "~/.cache/ms-playwright"))
S=pathlib.Path(__file__).parent; os.environ["HOME"]=str(S)
import olmocr.bench.katex.render as K, olmocr.bench.tests as T
from playwright.sync_api import sync_playwright
KD=pathlib.Path(K.__file__).parent; CF=S/"math_cache.pkl"
cache=pickle.load(open(CF,"rb")) if CF.exists() else {}
HTML="""<!DOCTYPE html><html><head><style>body{display:flex;justify-content:center;align-items:center;height:100vh;margin:0;background-color:white;color:black;}#equation-container{padding:0;font-size:24px;}</style></head><body><div id="equation-container"></div></body></html>"""
JS="""(eqs)=>eqs.map(eq=>{const c=document.getElementById("equation-container");c.innerHTML="";
try{katex.render(eq,c,{displayMode:true,throwOnError:true});}catch(e){return {err:e.message};}
const list=[];document.querySelectorAll('span').forEach(s=>{if(s.children.length===0&&/\\S/.test(s.textContent)){const r=s.getBoundingClientRect();list.push([s.textContent.trim(),r.x,r.y,r.width,r.height]);}});
const m=document.querySelector('.katex-mathml math');return {spans:list,mathml:m?m.outerHTML:""};})"""
def render_all(eqs):
    todo=[e for e in dict.fromkeys(eqs) if e not in cache]
    if not todo: return
    with sync_playwright() as p:
        b=p.chromium.launch();pg=b.new_context(viewport={"width":800,"height":400}).new_page()
        pg.set_content(HTML);pg.add_style_tag(path=str(KD/"katex.min.css"));pg.add_script_tag(path=str(KD/"katex.min.js"));pg.wait_for_load_state("networkidle")
        for i in range(0,len(todo),100):
            for e,r in zip(todo[i:i+100],pg.evaluate(JS,todo[i:i+100])): cache[e]=r
        b.close()
    t=CF.with_suffix(".%d"%os.getpid());pickle.dump(cache,open(t,"wb"));os.replace(t,CF)
def get(e,**k):
    r=cache[e]
    if "err" in r: return K.RenderedEquation(mathml=r["err"],spans=[],error=r["err"])
    return K.RenderedEquation(mathml=r["mathml"],spans=[K.SpanInfo(s[0],K.BoundingBox(*s[1:])) for s in r["spans"]])
def eqs(md):
    out=[]
    for p in (r"\\\((.+?)\\\)",r"\\\[(.+?)\\\]",r"\$\$(.+?)\$\$",r"\$(.+?)\$"):
        out+=[e.strip() for e in re.findall(p,md,re.DOTALL)];md=re.sub(p,"",md,flags=re.DOTALL)
    return out
def job(a):
    d,md=a;t=T.load_single_test(d);import signal
    def bail(*_): raise TimeoutError
    signal.signal(signal.SIGALRM,bail);signal.alarm(20)
    try: return bool(t.run(md)[0])
    except TimeoutError: return None
    finally: signal.alarm(0)
if __name__=="__main__":
    c=pathlib.Path(sys.argv[1]);only=set(open(sys.argv[2]).read().split());J=[];off=T.render_equation;T.render_equation=get
    for cat in ("arxiv_math","old_scans_math"):
        for l in open(S/"olmocr/bench_data"/(cat+".jsonl")):
            d=json.loads(l);p=c/(d["pdf"][:-4]+"_pg1_repeat1.md")
            if d["type"]=="math" and d["pdf"] in only and p.exists(): J.append((cat,d,p.read_text()))
    need=[d["math"] for _,d,_ in J]
    for md in {id(m):m for m in {j[1]["pdf"]:j[2] for j in J}.values()}.values(): need+=eqs(md)
    render_all(need)
    if "--verify" in sys.argv:
        random.seed(2);s=random.sample(need,int(sys.argv[sys.argv.index("--verify")+1]));bad=0
        for e in s:
            o,g=off(e,use_cache=False),get(e)
            bad+= (o.mathml!=g.mathml or [(x.text,round(x.bounding_box.x,1),round(x.bounding_box.y,1)) for x in o.spans]!=[(x.text,round(x.bounding_box.x,1),round(x.bounding_box.y,1)) for x in g.spans])
        print("verify: differs from official renderer",bad,"of",len(s))
    from multiprocessing import get_context
    with get_context("fork").Pool(4) as ex: R=ex.map(job,[(d,md) for _,d,md in J],chunksize=8)
    by=collections.defaultdict(list)
    for (cat,d,md),ok in zip(J,R): by[cat].append(bool(ok))
    for k,v in by.items(): print(f"{k:16}{100*sum(v)/len(v):6.1f}  tests {len(v)}")
    print("timeouts",sum(r is None for r in R),"| hypotheses that KaTeX rejects",sum("err" in cache[e] for e in need))
    json.dump({d["id"]:bool(ok) for (_,d,_),ok in zip(J,R)},open(c/"math.json","w"))
    if "--fail" in sys.argv:
        random.seed(int(os.environ.get("SEED",0)));F=[(d,md) for (cat,d,md),ok in zip(J,R) if not ok and cat==os.environ.get("CAT","arxiv_math")]
        import difflib
        for d,md in random.sample(F,min(len(F),int(sys.argv[sys.argv.index("--fail")+1]))):
            E=sorted(eqs(md),key=lambda x:-T.fuzz.ratio(x,d["math"]))
            print("\n",d["pdf"][11:],"\n  want",d["math"][:230].replace("\n"," "),"\n  best",(E[0][:260].replace("\n"," ") if E else None))
