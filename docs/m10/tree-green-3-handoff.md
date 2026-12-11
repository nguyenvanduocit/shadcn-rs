# TREE-GREEN-3 handoff

Goal: the remaining tests and measure harnesses red on HEAD (85825175) are green, each at its root cause; and the
toolchain stall (684) is shown gone or fixed. Issue-burn queue (docs/m10/issue-burn-2026-12-11.md), after
TREE-GREEN-2 (docs/m10/tree-green-2-handoff.md has the method and the causes found so far).

Issues (full text: `python3 .claude/guard/guard.py issues | grep "^ *N "`, or `grep -l "#N" .kanban/tasks/*.md`):
- 1000 `interact::tests::a_compositor_delta_costs_its_container_not_the_frame` (interact.rs:6890) and
  `a_write_in_place_under_an_open_menu_costs_what_was_written` expect the first `take_scroll` to read the whole
  frame; since FRAME-SLOT 18ec413a / SCROLL-SPACE 6c7ac438 the scroll index reads only scroll containers. Confirm
  that is the contract (ADR-0046/0048) and that the test's purpose (cost ∝ what changed) still holds; update to the
  contract, never loosen it.
- 997 `gui --test field_replay a_log_cut_after_the_digest_keeps_the_last_present_time`: hand-written fixture in log
  format 3, rejected since REPLAY-TURN 1fafa6e1 (D289, D303). Regenerate or rewrite it in format 4 through the
  writer, keeping what the test checks.
