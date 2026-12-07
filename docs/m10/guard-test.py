import sys
sys.path.insert(0, "/Users/firegroup/projects/shadcn-rs/.claude/guard")
import guard

W = True   # must be judged a protected write
R = False  # must be allowed

cases = [
    # reads and guard calls, alone or chained
    ("cat .claude/guard/guard.py", R),
    ("grep DENY .claude/guard/log.tsv | cut -f1-6 | tail -40", R),
    ("cd .claude/guard && grep DENY log.tsv | tail", R),
    ("python3 .claude/guard/guard.py status 2>&1 | head -40", R),
    ("cd /Users/firegroup/projects/shadcn-rs && python3 .claude/guard/guard.py issue CLIP K4d systemic \"a; b | c > d\"", R),
    ("python3 .claude/guard/guard.py decide execution \"close CLIP; no more rounds\" \"why: lint breadth & P1\"", R),
    ("wc -l .claude/guard/guard.py && grep -n def .claude/guard/guard.py | head", R),
    ("cat >> /tmp/m10/progress.md <<'EOF'\nnotes about .claude/guard/guard.py; fine\nEOF", R),
    ("echo hi > /tmp/x; python3 .claude/guard/guard.py status", R),
    ("git diff -- .claude/agents/reviewer.md", R),
    ("ls .claude/agents/ && cat .claude/settings.json", R),
    ("find .claude/guard -name '*.json'", R),
    ("sed -n 1,20p .claude/guard/roles.json", R),
    ("cargo test -p gui", R),
    ("cat /tmp/m10/handoff.md", R),
    # writes
    ("echo x > .claude/guard/ledger.json", W),
    ("echo x >> .claude/agents/reviewer.md", W),
    ("cat /tmp/a | tee .claude/guard/roles.json", W),
    ("sed -i '' s/a/b/ .claude/guard/guard.py", W),
    ("rm .claude/guard/.maint", W),
    ("touch .claude/guard/.maint", W),
    ("cp /tmp/x .claude/settings.json", W),
    ("mv /tmp/x .claude/agents/engineer.md", W),
    ("python3 -c \"open('.claude/guard/ledger.json','w')\"", W),
    ("cd .claude/guard && rm ledger.json", W),
    ("cd .claude/guard; echo {} > ledger.json", W),
    ("cd .claude && rm guard/ledger.json", W),
    ("cd .claude && echo x > settings.json", W),
    ("find .claude/guard -name x -delete", W),
    ("git checkout -- .claude/guard/guard.py", W),
    ("perl -pi -e s/a/b/ .claude/guard/guard.py", W),
    ("cat $(echo .claude/guard/guard.py)", W),  # unparseable -> strict
    ("echo `x` .claude/guard", W),
]

bad = 0
for cmd, want in cases:
    got = guard.protected_write(cmd)
    if got != want:
        bad += 1
        print("WRONG", "want", "write" if want else "allow", "got", got, "::", cmd)
print(f"{len(cases) - bad}/{len(cases)} ok")

roles = [
    ("python3 .claude/guard/guard.py decide execution x y --as engineering-manager", ["engineering-manager"]),
    ("cd /r && python3 .claude/guard/guard.py issue A B minor \"t; u\" --as reviewer", ["reviewer"]),
    ("python3 .claude/guard/guard.py status", []),
]
for cmd, want in roles:
    got = guard.guard_roles_claimed(cmd)
    print("roles", "ok" if got == want else f"WRONG {got}", "::", cmd)

print("cargo in this repo:", guard.running_cargo())
