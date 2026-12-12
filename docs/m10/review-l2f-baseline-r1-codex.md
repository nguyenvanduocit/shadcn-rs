# L2F-BASELINE r1 Codex review

Four IMPORTANT findings block the one-layout and complete-answer guarantees. I reproduced each on macOS in both modes. Engine paths below are relative to `crates/gui/src/layout/engine/`. The repro commands use the test file in the appendix and this environment.

```sh
export SHADCN_RS_AGENT=L2F-BASELINE-REVIEW-CODEX
```

## 1. IMPORTANT — A padded paragraph changes height depending on which question came first

At `cache.rs:1431–1436`, the new layout hit returns a final answer for a later measure. At `leaf.rs:246–274`, layout supplies the inset-adjusted available width while measurement also supplies the original known border-box width. GUI text prefers the known width at `crates/gui/src/layout/leaf.rs:359–364`.

With real `Leaf::Text` containing “test test”, width 80 and left padding 30, placement wraps at 50. The subsequent measure hits and returns height **48** and baselines **18, 42**. A fresh measure at the identical proposal wraps at 80 and returns height **24** and baselines **18, 18**. A separate fixed-height repro isolates a last-line change of 13 vs 5 with equal sizes. Both paths need to shape at the same content width. Cover both question orders.

```sh
cargo test -p gui --features testing --test poc_l2f_r1_codex -- actual_text padded_wrap
```

## 2. IMPORTANT — Two pending siblings still place a fill twice

At `mod.rs:2260–2263` deferral requires an empty parent cache. A 100 × 20 typed row with a hug and a fill retains that cache when both content edits report `Inner`. The hug grows from 20 to 40 while the fill's content also changes. The jobs run before the parent inspects their results (`mod.rs:2297–2307`). The boundary job at `mod.rs:2402–2413` places the fill at its previous width of 80. The hug fails verification, so the viewport pass places the row and its fill at the new width of 60 (`mod.rs:2376–2382, 2050`).

Both child requests were `PerformLayout` with `ran=true` in the same pass. The final box is right. `check_passes` reports `[1]: 0 measures, 2 layouts (1 allowed)`. Include multiple pending edits in the generator and defer placement wherever a pending sibling can change the proposal.

```sh
cargo test -p gui --features testing --test poc_l2f_r1_codex both_dirty -- --nocapture
```

## 3. IMPORTANT — A stretch child can supply a height-dependent line through a false D430 flag

`mod.rs:1506–1511` sets every leaf's baseline dependency to false. `mod.rs:1800` propagates this through stretch. The known-height shortcut at `cache.rs:249–256, 1371–1377` then replaces the size and keeps the old line.

A test leaf declares `available_height=true`, `width_reads_height=false` and `width_alone=false` under the existing `Measure` contract (`mod.rs:346–355, 384–392`). Its width is 8 and its baseline is half the supplied height. In a default typed row, measuring 80 × 20 then 80 × 40 gives **10** on the second ask, against **20** cold. This exercises the generic engine with a custom measure. Ordinary GUI text is height-independent. The D430 assumption about top-shaped leaves needs an enforceable premise or a conservative dependency for other measures.

```sh
cargo test -p gui --features testing --test poc_l2f_r1_codex leaf_reads_height
```

## 4. IMPORTANT — The live pass gate accepts a repeated projected B

`trace.rs:199–207` observes repetitions by raw input. `cache.rs:714–718` counts repeated projected runs in a single slot, but `cache.rs:779–806` visits that slot only once and `cache.rs:900–905` uses the raw repetition result whenever a trace exists. The direct `Passes::record` test at `crates/gui/tests/typed_layout.rs:5440–5458` misses this distinction.

