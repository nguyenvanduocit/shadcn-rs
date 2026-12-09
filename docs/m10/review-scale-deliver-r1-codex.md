# FIX

SCALE-DELIVER round 1, Codex review of issues 784 and 803. Presented routing, IME geometry, owner validation, and commit reuse passed the focused checks. Changing a transparent recipient's width adds one paint allocation per edited frame.

## IMPORTANT

### A recipient-only width edit allocates a new table every frame

**Class 13, long-term.** The review brief requires per-frame allocation counts to stay flat. In a warmed retained tree with a fixed hit child, changing the transparent parent's width took zero paint allocations with no handler and one with a mouse-down handler. Matrix-only edits and the final steady frame took zero in both cases. The measurement wraps only `Painter::record`, after layout has run, and uses a no-op handler that never runs.

- `crates/gui/src/paint.rs:2052` asks whether input geometry changed. At `paint.rs:2093–2101`, the recipient's new width changes its stored rectangle and triggers a table rebuild.
- `crates/gui/src/paint.rs:2360` writes the new record into reusable scratch. At `paint.rs:2556–2558`, a difference in one record copies the entire sorted slice into a fresh `Arc`. The allocation recurs on every width edit after warmup.
- `crates/gui/src/compositor/mod.rs:925` shares that new allocation with the commit. `compositor/mod.rs:1124` shares it with the snapshot. The extra allocation originates in the painter.

The control differs only by the transparent parent's no-op handler. The previous publisher gated records on `takes_pointer`, which is false for that parent with either fixture. The probe exercises five successive width changes and a steady frame. It also runs the same comparison with alternating scales and fixed width.

```rust
use gui::color::Color;
use gui::compositor::Commit;
use gui::interact::InputState;
use gui::layout::{Frame, LayoutTree};
use gui::motion::Motion;
use gui::paint::Painter;
use gui::prelude::*;
use gui::text::TextSystem;
use gui::{Div, Element, Signal, div};

#[global_allocator]
static HEAP: gui::heap::Counting = gui::heap::COUNTING;

fn record(painter: &mut Painter, frame: &Frame, text: &mut TextSystem, commit: &mut Commit) {
    painter.record(frame, text, (200, 200), 1.0, Color::WHITE, false, commit);
}

fn parent() -> Div {
    div()
        .height(100.0)
        .origin(Origin::At([Calc::px(0.0); 2]))
        .scale(0.5)
        .pass_through()
}

fn child() -> Div {
    div().width(50.0).height(100.0).cursor(Cursor::Pointer)
}

fn root(parent: Div) -> Element {
    div().size(200.0).pass_through().child(parent.child(child())).into_element()
}

#[test]
fn recipient_width_edit_keeps_paint_allocation_count() {
    fn samples(receiver: bool, matrix_only: bool) -> Vec<u64> {
        let width = Signal::new(100.0);
        let scale = Signal::new(0.5);
        let parent = parent().width(move || width.get()).scale(move || scale.get());
        let page = root(if receiver { parent.on_mouse_down(|_| {}) } else { parent });
        let state = InputState::default();
        let mut tree = LayoutTree::new();
        let mut painter = Painter::default();
        let mut text = TextSystem::new();
        let mut motion = Motion::default();
        let mut commit = Commit::default();
        let mut counts = Vec::new();
        for step in 0..10 {
            let alternate = step < 8 && step % 2 == 1;
            if matrix_only {
                scale.set(if alternate { 0.25 } else { 0.5 });
            } else {
                width.set(if alternate { 120.0 } else { 100.0 });
            }
            let frame = tree.layout(&page, 200.0, 200.0, state.state(), &mut motion, &mut text);
            let (_, heap) = gui::heap::measure(|| record(&mut painter, frame, &mut text, &mut commit));
            if step >= 4 {
                counts.push(heap.expect("counting allocator").allocations);
            }
        }
        counts
    }

    let passive = samples(false, true);
    let recipient = samples(true, true);
    eprintln!("alternating matrices then steady: passive={passive:?}, recipient={recipient:?}");
    assert_eq!(recipient, passive, "matrix-only allocation count");
    let passive = samples(false, false);
    let recipient = samples(true, false);
    eprintln!("alternating widths then steady: passive={passive:?}, recipient={recipient:?}");
    assert_eq!(recipient, passive, "transparent recipient geometry raises the allocation count");
}
```

Run in the temporary `crates/gui/tests/poc_scale_deliver.rs` on macOS, with `SHADCN_RS_AGENT=SCALE-DELIVER-REVIEW-CODEX cargo test --locked -p gui --test poc_scale_deliver -- --exact recipient_width_edit_keeps_paint_allocation_count late_press_rejects_same_key_from_a_different_owner recipient_only_commit_survives_composition_and_clears --nocapture`. Both `GUI_COLD_CHECK=0` and `GUI_COLD_CHECK=1` produced this output. The allocation counter encloses the same direct painter call in both runs.

