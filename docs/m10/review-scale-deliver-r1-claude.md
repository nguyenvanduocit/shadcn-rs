# SCALE-DELIVER review, Claude (r1)

**Verdict: FIX.** There is one IMPORTANT finding. Live delivery works in every case I tried, but the new cold-check comparison of the recipient table rejects correct tables.

## IMPORTANT

**I1. `GUI_COLD_CHECK=1` panics on any unmount, remount or keyed reorder when the frame has a transparent recipient.**
- **Class:** minor (a local mistake in the referee), but it breaks the cold check for any page with a recipient.
- **Root cause:** the referee compares the whole `HitTarget`, including the slot and the owner. The cold rebuild assigns both afresh.

**Code path:**
1. `paint.rs:2360`: each recipient record stores `target()`. That target holds `slot: frame.address(i)`, which is an arena slot with a generation (`layout/identity.rs:82-88`). It also holds `owner`, the reactive instance.
2. `app.rs:1371-1379`: the cold check paints a cold tree that was built separately. That tree has its own slots, slot generations and owners.
3. `paint.rs:4084`: `if x.target != y.target` compares those values one to one. They match at mount, because both builds allocate in the same order. After any churn (a row dropped, a swap, a remount) they diverge, and the check reports `recipient geometry differs`.
4. The hit table never compared these fields. The comment at `paint.rs:4048-4050` says transform IDs and instance numbers belong to their painter, and only node keys survive the cold rebuild.

**The live table is correct.** After the same edits, a press stamped with the post-edit frame and handled after a later scale-only change reaches the right row in its own space. So `node_of` accepts the live target, and the cold check is a false positive.

**Repro** (`crates/gui/tests/repro_scale_deliver_claude.rs`, now deleted). Helper and one of the failing tests:
```rust
fn rows_scenario(rows: Signal<Vec<u64>>, scale: Signal<f32>, got: KeyedGot, transparent: bool) -> Scenario {
    let mut s = Scenario::measuring(move || div().size(200.0).child(each(move || rows.get(), |r| *r, move |r| {
        let k = r.key();
        let row = div().size(100.0).origin(Origin::At([Calc::px(0.0); 2])).scale(move || scale.get())
            .on_mouse_down(move |e| got.set(Some((k, e.x - e.bounds.x, e.y - e.bounds.y))))
            .child(div().width(50.0).height(100.0).cursor(Cursor::Pointer));
        if transparent { row.pass_through() } else { row }
    })).into_element(), 200, 200, 1.0).expect("scenario");
    s.frame("rows").expect("present");
    s
}
#[test]
fn unmounted_row_receives_nothing() {
    let rows = Signal::new(vec![1_u64, 2]);
    let got: KeyedGot = Signal::new(None);
    let mut s = rows_scenario(rows, Signal::new(0.5), got, true);
    let q = s.queue(Input::MouseDown { x: 10.0, y: 20.0 });
    s.act("drop row 1", || rows.set(vec![2]));
    s.frame("dropped").expect("present");
    s.handle(q);
    assert_eq!(got.get_untracked(), None);
}
```

**Output.** Plain, all 11 repro tests pass. With `GUI_COLD_CHECK=1`:
```
test each_row_hit_keyed_swap_cold ... ok          (same rows taking the pointer: hits pass)
test each_row_recipient_mount_only ... ok
test keyed_swap_routes_to_the_shown_row_in_its_space ... FAILED
test live_table_after_swap_still_places_the_rows ... FAILED
test live_table_after_unmount_still_places_the_survivor ... FAILED
test plain_keyed_recipient_swap_cold ... FAILED   (keyed divs remounted through `show`)
test remounted_row_is_not_the_shown_one ... FAILED
test unmounted_row_receives_nothing ... FAILED
incremental paint of frame 2 differs from a cold one: recipient geometry differs at NodeKey(12884901889)
incremental paint of frame 3 differs from a cold one: recipient geometry differs at NodeKey(8589934594)
```

