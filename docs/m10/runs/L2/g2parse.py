# G2 (D092) from docs/m10/runs/L2/g2-setN: per scene, median over the runs of
# the drawing-frame CPU p50, pool vs one thread, before vs after; PASS/FAIL
# and steady allocations; user CPU of each whole run.
import re, statistics as st, sys, glob, os
d = sys.argv[1]
runs = {}
for f in sorted(glob.glob(f'{d}/*.log')):
    b, t, i = os.path.basename(f)[:-4].split('-')
    text = open(f).read()
    scenes = {}
    for blk in re.split(r'\n(?=[a-z0-9]+: )', text):
        m = re.match(r'([a-z0-9]+): ', blk)
        if not m:
            continue
        name = m.group(1)
        p50 = re.search(r'drawing frames ×\d+\s+cpu p50 ([\d.]+)ms', blk)
        alloc = re.search(r'steady allocations p50 (\d+)\s+p95 (\d+)\s+max (\d+)', blk)
        verdict = 'PASS' if re.search(r'^\s+PASS', blk, re.M) else ('FAIL' if 'FAIL' in blk else '?')
        scenes[name] = (float(p50.group(1)) if p50 else None, alloc.groups() if alloc else None, verdict)
    user = re.search(r'^user ([\d.]+)', text, re.M)
    real = re.search(r'^real ([\d.]+)', text, re.M)
    runs.setdefault((b, t), []).append((scenes, float(user.group(1)) if user else None, float(real.group(1)) if real else None))
names = sorted({n for v in runs.values() for s, _, _ in v for n in s})
def med(b, t, n):
    xs = [s[n][0] for s, _, _ in runs.get((b, t), []) if n in s and s[n][0] is not None]
    return st.median(xs) if xs else None
print(f"{'scene':10} {'bef 1t':>8} {'bef pool':>8} {'aft 1t':>8} {'aft pool':>8}  a:pool<=1t*1.1+.5  b:1t<=bef*1.1+.5  verdicts  allocs(before/after)")
bad = []
for n in names:
    b1, bp, a1, ap = med('before', 'one', n), med('before', 'pool', n), med('after', 'one', n), med('after', 'pool', n)
    if None in (b1, bp, a1, ap):
        continue
    ga = ap <= a1 * 1.10 + 0.5
    gb = a1 <= b1 * 1.10 + 0.5
    verd = {k: sorted({s[n][2] for s, _, _ in v if n in s}) for k, v in runs.items()}
    al = {k: sorted({s[n][1] for s, _, _ in v if n in s and s[n][1]}) for k, v in runs.items()}
    flip = any('FAIL' in verd[(b, t)] for b, t in verd if b == 'after') and not any('FAIL' in verd[(b, t)] for b, t in verd if b == 'before')
    print(f"{n:10} {b1:8.2f} {bp:8.2f} {a1:8.2f} {ap:8.2f}  {'ok' if ga else 'FAIL':>4}  {'ok' if gb else 'FAIL':>4}  {'PASS->FAIL' if flip else 'same'}  {al[('before','pool')]}/{al[('after','pool')]}")
    if not (ga and gb) or flip:
        bad.append(n)
for k, v in sorted(runs.items()):
    print(k, 'user', [u for _, u, _ in v], 'real', [r for _, _, r in v])
print('failing:', bad)
