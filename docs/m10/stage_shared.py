# Stage crates/chatcn/src/gallery/mod.rs and crates/chatcn/tests/it/main.rs as HEAD plus the wiring lines of the
# named categories only, so verified batches commit one by one while other batches' wiring stays unstaged.
# Usage: python3 docs/m10/stage_shared.py commerce [settings ...]   (coordination helper, not committed)
import re
import subprocess
import sys

cats = sys.argv[1:]


def head(p):
    return subprocess.run(["git", "show", f"HEAD:{p}"], capture_output=True, text=True, check=True).stdout


def stage(p, text):
    blob = subprocess.run(["git", "hash-object", "-w", "--stdin"], input=text, capture_output=True, text=True,
                          check=True).stdout.strip()
    mode = subprocess.run(["git", "ls-files", "-s", p], capture_output=True, text=True, check=True).stdout.split()[0]
    subprocess.run(["git", "update-index", "--cacheinfo", f"{mode},{blob},{p}"], check=True)


p = "crates/chatcn/src/gallery/mod.rs"
h = head(p)
hl = set(h.split("\n"))
lines = open(p).read().split("\n")
out, i = [], 0
while i < len(lines):
    line = lines[i]
    m = re.match(r"pub mod (\w+);$", line)
    if m and line not in hl:
        if m.group(1) in cats:
            out.append(line)
        i += 1
        continue
    if line.strip() == "Category {" and i + 3 < len(lines):
        block = lines[i:i + 4]
        t = re.search(r"pages: (\w+)::PAGES", block[2])
        cat = t.group(1) if t else None
        if cat and f"pub mod {cat};" not in h:
            if cat in cats:
                out.extend(block)
            i += 4
            continue
    out.append(line)
    i += 1
stage(p, "\n".join(out))

p = "crates/chatcn/tests/it/main.rs"
hl = set(head(p).split("\n"))
out = []
for line in open(p).read().split("\n"):
    m = re.match(r"mod (\w+);$", line)
    if m and line not in hl and not any(m.group(1) == c or m.group(1).startswith(c + "_") for c in cats):
        continue
    out.append(line)
stage(p, "\n".join(out))
