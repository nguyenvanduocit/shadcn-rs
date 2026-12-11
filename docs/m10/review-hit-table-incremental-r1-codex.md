# FAIL — HIT-TABLE-INCREMENTAL r1

**IMPORTANT · class 13. Rounding one row repacks the entire hit space.** The repro commits a shape change in a 40-row page and checks every hit’s rectangle, slop and transform. All remain equal. The painter correctly publishes the new shape, but it sends every changed hit to the spatial index. The index marks that space dirty unconditionally and packs every member. This violates T3’s requirement to reuse spaces whose indexed bounds and membership stayed equal. Compare the new bounds with the stored bounds before marking a space dirty. [paint.rs:2332](../../crates/gui/src/paint.rs#L2332) · [clip.rs:1001](../../crates/gui/src/clip.rs#L1001) · [clip.rs:1009](../../crates/gui/src/clip.rs#L1009)

**Repro** (`crates/gui/tests/poc_hti_codex.rs`, removed after the run)

```rust
use gui::inspect::hit_work;
use gui::prelude::*;
use gui::style::Corners;
use gui::{Scenario, Signal, div};

#[test]
fn rounding_one_box_keeps_the_spatial_index() {
    let radius = Signal::new(0.0_f32);
    let mut s = Scenario::measuring(move || {
        div().children((0..40).map(|i| {
            let row = div().width(80.0).height(10.0).on_click(|_| {});
            if i == 5 { row.radius(move || Corners::all(radius.get())) } else { row }
        })).into_element()
    }, 100, 400, 1.0).unwrap();
    s.settle().unwrap();
    let before = s.presented();
    let start = hit_work();
    s.act("round one row", || radius.set(4.0));
    s.settle().unwrap();
    let after = s.presented();
    assert!(after.commit > before.commit);
    assert_eq!(before.hits.len(), after.hits.len());
    assert!(before.hits.iter().zip(after.hits.iter()).any(|(a,b)| a.shape != b.shape));
    for (a,b) in before.hits.iter().zip(after.hits.iter()) {
        assert_eq!((a.rect, a.slop, a.transform), (b.rect, b.slop, b.transform));
    }
    let work = hit_work().since(start);
    assert_eq!(work.spaces_built, 0, "{work:?}");
}
```

`SHADCN_RS_AGENT=REVIEW-HTI-codex cargo test -p gui --features testing --test poc_hti_codex -- --nocapture` exited 101.

```text
thread 'rounding_one_box_keeps_the_spatial_index' (3625955) panicked at crates/gui/tests/poc_hti_codex.rs:28:5:
assertion `left == right` failed: HitWork { table_walks: 0, index_builds: 1, spaces_built: 1, candidates: 0, placed: 0 }
  left: 1
 right: 0
```

**Plausible**

- The cold check skips scroll extents for ordinary scrollers too. An incorrect `end` could change whether a wheel scrolls that box, yet pass the comparison. Check the published extent against its own live layout’s range, which also permits history-dependent virtual-list estimates. A retained `recorded` range needs a coverage check against the retained recording. I did not reproduce a stale extent. [paint.rs:4797](../../crates/gui/src/paint.rs#L4797) · [scroll.rs:1601](../../crates/gui/src/compositor/scroll.rs#L1601)
- A patch scans all moving nodes for endpoints. A single endpoint anywhere sends even an unrelated patch through the full walk. The work counters omit the scan. [paint.rs:2292](../../crates/gui/src/paint.rs#L2292)
- The UI and render thread can contend on the placement mutex. Every hit through `spaces_at` holds it through the space-tree query, including cache hits. Commit and presentation carry the index alongside the table, and lookup verifies the allocation identity. I found no stale-table or cross-window hit. [clip.rs:1090](../../crates/gui/src/clip.rs#L1090)

**Nit.** The compositor wheel and zoom cases assert presentation advances. The two list UI rows call `settle` and check upper bounds on work, so a skipped UI commit could satisfy their assertions. Check that the UI commit advances and its presented scroll offset reaches the requested value. [hit_table_measure.rs:249](../../crates/shadcn/tests/hit_table_measure.rs#L249)

**Out of scope.** The shifting-window walk is already filed with the architect. On HEAD `4d4695f3`, both `scrolled_children_move_up_and_are_clipped` and `a_scroll_offset_moves_content_by_whole_device_pixels` assert directly on layout output before paint or hit indexing. This source spot-check supports their pre-existing classification. I did not rerun those tests or independently verify the other 17. [layout/tests.rs:1263](../../crates/gui/src/layout/tests.rs#L1263)
