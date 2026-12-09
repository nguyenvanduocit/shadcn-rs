# Inclusive and self samples per function on one thread of two macOS `sample`
# files, side by side. Usage: incl.py BEFORE AFTER THREAD [N]
# A function's inclusive count is counted once per stack (recursion not doubled).
import re, sys


def load(path, thread):
    lines = open(path).read().split('\n')
    start = next(i for i, l in enumerate(lines) if thread in l and 'Thread_' in l)
    rows = []
    for l in lines[start + 1:]:
        if 'Thread_' in l or not l.strip():
            break
        m = re.match(r'^([ +!:|]*)(\d+) (\S+)', l)
        if m:
            rows.append((len(m.group(1)), int(m.group(2)), short(m.group(3))))
    incl, slf = {}, {}
    stack = []  # (depth, name)
    for i, (d, n, f) in enumerate(rows):
        while stack and stack[-1][0] >= d:
            stack.pop()
        names = {s for _, s in stack}
        if f not in names:
            incl[f] = incl.get(f, 0) + n
        stack.append((d, f))
        kids, cd = 0, None
        for d2, n2, _ in rows[i + 1:]:
            if d2 <= d:
                break
            if cd is None:
                cd = d2
            if d2 == cd:
                kids += n2
        slf[f] = slf.get(f, 0) + n - kids
    return incl, slf


def short(f):
    f = re.sub(r'Cs[0-9A-Za-z]{11,13}_\d+', '', f)
    k = re.findall(r'\d+([a-z_][a-z_0-9]{2,})', f)
    return '.'.join(k[-3:]) if k else f[:40]


b_incl, b_self = load(sys.argv[1], sys.argv[3])
a_incl, a_self = load(sys.argv[2], sys.argv[3])
n = int(sys.argv[4]) if len(sys.argv) > 4 else 30
for title, b, a in (('inclusive', b_incl, a_incl), ('self', b_self, a_self)):
    print('==', title, 'before after diff')
    keys = sorted(set(b) | set(a), key=lambda k: -abs(a.get(k, 0) - b.get(k, 0)))
    for k in keys[:n]:
        print('%6d %6d %+6d  %s' % (b.get(k, 0), a.get(k, 0), a.get(k, 0) - b.get(k, 0), k))
