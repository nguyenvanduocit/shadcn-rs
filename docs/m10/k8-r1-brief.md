# K8 round 1: brief (engine lane, cap 3)

## Goal

Delete the legacy render path. `python3 tools/score.py` shows 21 legacy sites left:
- `tests` 3, the three tests in `docs/m10/k8-delete-list.md`;
- `gui-internal` 18.

Every family is at 0.

## Delete

Use the K8 row in `docs/plan-2026-11-21.md` and the K8 goal in `docs/m10/goals-2026-11-29.md` (line 173):

- `component::{render, Render, render_scopes, KEPT_RENDERS, expand, ...}`;
- `Ctx<P>`, `Slot`, `Element::Component`;
- `Part`/`PartProps` (`shadcn/src/part.rs`);
- the `P` parameter of `UseModel<P, T>`;
- `Why`, `Rendered`, `take_rendered`, `Stats.renders`, `on_updated`, `is_cold_render`;
- the bridge: the shared mount, `Waiting`, the exit ghost, `PathSeg` chains, and `motion::inert`/`leaving_copy` where only legacy uses them;
- the 3 tests in `docs/m10/k8-delete-list.md`;
- the 18 gui-internal sites (`python3 tools/score.py --family gui-internal`).

Then re-export `component::once` at the root.

## Settle every open issue K8 owns

Run `python3 .claude/guard/guard.py issues K8`. The issues are 45, 40, 102, 137, 155, 163, 207, 218, 71 and 103, plus any that list K8 as owner. For each issue, do one of:
- fix it, with a test that fails before the fix;
- show that the deletion removes it, naming the deleted code;
- report it in your report with the reason it can't be settled here. Don't skip any.

## Rules

- **Test count.** The 3 deleted tests lower the `#[test]` count, and the scoreboard ratchet forbids that. List the exact count change in your report. I will record a decision. Delete nothing else that is a test unless its behaviour is gone; list each one you delete.
- **ADR-0013.** Mark it Superseded by ADR-0026, and update the ADR index.
- **Claims.**
  - Ask once for every path you need: gui `component*`, `engine*`, `app.rs`, `element.rs`, `interact.rs`, devtools, inspect, holder, `access/bound`, `lib.rs`, `shadcn/src/part.rs`, the touched tests, `docs/adr/0013*` and `docs/adr/README.md`.
  - `crates/gui/src/motion.rs` belongs to MOTION-PURE until it commits. Leave motion edits for last and ask for that claim then.
- **Shared tree.** Edit with Edit/Write only, keep the tree compiling, and don't commit.

## Engine lane

Before deleting, write `docs/research-2026-12-01-k8.md`. Keep it short: which contracts lose their second path (class 26) and which failure classes the deletion touches. The red tests are the issue fixes above. The seeded generators for structure, presence and reactive must still pass. Remove any legacy arm from a generator.

## Acceptance

- `cargo build --workspace --all-targets --locked`;
- the tests of the touched crates and files pass, plain and with `GUI_COLD_CHECK=1`;
- `python3 tools/score.py --flows --measure` shows legacy_total 0 and no REGRESS, apart from the recorded test-count drop;
- gui and shadcn clippy pass with `-D warnings`.

Write `docs/m10/k8-r1-report.md`.