**Fix direction:** compare keys plus the node each target resolves to in its own build, or key, rect and matrices, as the hit comparison does. Do not compare raw slot and owner.

**Generator gap:** `compare_scale_edits` has one static recipient and no structural edit, so it cannot catch this. The generator needs seeded unmount, remount and reorder steps with recipients inside `each` or `show`.

## PLAUSIBLE
- **P1 (long-term).** `receives_geometry` (`paint.rs:928`) accepts any `pass_through` node, and `pass_through` also covers the subtree under `pass_through_all` (`layout/patch.rs:1681`). During a splitter drag (`primitives/src/splitter.rs:1782`) or in sidebar icon mode (`shadcn/src/sidebar.rs:380`), every handler or focus node in that subtree moves from `hits` into `recipients`. The pointer cannot reach those as recipients. The table is rebuilt at drag start and end, at a size proportional to the panel contents. I did not measure this.

## NIT
- **N1.** `ShownText` derives only `PartialEq`, not `Eq`. So `*c.recipients != *work.recipients` (`paint.rs:2557`) and `replaced()` compare a recipient's text by content, with no pointer check first. This only affects focused transparent fields, which are rare.
- **N2.** `recipient_changed` (`paint.rs:2098`) checks only the rect and owner. It relies on the `p != was` and `text_changed` triggers for the transform and the text. That is correct today, but the safety net behind it is the cold check, which I1 currently weakens.

## Probed, no finding
- **The recipient table stays out of hit selection and wheel discovery.** `TableIndex::of(scrollers, hits)` and `HitView` read only `hits`. The task's generator checks the miss on the parent alone, and the miss in a fresh wheel gesture.
- **Matrix-only commits share tables.** The painter replaces `c.recipients` only when the content differs, `Commit::tables` uses `replaced`, and the generator asserts `ptr_eq`.
- **Commit and snapshot plumbing.** `Commit::clear` and `is_empty`, `apply_at`, `Presented::take_tables` and the reused pool frame in `compose.rs:1072` all carry the table.
- **Exact owner in `Anchor::of`.** It finds the record by key, then filters with `node_of` on slot, id and owner. Keys are unique per table, so `binary_search` is safe.
- **Nested transparent recipients** (outer gets `(20,40)`, inner gets `(40,80)`). A node that was a recipient when shown and takes the pointer now still uses its shown record. A keyed swap routes to the shown row in its own space. Unmount and remount deliver nothing. All pass plain.
- **Focusable transparent input caret.** `scaled_pass_through_field_keeps_its_presented_ime_caret` passes plain and cold. Without the record's text, `field()` returns `None` and the area becomes the whole box.
- **Allocations per frame.** The `recipients` Vec is retained, and the `Arc` is reallocated only when the table changes. Steady frames allocate nothing.
- **Generator referee independence.** The expected coordinates `(22,12)` and width come from the declared pose and width, analytically. The variant that drops the recipient table is rejected by the same referee, so that part is independent. Its gap is the one in I1.
- **Task tests rerun:** the five `scaled_` tests in `presented_routing` and `clip::tests::the_index_finds_what_a_walk_of_the_table_finds` pass plain and cold.

## Failure classes probed
- 3 (disposal: a stale record after unmount or remount delivers nothing)
- 7 (nesting)
- 8 (identity across remount and keyed swap)
- 11 (referee; I1 is the reverse case, see below)
- 13 (growth and allocation per frame)
- 24 (target chosen by position: the keyed swap resolves by key and instance)
- 26 (second path to one judgement: `Anchor::of` uses the same `node_of` rule as hits)

**Proposed new class: "A referee that compares per-build identity."** Question: does the cold or incremental comparison compare values that each build assigns on its own, such as arena slots, slot generations, reactive owners or property IDs, instead of what they name? If so, it rejects a correct live state after any structural churn. Example: this I1.

No out-of-scope issues to file. The repro file `crates/gui/tests/repro_scale_deliver_claude.rs` is deleted. Early on I ran one shell heredoc into `/dev/null`; it wrote nothing.


