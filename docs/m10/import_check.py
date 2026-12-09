"""Static pre-check for coder batches: every name imported from gui/primitives/shadcn/crate
must be declared `pub` somewhere in that crate. Read-only. Usage: python3 import_check.py <filelist>"""
import re, sys, os, glob

ROOTS = {'gui': 'crates/gui/src', 'primitives': 'crates/primitives/src', 'shadcn': 'crates/shadcn/src',
         'crate': 'crates/chatcn/src', 'chatcn': 'crates/chatcn/src'}
decl = {}
for k, r in ROOTS.items():
    names = set()
    for p in glob.glob(r + '/**/*.rs', recursive=True):
        s = open(p, errors='ignore').read()
        names |= set(re.findall(r'pub(?:\([^)]*\))?\s+(?:async\s+)?(?:const\s+)?(?:unsafe\s+)?(?:fn|struct|enum|const|type|trait|static|mod|macro_rules!?)\s+(\w+)', s))
        names |= set(re.findall(r'pub use [^;]*?\bas (\w+)', s))
        names |= set(re.findall(r'macro_rules!\s+(\w+)', s))
        for m in re.finditer(r'pub use ([^;]*);', s):
            names |= set(re.findall(r'(\w+)\s*(?:[,}]|$)', m.group(1)))
    decl[k] = names


def leaves(tree):
    """Yield leaf names of a use tree string."""
    tree = re.sub(r'\s+as\s+\w+', '', tree)
    tree = re.sub(r'\s+', '', tree)
    out = []
    def walk(t):
        depth = 0; parts = []; cur = ''
        for c in t:
            if c == '{': depth += 1
            if c == '}': depth -= 1
            if c == ',' and depth == 0: parts.append(cur); cur = ''
            else: cur += c
        parts.append(cur)
        for p in parts:
            if not p: continue
            if '{' in p:
                i = p.index('{'); walk(p[i + 1:-1])
            else:
                out.append(p.split('::')[-1])
    walk(tree)
    return out

bad = 0
for path in open(sys.argv[1]).read().split():
    if not path.endswith('.rs'): continue
    s = open(path).read()
    for m in re.finditer(r'^\s*(?:pub(?:\([^)]*\))?\s+)?use\s+(gui|primitives|shadcn|crate|chatcn)::([^;]*);', s, re.M):
        root, tree = m.group(1), m.group(2)
        for leaf in leaves(tree):
            if leaf in ('self', '*', ''): continue
            if leaf not in decl[root]:
                line = s[:m.start()].count('\n') + 1
                print(f'{path}:{line}: {root}::...::{leaf} not found'); bad += 1
print('suspects:', bad)
