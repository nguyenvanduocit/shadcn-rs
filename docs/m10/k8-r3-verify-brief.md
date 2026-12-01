# K8 round 3: verify only (cap 3, final round)

Read first:
- the "Round 3 (post-commit sweep)" section of `docs/m10/k8-r1-report.md`;
- D158 in `docs/decisions.tsv`.

Round 3 contains K8's changes after commit `e6930963`. Run `git diff e6930963 -- <file>` on the claimed files listed below. Do not hunt for new problems outside them.

Claimed files:
- `crates/gui/src/{chunk/tests.rs, clip.rs, text/tests.rs, element.rs, engine/verify.rs, field/replay.rs, list/view.rs}`
- `crates/gui/tests/{compose_alloc.rs, field_determinism.rs}`
- `crates/primitives/src/{date_picker.rs, drawer.rs, scroll_area.rs, splitter.rs}`
- `crates/primitives/tests/{overlays.rs, structure.rs}`
- `crates/shadcn/src/{resizable.rs, scroll_area.rs}`

## Check

1. **`node_ref` closure (`element.rs`).**
   - It is the ordinary attribute binding, not a second path (class 26).
   - The ref swaps, then the read panics, then the ref clears. At each step AccessKit's `controls` and `labelled_by` targets are right, and no stale relation is left.
   - The old fixed-value setter still works.
2. **Splitter and resizable.**
   - The handle's `controls` relation resolves after the panel's deferred registration.
   - Neither the splitter nor resizable has a caller override left.
3. **Scroll area: one owner.**
   - The primitive alone decides whether the bar, thumb and corner are mounted.
   - Changes to the policy, the overflow, the track thickness and the axes each show the right parts.
   - The styled wrapper sets no competing visibility.
   - Bindings do not rise. Run `score.py --measure` for the scroll cases.
4. **The date and range pickers' trigger.**
   - `aria-expanded`, availability and the accessible name follow the open, close, disabled and unavailable states.
   - `aria-expanded` is `Some(true)` while open.
5. **Drawer fixture.** A Kept panel is hidden and inert after Escape, and the same node shows again on reopen.
6. **Sweep fixes 1–6 and triage.**
   - Sample 4 of them. Each must now be a real binding or control, and must keep its original assertion. None may be a weakened assertion or an untracked read that hides a real stale snapshot.
   - The `verify.rs` and `list/view.rs` panic-text assertions: confirm the diagnostic is the D159 one and that it names the call site.
7. **New problems.** Raise a new IMPORTANT finding only if round 3 caused it, with a repro that was run.

Out of scope, already filed or owned elsewhere:
- the Taffy oracle failures (filed to RELEASE);
- ANNOUNCE Log snapshot deltas;
- the `Rows.next_row` patch (applied by SNAPSHOT-READ);
- the GPU `Queue` audit flags (ANNOUNCE).

## Rules

- Read-only on source.
- PoC files: `poc_<tag>.rs` (Codex) or `repro_<tag>.rs` (Claude). Create them only with Write/Edit, and delete them before replying. No Bash file writes, no logs.
- Run narrow tests, plain and with `GUI_COLD_CHECK=1`.
- Verdict: PASS or FAIL.
- Codex writes `docs/m10/k8-r3-codex.md`. Claude writes nothing and replies in text.
