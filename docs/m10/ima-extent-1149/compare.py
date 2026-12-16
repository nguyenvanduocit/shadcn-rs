"""IMA-EXTENT #1149: first box where gui's R5 boxes (gui.log) differ from Chrome 145 (chrome-<w>.json).

usage: python3 compare.py <dir>
Chrome's d446 controls are [ColumnWrap/FrGrid, FrGrid/ColumnWrap, seed 8, seed 1000045] at depth 128, preorder.
"""
import ast, json, sys

d = sys.argv[1]
names = ["Css(ColumnWrap)/Css(FrGrid)", "Css(FrGrid)/Css(ColumnWrap)", "seed 8", "seed 1000045"]
gui = {}
for line in open(f"{d}/gui.log"):
    if line.startswith("R5 boxes"):
        _, name, width, boxes = line.rstrip("\n").split("\t")
        gui[(name, width)] = ast.literal_eval(boxes)
for w, key in [("0", "Definite(0.0)"), ("400", "Definite(400.0)")]:
    chrome = json.load(open(f"{d}/chrome-{w}.json"))
    for i, name in enumerate(names):
        g = gui.get((name, key))
        if g is None:
            continue
        c = chrome[i]
        first = next((k for k, (a, b) in enumerate(zip(g, c)) if any(abs(x - y) > 1 / 64 + 1e-3 for x, y in zip(a, b))), None)
        print(f"{name} width {w}: {len(g)} gui boxes, {len(c)} chrome; first difference at {first}")
        if first is not None:
            for k in range(max(0, first - 2), min(len(g), first + 3)):
                print(f"  {k}: gui {g[k]} chrome {c[k]}")
            print(f"  root: gui {g[0]} chrome {c[0]}")
            bad = [k for k, (a, b) in enumerate(zip(g, c)) if any(abs(x - y) > 1 / 64 + 1e-3 for x, y in zip(a, b))]
            print(f"  {len(bad)} differ; the last ten (deepest in preorder):")
            for k in bad[-10:]:
                print(f"  {k}: gui {g[k]} chrome {c[k]}")
            sized = [k for k, (a, b) in enumerate(zip(g, c)) if any(abs(x - y) > 1 / 64 + 1e-3 for x, y in zip(a[2:], b[2:]))]
            print(f"  {len(sized)} differ in size; the last ten:")
            for k in sized[-10:]:
                print(f"  {k}: gui {g[k]} chrome {c[k]}")
