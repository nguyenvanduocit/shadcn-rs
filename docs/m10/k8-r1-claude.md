# K8 round 1: Claude review

**Verdict: FAIL.** Two IMPORTANT findings.

## I1. A restyle on a range root takes down the whole window and remounts the app every turn

Failure classes 1 and 9.

**Code path**
- `component.rs:2202-2207` raises the D153 fault with `engine::go_on` (`resume_unwind`, `engine/turn.rs:769`), not through `contain(failed, parent, Fault::..)` (`component.rs:814`).
- The unwind reaches `Root::resolve` (`:1244`), then `failed`, then `poison` (`:1300`), which tears down the whole tree.
- `app.rs:902` keeps the frame stale, and each later turn remounts the app and faults again.

**Repro** (`repro_k8b.rs`, run plain and cold, then deleted). A stateful sibling plus `show(open)`, whose branch holds `once::component(|| show(..)).named("range-owner").restyle(width 24)`. After `open = true`:
- the texts are empty;
- setups climb 1 → 2 → 3 → 4, once per turn.

A setup panic, by contrast, empties only its own slot.

**Fix:** route the fault through `contain`, so only the owning slot is affected.

## I2. The D151 root migration missed fixtures, and the cold check does not catch a stale root read

Systemic.

**Failing tests.** `crates/gui/tests/shown_frames.rs` was never migrated. Its roots still read signals at mount (:145, :544, :622 and others). `cargo test -p gui --test shown_frames` gives 22 passed, 6 failed:
- `a_click_queued_under_a_frame_picks_the_span_it_showed_when_only_the_spans_text_changed`
- `a_click_queued_under_a_keyed_span_reaches_it_after_spans_were_put_before_it`
- `a_cursor_changed_alone_shows_with_its_frame`
- `a_node_removed_since_shows_its_frames_cursor_until_a_frame_without_it`
- `a_span_taken_away_since_shows_its_frames_cursor_until_a_frame_without_it`
- `a_frame_entered_before_the_pointer_moved_onto_its_box_is_hovered_at_its_vblank`

**Passing but empty.** These tests still pass, but no longer test anything:
- `shown_frames::a_click_queued_under_a_picks_the_span_a_showed`
- `interaction.rs:261 a_handle_a_render_makes_starts_as_its_node_is`
- `dispatch_turn.rs:241 a_hooks_panic_before_a_renders_stays_first`

In each, the root read never re-runs, so the branch under test cannot happen.

**The cold check misses it** (`repro_k8c.rs`). A root `div().child(text(label.get()))`, then `label.set("after")`: the frame is OK and the stale snapshot is still shown, plain and cold. The cold traversal reuses the mounted description (class 18). D151 assumed the cold check catches this, and it does not. Detection rests only on each test's own update assertions.

## Checks that held

- Nested ranges: component, show, component, each, flipping 0/N with a reorder; dynamic_view siblings.
- D154/D155: on a 1M-row scroll, the row-role checks equal the rows that enter.
- D152 decoration.
- Performance: 57 measure cases, 0 regressions.
- Dead legacy code: none left.
- All 13 retired tests are legacy-only.

## Filed

`.restyle()` on a bare control node is dropped silently, while the same misuse through a component faults (class 26). Owner: API.

## NIT

`SETUPS` drains only in `draw_frame`, so it grows in harnesses without a pipeline.