## Round 2 (verify only)

**Verdict: PASS.** I1 is FIXED. The new cold check reads as a real referee, but no test yet shows it catching a broken recipient table.

## I1: FIXED

I rebuilt the same 11 repro tests on the round 2 tree. The first two builds failed on FIELD-WIRE's shared errors (`profile/wire.rs:541`, the `[u64; 38]` `Default` derive, issue 834). A retry loop got a clean build on its third try.

- **Plain:** 11 passed. Delivery is unchanged:
  - Nested outer recipient gets `(20,40)`, nested inner gets `(40,80)`.
  - A keyed swap with a stale frame gets `(1,20,40)`.
  - The live table after a swap or an unmount gets `(2,20,40)`.
  - A node that was transparent when shown and takes the pointer now gets `(40,60)`.
  - Unmount and remount deliver nothing.
- **`GUI_COLD_CHECK=1`:** 11 passed. In round 1, six of these tests failed with `recipient geometry differs`:
  - `keyed_swap_routes_to_the_shown_row_in_its_space`
  - `live_table_after_swap_still_places_the_rows`
  - `live_table_after_unmount_still_places_the_survivor`
  - `plain_keyed_recipient_swap_cold`
  - `remounted_row_is_not_the_shown_one`
  - `unmounted_row_receives_nothing`

The engineer's `compare_recipient_structure` (`clip.rs`) covers my scenario: seeded keyed rotations, unmounts and reinserts under `each`, then the whole list hidden and remounted under `show`. Its expected key and point come from the declared row order and pose.

## Is the new comparison still a real referee?

From reading `paint.rs:4107-4124` and `same_recipient_text` (`paint.rs:4242`), it still catches every broken variant I can think of:

| Broken variant | Caught by |
|---|---|
| A dropped table, or a missing or extra row | the length check |
| The wrong node | `target.key` |
| A wrong rect or a wrong offset | the rect translated by its transform's offset |
| A wrong scale or turn | the matrix chain, compared by value |
| Text lost or wrong, including caret, selection and scroll | `same_recipient_text`, with only the per-painter scroll ID cleared |

It drops only the slot and the owner, the per-build values that caused I1. Those are still checked where they mean something: in `node_of` on the live dispatch path.

## Remaining gap (NIT, not run because it needs private API)

No test shows that `scene_differs` rejects a broken recipient table. The generator's broken variant (`broken.recipients = Arc::default()`, `clip.rs:3023`) tests the delivery path, not the cold referee. Class 11 asks for that proof. I suggest a unit test in `paint.rs` `mod tests`, next to the existing `scene_differs` tests at about lines 4909–4920:

```rust
#[test]
fn the_cold_referee_rejects_a_broken_recipient_table() {
    let mut s = crate::Scenario::measuring(
        || crate::div().size(200.0).child(crate::div().size(100.0).scale(0.5).pass_through()
            .on_mouse_down(|_| {}).child(crate::div().size(40.0).cursor(crate::style::Cursor::Pointer))).into_element(),
        200, 200, 1.0).expect("scenario");
    s.frame("one").expect("a frame");
    let a = s.scene().clone(); // or the painter's scene through the crate-private accessor
    let frame = Frame::default();
    assert_eq!(scene_differs(&frame, &a, &a.clone()), None);
    let mut dropped = a.clone();
    dropped.compositing.recipients = Arc::default();
    assert!(scene_differs(&frame, &a, &dropped).is_some(), "a dropped table");
    let mut moved = a.clone();
    let mut rows = moved.compositing.recipients.to_vec();
    rows[0].rect.x += 4.0;
    moved.compositing.recipients = rows.into();
    assert!(scene_differs(&frame, &a, &moved).is_some(), "a wrong rect");
}
```

I deleted `crates/gui/tests/repro_scale_deliver_claude.rs` and confirmed it is gone. I touched no other file and wrote no log files.
