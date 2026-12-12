# BASELINE-STALE r1, Codex review (copied by the orchestrator)

FAIL — two IMPORTANT findings, both work-count regressions. Each turns a one-child edit into a layout pass over
1,000 fixed siblings. The first happens even when every field of the child's answer is unchanged.

## 1. [IMPORTANT] After a resize, `final_answer` cannot find the answer the parent used
- The parent records its latest question in `c.input` (mod.rs:2720), then accepts a cache hit for an equivalent
  question (cache.rs:1195). The cached entry keeps its original `LayoutInput`.
- After a resize from 400 to 500, `final_answer`'s exact-input lookup (cache.rs:1076) misses, even when the edited
  fixed child returns exactly the same measurement.
- `relayout` treats the missing answer as a change (mod.rs:2151).
- `(calls, misses)` went from `(2, 1)` under the old rule to `(1002, 2)`. Without the resize, both rules give
  `(2, 1)`.

## 2. [IMPORTANT] A change of only the last baseline relays out a typed row that reads only the first
- The second child's size, overflow and first baseline stay the same; its last baseline changes from 6 to 7.
- `answers_as_before` compares the whole `Baselines` value (cache.rs:328), but the typed row reads only
  `out.baselines.first` (typed.rs:756).
- `(calls, misses)` went from `(2, 1)` to `(1003, 2)`, with no resize.
- Real text measurement produces this field (leaf.rs:457).

## Repro (`old = true` selects the pre-fix boundary rule)

```rust
use gui::layout::engine::{Change, Measure, Measured, Node, Schedule, set_boundary_size_only};
use taffy::prelude::*;
struct Label(f32);
impl Measure for Label {
    type Cx = ();
    fn measure(&self, _: &mut (), _: Size<Option<f32>>, _: Size<AvailableSpace>) -> Measured {
        Measured { size: Size { width: 8., height: 8. }, baselines: taffy::Baselines { first: Some(5.), last: Some(self.0) } }
    }
}
fn misses(old: bool, resize: bool, last: f32, n: usize) -> (u64, u64) {
    let previous = set_boundary_size_only(old);
    let mut root = Node::row(Style::default(), |r| { for _ in 0..n { r.fixed(10., Node::new(Style::default(), Some(Label(6.)))); } });
    root.style.size.height = length(20.);
    root.recount();
    let layout = |tree: &mut Node<Style, Label>, width| tree.compute_root(
        Size { width: AvailableSpace::Definite(width), height: AvailableSpace::Definite(20.) }, &mut (),
        Schedule { parallel: false, reverse: false });
    layout(&mut root, 400.);
    let size_before = root.children[1].layout().size;
    let width = if resize { 500. } else { 400. };
    layout(&mut root, width);
    assert_eq!(root.children[1].layout().size, size_before);
    assert!(root.children[1].is_boundary());
    root.children[1].leaf = Some(Label(last));
    let change = root.children[1].settle(false, true, Change::None);
    root.settle_child(1, change);
    let stats = layout(&mut root, width);
    set_boundary_size_only(previous);
    (stats.calls, stats.misses)
}
#[test] fn bs_comparison() { assert_eq!(misses(false, true, 6., 1000), misses(true, true, 6., 1000)); }
#[test] fn bs_last() { assert_eq!(misses(false, false, 7., 1000), misses(true, false, 7., 1000)); }
```

Both tests exited 101 with the numbers above.
