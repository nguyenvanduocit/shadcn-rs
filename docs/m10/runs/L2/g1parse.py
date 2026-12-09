import re, statistics as st, sys

t = open(sys.argv[1]).read()
d = {b: {'1w': [], '1i': [], 'pw': [], 'pc': [], 'm': set()} for b in ('before', 'after')}
pat = r'(\d+) misses.*?\n.*?median\s+([\d.]+) ms, cpu\s+([\d.]+) ms.*?([\d.]+)M instr'
for blk in re.split(r'=== ', t)[1:]:
    b = blk.split()[0]
    one = re.search(r'cold, 1 thread.*?' + pat, blk, re.S)
    pool = re.search(r'cold, 7 threads.*?' + pat, blk, re.S)
    d[b]['m'].add((one.group(1), pool.group(1)))
    d[b]['1w'].append(float(one.group(2)))
    d[b]['1i'].append(float(one.group(4)))
    d[b]['pw'].append(float(pool.group(2)))
    d[b]['pc'].append(float(pool.group(3)))
m = st.median
print(t.splitlines()[0])
print(t.strip().splitlines()[-1])
for b in d:
    print(b, 'misses', d[b]['m'])
    for k, v in d[b].items():
        if k != 'm':
            print('  ', k, round(m(v), 3), [round(x, 2) for x in v])
B, A = d['before'], d['after']
print('instr x%.4f  1t wall x%.4f  pool wall x%.4f  pool cpu x%.4f  after pool wall %.3f ms' % (
    m(A['1i']) / m(B['1i']), m(A['1w']) / m(B['1w']), m(A['pw']) / m(B['pw']),
    m(A['pc']) / m(B['pc']), m(A['pw'])))
