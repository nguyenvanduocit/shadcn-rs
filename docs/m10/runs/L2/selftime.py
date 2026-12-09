# Self samples per function on one thread of a macOS `sample` call tree,
# below the first frame matching ROOT. Usage: selftime.py FILE THREAD ROOT
import re, sys
path, thread, root = sys.argv[1], sys.argv[2], sys.argv[3]
lines = open(path).read().split('\n')
start = next(i for i, l in enumerate(lines) if thread in l and 'Thread_' in l)
rows = []
for l in lines[start + 1:]:
    if 'Thread_' in l or not l.strip():
        break
    m = re.match(r'^([ +!:|]*)(\d+) (\S+)', l)
    if m:
        rows.append((len(m.group(1)), int(m.group(2)), m.group(3)))
def short(f):
    f = re.sub(r'Cs[0-9A-Za-z]{11,13}_\d+', '', f)
    k = re.findall(r'\d+([a-z_][a-z_0-9]{2,})', f)
    return '.'.join(k[:3]) if k else f[:40]
selfs, inside, rdepth = {}, False, None
for i, (d, n, f) in enumerate(rows):
    if not inside:
        if re.search(root, f):
            inside, rdepth = True, d
        else:
            continue
    elif d <= rdepth:
        break
    kids = 0
    for d2, n2, _ in rows[i + 1:]:
        if d2 <= d:
            break
        if kids == 0 or d2 == first:
            pass
    # children: next rows deeper than d until depth back to d; direct children have minimal depth
    child_depth = None
    kids = 0
    for d2, n2, _ in rows[i + 1:]:
        if d2 <= d:
            break
        if child_depth is None:
            child_depth = d2
        if d2 == child_depth:
            kids += n2
    s = short(f)
    selfs[s] = selfs.get(s, 0) + n - kids
for k, v in sorted(selfs.items(), key=lambda x: -x[1])[:int(sys.argv[4]) if len(sys.argv) > 4 else 25]:
    print(v, k)