```text
test recipient_only_commit_survives_composition_and_clears ... ok
test late_press_rejects_same_key_from_a_different_owner ... ok
alternating matrices then steady: passive=[0, 0, 0, 0, 0, 0], recipient=[0, 0, 0, 0, 0, 0]
alternating widths then steady: passive=[0, 0, 0, 0, 0, 0], recipient=[1, 1, 1, 1, 1, 0]
assertion `left == right` failed: transparent recipient geometry raises the allocation count
  left: [1, 1, 1, 1, 1, 0]
 right: [0, 0, 0, 0, 0, 0]
test recipient_width_edit_keeps_paint_allocation_count ... FAILED
```

## PLAUSIBLE

- **Class 11, minor.** The scene cold comparison checks only whether each recipient has a text record at `crates/gui/src/paint.rs:4090`. Two otherwise identical recipient records with different carets would satisfy that check. The seeded dispatch fixture has no field. A separate public test moved a transparent field's caret from Home to End and verified that IME geometry followed the presentation in both modes. No stale caret was reproduced.

## NIT

None.

## Failure classes and probes

| Classes | Probe and result |
| --- | --- |
| 3, 8, 19, 24 | The public stale-press probe held the old snapshot, verified a matching owner got `(40, 60)`, then disposed it. The disposed callback stayed silent. The same parent key under a different live scope used fallback coordinates `(20, 30)` after a valid child hit. After removing the subtree the late press delivered nothing. `Anchor::of` checks its own record before walking parents and resolves key, address and owner via `node_of` at `crates/gui/src/interact/shown.rs:150–170` and `crates/gui/src/interact.rs:1590–1598`. |
| 7, 26 | The seeded fixture routes a child hit and its wheel gesture to the transparent parent. A fresh gesture and press in the parent-only area miss, including the singular pose. The publisher keeps recipient records separate from the hit index at `crates/gui/src/paint.rs:2359–2365,2535–2558`. `Commit::tables` supplies a new index only with a hit or scroll replacement at `crates/gui/src/compositor/mod.rs:925–929`. |
| 9, 13 | The public commit probe published a recipient-only replacement with equal properties and no changed chunks or hits. It exercised `Commit::is_empty` before and after `clear`, applied and composed repeated frames with an older snapshot retained, and then applied an empty recipient replacement. The composed input switched from own-space geometry to fallback while hits remained shared on publication. This covers `crates/gui/src/compositor/mod.rs:865–893,925–953,1122–1129,2065–2067` and the reuse path at `crates/gui/src/compositor/compose.rs:1050–1073`. |
| 11, 12 | The seeded coordinate referee computes window points from the declared scale, angle and layout offsets and reads actual dispatch output. It checks the recipient width in the new and retained snapshots. Removing only the recipient table leaves the child hit intact and fails the coordinate predicate. The fixture also retains both table allocations across matrix edits. See `crates/gui/src/clip.rs:2950–2954,2982–3041`. The broken snapshot is a clone of the held snapshot. |
| 13 | The retained-painter allocation probe measured matrix edits, recipient-width edits, and steady frames. Only the recipient-width edits raised the allocation count. |

The two `scaled_pass_through` presentation tests, the exact `clip::tests::the_index_finds_what_a_walk_of_the_table_finds` unit test, and the separate caret-update probe passed plain and with `GUI_COLD_CHECK=1`. The commit and stale-owner probes passed in both modes as shown above. The temporary `poc_scale_deliver.rs` file was deleted after the runs.

## Round 2

**PASS. The round 1 IMPORTANT finding is FIXED.** The recreated allocation repro measured zero paint allocations on all five warmed recipient-width edits and the steady frame in both modes. The permanent `presented_routing::recipient_width_edit_keeps_paint_allocation_count` regression covers the same fixture, input changes, warmup and measured interval, and asserts zero explicitly.

At `crates/gui/src/paint.rs:2575–2598`, equal tables remain shared. A changed table reuses a retired buffer only when `Arc::get_mut` grants exclusive access, then overwrites the entire slice before publishing it. Changing the record count clears the retired pool. The added snapshot probe held a width-100 presentation across six width changes and dispatched through both snapshots after every change. The held presentation continued to deliver width 100, and each new snapshot delivered its own width with the same local point. The edits after warmup allocated zero and kept sharing the hit table.

The seeded dispatch generator and the three keyed-row regressions passed plain and cold when rerun from the engineer's round 2 binaries. The generator checks pointer identity of both tables across matrix-only edits and continued hit-table sharing across recipient-width changes. The row tests cover late input after unmount, remount and keyed reorder.

After retrying the shared FIELD-WIRE build errors, the recreated PoC and snapshot probe both passed from a fresh build. Both runs used `SHADCN_RS_AGENT=SCALE-DELIVER-REVIEW-CODEX cargo test --locked -p gui --test poc_scale_deliver -- --exact recipient_width_edit_keeps_paint_allocation_count reused_recipient_buffers_preserve_snapshot_widths --nocapture`, with `GUI_COLD_CHECK=1` for the second run.

```text
test reused_recipient_buffers_preserve_snapshot_widths ... ok
alternating matrices then steady: passive=[0, 0, 0, 0, 0, 0], recipient=[0, 0, 0, 0, 0, 0]
alternating widths then steady: passive=[0, 0, 0, 0, 0, 0], recipient=[0, 0, 0, 0, 0, 0]
test recipient_width_edit_keeps_paint_allocation_count ... ok
```

Deleted the temporary `poc_scale_deliver.rs` after verification.
