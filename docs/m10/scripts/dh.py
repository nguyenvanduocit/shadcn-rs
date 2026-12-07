import json,sys
def load(p):
    d=json.load(open(p)); ft=d['ftbl']
    out={}
    for pp in d['pps']:
        key=tuple(ft[i] for i in pp['fs'][:40])
        a=out.setdefault(key,[0,0])
        a[0]+=pp.get('gb',0); a[1]+=pp.get('eb',0)
    return out
a=load(sys.argv[1]); b=load(sys.argv[2]); field=int(sys.argv[3])
rows=[]
for k in set(a)|set(b):
    da=a.get(k,[0,0])[field]; db=b.get(k,[0,0])[field]
    if db-da>0: rows.append((db-da,k))
rows.sort(reverse=True)
print("total delta", sum(r[0] for r in rows))
for d,k in rows[:12]:
    print("=====",d)
    for f in k:
        if any(s in f for s in ('gui::','primitives::','shadcn::','stress::')) : print("   ",f[:200])
