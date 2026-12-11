PASS — APPEND-ALLOC r1. No IMPORTANT finding for the D382 workload.

[PLAUSIBLE] crates/gui/src/clip.rs:872 — The new membership pass uses an unbounded `u32` range as the left iterator of `zip`. In a checked build, advancing it at `u32::MAX` panics before it yields that representable ID. The former pass enumerated the slice with `usize` and converted each index. The reduced repro below reached the failing iterator state. I did not build a multi-billion-hit table or reproduce this through the GUI. Use `space_of.iter().enumerate()` and restore the previous checked index conversion.

[NIT] crates/gui/src/clip.rs:3901 — The allocation test's comment promises O(n) work. STR packing sorts arbitrary coordinates in O(n log n) worst-case time. Use the complexity already documented above `Rtree` at line 1320. Documentation finding from inspection.

The public point-query probe passed for 0 and 1 entries and for counts immediately below, at, and above 16, 256 and 4,096. It placed the only hittable box first, midway and last. The all-finite run exercises exact level boundaries. The mixed run also exercises the loose-box path. In the implementation, each STR comparator ends in a distinct entry or run index, each rewritten scratch slot belongs to an already-consumed run, and each parent span stays relative to the preceding level. I found no changed hit or z-order result.

The allocation test brackets the synchronous rebuild and performs its fresh-build comparison outside the counter. For a fixed number of spaces, each membership buffer has its counted capacity, including the separate finite and loose counts. The total node capacity sums the successive rounded-up level sizes. The handoff reports 13/12/12 allocations for append/insert/remove at every measured size. I did not independently rerun those measurements. The growth walk compares the winning table index on the actual query path. The structural referee also reconstructs membership from the hits' transforms and checks every level's coverage of its predecessor. This gives it evidence independent of the fresh packer for wrong-space entries and shifted cuts.

Out of scope — D383 remains with performance-dx-lead. The handoff reports frame allocations of 119/123/125 against ceilings of 97/102/104.

### Repro code

```rust
use gui::prelude::*;
use gui::{Scenario, div};

#[test]
fn final_representable_member_index() {
    let mut ids = u32::MAX..;
    let mut remaining = ids.by_ref().zip([0_u32]);
    assert_eq!(remaining.next(), Some((u32::MAX, 0)));
}

#[test]
fn only_one_box_hits_at_each_level_boundary() {
    let mut s = Scenario::measuring(
        || div().width(48.0).height(48.0).on_click(|_| {}).into_element(),
        64, 64, 1.0,
    ).unwrap();
    s.frame("one box").unwrap();
    let mut p = (*s.presented()).clone();
    let h = *p.hits.last().unwrap();
    let pick = |p: &_| gui::interact::hit_presented(s.last(), Some(p), 12.0, 12.0);
    let want = pick(&p);
    assert!(want.is_some());
    p.hits = Vec::new().into();
    assert_eq!(pick(&p), None);
    for n in [1, 15, 16, 17, 255, 256, 257, 4095, 4096, 4097] {
        for exceptional in [false, true] {
          for at in [0, n / 2, n - 1] {
            let mut boxes = vec![h; n];
            for (i, b) in boxes.iter_mut().enumerate() {
                if i != at {
                    b.rect.x = if exceptional {
                        [80.0, -80.0, f32::MAX, f32::INFINITY, f32::NAN][i % 5]
                    } else {
                        80.0
                    };
                    b.rect.width = 0.0;
                }
            }
            p.hits = boxes.into();
            assert_eq!(pick(&p), want, "n={n} at={at}");
          }
        }
    }
}
```

### Filtered runs on macOS

```text
SHADCN_RS_AGENT=APPEND-ALLOC cargo test -p gui --test poc_aa_codex only_one_box_hits_at_each_level_boundary -- --exact
test only_one_box_hits_at_each_level_boundary ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.36s

SHADCN_RS_AGENT=APPEND-ALLOC cargo test -p gui --test poc_aa_codex final_representable_member_index -- --exact
test final_representable_member_index ... FAILED
thread 'final_representable_member_index' (5473614) panicked at /rustc/20ddd01716a87c0fcf06ae4752d85a4abc15bcdf/library/core/src/iter/range.rs:548:1:
attempt to add with overflow
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1 filtered out; finished in 0.00s
```
