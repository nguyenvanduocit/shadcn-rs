"""IMA-EXTENT diagnostic: per extent chain, the deepest levels at which a length leaves +-2^25.

Reads the output of `IMA_EXTENT_REPORT=1 cargo test ... depth::extent_producers -- --nocapture`.
Columns: raw question, caller/projected/source, answer size, answer lines, pair, margins, overflow, box.
"""
import re, sys
E = 33554432.0
NAMES = ["raw", "proj", "size", "lines", "pair", "margin", "overflow", "box"]
chains = []
for line in open(sys.argv[1]):
    line = line.rstrip("\n")
    if line.startswith("extent chain"):
        chains.append([line, []])
    elif chains and re.match(r"^\d+\t", line):
        lv, kind, own, kids = line.split("\t")
        f = lambda s: [float(x) for x in s.strip("[]").split(", ")]
        chains[-1][1].append((int(lv), kind, f(own), f(kids)))
for name, rows in chains:
    print(name)
    big = [r for r in rows if max(r[2]) > E]
    if not big:
        print("  bounded")
        continue
    deepest = max(r[0] for r in big)
    for lv, kind, own, kids in rows:
        if deepest - 3 <= lv <= deepest + 1:
            o = " ".join(f"{n}={v:.4g}" for n, v in zip(NAMES, own) if v > E)
            k = " ".join(f"{n}={v:.4g}" for n, v in zip(NAMES, kids) if v > E)
            print(f"  {lv} {kind:18} own[{o}] kids[{k}]")
