"""Scores a folder with the official olmocr-bench 0.4.27 test classes. Math needs a Chromium download, so math tests are counted as 0 (Docling also scores 0 there).
args: candidate_dir [--fail category] ; only scores PDFs that have an output file"""
import os,random,sys,json,pathlib,collections,functools
from concurrent.futures import ProcessPoolExecutor
from olmocr.bench.tests import load_single_test,BaselineTest
B=pathlib.Path(__file__).parent/"olmocr/bench_data"
def job(a):
    cat,pdf,md,tests=a;out=[]
    for d in tests:
        if d is None: t=BaselineTest(pdf=pdf,page=1,id=pdf+"_baseline",type="baseline")
        else: t=load_single_test(d)
        try: ok,why=t.run(md)
        except Exception as e: ok,why=False,"ERR "+repr(e)
        out.append(("baseline" if d is None else cat,bool(ok),t.id,why))
    return out
if __name__=="__main__":
    c=pathlib.Path(sys.argv[1]);J=[];have=0
    seen_base=collections.defaultdict(set);byp=collections.defaultdict(list)
    only=set(open(os.environ['LIST']).read().split()) if 'LIST' in os.environ else None
    for f in sorted(B.glob("*.jsonl")):
        for l in open(f):
            d=json.loads(l)
            byp[(f.stem,d["pdf"])].append(d)
    math=collections.Counter();done=set()
    for (cat,pdf),ts in byp.items():
        p=c/(pdf[:-4]+"_pg1_repeat1.md")
        if not p.exists() or (only and pdf not in only): continue
        md=p.read_text();has_base=any(t["type"]=="baseline" for t in ts)
        run=[t for t in ts if t["type"]!="math"];math[cat]+=len(ts)-len(run)
        if pdf not in done and not has_base: run.append(None)
        done.add(pdf);J.append((cat,pdf,md,run))
    R=collections.defaultdict(list);F=collections.defaultdict(list)
    with ProcessPoolExecutor(6) as ex:
        for o in ex.map(job,J,chunksize=8):
            for cat,ok,i,w in o:
                R[cat].append(ok)
                if not ok:F[cat].append((i,w))
    for k,n in math.items():
        if n:R[k]+= [False]*n
    doc={"arxiv_math":0.0,"baseline":99.1,"headers_footers":89.7,"long_tiny_text":68.6,"multi_column":73.8,"old_scans":25.1,"old_scans_math":0.0,"table_tests":70.9}
    tot=0
    print(f"{'category':18}{'ours':>7}{'docling*':>9}{'tests':>7}")
    for k in doc:
        s=100*sum(R[k])/len(R[k]) if R[k] else 0;tot+=s;print(f"{k:18}{s:7.1f}{doc[k]:9.1f}{len(R[k]):7}")
    print(f"{'MACRO':18}{tot/8:7.1f}{53.4:9.1f}   (pdfs {len(done)})")
    random.seed(0);b=sorted(sum(sum(random.choices(R[k],k=len(R[k])))/len(R[k]) if R[k] else 0 for k in doc)*100/8 for _ in range(300));print(f"95% range {b[7]:.1f} to {b[292]:.1f}")
    if "--fail" in sys.argv:
        for i,w in F[sys.argv[sys.argv.index('--fail')+1]][:25]: print(i,"|",w[:260].replace("\n"," "))
