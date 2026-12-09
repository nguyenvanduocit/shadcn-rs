# Self samples per source line on one thread of a macOS `sample` file, below
# frames matching ROOT and outside frames matching SKIP. Usage:
# lines.py FILE THREAD ROOT SKIP [N]
import re, sys

path, thread, root, skip = sys.argv[1:5]
n_out = int(sys.argv[5]) if len(sys.argv) > 5 else 30
lines = open(path).read().split('\n')
start = next(i for i, l in enumerate(lines) if thread in l and 'Thread_' in l)
rows = []
for l in lines[start + 1:]:
    if 'Thread_' in l or not l.strip():
        break
    m = re.match(r'^([ +!:|]*)(\d+) (\S+).*?(\S+\.rs:\d+)?\s*$', l)
    if m:
        rows.append((len(m.group(1)), int(m.group(2)), m.group(3), m.group(4) or '?'))
out = {}
stack = []
for i, (d, n, f, at) in enumerate(rows):
    while stack and stack[-1][0] >= d:
        stack.pop()
    stack.append((d, f))
    names = [s for _, s in stack]
    if not any(re.search(root, s) for s in names) or any(re.search(skip, s) for s in names):
        continue
    kids, cd = 0, None
    for d2, n2, _, _ in rows[i + 1:]:
        if d2 <= d:
            break
        if cd is None:
            cd = d2
        if d2 == cd:
            kids += n2
    k = re.findall(r'\d+([a-z_][a-z_0-9]{2,})', re.sub(r'Cs[0-9A-Za-z]{11,13}_\d+', '', f))
    key = ('.'.join(k[-2:]) if k else f[:30]) + ' ' + at
    out[key] = out.get(key, 0) + n - kids
print('total', sum(out.values()))
for k, v in sorted(out.items(), key=lambda x: -x[1])[:n_out]:
    print(v, k)
