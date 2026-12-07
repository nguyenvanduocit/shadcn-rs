**Verdict: FAIL.** The class is not closed by construction. One important finding: a live pipeline that a check drops still has part of its teardown done in the check's world, so it never happens live.

## IMPORTANT

**I1. A live layout tree dropped in a check disposes its nodes' interaction flags in the check's world. After the switch back, the flags stay alive and keep answering live reads.**

- **Class:** systemic.
- **Root cause:** whether a pipeline-owned drop that ends engine state goes through `engine::dropped` depends on whether its author remembered to call it. Nothing requires it. The obligations lint classes `NodeInteraction` as `Unique` (`crates/gui/tests/obligations.rs:213`), which needs no `LiveDrop`. So the drop does not appear in the S4 live-drops table, and every lint still passes: `obligations` 9/9 and `the_adr_names_every_drop_that_reaches_the_live_queue` ran green on this tree.

**Code path:**
1. The check drops a live `Pipeline` or `LayoutTree`, for example an app letting go of its last handle to a window during a render. This is the ADR S4 scenario.
2. `LayoutTree::drop` runs `self.extras.clear()` in the running world (`crates/gui/src/layout/mod.rs:631-635`).
3. That drops `Extra`. `Extra::drop` queues only its `hidden` tracker live (`layout/mod.rs:260-266`). Its field `interaction: NodeInteraction` (`layout/mod.rs:257`) drops in place.
4. `NodeInteraction::drop` calls `clear()` (`crates/gui/src/interact.rs:562-566`).
5. `clear()` → `unbind()` (`interact.rs:532-550`):
   - It removes the handle from `BOUND`. `BOUND` is a `[Fork(log)]` map (`interact.rs:147`), so the removal is written to the check's overlay and undone by the switch.
   - `flags.bound.set(None)` is skipped because `cold()` is true.
6. `f.dispose()` → `NodeFlags::dispose` → `dispose_quietly` on the six flag signals (`interact.rs:627-638`). These disposals happen in the forked reactive arena and are undone by the switch.
7. `Pipeline::drop` (`app.rs:233`) hands only `close_window` to the live queue, so nothing ends these live.

**Result:** six signals and a `BOUND` entry are left behind for every interactive node. The app's `Interaction` handle keeps reading the dead window's flags; for example `hovered()` stays `true` forever. This is engine-owned state, so it falls inside the stated boundary.

**Repro test** (it was `crates/gui/tests/repro_opusf19h.rs`, now deleted):
```rust
#![cfg(debug_assertions)]
use gui::layout::{LayoutTree, UiState};
use gui::prelude::*;

fn lay_out(tree: &mut LayoutTree, i: gui::Interaction) {
    tree.layout(&gui::div().width(10.0).height(10.0).interaction(i).into_element(),
        100., 100., &UiState::default(), &mut gui::Motion::default(), &mut gui::text::TextSystem::new());
}
fn signals() -> usize { gui::reactive::graph().signals }

#[test]
fn a_live_tree_dropped_in_a_check_ends_its_flags_as_a_live_drop() {
    { let mut t = LayoutTree::new(); lay_out(&mut t, gui::Interaction::new()); drop(t); gui::engine::shutdown(); }
    let before = signals();
    let mut t = LayoutTree::new(); lay_out(&mut t, gui::Interaction::new());
    let laid = signals(); drop(t); gui::engine::shutdown();
    let after_live = signals();
    println!("live drop: before {before}, laid out {laid}, after drop {after_live}");
    let before = signals();
    let mut t = LayoutTree::new(); lay_out(&mut t, gui::Interaction::new());
    let laid = signals();
    gui::testing::in_check(move || drop(t)); gui::engine::shutdown();
    let after_check = signals();
    println!("check drop: before {before}, laid out {laid}, after drop {after_check}");
    assert_eq!(after_check - before, after_live.saturating_sub(before),
        "a live tree dropped in a check left signals behind that a live drop ends");
}

fn hovered_scenario(i: gui::Interaction) -> gui::Scenario {
    let mut s = gui::Scenario::measuring(
        move || gui::div().width(50.0).height(50.0).interaction(i).into_element(), 100, 100, 1.0).expect("a scenario");
    s.settle().expect("settled"); s.hover(10.0, 10.0); s.settle().expect("settled"); s
}

#[test]
fn a_live_window_dropped_in_a_check_leaves_its_hover_flags_live() {
    let i = gui::Interaction::new();
    let s = hovered_scenario(i); assert!(i.hovered());
    drop(s); gui::engine::shutdown();
    let live_after = (i.hovered(), signals());
    let j = gui::Interaction::new();
    let s = hovered_scenario(j); assert!(j.hovered());
    let base = signals();
    gui::testing::in_check(move || drop(s)); gui::engine::shutdown();
    let check_after = (j.hovered(), signals());
    println!("live drop: hovered {} signals {}; check drop: hovered {} signals {} (with window {base})",
        live_after.0, live_after.1, check_after.0, check_after.1);
    assert_eq!(check_after.0, live_after.0, "the handle reads the window's flags after the window ended");
}
```

Expected: both drops end the same way. After the check's drop, the leftover signal count matches the live drop and the handle reads `hovered() == false`.

**Output** (`cargo test -p gui --test repro_opusf19h -- --nocapture --test-threads=1`):
```
test a_live_tree_dropped_in_a_check_ends_its_flags_as_a_live_drop ... live drop: before 6, laid out 12, after drop 6
check drop: before 6, laid out 12, after drop 12
assertion `left == right` failed: a live tree dropped in a check left signals behind that a live drop ends
  left: 6
 right: 0
FAILED
test a_live_window_dropped_in_a_check_leaves_its_hover_flags_live ... live drop: hovered false signals 2; check drop: hovered true signals 8 (with window 14)
assertion `left == right` failed: the handle reads the window's flags after the window ended
  left: true
 right: false
FAILED
test result: FAILED. 0 passed; 2 failed
```

**Why claims 4 and 5 miss it:** V2 and `a_live_pipeline_dropped_in_a_check_ends_as_a_live_drop` (`engine/verify.rs:1202`) build a pipeline with only `text("window")`. That tree has no interaction flags, so this drop never runs in those tests.

**Fix direction:** make the rule structural, not a per-type remembered call. Either:
- a pipeline-unique drop that disposes reactive nodes or writes a logged piece must take `LiveDrop` (the lint fails `Unique`/`Private` drops that reach `dispose*`, `ForkMap` writes or `.release(` without it); or
- `LayoutTree::drop` hands its whole extras vector to `engine::dropped` when the tree is not the running world's.

## PLAUSIBLE (no repro)

- **P1 (long-term):** in release builds, `WorldCell`/`WorldRefCell` take their world from a `const fn now() -> 0` (`engine/world_cell.rs:28-31`). The refusal is safe only while checks are compiled only with debug assertions. When F2 release sampling lands, every refusal turns off silently unless `now()` follows `is_cold`. No test ties the two together.
- **P2 (systemic, same root as I1):** the obligations lint still accepts `Unique` and `Private` drops that end engine state in the running world. `NodeInteraction` is the one I reproduced. I did not exhaustively audit the other `Unique` entries for state that a fork rolls back.

## NIT

- A cell a check made that escapes into app heap makes later live writes panic (`Wait::drop` → `leave` → `try_borrow_mut` refuses). This only happens if a render breaks the purity contract, so it is outside the engine boundary. Still, it is a live panic rather than a no-op.

## OUT-OF-SCOPE

None filed.

The repro file `crates/gui/tests/repro_opusf19h.rs` is deleted (`ls` reports it missing). I made no other edits and no git writes.
