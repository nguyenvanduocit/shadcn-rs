"""Per-symbol instruction diff of two ima-edge-profile.py logs: python3 ima-extent-profdiff.py OFF AFTER"""
import sys, re
def load(p):
    d = {}
    for l in open(p):
        parts = l.rstrip('\n').split('\t')
        if len(parts) == 2 and parts[0].isdigit():
            d[parts[1]] = d.get(parts[1], 0) + int(parts[0])
    return d
o, a = load(sys.argv[1]), load(sys.argv[2])
print('total', sum(o.values()), sum(a.values()), sum(a.values()) - sum(o.values()))
rows = sorted(((a.get(k, 0) - o.get(k, 0), k) for k in set(a) | set(o)), key=lambda x: -abs(x[0]))[:30]
for d, k in rows:
    short = re.sub(r'Cs[0-9A-Za-z]+_', '', k)
    print(f"{d:>11} {o.get(k,0):>11} {a.get(k,0):>11} {short[:110]}")
