"""Production lines of Rust sources: test modules (#[cfg(...test...)] mod x { ... }
and test fns) removed. Prints total, code (non-blank, non-comment) per file.
Usage: count_prod.py <label> <file>... ; reads files given as paths, or
'git:<rev>:<path>' read via git cat-file."""
import re, subprocess, sys

def read(spec):
    if spec.startswith("git:"):
        _, rev, path = spec.split(":", 2)
        r = subprocess.run(["git", "cat-file", "-p", f"{rev}:{path}"], capture_output=True, text=True)
        return r.stdout
    try:
        return open(spec).read()
    except FileNotFoundError:
        return ""

def strip_tests(src):
    lines = src.split("\n")
    out, i = [], 0
    while i < len(lines):
        l = lines[i].strip()
        if re.match(r"#\[cfg\(.*\btest\b.*\)\]$", l) or l == "#[test]":
            # skip attribute lines then the item
            j = i + 1
            while j < len(lines) and lines[j].strip().startswith("#["):
                j += 1
            if j < len(lines):
                item = lines[j].strip()
                if item.endswith(";"):
                    i = j + 1
                    continue
                depth, k, opened = 0, j, False
                while k < len(lines):
                    depth += lines[k].count("{") - lines[k].count("}")
                    if "{" in lines[k]:
                        opened = True
                    if opened and depth <= 0:
                        break
                    k += 1
                i = k + 1
                continue
        out.append(lines[i])
        i += 1
    return out

label, files = sys.argv[1], sys.argv[2:]
tt = tc = 0
for f in files:
    ls = strip_tests(read(f))
    code = [l for l in ls if l.strip() and not l.strip().startswith("//")]
    tt += len(ls); tc += len(code)
    print(f"{label} {f.split(':')[-1]}: {len(ls)} lines, {len(code)} code")
print(f"{label} TOTAL: {tt} lines, {tc} code")
