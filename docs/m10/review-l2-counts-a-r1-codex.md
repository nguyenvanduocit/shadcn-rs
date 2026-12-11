# L2-COUNTS-A r1, Codex review (copied by the orchestrator)

FAIL — D372 gate (1).

[IMPORTANT] crates/gui/src/layout/engine/cache.rs:962 — reusing a width-only answer can change an exact width. With an
exact outer width 16_000_001.0 and left padding 0.5, the width-only probe subtracts the padding and adds it back in
f32 (16_000_000.0); a fresh both-sizes probe returns the exact width. The new path copies the first into the second
answer and the difference reaches the root box. Width-only branches: typed.rs:1274 and typed.rs:1758. Fix: return the
original exact outer width from `f.w` in both width-only branches; add row and stack cases with fractional padding and
an exact width where subtract-and-restore changes the value to the generator.

[PLAUSIBLE] handoff:89 — gates (3) and (5) baseline isolates only the lookup: both binaries include the new
`heights_read` work, and `layout_bench cold1` builds and recounts trees inside the measured process
(layout_bench.rs:522). Repeat the interleaved comparison against the complete pre-change implementation.

[PLAUSIBLE] typed_layout.rs:2005 — gate (4)'s cold allocation count is unverified: the cited test lays out first
outside the counter. Record before/after allocations around the first layout of equivalent fresh trees.

No defect found in the per-mode leaf flag or the scheduling predicate (`has` and `get` share `at_known_height`).

## Repro (crates/gui/tests/poc_l2a_codex.rs, removed)

```rust
use gui::layout::engine::{Align, Measure, Measured, Node, Place, Precision, Schedule, set_precision};
use taffy::prelude::*;

struct Leaf;
impl Measure for Leaf {
    type Cx = ();
    fn measure(&self, _: &mut (), _: Size<Option<f32>>, _: Size<AvailableSpace>) -> Measured {
        Measured::size(Size::ZERO)
    }
}
type N = Node<Style<String>, Leaf>;

fn layout(root: &mut N) -> f32 {
    root.recount();
    root.compute_root(Size::MAX_CONTENT, &mut (), Schedule::default());
    root.layout().size.width
}

fn width(p: Precision, prime: bool, stack: bool) -> f32 {
    let previous = set_precision(p);
    let mut style = Style::default();
    style.size = Size { width: length(16_000_001.0), height: length(30.0) };
    style.padding.left = length(0.5);
    let leaf = N::new(Style::default(), None);
    let child = if stack {
        N::stack(style, |s| { s.child(Place { x: Align::Start, y: Align::Start }, leaf); })
    } else {
        N::row(style, |r| { r.hug(leaf); })
    };
    let child = if prime {
        let mut warm = N::row(Style::default(), |r| { r.fit(1.0, child); });
        layout(&mut warm);
        warm.children.pop().unwrap()
    } else { child };
    let middle = N::row(Style::default(), |r| { r.hug(child); });
    let mut root = N::row(Style::default(), |r| { r.hug(middle); });
    let result = layout(&mut root);
    set_precision(previous);
    result
}

fn check(stack: bool) {
    let cold = width(Precision::Off, false, stack);
    assert_eq!(cold, 16_000_001.0);
    assert_eq!(width(Precision::Off, true, stack), cold);
    assert_eq!(width(Precision::On, true, stack), cold);
}

#[test]
fn padded_exact_width_row() { check(false); }

#[test]
fn padded_exact_width_stack() { check(true); }
```

Output: both FAILED at the last assertion, `left: 16000000.0 right: 16000001.0` (exit 101).
