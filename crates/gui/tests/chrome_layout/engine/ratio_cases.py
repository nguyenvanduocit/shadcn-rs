"""D433/D434. Print ratio_cases.html to stdout, then capture engine/ratio_cases with layout.mjs."""
import sys
from itertools import combinations, product
from pathlib import Path

ROW = "display:flex;"
COL = ROW + "flex-direction:column;"
GRID = "display:grid;"
ABS = "position:absolute;left:0;top:0;"
PAIR = '<div style="height:50%"></div><div style="height:60px"></div>'
SMALL = '<div style="width:100px;height:10px"></div>'
WIDE = PAIR.replace("height:", "width:120px;height:")
TEXT = '<p>Hello world</p>'
rows = []
general_grid = []


def case(name, parent, style, kids=PAIR, tag="div", label=""):
    attrs = f'id="{name}"' + (f' data-factors="{label}"' if label else "")
    prop = f'style="aspect-ratio:2;{style}"'
    if tag == "img":
        w, h = kids
        src = f"data:image/svg+xml,%3Csvg%20xmlns='http://www.w3.org/2000/svg'%20width='{w}'%20height='{h}'/%3E"
        box = f'<img {prop} data-natural="{w}x{h}" src="{src}"/>'
    else:
        box = f'<{tag} {prop}>{kids}</{tag}>'
    if parent is not None:
        box = f'<div style="width:400px;{parent}">{box}</div>'
    # D434. Generate the implicit-track sweep as its own fixture.
    # All named general-grid review cases also run in the active suite.
    target = general_grid if label.startswith(("general ", "generalStart ")) else rows
    target.append(box.replace(" ", f" {attrs} ", 1))


# The two reviews, kept by name independently of the covering array.
W = "width:60px;"
MAX = "max-width:60px;"
H = "height:100px;"
PCT = "max-height:20%;"
case("absolute", H, ABS + W + MAX)
case("reverse", "", "height:30px;max-height:30px;", WIDE)
case("inner_row", "", ROW + W + MAX)
case("line", ROW, W + MAX)
case("wrap", ROW + "flex-wrap:wrap;height:75px;", W + MAX)
case("column", COL, COL + "max-height:20px;")
case("grid_pct", GRID + H, PCT)
case("inset_pct", H, ABS + "right:0;" + PCT)
case("pct", ROW, W + "height:50%;")
case("fit", H, ABS + PCT)
case("root_flex", None, COL + MAX)
case("root_grid", None, GRID + MAX)
start = GRID + "justify-items:start;"
column_start = COL + "align-items:flex-start;"
case("column_start", column_start, "", SMALL)
case("grid_start", start, "", SMALL)
case("absolute_block", H, ABS, SMALL)
case("absolute_flex", H, ABS + ROW, SMALL)
case("grid_start_text", start, "", "Hello world", "p")
case("grid_start_paragraph", start, "", TEXT)
case("column_start_text", column_start, "", "Hello world", "p")
case("root_fit_content", None, "width:fit-content;", SMALL)
for limit in ("20%", "20px"):
    case("grid_rows_" + limit, GRID + "grid-template-rows:100px;", "max-height:" + limit, "")
case("absolute_pct_max", H, "position:absolute;left:0;right:0;" + PCT, "")
case("absolute_pct_min", H, ABS + "min-height:30%;", "")
case("issue_1119", ROW + "height:40px;align-items:stretch;", "max-height:20px;", SMALL)

# Reconstruct the review's 12 placements x 4 displays x 23 variants.
parents = {
    "root": None, "block": "", "row": ROW, "start": ROW + "align-items:flex-start;",
    "stretch": ROW + H, "wrap": ROW + "flex-wrap:wrap;height:75px;",
    "column": COL, "columnStart": column_start, "columnFixed": COL + H,
    "tracks": GRID + "grid-template-columns:400px;", "absolute": H, "inset": H,
}
inner = {"block": "", "row": ROW, "column": COL, "grid": GRID}
sources = {"px": W, "percent": "width:15%;", "auto": "", "key": "width:fit-content;", "reverse": "height:30px;"}
limits = {"none": "", "below": "max-height:20px;", "equal": MAX, "above": "max-height:75px;",
          "percent": PCT, "zero": "min-height:0;", "min": "min-width:60px;", "inline": "max-width:15%;"}
contents = {"small": '<div style="width:20px;height:10px"></div>', "wide": SMALL,
            "tall": '<div style="height:60px"></div>', "pct": PAIR}
# Each placement supplies a different auto-width source. Both inset and
# block flow stretch implicitly. A column stretch is explicit (L2).
def source(ctx, width):
    if width != "auto":
        return width
    if ctx in ("column", "columnFixed"):
        return "explicit"
    if ctx in ("root", "block", "inset", "tracks", "general"):
        return "implicit"
    return "content"


