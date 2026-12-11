# L2-COUNTS-C r1, Codex review (copied by the orchestrator)

FAIL — one IMPORTANT finding.

## 1. [IMPORTANT] A baseline-aligned row still lays out a typed child twice when its content outgrows the ratio

**Case:** a 60 px wide wrapping row with `aspect-ratio: 2`, so it starts 30 px tall. It holds two typed children
aligned by baseline: one is `50%` tall, the other 60 px tall. In one `compute_root`, the percentage-height child is
laid out twice. That breaks issue 98's bound of one layout per node.

**Code path:**
1. `preliminary` calls `calculate_children_base_lines` (flex.rs:486) before the row reaches `stops` (flex.rs:500).
2. With two children on the line aligned by baseline, that function asks `RunMode::PerformLayout` of each child
   (flex.rs:1778).
3. So the `50%` child is laid out at 15 px before the row rejects the 30 px height.
4. `with_ratio` then reruns the row at 60 px (sizing.rs:323), where that child needs 30 px.

Both `Ratio::stands` decisions agree; the first child layout simply happens too early.

**Repro** (run plain and with `GUI_COLD_CHECK=1`, both exit 101):

```rust
use gui::layout::engine::{Measure, Measured, Node, Schedule};
use taffy::prelude::*;
type Style = taffy::Style<String>;
struct Leaf;
impl Measure for Leaf {
    type Cx = ();
    fn measure(&self, _: &mut (), _: Size<Option<f32>>, _: Size<AvailableSpace>) -> Measured { Size::ZERO.into() }
}
type N = Node<Style, Leaf>;
#[test]
fn baseline_ratio() {
    let mut root = N::new(Style {
        size: Size { width: length(60.), height: auto() },
        aspect_ratio: Some(2.),
        flex_wrap: FlexWrap::Wrap,
        align_items: AlignItems::BASELINE,
        ..Style::default()
    }, None);
    for height in [percent(0.5), length(60.)] {
        root.children.push(N::row(Style { size: Size { width: length(20.), height }, ..Style::default() },
            |r| { r.hug(N::new(Style::default(), Some(Leaf))); }));
    }
    root.recount();
    root.compute_root(Size { width: AvailableSpace::Definite(400.), height: AvailableSpace::MaxContent }, &mut (),
        Schedule { parallel: false, reverse: false });
    let layouts: Vec<_> = root.children.iter().map(|n| n.passes().layouts).collect();
    println!("root {:?}, child layouts {layouts:?}", root.layout().size);
    assert_eq!(layouts, [1, 1]);
}
```

```
root Size { width: 60.0, height: 60.0 }, child layouts [2, 1]
assertion `left == right` failed  left: [2, 1]  right: [1, 1]
```

## Checked, no finding
- **Geometry:** a 24-case comparison against the whole-run variant passed. It covered nested ratio wraps,
  wrap-reverse, absolute children, definite heights and min/max clamps.
- **The seal:** no blocker in the `run_jobs` / `plan_jobs` seal.
- **97's closure:** no blocker. Issue 1027 names the seed, the node path, the constraints and the expected width
  bound.