A typed row styled 80 wide receives three 80 × 20 requests in one pass, inherent, content, then inherent with an unused parent width of 300. The mode switch clears the store (`cache.rs:1451–1461`). All three run. The first and third project identically, as expected since no percentage reads that width. The diagnostic prints `B(=80 x =20) -> 20 ran 2x`, yet `fault(Bound::RegionRoot, false)` returns `None`. This is a diagnostic-parent repro with the ordinary cache. Count executions per projected cell on the live trace and keep raw repetition for the cold referee.

```sh
cargo test -p gui --features testing --test poc_l2f_r1_codex projected_repeat -- --nocapture
```

## NIT — The ADR edit landed in the usage table

`docs/adr/0027-a-typed-container-lays-out-in-one-pass.md:45` puts three fields into a two-column historical count table. Line 658 still says the structural exemption stays, contradicting line 518. Restore the historical count and put the new rule in the three-column table at line 658.

```sh
rg -n '^\| Baseline alignment|D398 withdrawn' docs/adr/0027-*
```

## Checks that held

- Twenty filtered `typed_layout` tests passed plain and cold, including the broken baseline and ratio placements, dropped answer, boundary and D372 variants. The IMA answer comparison uses raw proposals and fresh subtree executions. Its seeded report recorded zero duplicate placements and zero unequal merges on its sample.
- `chrome_layout::layout_matches_chrome` passed in both modes with 57 matching fixtures, including the nested row, and one existing documented exception. The additional grid ratio and RTL wrap checks passed in both modes.
- The retained generator passed 400 additional baseline seeds on four schedules with 24 edits each, plain, including its own sequential cold comparison.
- The steady allocation check passed. The D372 fixture recorded 5,809 allocations both ways. The release table counts of 170,007 misses and 60,000 leaf measures on both schedules come from `docs/m10/l2f-baseline-handoff.md:105–107`. I limited execution to filtered tests and repros.

```sh
TYPED_FROM=3000075 TYPED_SEEDS=3000475 TYPED_ALL=1 cargo test -p gui --features testing --test typed_layout typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit -- --exact --nocapture
```

<details>
<summary>Repro source and commands for both modes</summary>

I removed the temporary file after running these commands. Its contents are included for reproduction at `crates/gui/tests/poc_l2f_r1_codex.rs`.

```sh
cargo test -p gui --features testing --test poc_l2f_r1_codex -- --nocapture
GUI_COLD_CHECK=1 cargo test -p gui --features testing --test poc_l2f_r1_codex -- --nocapture
```

