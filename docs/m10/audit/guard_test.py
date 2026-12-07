import importlib.util

spec = importlib.util.spec_from_file_location("g", "/Users/firegroup/projects/shadcn-rs/.claude/guard/guard.py")
g = importlib.util.module_from_spec(spec)
spec.loader.exec_module(g)
cases = {
    "sed -i '' 's/a/b/' crates/gui/src/lib.rs": 1,
    "cat > crates/gui/tests/x.rs <<'EOF'\nfn a(){}\nEOF": 1,
    "git stash": 1,
    "git -C /x stash pop": 1,
    "git reset --hard HEAD": 1,
    "git checkout -- crates/gui/src/a.rs": 1,
    "git restore crates/gui/src/a.rs": 1,
    "git reset -q -- crates/gui/tests/a.rs": 0,
    "git add -A && git commit -q -F /tmp/m.txt": 0,
    "git checkout -b k4f": 0,
    "cargo test -p gui > /tmp/m10/log.txt 2>&1": 0,
    "cat > /tmp/m10/x.rs <<EOF\nEOF": 0,
    "sed -n 1,20p crates/gui/src/lib.rs": 0,
    "echo x >> docs/adr/0026.md": 1,
    "echo x >> /tmp/m10/progress.md": 0,
    "rm -f crates/gui/tests/repro_x.rs": 0,
    "tee crates/gui/src/a.rs < /tmp/a": 1,
    "grep -n 'git stash' docs/x.md": 0,
}
bad = 0
for c, e in cases.items():
    r = bool(g.shell_source_write(c))
    bad += r != e
    print("OK " if r == e else "BAD", e, repr(c[:45]), g.shell_source_write(c))
print("bench", bool(g.BENCH_RE.search("crates/shadcn/bench.sh")), bool(g.BENCH_RE.search("cargo test -p gui")))
print("BAD COUNT", bad)
