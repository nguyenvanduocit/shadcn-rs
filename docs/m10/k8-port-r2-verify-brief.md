# K8-PORT round 2: verify only

Read `docs/m10/k8-port-r2-brief.md` and the "Round 2" section of `docs/m10/k8-port-r1-report.md`.

## Check

1. **Rerun your five round-1 probes** against the ported tests. For each, mark FIXED or NOT FIXED, and say whether the ported test asserts what the original asserted:
   1. structural fault recovery (`dispatch_turn`);
   2. `show` write refusal on mount and after invalidation;
   3. a same-frame sibling effect;
   4. the parent keeping its output after a child effect panics;
   5. the cold check continuing after a dependency-free fault.
2. **The delete list now has three entries.** For each one, does its behaviour truly not exist on run-once? Name any entry where it does.
3. **`shadcn/src/part.rs`.** Only the three unused helpers were removed: `bind_field`, `part_root` and `part_at`.

## Rules

- Read-only.
- Name any PoC `poc_<tag>.rs`, and delete it before you reply.
- Run each check plain and with `GUI_COLD_CHECK=1`.
- Verdict: PASS, or FAIL with the item, the code path and the repro you ran.
- Raise a new IMPORTANT finding only if round 2 caused it, and only with a repro you ran.
- Write `docs/m10/k8-port-r2-codex.md`.
