# SNAPSHOT-READ round 1: brief (engine lane, cap 3)

**Decision.** D158 (`docs/decisions.tsv`) amends how D151 detects stale reads. Review showed that the `GUI_COLD_CHECK` cold check cannot see a stale snapshot taken in a run-once body: the cold traversal reuses the mounted description, which is failure class 18.

## Mechanism (D158)

- **Debug only.** Build it under `debug_assertions`, so tests get it too. It is compiled out of release.
- **Record body reads.** The reactive runtime records every signal that a live run-once body reads with `get` or `with`, together with the caller location via `#[track_caller]`. Bodies are component, root, layer and virtual-row bodies.
- **Fault on a later write.** A write to such a signal while that body is still alive raises a fault through the existing fault path. The fault names the component, the signal and the read site. A `Scenario` fails on it.
- **Opt-out.** A deliberate snapshot uses `get_untracked`, `with_untracked` or `untrack(..)`. Reads inside bindings, controls, effects and handlers are not body reads.
- **Cost.** A debug-only side table, touched only on body reads and on writes to the signals in it. No release cost and no per-frame work.
- **New failure class:** "stale snapshot in a run-once body". Add it to `docs/failure-classes.md`.

## Steps

1. **Research now; you have no source claims yet.** K8 holds the reactive and component files until its round 2 commits. Write `docs/research-2026-12-01-snapshot-read.md` and cite file:line from 2–3 peers (`refx`, or the `refindex` MCP):
   - Solid's dev-mode warnings for reads outside a tracking scope;
   - Leptos's untracked-read warnings in debug builds;
   - Vue's dev warnings, if any.

   Note how each one avoids false positives, such as a read made once to initialise a value. Then draft the API surface and the side-table design in the note.
2. **Wait for claims.** I'll tell you when K8 has committed and the files are free. Then ask once for every path you need.
3. **Red tests first.**
   - The class test: a root body reads `label.get()`, then `label.set(..)`. It must fault and name the component, the signal and the read site. Show it fails, with no fault raised, before the change.
   - The opt-out passes.
   - A read in a binding, control or handler is not flagged.
   - A disposed body is not flagged.
   - A panic in the middle of a body leaves no stale entry in the table.
   - A body that re-enters the engine is handled correctly.
4. **Generator.** Extend the reactive generator so that seeded bodies make random snapshot and binding reads, and the referee expects a fault exactly when a snapshot read is later written. Show that a broken variant fails it.
5. **Workspace sweep.** Run the gui, primitives and shadcn tests, plain and cold. Each stale read the mechanism finds is either a real bug or an intended snapshot. Report each one with its file:line. Intended snapshots become `get_untracked` in your change. Real bugs go back to K8 as port fixes; list them, and don't fix them yourself unless I hand you the file.

Write `docs/m10/snapshot-read-r1-report.md`. Don't commit.