- 987 `gui --test span_measure gui_span_measure` fails at span_measure.rs:177 (one of 827's failed measure commands).
- 988 `gui --lib frame_slot_measure` fails at frame_slot.rs:1691 (`publications.all(...)`). TREE-GREEN-2 saw it fail
  with the old trace code too, so it predates 941's change.
- 684 (systemic) nightly cargo stalled on the rustc-info read before the primitives doctests (shared target/ on
  /Volumes/Build). Since 97af0458 the nightly steps build in the agent's own dir. Run the two nightly doctest steps
  of tools/check.sh once (the `nightly()` function) and record wall time; if it completes, resolve 684 with that
  evidence; if it stalls, sample the process and find the lock.

For 987/988: is the failure a stale expectation after an accepted contract (name the decision), or a real engine
regression (bisect by reading git history, then fix at the owner with a failing test first)? A measure harness
assertion is never relaxed without the decision that caused the change named.

Rules: AGENTS.md. One writer (you). Edit/Write only, no git writes, no /tmp, SHADCN_RS_AGENT=TREE-GREEN-3, filtered
runs only (plain and GUI_COLD_CHECK=1), never kill processes you did not start. Claim extra paths with
`python3 .claude/guard/guard.py claim TREE-GREEN-3 <paths>`. Engine lane: end with a `contract-tests:` line (D375).
Append results per issue below, run `tools/check.sh <your paths>`, report and stop.

## Results (r1)

- **1000 interact first-read cost: a stale expectation of ADR-0046.** FRAME-SLOT 18ec413a: the frame's one
  publication walk orders the scrollers and the layer policies, and `ScrollIndex::refresh` and
  `layer::Stack::read_all` rebuild from `published_scrollers()` and `published_policies()`. They no longer walk
  the frame. Both tests now assert the exact cost of the first read. The delta test asserts the published
  scrollers (1) plus the one `find` visit. The menu test asserts the published policies (1) and checks that the
  menu is read. The warm bounds after that are unchanged. Red on HEAD (`the first reads the frame`, plain and
  cold), green plain and cold.
- **997 cut-after-digest fixture: a format older than the reader.** The case is issue 144's: a log cut right
  after frame 2's digest, where frame 2 is granted at 10 ms and frame 1 is presented at 20 ms. It is now built by
  `cut_after_digest()` in field_replay.rs as an `InputLog` and written by `InputLog::write` (format 4, with a turn
  sample before setup and before each UI step). `the_cut_after_digest_log_is_as_generated` compares the fixture
  with the writer's output and names the regenerating command, `write_cut_after_digest_log` (ignored). The digest
  is unchanged (d51c70d14cec1046) and the replay is Clean. Red (`Diverged … log format 3 predates UI turn
  samples`) → green, plain and cold.
- **987 span_measure: a stale expectation after FIELD-ACCEPT 063b70aa (issue 844).** `begin_setup` now names a
  keyed row's setup in `FrameReport::setups` as well as a child component's, so the report counts what the field
  record's Setups counts. The probe showed the hover move's setups as `["dynamic_view", "span_layers"]`: the row
  that the view's new key mounts, then the layer's component in it. That row was always made; before, it was not
  listed. The remove step likewise lists `["dynamic_view"]` (the row for no key). The harness asserts those exact
  names and prints the counts. Baselines moved with issue 844 named (measures.tsv: span_layers hover setups
  1 → 2, remove setups 0 → 1). Unmounts, bindings, layout misses and anchor visits are unchanged.
- **988 frame_slot_measure: the publication part is a stale expectation after D341; the remainder is filed (1003,
  owner APPEND-ALLOC).** HIT-TABLE-INCREMENTAL 3a476797 (D341, issue 958) moved the hit index build into the paint
  publication step (paint.rs `keep_compositing`, and the patch path). Per-site probes put all of the insert's
  n-growth in `HitIndex::rebuilt` → `regrouped` → `HitSpace::build`: 25/39/65 allocations at 64/1024/4096
  siblings, because the space the siblings share is packed again when the table length changes. The rest of the
  publication was 21/21/21. Fix: `layout::index_step` counts the index pack apart (cfg(test) only; it adds no
  work), and the harness prints `index_alloc`. The publication assertion is unchanged and holds (alloc 21/21/21).
  The next assertion, `sample.alloc <= before_alloc` (frame_slot.rs:1702), still fails: frame alloc is 130/148/176
  against the pre-FRAME-SLOT ceilings 97/102/104. That is the index growth plus a constant +7..+8, the same class
  D382 assigned to APPEND-ALLOC (issue 1001, first suspect 3a476797). Filed as issue 1003 with these numbers. I
  did not relax it.
- **986 (D379).** The test keeps `found.is_empty()` and requires non-empty hop and take samples. It prints hop,
  take and late-send p99 and max. Only with `GUI_TIMING_GATE=1` does it assert, in order: late-send p99 < 1 ms
  ("machine not quiet: the harness sent late"), then hop p99 < 1 ms, then take p99 < 16 ms. Load 4.3–5.6: plain
  398 cases, 0 found, pass (hop p99 0.53 ms, take p99 22.7 ms, late sends p99 22.5 ms). Cold: 0 found, pass.
  Gated: fails at the precondition with late-send p99 22.3 ms, as D379 intends on a busy machine.
- **998 (D380).** `parked_handler_is_hung_in_turn` keeps the exact `Hung { frame: 2, line: 8, at: Stuck::Turn }`.
  It adds `assert_short_stall(turn)` on the Line slot and prints the wall time. Pass plain and cold. The wall times
  were 692 ms and 607 ms, both over the old 600 ms bound, while the credited stall was inside the window.
- **684 nightly stall: gone.** At load 5.4–7.2, `check.sh`'s `nightly()` was run with SHADCN_RS_AGENT=TREE-GREEN-3,
  building in its own dir `/Volumes/Build/shadcn-rs/agents/TREE-GREEN-3/nightly`. Both steps completed with no
  stall: shadcn `--doc typed_part_errors` 10 passed in 72 s wall (cold nightly dir), primitives `--doc` 8 passed in
  30 s wall. Resolved as fixed (97af0458 moved the steps off the shared target/).
- Lane note: no gui contract changed. The edits are test expectations, fixtures and a cfg(test) allocation
  counter (`index_step`, a pass-through outside tests), so there is no research note, generator edit or referee
  work.
- Merge paths: crates/gui/src/interact.rs crates/gui/src/compositor/replay.rs crates/gui/src/layout/mod.rs
  crates/gui/src/layout/write.rs crates/gui/src/layout/referee/frame_slot.rs crates/gui/src/paint.rs
  crates/gui/tests/field_replay.rs crates/gui/tests/field_generated/cut-after-digest.log
  crates/gui/tests/span_measure.rs docs/m10/measures.tsv docs/m10/tree-green-3-handoff.md. measures.tsv also holds
  the orchestrator's two D283 rows from before this task. `tools/check.sh <paths>`: PASS.
- contract-tests: gui lib interact::tests::a_compositor_delta_costs_its_container_not_the_frame +
  a_write_in_place_under_an_open_menu_costs_what_was_written 2/2 plain and cold;
  compositor_state::replay::a_fault_before_any_input_loses_and_moves_no_wheel_and_replays 1/1 plain and cold
  (gated run fails at its quiet-machine precondition, by design); field_replay
  a_log_cut_after_the_digest_keeps_the_last_present_time + the_cut_after_digest_log_is_as_generated +
  parked_handler_is_hung_in_turn 3/3 plain and cold; span_measure gui_span_measure 1/1; frame_slot_measure still
  red at frame_slot.rs:1702 (issue 1003, APPEND-ALLOC).