def emit(name, ctx, width, limit, content, kind, sizing="border", scroll=False, pad=False):
    css = inner.get(kind, "display:block;") + sources[width] + limits[limit]
    if ctx in ("absolute", "inset"):
        css += ABS + ("right:0;" if ctx == "inset" else "")
    if pad:
        css += f"box-sizing:{sizing}-box;padding:6px;border-width:2px;"
    if scroll:
        css += "overflow:hidden;"
    tag = {"text": "p", "image": "img"}.get(kind, "div")
    kids = contents[content]
    if tag == "p":
        kids = {"small": "I", "wide": "Hello world", "tall": "Hi Hi Hi Hi Hi Hi Hi Hi"}[content]
    if tag == "img":
        kids = {"small": (20, 10), "wide": (100, 50), "tall": (20, 60)}[content]
    label = [ctx, source(ctx, width), limit, content, kind, sizing, str(int(scroll))]
    case(name, parents[ctx], css, kids, tag, " ".join(label))
    return tuple(label)


variants = [
    ("px", "none", "pct"), ("px", "equal", "pct"), ("px", "below", "pct"),
    ("px", "above", "pct"), ("px", "zero", "pct"), ("px", "percent", "pct"),
    ("px", "inline", "wide"), ("px", "min", "small"), ("px", "none", "tall"),
    ("percent", "none", "small"), ("percent", "equal", "pct"), ("percent", "zero", "pct"),
    ("auto", "none", "wide"), ("auto", "below", "small"), ("auto", "percent", "small"),
    ("reverse", "none", "wide"), ("reverse", "none", "small"), ("px", "none", "pct", "border", True),
    ("px", "none", "small", "content", False, True), ("px", "none", "small", "border", False, True),
    ("px", "equal", "tall", "content", True, True), ("px", "equal", "tall", "border", True, True),
    ("px", "zero", "small", "content", False, True),
]
labels = []
for ctx, kind, (i, variant) in product(parents, inner, enumerate(variants)):
    labels.append(emit(f"seed-{ctx}-{kind}-{i}", ctx, *variant[:3], kind, *variant[3:]))
assert len(labels) == 1104

parents.update({
    "rowFixed": ROW + H + "align-items:flex-start;",
    "tracksStart": GRID + "grid-template-columns:400px;justify-items:start;",
    "general": GRID, "generalStart": start,
})
# Fill uncovered triples of the four geometry factors and pairs of all
# seven. Auto width is constrained by the placement, as are leaf contents.
groups = list(combinations(range(7), 2)) + list(combinations(range(4), 3))


def keys(row):
    return {(cols, tuple(row[i] for i in cols)) for cols in groups}


seen = set().union(*(keys(row) for row in labels))


def cover(ctx, width, limit, content, kind, sizing, scroll):
    row = (ctx, source(ctx, width), limit, content, kind, sizing, str(int(scroll)))
    missing = keys(row) - seen
    if missing:
        labels.append(emit(f"cover-{len(labels)}", ctx, width, limit, content, kind, sizing, scroll, sizing == "content"))
        seen.update(missing)


for ctx, width, limit, content in product(parents, sources, limits, contents):
    cover(ctx, width, limit, content, "block", "border", False)
for ctx, width, limit, content, kind, sizing, scroll in product(
        parents, sources, limits, contents, [*inner, "text", "image"], ("border", "content"), (False, True)):
    if kind in ("text", "image") and content == "pct":
        continue
    cover(ctx, width, limit, content, kind, sizing, scroll)

# Check projections independently of the greedy construction.
for cols in groups:
    projected = {tuple(row[i] for i in cols) for row in labels}
    for values in product(*(sorted({row[i] for row in labels}) for i in cols)):
        required = dict(zip(cols, values))
        if 0 in required and 1 in required and required[1] not in {source(required[0], w) for w in sources}:
            continue
        if required.get(4) in ("text", "image") and required.get(3) == "pct":
            continue
        assert values in projected, (cols, values)

print("<!-- Generated by ratio_cases.py. Each direct child is one root. -->")
print('<div style="height:600px">')
if sys.argv[1:] == ["--general-grid"]:
    # Keep every no-template row of the original §9 matrix, including #1102.
    for line in Path(__file__).with_name("ratio_matrix.html").read_text().splitlines():
        if 'id="tracks-' in line:
            line = line.replace('id="tracks-', 'id="grid-')
            general_grid.append(line.replace(";grid-template-columns:400px", "").replace(";grid-template-columns:100px", ""))
    print(*general_grid, sep="\n")
else:
    assert len(sys.argv) == 1
    print(*rows, sep="\n")
print("</div>")
