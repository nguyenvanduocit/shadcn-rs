[guard:K4d r5] Review round 4 failed. Read docs/m10/runs/K4d/r5-findings.md, then fix at the root cause, each with a regression test that fails without the fix.

End of session: write docs/m10/runs/K4d/r5-report.json and stop. The supervisor reads only this file; chat text does not count.
```json
{"status": "done" | "blocked" | "handoff", "summary": "...", "claims": ["one per change, with test names"], "files": ["every file you changed"], "tests": ["test targets you ran and their result"], "failure_classes": ["failure classes you covered"], "blocked_reason": "only when blocked"}
```
Use `blocked` when you need a decision you do not own (scope, architecture, a path another task holds); say who owns it.