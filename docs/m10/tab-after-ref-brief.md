# TAB-AFTER-REF brief (orchestrator, 2026-11-30)

This is an engine-lane task (D112), cap 3. The architect's decision D137 is the contract (`docs/decisions.tsv`), and it closes issue 184.

**Goal.** A deferred layer's Tab order follows its invoker, such as the open navigation item's trigger, not the node that declared it. The HTML popover, reka's `NavigationMenuItem` FocusProxy and GTK all put the surface after its invoker.

## Rule (D137)

1. `Deferred::tab_after` takes `IntoValue<Option<NodeRef>>`, a value or a tracked closure. The closure is read under the layer root's tracker, as `deferred_at` positioning is. A change is written in place: same layer id, no remount.
2. When Tab order is built, the target is looked up with `Frame::ref_index`: the first live carrier anywhere in the frame (D132), not only below the declarer. Nothing is cached.
3. Tab falls back to "after the declarer's subtree" when the target is `None`, has no live carrier, sits inside the layer itself, or is below the top modal floor.
4. The `ElementKey` form is removed. There is no compatibility shim.

## Code

- `element.rs:870` (`Deferred::tab_after`)
- `layer.rs:477-495` (`read_tab_owner`)
- `focus.rs:1240` (one owner per layer)
- `layout/frame.rs:546` (`ref_index`)

## Callers

- `crates/gui/tests/layers.rs:946`: yours.
- `crates/shadcn/src/navigation_menu.rs:330` and `crates/primitives/tests/menus.rs:2584`: held by PORT-menu. When the API compiles, tell me. I'll have PORT-menu switch those two call sites right away, keeping one Deferred in the navigation root with `tab_after` bound to the open item's trigger `NodeRef`. Don't edit them yourself.

## Acceptance

- Issue 184's repro, `cargo test --locked -p primitives --test menus a_viewport_shows_the_open_panel_and_its_tab_stops_follow_the_trigger`, passes plain and with `GUI_COLD_CHECK=1` once PORT-menu's call site moves.
- A gui test where the target is declared outside the declarer.
- The fallback cases.

## Failure classes

Write red tests first, in `crates/gui/tests/tab_after.rs`:
- 8: the trigger is remounted with the same ref, and a leaving node answers no ref.
- 10: a target inside its own layer must not loop.
- 6: value then closure.
- 9: the ref attaches after the layer opens.
- 2: the closure writes a signal.
- 1: the closure panics, and the last good target stays.

## Generator

Extend the dispatch/presence generator with random `tab_after` targets, judged against a cold Tab order. Show that a broken variant (a cached target index) is caught.

## Peer research

Write `docs/research-2026-11-30-tab-after-ref.md`. Keep it short; the architect's decision already cites reka, HTML popover and GTK.

## Claims and rules

**Claims.**
- `crates/gui/src/element.rs`
- `crates/gui/src/layer.rs`
- `crates/gui/src/focus.rs`
- `crates/gui/src/layout/frame.rs`
- `crates/gui/tests/layers.rs`
- `crates/gui/tests/tab_after.rs`
- the research note
- `docs/m10/tab-after-ref-r1-report.md`

Ask me before touching anything else. LAY-DIRTY is editing `layout/mod.rs`, `layout/patch.rs` and `layout/engine/mod.rs` at the same time.

**Rules.**
- Edit with Edit/Write only, in the shared tree.
- Run only what you touched, plain and cold.
- Then run `python3 tools/score.py --measure`.
- Do not commit. Write the report, then reply in a few lines.
