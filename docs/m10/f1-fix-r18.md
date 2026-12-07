# F1 — fix round 18. Reviews r18:
- Verify Codex (r17 hunt): 1,3,4,5 RESOLVED; 2 CHANGED per the AppHandle contract (accepted).
- Verify Opus (r17 hunt):
  - I1 FIXED.
  - The poison-in-check path is FIXED, but the named test `a_render_panicking_in_a_check_leaves_the_live_root_whole` is VACUOUS: it never renders in the check. Use an unrendered live root so the check's resolve does the first render, which panics.
  - I2 CHANGED (accepted).
  - **I3 NOT FIXED:** `ForkData` and `fork_data::Sealed` are pub (doc-hidden), so a hand impl from any crate admits `&'static Cell` and a check writes live.
- Hunt Codex FAIL 3 (/tmp/m10/f1-codex-r18.md; full code: paseo get_agent_activity 43246e41-86bc-4ddd-b440-b87870884372 limit 1). Codex 3 = Opus verify I3.
- Hunt Opus PASS, with plausible items and nits (in /private/tmp/claude-502/-Users-firegroup-projects-shadcn-rs/39db7698-b1de-49e7-ab38-ae5d702e2229/tasks/af3bc70794c9c895a.output, last assistant message).
FIRST STEP: each failing repro as a regression test, shown failing; fix the vacuous test and show it now reaches poison() in the check.

## Why round 17 did not close the class
Two things still rest on a caller's word rather than a type:
- **The seal.** It is public, so "only the derive implements ForkData" is a convention.
- **The field allowlist's PerWorld category.** It asserts "this Cell is per world" without proof. Two entries were shown false: `Members` (Codex 2: a check-local LayoutTree publishes into the live list) and `Registry::visits` (Codex nit). The lint is also a text scan with blind spots: aliases hiding a cell, tuple enum variants skipped, primitives/shadcn not scanned (Opus nit).

Plus one path confusion: a live owner's Drop (Pipeline::drop) calls the explicit close, which acts in the check's world during a check, so the live window's mailbox is never retired (Codex 1).

## Decisions
1. **Seal ForkData completely.**
   - Make the supertrait private (`pub trait ForkData: private::Sealed`, with `mod private` not pub). Nothing outside gui can implement it.
   - Inventory the real callers of `#[derive(ForkData)]` across the workspace.
     - If none outside gui need it, delete the derive crate (gui-derive) and implement ForkData inside gui only for the closed set (integers, floats, bool, char, arrays, tuples, Option, engine ids).
     - If a caller needs a struct, give it a tuple or an engine-provided type, or justify the derive. Rust cannot tell derive output from a hand impl. The alternative, bytemuck's `unsafe trait` + derive, conflicts with forbid(unsafe_code).
   - Record the choice and the revisit condition ("a downstream crate needs its own logged data struct") in ADR-0034 S7.
   - Compile-fail fixtures: a hand impl from outside gui (with an alias, too), `&'static Cell`.
   - Delete the text lint `fork_data_is_derived` if the seal makes it redundant.
2. **No "PerWorld" by assertion.**
   - Remove the PerWorld category from the field allowlist. State that must differ per world lives in a registry piece (or is reached only through one, like the arena's forked values written through `update`). Each former PerWorld entry is either moved into the registry, or proved Immutable or Plumbing.
   - Members: give its owner/items a registry piece (or make publication depend on the world, `forking()`, not on which constructor made the tree). LayoutTree::new inside a check must never publish to live.
   - `Registry::visits` and the holder `Entries`/`Slot` Cells written through `&` in `with_untracked` (Opus plausible 1): move these writes to the forked path, or prove them unreachable from a check by a test, not a comment.
   - Immutable entries must be enforced by type where possible (OnceCell/set-once, or written only in the constructor). Plumbing entries must name the thread and why no check reaches them.
   - Tests: Codex 2 and the visits nit as regression tests.
3. **The field lint parses types, across the workspace.**
   - Use syn, as the dispatch agent's kept-closure lint does (share the parser helper; coordinate with clip agent ab68d3cec00aadf73).
   - Scan gui, primitives and shadcn src.
   - Resolve local type aliases, handle tuple and enum variants, and flag fields whose type contains Cell/RefCell/OnceCell/atomics/Rc<..Cell..>.
   - Make the lint fail on a deliberately broken fixture for each former blind spot: an alias, a tuple variant, a primitives type.
   - Opus's alias hits (LayoutTree.marks, decoration actions, InputLatencies, LostWaker) get classified like everything else.
4. **A live owner's Drop never takes the explicit-close path.**
   - Split each obligation type's Drop from its explicit operation. Drop during a check queues the live transition via LiveDrop. The explicit close/dispose/retire acts in the check's world.
   - Pipeline::drop, FocusRoot::drop (including `cx::unmade`, which writes the Shared WINDOW_OF index directly from a check: queue it, or record why it is safe in the ADR), Root::drop, Views, Sender.
   - Lint: a Drop in the S4 table must not call the explicit op.
   - Test: Codex 1 (a live Pipeline dropped in a check; after the switch and shutdown, the sender refuses), plus the same for a Scope.
5. **The ADR and the lint must say the same thing about LiveDrop** (Opus nit). Either list the engine-private unique values that build `LiveDrop::in_drop()` in the ADR's S4, or restrict the lint to the S4 table. Pick one and make them match.
6. **V2 compares what a check can change.**
   - Add WINDOW_WORK (life, effects, owned), WINDOW_FOCUS.hand_on, the mailbox maps OPEN and MADE, the clock's TIMERS, and POST hooks.
   - Generate a check that closes a whole window, and one that drops a live Pipeline.
   - Measure the first-write cost of ROOTS/VIEWS for a check touching 1 of 10,000 roots (Opus nit; the claim is O(touched)).
   - Deliberately broken variants that must be caught:
     - a PerWorld Cell written live;
     - Pipeline::drop calling close() in a check;
     - the seal made public.

Files others edit:
- Clip/dispatch (ab68d3cec00aadf73, round 17): the window state machine, window stack and close fixed point in focus.rs/app.rs. Decision 4 touches Pipeline::drop/FocusRoot::drop, so agree on the split in /tmp/m10/coord-window-record.md. Clip is also building a syn-based lint: share the helper.
- Scroll (aa21c065995515c55): compositor/*, window.rs, scroll.rs input path.
Reference: /tmp/m10/prior-agents.md. This is your third round. If round 19's review still finds important issues, a fresh agent takes over, so leave the tree and progress notes handoff-ready.
Checks: fail-without for each decision (revert only your own lines); fmt own lines; clippy -p gui -p primitives -p shadcn --all-targets -D warnings; gui lib plain + GUI_COLD_CHECK=1; fork_r17, fork_owns_only_its_own, fork_doom, obligations, process_state, window_owns_work; primitives; shadcn lib; gui doctests. CARGO_BUILD_JOBS=4, one cargo command at a time.
Report as before, with the new allowlist (by category, with reasons), the derive decision, and the ADR diffs.