```rust
use gui::layout::engine::{
    Change, Measure, MeasureReads, Measured, Node, Schedule, Worker, check_passes, cold_answer, trace_ask,
};
use taffy::prelude::*;
use taffy::{LayoutInput, RequestedAxis, RunMode, SizingMode};
type Style = taffy::Style<String>;
struct Cx;
impl Worker for Cx {
    fn with_worker<R>(f: impl FnOnce(&mut Self) -> R) -> R {
        f(&mut Cx)
    }
}
#[derive(Clone)]
struct Label(f32);
impl Measure for Label {
    type Cx = Cx;
    fn reads(&self) -> MeasureReads {
        if self.0 < 0.0 {
            MeasureReads {
                available_height: true,
                width_reads_height: false,
                width_alone: false,
            }
        } else {
            MeasureReads::TEXT
        }
    }
    fn measure(&self, _: &mut Cx, known: Size<Option<f32>>, av: Size<AvailableSpace>) -> Measured {
        if self.0 == 70. {
            let width = known.width.map_or(av.width, AvailableSpace::Definite);
            let wrap = matches!(width,AvailableSpace::Definite(w) if w<70.);
            let h = if wrap { 16. } else { 8. };
            return Measured {
                size: Size {
                    width: if wrap { 35. } else { 70. },
                    height: h,
                },
                baselines: taffy::Baselines {
                    first: Some(5.),
                    last: Some(h - 3.),
                },
            };
        }
        let h = if self.0 < 0.0
            && let AvailableSpace::Definite(h) = av.height
        {
            h
        } else {
            8.0
        };
        Measured {
            size: Size {
                width: self.0.abs(),
                height: h,
            },
            baselines: taffy::Baselines {
                first: Some(h / 2.0),
                last: Some(h / 2.0),
            },
        }
    }
}
type N = Node<Style, Label>;
fn label(w: f32) -> N {
    N::new(Style::default(), Some(Label(w)))
}
fn css(style: Style, kids: Vec<N>) -> N {
    let mut n = N::new(style, None);
    n.children = kids;
    n.recount();
    n
}
fn p(h: f32) -> LayoutInput {
    LayoutInput {
        run_mode: RunMode::ComputeSize,
        axis: RequestedAxis::Both,
        sizing_mode: SizingMode::InherentSize,
        known_dimensions: Size {
            width: Some(80.),
            height: Some(h),
        },
        available_space: Size {
            width: AvailableSpace::Definite(80.),
            height: AvailableSpace::Definite(h),
        },
        ..LayoutInput::HIDDEN
    }
}
fn lay(n: &mut N) {
    n.compute_root(
        Size::MAX_CONTENT,
        &mut Cx,
        Schedule {
            parallel: false,
            reverse: false,
        },
    );
}
#[test]
fn both_dirty() {
    let mut root = N::row(
        Style {
            size: Size {
                width: length(100.),
                height: length(20.),
            },
            ..Style::default()
        },
        |r| {
            r.hug(label(20.));
            r.fill(1., label(15.));
        },
    );
    root.recount();
    root.trace_questions();
    lay(&mut root);
    for (i, w) in [40., 25.].into_iter().enumerate() {
        let child = &mut root.children[i];
        child.leaf = Some(Label(w));
        let change = child.settle(false, true, Change::None);
        eprintln!("child {i} {change:?} boundary {}", child.is_boundary());
        root.settle_child(i, change);
    }
    lay(&mut root);
    let c = &root.children[1];
    eprintln!(
        "proposals {:?}",
        c.questions()
            .iter()
            .map(|q| (q.raw.run_mode, q.raw.known_dimensions, q.ran))
            .collect::<Vec<_>>()
    );
    assert_eq!(c.layout().size.width, 60.);
    assert_eq!(check_passes(&root), Vec::<String>::new());
}
#[test]
fn leaf_reads_height() {
    let make = || {
        N::row(Style::default(), |r| {
            r.hug(label(-8.));
        })
    };
    let mut n = make();
    n.recount();
    n.trace_questions();
    n.question_pass(&mut |n| {
        trace_ask(n, p(20.), &mut Cx);
        let actual = trace_ask(n, p(40.), &mut Cx);
        let expected = cold_answer(&mut make(), p(40.), &mut Cx);
        assert_eq!(actual.baselines, expected.baselines);
    })
}
#[test]
fn padded_wrap() {
    let make = || {
        let mut n = label(70.);
        n.style.padding.left = length(20.);
        n
    };
    let mut n = make();
    n.recount();
    let mut q = p(40.);
    q.run_mode = RunMode::PerformLayout;
    let placed = trace_ask(&mut n, q, &mut Cx);
    q.run_mode = RunMode::ComputeSize;
    let hit = trace_ask(&mut n, q, &mut Cx);
    let cold = cold_answer(&mut make(), q, &mut Cx);
    eprintln!(
        "placed {:?}, hit {:?}, cold {:?}",
        placed.baselines, hit.baselines, cold.baselines
    );
    assert_eq!(cold.baselines, hit.baselines);
}
#[test]
fn grid_ratio() {
    for height in [10_f32, 80.] {
        let mut child = label(15.);
        child.style.size.height = length(height);
        let mut grid = css(
            Style {
                display: Display::Grid,
                aspect_ratio: Some(2.),
                size: Size {
                    width: length(60.),
                    height: auto(),
                },
                ..Style::default()
            },
            vec![child],
        );
        lay(&mut grid);
        assert_eq!(grid.layout().size.height, height.max(30.));
        assert!(check_passes(&grid).is_empty());
    }
}
#[test]
fn projected_repeat() {
    let mut n = N::row(
        Style {
            size: Size {
                width: length(80.),
                height: auto(),
            },
            ..Style::default()
        },
        |r| {
            r.hug(label(8.));
        },
    );
    n.recount();
    n.trace_questions();
    let a = p(20.);
    let b = LayoutInput {
        sizing_mode: SizingMode::ContentSize,
        ..a
    };
    let d = LayoutInput {
        parent_size: Size {
            width: Some(300.),
            height: None,
        },
        ..a
    };
    n.question_pass(&mut |n| {
        for ask in [a, b, d] {
            trace_ask(n, ask, &mut Cx);
        }
    });
    let qs = n.questions();
    let passes = n.passes();
    eprintln!(
        "ran {:?} passes {} fault {:?}",
        qs.iter().map(|q| q.ran).collect::<Vec<_>>(),
        passes.questions(),
        passes.fault(gui::layout::engine::Bound::RegionRoot, false)
    );
    assert!(qs.iter().all(|q| q.ran));
    assert_eq!(qs[0].projected, qs[2].projected);
    assert!(passes.fault(gui::layout::engine::Bound::RegionRoot, false).is_some());
}
#[test]
fn actual_text() {
    use gui::layout::{BoxStyle, Leaf};
    let make = || {
        let mut s = BoxStyle::default();
        s.padding.left = 30.;
        Node::new(
            s,
            Some(
                Leaf::Text {
                    width_rounds_up: false,
                    content: "test test".into(),
                    text: gui::style::ResolvedText::root(gui::Color::BLACK),
                    runs: Default::default(),
                    objects: vec![],
                }
                .measuring(),
            ),
        )
    };
    let mut ts = gui::text::TextSystem::new();
    let mut n = make();
    n.recount();
    n.trace_questions();
    let mut q = p(40.);
    q.known_dimensions.height = None;
    q.available_space.height = AvailableSpace::MaxContent;
    n.question_pass(&mut |n| {
        trace_ask(
            n,
            LayoutInput {
                run_mode: RunMode::PerformLayout,
                ..q
            },
            &mut ts,
        );
        let hit = trace_ask(n, q, &mut ts);
        let cold = cold_answer(&mut make(), q, &mut gui::text::TextSystem::new());
        assert!(!n.questions()[1].ran);
        assert_eq!((hit.size, hit.baselines), (cold.size, cold.baselines));
    });
}
#[test]
fn rtl_wrap() {
    use taffy::FlexDirection::*;
    for flex_direction in [Row, RowReverse, Column, ColumnReverse] {
        for flex_wrap in [FlexWrap::Wrap, FlexWrap::WrapReverse, FlexWrap::NoWrap] {
            let make = || {
                let children = [22., 26., 41., 38., 29.]
                    .into_iter()
                    .enumerate()
                    .map(|(i, w)| {
                        let mut n = label(w);
                        n.style.padding.top = length(2. * i as f32);
                        n.style.margin.top = length(i as f32);
                        n
                    })
                    .collect();
                css(
                    Style {
                        direction: taffy::Direction::Rtl,
                        flex_direction,
                        flex_wrap,
                        align_items: AlignItems::BASELINE,
                        ..Style::default()
                    },
                    children,
                )
            };
            let q = p(40.);
            let a = cold_answer(&mut make(), q, &mut Cx);
            let b = cold_answer(
                &mut make(),
                LayoutInput {
                    run_mode: RunMode::PerformLayout,
                    ..q
                },
                &mut Cx,
            );
            assert_eq!(a.baselines, b.baselines, "{flex_direction:?} {flex_wrap:?}");
        }
    }
}
```

</details>

FAIL
