//! Typed containers (ADR-0027, L2): `row()`, `column()` and `stack()` laid
//! out by `layout::engine::typed`, checked four ways.
//!
//! - **The ADR's own numbers**: the shrink and grow tables ("How fits
//!   shrink", "How fills grow"), the `AtMost` row, spacers, overlays, the
//!   stack, written as the ADR computes them by hand.
//! - **A seeded generator** (AGENTS.md, "A seeded generator per engine
//!   area"): random typed trees under random edits (text, a child's slot,
//!   a container's kind, gap, padding and direction, the space), each step
//!   judged against a cold rebuild and against [`model`], an independent
//!   reading of the ADR's rules: a recursive function with no cache, no
//!   `LayoutInput`, no relayout boundary, that reads the description and
//!   not the engine's tree. Every step also checks that each slot's size
//!   lies within its [min, max] and checks the live and cold pass bounds
//!   (`check_passes`, a gate again by D399): two measures and one layout per
//!   node of a pure typed subtree; under CSS containers each question once,
//!   one width alone and one both-sizes measure per (width, height) cell,
//!   the root-relative count below a region's root and the tripwire of
//!   `ROOT_FINITE_CEILING` finite widths and heights (D397); one layout a
//!   node everywhere. Every step's counters and misses are the same on the four
//!   schedules (G4, D399), and the scaling test
//!   (`the_bridge_region_scales_by_a_constant_factor`) holds the bridge
//!   region's work per node constant in siblings and in a chain's tail
//!   (D403).
//! - **The failure classes** of `docs/failure-classes.md` the engine
//!   touches: a measure kept across a change inside (cache invalidation), a
//!   panic in a measure part-way through a pass, growth per frame (a steady
//!   frame allocates nothing; a relayout allocates the same at 100 and
//!   1 000 children).
//! - **Referee proofs**: the gate and the model each shown to catch a
//!   deliberately broken variant.

#![expect(
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::expect_used,
    clippy::indexing_slicing,
    reason = "a test harness: small numbers, and a failure is a failed test"
)]

use std::sync::atomic::{AtomicBool, Ordering};

use gui::layout::engine::typed::{Kind, Row};
use gui::layout::engine::{
    Align, Anchor, Change, Edge, Item, Lay, Measure, MeasureReads, Measured, Node, NodeStyle, Offset, Place, Precision,
    Px, ROOT_FINITE_CEILING, Schedule, Slot, Typed, Worker, check_passes, check_passes_split, set_boundary_size_only,
    set_boundary_whole_answer, set_drop_margin_answers, set_layout_baseline_probe, set_layout_ratio_probe,
    set_precision,
};
use taffy::prelude::*;
use taffy::{Layout, Point};

#[path = "typed_layout/baseline_edits.rs"]
mod baseline_edits;
#[path = "typed_layout/depth.rs"]
mod depth;
#[path = "typed_layout/edge.rs"]
mod edge;
#[path = "typed_layout/forwarding.rs"]
mod forwarding;
#[path = "typed_layout/ima.rs"]
mod ima;
#[path = "typed_layout/intrinsic_chrome.rs"]
mod intrinsic_chrome;
#[path = "typed_layout/keys.rs"]
mod keys;
use gui::layout::engine::{Question, QuestionKind, TraceVariant, cold_answer, same_request, trace_ask};
type Style = taffy::Style<String>;

// ── Leaves ───────────────────────────────────────────────────────────────────

/// Set to make every [`Leaf::Panic`] panic when measured.
static PANIC: AtomicBool = AtomicBool::new(false);

/// Held by each test that sets [`PANIC`], so two never set it at once.
static PANICKING: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// What a leaf measures: text 7 px a character and 20 px a line, wrapped at
/// spaces, or a leaf that panics while [`PANIC`] is set.
#[derive(Clone, Debug, PartialEq)]
enum Leaf {
    Text(String),
    Panic,
    /// Text set in columns of lines 20 px tall: as many lines to a column
    /// as the height it is given holds, so its width reads its height
    /// (D091, rule 6).
    Tall(String),
    /// A box 8 x 8 whose first baseline is 5 px down and whose last is
    /// this far down (as text measures both: issue 1033, review r1).
    Lined(f32),
    Line(f32),
    LimitWidth,
    Limit,
    /// App code that answers this, whatever it is asked (the hostile
    /// magnitudes of `depth::membrane`, ADR-0055 §7).
    Answer(Measured),
    /// A one-line field, 140 x 20, which a percentage width compresses
    /// (D573).
    Field,
}

/// [`Leaf::Tall`]'s size.
fn tall_size(s: &str, known: Size<Option<f32>>, available: Size<AvailableSpace>) -> Size<f32> {
    let words = s.split(' ').count().max(1);
    let longest = s.split(' ').map(str::len).max().unwrap_or(0) as f32 * 7.0;
    let height = known.height.or(match available.height {
        AvailableSpace::Definite(h) => Some(h),
        _ => None,
    });
    let per = height.map_or(words, |h| ((h / 20.0).floor() as usize).clamp(1, words));
    let columns = words.div_ceil(per);
    Size {
        width: known.width.unwrap_or(columns as f32 * (longest + 7.0)),
        height: known.height.unwrap_or(per as f32 * 20.0),
    }
}

fn text_size(s: &str, width: AvailableSpace) -> Size<f32> {
    let words: Vec<usize> = s.split(' ').map(str::len).collect();
    let longest = words.iter().copied().max().unwrap_or(0) as f32 * 7.0;
    let all = s.len() as f32 * 7.0;
    let width = match width {
        AvailableSpace::MinContent => longest,
        AvailableSpace::MaxContent => all,
        AvailableSpace::Definite(w) => w.min(all).max(longest),
    };
    let mut lines = 1_u32;
    let mut line = 0.0_f32;
    for w in words {
        let w = w as f32 * 7.0;
        if line > 0.0 && line + 7.0 + w > width + 0.01 {
            lines += 1;
            line = w;
        } else {
            line += if line > 0.0 { 7.0 + w } else { w };
        }
    }
    Size {
        width,
        height: lines as f32 * 20.0,
    }
}

/// A pass's context: the leaf measures it ran (a pool thread counts apart).
#[derive(Default)]
struct Count(u64);

impl Worker for Count {
    fn with_worker<R>(f: impl FnOnce(&mut Self) -> R) -> R {
        f(&mut Self::default())
    }
}

impl Measure for Leaf {
    type Cx = Count;
    fn reads(&self) -> MeasureReads {
        match self {
            Self::Limit | Self::LimitWidth => MeasureReads::ALL,
            Self::Tall(_) => MeasureReads {
                available_height: true,
                width_reads_height: true,
                baseline_reads_height: false,
                centred: false,
                width_alone: false,
            },
            _ => MeasureReads::TEXT,
        }
    }
    fn percent_width_compresses(&self) -> bool {
        matches!(self, Self::Field)
    }
    /// A text's max-content and min-content answers from one measure, as
    /// gui's text leaf shares them (`layout/leaf.rs` `measure_pair`): the
    /// intrinsic pair asks both together since b622107f, and a leaf measure
    /// is one paragraph laid out. Other asks, and other leaves, measure
    /// twice.
    fn measure_pair(
        &self,
        cx: &mut Count,
        known: Size<Option<f32>>,
        max: Size<AvailableSpace>,
        min: Size<AvailableSpace>,
    ) -> ([Measured; 2], u64) {
        match self {
            Self::Text(s)
                if known.width.is_none()
                    && max.width == AvailableSpace::MaxContent
                    && min.width == AvailableSpace::MinContent =>
            {
                cx.0 += 1;
                (
                    [
                        text_size(s, AvailableSpace::MaxContent).into(),
                        text_size(s, AvailableSpace::MinContent).into(),
                    ],
                    1,
                )
            }
            _ => ([self.measure(cx, known, max), self.measure(cx, known, min)], 2),
        }
    }

    fn measure(&self, cx: &mut Count, known: Size<Option<f32>>, available: Size<AvailableSpace>) -> Measured {
        cx.0 += 1;
        match self {
            Self::Text(s) => text_size(s, known.width.map_or(available.width, AvailableSpace::Definite)).into(),
            Self::Tall(s) => tall_size(s, known, available).into(),
            Self::LimitWidth => Size {
                width: known.width.unwrap_or(match available.height {
                    AvailableSpace::Definite(h) => h,
                    AvailableSpace::MaxContent => 76.,
                    AvailableSpace::MinContent => 7.,
                }),
                height: 12.,
            }
            .into(),
            Self::Line(line) => Measured {
                size: Size {
                    width: 10.,
                    height: 10.,
                },
                baselines: taffy::Baselines {
                    first: Some(*line),
                    last: Some(*line),
                },
            },
            Self::Limit => Size {
                width: 20.,
                height: match available.height {
                    AvailableSpace::Definite(h) => h,
                    AvailableSpace::MaxContent => 40.,
                    AvailableSpace::MinContent => 10.,
                },
            }
            .into(),
            Self::Answer(m) => *m,
            Self::Field => Size {
                width: 140.0,
                height: 20.0,
            }
            .into(),
            Self::Lined(last) => Measured {
                size: Size {
                    width: 8.0,
                    height: 8.0,
                },
                baselines: taffy::Baselines {
                    first: Some(5.0),
                    last: Some(*last),
                },
            },
            Self::Panic => {
                assert!(!PANIC.load(Ordering::Relaxed), "a measure panicked");
                Size {
                    width: 10.0,
                    height: 10.0,
                }
                .into()
            }
        }
    }
}

type N = Node<Style, Leaf>;

fn text(s: &str) -> N {
    N::new(Style::default(), Some(Leaf::Text(s.to_owned())))
}

/// A box of its own size in px (its content under `hug` and `fit`).
fn sized(w: f32, h: f32) -> N {
    N::new(
        Style {
            size: Size {
                width: length(w),
                height: length(h),
            },
            ..Style::default()
        },
        None,
    )
}

fn padded(px: f32) -> Style {
    Style {
        padding: Rect {
            left: LengthPercentage::length(px),
            right: LengthPercentage::length(px),
            top: LengthPercentage::length(0.0),
            bottom: LengthPercentage::length(0.0),
        },
        ..Style::default()
    }
}

const SEQUENTIAL: Schedule = Schedule {
    parallel: false,
    reverse: false,
};

fn lay_out(n: &mut N, width: AvailableSpace, height: AvailableSpace) {
    n.compute_root(Size { width, height }, &mut Count::default(), SEQUENTIAL);
}

fn exact(n: &mut N, w: f32, h: f32) {
    let style = Style {
        size: Size {
            width: length(w),
            height: length(h),
        },
        ..n.style.clone()
    };
    n.style = style;
    n.recount();
    lay_out(n, AvailableSpace::Definite(w), AvailableSpace::Definite(h));
}

/// The children's widths (main sizes of a row).
fn widths(n: &N) -> Vec<f32> {
    n.children.iter().map(|c| c.layout().size.width).collect()
}

fn xs(n: &N) -> Vec<f32> {
    n.children.iter().map(|c| c.layout().location.x).collect()
}

fn overflow_geometry(n: &N) -> Vec<Rect<f32>> {
    fn visit(n: &N, rects: &mut Vec<Rect<f32>>) {
        rects.push(n.layout().scrollable_overflow_rect);
        for child in &n.children {
            visit(child, rects);
        }
    }
    let mut out = Vec::new();
    visit(n, &mut out);
    out
}

#[test]
fn an_in_box_rename_costs_the_same_at_any_row_count() {
    let mut counts = Vec::new();
    for rows in [100, 1_000, 10_000] {
        let build = |label: &str| {
            let mut tree = N::column(Style::default(), |column| {
                for i in 0..rows {
                    column.fixed(
                        20.0,
                        N::row(Style::default(), |row| {
                            row.hug(text(if i == rows / 2 { label } else { "row 500" }));
                        }),
                    );
                }
            });
            tree.style.size.width = length(300.0);
            tree.recount();
            tree
        };
        let space = Size {
            width: AvailableSpace::Definite(300.0),
            height: AvailableSpace::MaxContent,
        };
        let mut live = build("row 500");
        live.compute_root(space, &mut Count::default(), SEQUENTIAL);
        let mut edits = Vec::new();
        for label in ["row 501", "an edited row label"] {
            let row = &mut live.children[rows / 2];
            row.children[0].leaf = Some(Leaf::Text(label.into()));
            let change = row.children[0].settle(false, true, Change::None);
            let change = row.settle_child(0, change);
            live.settle_child(rows / 2, change);
            let stats = live.compute_root(space, &mut Count::default(), SEQUENTIAL);
            edits.push((stats.calls, stats.misses, stats.overflow_walk, stats.scanned));
            let mut cold = build(label);
            cold.compute_root(space, &mut Count::default(), SEQUENTIAL);
            assert_eq!(boxes(&live), boxes(&cold));
            assert_eq!(overflow_geometry(&live), overflow_geometry(&cold));
            assert_eq!(live.compute_root(space, &mut Count::default(), SEQUENTIAL).calls, 0);
        }
        counts.push(edits);
    }
    assert!(counts.windows(2).all(|w| w[0] == w[1]), "{counts:?}");
    assert!(counts[0][0].0 <= 2 && counts[0][0].1 <= 1, "{counts:?}");
    assert!(counts[0][1].0 <= 4 && counts[0][1].1 <= 2, "{counts:?}");
}

#[test]
fn stretched_leaf_overflow_uses_the_placed_padding_box() {
    let mut label = text("x");
    label.style.padding.bottom = length(10.);
    let mut row = N::row(Style::default(), |items| {
        items.fixed(50., label);
        items.fixed(10., sized(10., 40.));
    });
    row.recount();
    // Visible content ends at 20 px. Stretch can move the padding edge
    // to either side of it, including below the natural 30 px box.
    for (cap, edge) in [(40., 40.), (15., 20.), (35., 35.)] {
        row.style.max_size.height = length(cap);
        row.settle(true, false, Change::None);
        row.compute_root(Size::MAX_CONTENT, &mut Count::default(), SEQUENTIAL);
        let placed = row.children[0].layout();
        assert_eq!(placed.size.height, cap);
        assert_eq!(placed.scrollable_overflow_rect.bottom, edge);
    }
}

#[test]
fn one_axis_clip_in_a_cold_layout() {
    use taffy::Overflow;
    for (clip, bottom) in [(Overflow::Clip, 90.0), (Overflow::Hidden, 20.0)] {
        let build = |height| {
            N::column(Style::default(), |column| {
                column.fixed(
                    20.0,
                    N::column(
                        Style {
                            overflow: Point {
                                x: clip,
                                y: Overflow::Visible,
                            },
                            ..Style::default()
                        },
                        |inner| {
                            inner.fixed(height, sized(250.0, 90.0));
                        },
                    ),
                );
            })
        };
        let mut tree = build(90.0);
        exact(&mut tree, 100.0, 20.0);
        assert_eq!(tree.children[0].layout().scrollable_overflow_rect.bottom, 90.0);
        assert_eq!(tree.layout().scrollable_overflow_rect.bottom, bottom, "{clip:?}");
        let inner = &mut tree.children[0];
        inner.children[0].item = Item::of(Slot::Fixed(Px::new(120.0)));
        let change = inner.children[0].settle(true, false, Change::None);
        let change = inner.settle(false, false, change);
        tree.settle(false, false, change);
        let stats = tree.compute_root(
            Size {
                width: AvailableSpace::Definite(100.0),
                height: AvailableSpace::Definite(20.0),
            },
            &mut Count::default(),
            SEQUENTIAL,
        );
        let mut cold = build(120.0);
        exact(&mut cold, 100.0, 20.0);
        assert_eq!(boxes(&tree), boxes(&cold));
        assert_eq!(overflow_geometry(&tree), overflow_geometry(&cold));
        assert_eq!(stats.overflow_walk, u64::from(clip == Overflow::Clip));
    }
}

fn escaping_rows(rows: usize, labels: &[usize; 2]) -> N {
    let mut tree = N::column(Style::default(), |column| {
        for i in 0..rows {
            column.fixed(
                20.0,
                N::row(Style::default(), |row| {
                    row.hug(text(&"w".repeat(labels.get(i).copied().unwrap_or(1))));
                }),
            );
        }
    });
    tree.style.size.width = length(100.0);
    tree.recount();
    tree
}

fn edit_row(tree: &mut N, index: usize, label: String) -> Change {
    let row = &mut tree.children[index];
    row.children[0].leaf = Some(Leaf::Text(label));
    let change = row.children[0].settle(false, true, Change::None);
    let change = row.settle_child(0, change);
    tree.settle_child(index, change)
}

#[test]
fn a_shrinking_label_that_held_the_overflow_gives_the_next_one() {
    let space = Size {
        width: AvailableSpace::Definite(100.0),
        height: AvailableSpace::MaxContent,
    };
    let mut all_counts = Vec::new();
    for rows in [100, 1_000, 10_000] {
        let mut labels = [36, 26];
        let mut live = escaping_rows(rows, &labels);
        live.compute_root(space, &mut Count::default(), SEQUENTIAL);
        let mut counts = Vec::new();
        for (index, len) in [(0, 6), (0, 26), (1, 6), (0, 6)] {
            labels[index] = len;
            edit_row(&mut live, index, "w".repeat(len));
            let stats = live.compute_root(space, &mut Count::default(), SEQUENTIAL);
            counts.push((stats.calls, stats.misses));
            let mut cold = escaping_rows(rows, &labels);
            cold.compute_root(space, &mut Count::default(), SEQUENTIAL);
            assert_eq!(
                live.layout().scrollable_overflow_rect.right,
                (7 * labels[0].max(labels[1])).max(100) as f32
            );
            assert_eq!(boxes(&live), boxes(&cold));
            assert_eq!(overflow_geometry(&live), overflow_geometry(&cold));
        }
        all_counts.push(counts);
    }
    assert!(all_counts.windows(2).all(|w| w[0] == w[1]), "{all_counts:?}");
}

#[test]
fn an_overflow_change_survives_the_next_cache_hit() {
    let build = |labels, sibling| {
        // Cross the stack memo threshold so a later sibling edit can reuse Final.
        let mut children = vec![escaping_rows(3, &labels), text(sibling)];
        children.extend((0..36).map(|_| sized(10.0, 10.0)));
        let mut outer = flex_column(children);
        outer.recount();
        outer
    };
    let mut tree = build([36, 26], "end");
    let space = Size {
        width: AvailableSpace::Definite(100.0),
        height: AvailableSpace::MaxContent,
    };
    tree.compute_root(space, &mut Count::default(), SEQUENTIAL);
    let change = edit_row(&mut tree.children[0], 0, "w".repeat(6));
    tree.settle(false, false, change);
    tree.compute_root(space, &mut Count::default(), SEQUENTIAL);
    let resized = Size {
        width: AvailableSpace::Definite(120.0),
        ..space
    };
    for sibling in ["end", "a taller sibling that wraps onto another line"] {
        if sibling != "end" {
            tree.children[1].leaf = Some(Leaf::Text(sibling.into()));
            let change = tree.children[1].settle(false, true, Change::None);
            tree.settle(false, false, change);
        }
        tree.compute_root(resized, &mut Count::default(), SEQUENTIAL);
        let mut cold = build([6, 26], sibling);
        cold.compute_root(resized, &mut Count::default(), SEQUENTIAL);
        assert_eq!(boxes(&tree), boxes(&cold));
        assert_eq!(overflow_geometry(&tree), overflow_geometry(&cold));
    }
}

#[test]
fn a_verified_child_whose_overflow_moved_does_not_rerun_its_parent() {
    let mut counts = Vec::new();
    for rows in [100, 1_000, 10_000] {
        let build = |label: &str| {
            let children = (0..rows)
                .map(|i| {
                    let mut row = N::row(Style::default(), |slots| {
                        slots.hug(text(if i == rows / 2 { label } else { "row 500" }));
                    });
                    row.style.size.width = length(300.0);
                    row.style.size.height = length(20.0);
                    row
                })
                .collect();
            flex_column(children)
        };
        let space = Size {
            width: AvailableSpace::Definite(300.0),
            height: AvailableSpace::MaxContent,
        };
        let mut tree = build("row 500");
        tree.compute_root(space, &mut Count::default(), SEQUENTIAL);
        assert!(!tree.children[rows / 2].is_boundary());
        edit_row(&mut tree, rows / 2, "an edited row label".into());
        let stats = tree.compute_root(space, &mut Count::default(), SEQUENTIAL);
        counts.push((stats.calls, stats.misses, stats.placements));
        let mut cold = build("an edited row label");
        cold.compute_root(space, &mut Count::default(), SEQUENTIAL);
        assert_eq!(boxes(&tree), boxes(&cold));
        assert_eq!(overflow_geometry(&tree), overflow_geometry(&cold));
    }
    assert!(counts.windows(2).all(|w| w[0] == w[1]), "{counts:?}");
    assert_eq!(counts[0].2, 1, "only the edited row places its children");
}

#[test]
fn an_escaping_label_in_a_hoisted_box_updates_its_containing_block() {
    let build = |labels| {
        let mut positioned = escaping_rows(3, &labels);
        positioned.style.position = Position::Absolute;
        let mut wrapper = flex_column(vec![positioned]);
        wrapper.style.position = Position::Static;
        let mut root = flex_column(vec![wrapper]);
        root.style.position = Position::Relative;
        root.style.size.width = length(100.0);
        root.recount();
        root
    };
    let space = Size {
        width: AvailableSpace::Definite(100.0),
        height: AvailableSpace::MaxContent,
    };
    let mut live = build([36, 26]);
    live.compute_root(space, &mut Count::default(), SEQUENTIAL);
    let before = live.layout().scrollable_overflow_rect.right;
    let wrapper = &mut live.children[0];
    let change = edit_row(&mut wrapper.children[0], 0, "w".repeat(6));
    let change = wrapper.settle(false, false, change);
    live.settle(false, false, change);
    let stats = live.compute_root(space, &mut Count::default(), SEQUENTIAL);
    let mut cold = build([6, 26]);
    cold.compute_root(space, &mut Count::default(), SEQUENTIAL);
    assert!(before > cold.layout().scrollable_overflow_rect.right);
    assert_eq!(overflow_geometry(&live), overflow_geometry(&cold));
    assert_eq!(
        stats.placements, 1,
        "only the row with the edited label needs layout: {stats:?}"
    );
}

#[derive(Clone, Copy)]
struct PositionedColumn {
    absolute: bool,
    chars: usize,
}

fn positioned_tree(root_position: Position, relative: bool, columns: &[PositionedColumn; 2]) -> N {
    let mut wrapper = flex_column(
        columns
            .iter()
            .map(|d| {
                let mut n = escaping_rows(2, &[d.chars, 1]);
                n.style.position = if d.absolute {
                    Position::Absolute
                } else {
                    Position::Static
                };
                n
            })
            .collect(),
    );
    wrapper.style.position = if relative { Position::Relative } else { Position::Static };
    let mut root = flex_column(vec![wrapper]);
    root.style.position = root_position;
    root.style.size.width = length(100.0);
    root.recount();
    root
}

/// The owner comes from the description. All boxes here are visible, LTR,
/// unpadded and in the same border/padding coordinate system.
fn positioned_model(root: &N, root_position: Position, relative: bool, columns: &[PositionedColumn; 2]) {
    fn add(rect: &mut Rect<f32>, node: &N, inner: Rect<f32>) {
        let l = node.layout();
        let right = l.size.width.max(inner.right);
        let bottom = l.size.height.max(inner.bottom);
        if right > 0.0 && bottom > 0.0 {
            rect.left = rect.left.min(l.location.x + inner.left.min(0.0));
            rect.top = rect.top.min(l.location.y + inner.top.min(0.0));
            rect.right = rect.right.max(l.location.x + right);
            rect.bottom = rect.bottom.max(l.location.y + bottom);
        }
    }
    let wrapper = &root.children[0];
    let mut root_rect = Rect::ZERO;
    let mut wrapper_rect = Rect::ZERO;
    for (d, col) in columns.iter().zip(&wrapper.children) {
        let mut col_rect = Rect::ZERO;
        for (row, chars) in col.children.iter().zip([d.chars, 1]) {
            let leaf = &row.children[0];
            let content = Rect {
                right: chars as f32 * 7.0,
                bottom: 20.0,
                ..Rect::ZERO
            };
            assert_eq!(content, leaf.layout().scrollable_overflow_rect);
            let mut row_rect = Rect::ZERO;
            add(&mut row_rect, leaf, content);
            assert_eq!(row_rect, row.layout().scrollable_overflow_rect);
            add(&mut col_rect, row, row_rect);
        }
        assert_eq!(col_rect, col.layout().scrollable_overflow_rect);
        if d.absolute && !relative && root_position == Position::Static {
            // The viewport owns this column. The root element itself only
            // includes boxes claimed by its own layout.
            continue;
        }
        add(
            if d.absolute && !relative {
                &mut root_rect
            } else {
                &mut wrapper_rect
            },
            col,
            col_rect,
        );
    }
    assert_eq!(wrapper_rect, wrapper.layout().scrollable_overflow_rect);
    add(&mut root_rect, wrapper, wrapper_rect);
    assert_eq!(root_rect, root.layout().scrollable_overflow_rect);
}

#[test]
fn positioned_grid_edits_follow_current_tracks() {
    let fixture = |column, row| {
        let mut root = N::new(
            Style {
                display: Display::Grid,
                position: Position::Relative,
                grid_template_columns: vec![length(50.0), length(50.0)],
                grid_template_rows: vec![length(30.0), length(30.0)],
                size: Size {
                    width: length(100.0),
                    height: length(60.0),
                },
                ..Style::default()
            },
            None,
        );
        root.children.push(N::new(
            Style {
                position: Position::Absolute,
                grid_column: Line {
                    start: line(column),
                    end: auto(),
                },
                grid_row: Line {
                    start: line(row),
                    end: auto(),
                },
                size: Size {
                    width: length(8.0),
                    height: length(8.0),
                },
                ..Style::default()
            },
            None,
        ));
        root.recount();
        root
    };
    for seed in 1..=16 {
        let mut rng = Rng(seed);
        let mut live = fixture(1, 1);
        let run = |node: &mut N| node.compute_root(Size::MAX_CONTENT, &mut Count::default(), SEQUENTIAL);
        run(&mut live);
        for step in 0..16 {
            let (column, row) = if step == 0 {
                (2, 1)
            } else {
                (rng.pick(&[1, 2]), rng.pick(&[1, 2]))
            };
            let child = &mut live.children[0];
            child.style.grid_column.start = line(column);
            child.style.grid_row.start = line(row);
            let change = child.settle(true, false, Change::None);
            live.settle_child(0, change);
            run(&mut live);
            let mut cold = fixture(column, row);
            run(&mut cold);
            assert_eq!(
                live.children[0].layout(),
                cold.children[0].layout(),
                "seed {seed}, step {step}"
            );
        }
    }
}

#[test]
fn positioned_overflow_follows_its_owner_after_reorders_and_edits() {
    assert_eq!(positioned_edits(false), None);
}

#[test]
fn positioned_generator_detects_a_stale_slot_after_reorder() {
    assert!(positioned_edits(true).is_some());
}

fn positioned_edits(stale_slot: bool) -> Option<u64> {
    let space = Size {
        width: AvailableSpace::Definite(100.0),
        height: AvailableSpace::MaxContent,
    };
    for schedule in FOUR {
        for seed in 1..=64 {
            let mut rng = Rng(seed);
            let mut relative = false;
            let mut root_position = if seed % 2 == 0 {
                Position::Static
            } else {
                Position::Relative
            };
            let mut columns = [
                PositionedColumn {
                    absolute: true,
                    chars: 36,
                },
                PositionedColumn {
                    absolute: true,
                    chars: 26,
                },
            ];
            let mut live = positioned_tree(root_position, relative, &columns);
            live.compute_root(space, &mut Count::default(), schedule);
            for _ in 0..24 {
                let wrapper = &mut live.children[0];
                let i = rng.below(2);
                let step = rng.below(7);
                let reach = match step {
                    0 => {
                        relative = !relative;
                        wrapper.style.position = if relative { Position::Relative } else { Position::Static };
                        wrapper.settle(true, false, Change::None)
                    }
                    1 => {
                        columns[i].absolute = !columns[i].absolute;
                        wrapper.children[i].style.position = if columns[i].absolute {
                            Position::Absolute
                        } else {
                            Position::Static
                        };
                        let reach = wrapper.children[i].settle(true, false, Change::None);
                        wrapper.settle_child(i, reach)
                    }
                    2 => {
                        columns.swap(0, 1);
                        wrapper.children.swap(0, 1);
                        wrapper.settle(false, true, Change::None)
                    }
                    3 => {
                        root_position = if root_position == Position::Static {
                            Position::Relative
                        } else {
                            Position::Static
                        };
                        live.style.position = root_position;
                        Change::None
                    }
                    5 => {
                        columns.swap(0, 1);
                        wrapper.children.swap(0, 1);
                        let structure = wrapper.settle(false, true, Change::None);
                        columns[i].chars = rng.pick(&[6, 26, 36]);
                        let edit = edit_row(&mut wrapper.children[i], 0, "w".repeat(columns[i].chars));
                        structure.max(wrapper.settle_child(if stale_slot { 1 - i } else { i }, edit))
                    }
                    6 => {
                        let first = edit_row(&mut wrapper.children[i], 0, "short".into());
                        let first = wrapper.settle_child(i, first);
                        columns[i].chars = rng.pick(&[6, 26, 36]);
                        let second = edit_row(&mut wrapper.children[i], 0, "w".repeat(columns[i].chars));
                        first.max(wrapper.settle_child(i, second))
                    }
                    _ => {
                        columns[i].chars = rng.pick(&[6, 26, 36]);
                        let reach = edit_row(&mut wrapper.children[i], 0, "w".repeat(columns[i].chars));
                        wrapper.settle_child(i, reach)
                    }
                };
                if step == 3 {
                    live.settle(true, false, reach);
                } else {
                    live.settle_child(0, reach);
                }
                live.compute_root(space, &mut Count::default(), schedule);
                let mut cold = positioned_tree(root_position, relative, &columns);
                cold.compute_root(space, &mut Count::default(), SEQUENTIAL);
                positioned_model(&cold, root_position, relative, &columns);
                if live.hoisted() != cold.hoisted()
                    || boxes(&live) != boxes(&cold)
                    || overflow_geometry(&live) != overflow_geometry(&cold)
                {
                    return Some(seed);
                }
            }
        }
    }
    None
}

#[test]
fn a_changed_static_position_replaces_the_hoisted_box() {
    let build = |height| {
        let mut badge = sized(10.0, 10.0);
        badge.style.position = Position::Absolute;
        let mut block = css_box(
            Style {
                display: Display::Block,
                ..Style::default()
            },
            vec![sized(20.0, height), badge],
        );
        block.style.size.height = length(100.0);
        let mut root = flex_column(vec![block]);
        root.style.position = Position::Relative;
        root.recount();
        root
    };
    let space = Size {
        width: AvailableSpace::Definite(100.0),
        height: AvailableSpace::MaxContent,
    };
    let mut live = build(20.0);
    live.compute_root(space, &mut Count::default(), SEQUENTIAL);
    let old = live.children[0].children[1].layout().location;
    let block = &mut live.children[0];
    block.children[0].style.size.height = length(35.0);
    let change = block.children[0].settle(true, false, Change::None);
    let change = block.settle(false, false, change);
    live.settle(false, false, change);
    live.compute_root(space, &mut Count::default(), SEQUENTIAL);
    let mut cold = build(35.0);
    cold.compute_root(space, &mut Count::default(), SEQUENTIAL);
    assert_ne!(old, cold.children[0].children[1].layout().location);
    assert_eq!(boxes(&live), boxes(&cold));
    assert_eq!(overflow_geometry(&live), overflow_geometry(&cold));
}

fn close(a: &[f32], b: &[f32]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.01)
}

#[track_caller]
fn assert_close(got: &[f32], want: &[f32]) {
    assert!(close(got, want), "got {got:?}, want {want:?}");
}

// ── The ADR's tables ─────────────────────────────────────────────────────────

/// Two fits of (weight, content) in a row `width` wide.
fn two_fits(a: (f32, f32), b: (f32, f32), width: f32, min_a: Option<f32>) -> Vec<f32> {
    let mut n = N::row(Style::default(), |r| {
        let s = r.fit(a.0, sized(a.1, 10.0));
        if let Some(m) = min_a {
            let _ = s.min(m);
        }
        r.fit(b.0, sized(b.1, 10.0));
    });
    exact(&mut n, width, 10.0);
    widths(&n)
}

#[test]
fn fits_shrink_as_the_adr_tables_say() {
    // The reviewers' inputs, recomputed in round 3.
    assert_close(&two_fits((9.0, 100.0), (1.0, 100.0), 50.0, None), &[0.0, 50.0]);
    assert_close(&two_fits((10.0, 10.0), (1.0, 100.0), 60.0, None), &[0.0, 60.0]);
    assert_close(&two_fits((9.0, 10.0), (1.0, 90.0), 50.0, None), &[0.0, 50.0]);
    assert_close(
        &two_fits((10.0, 100.0), (1.0, 100.0), 150.0, None),
        &[54.545_456, 95.454_544],
    );
    assert_close(&two_fits((10.0, 100.0), (1.0, 100.0), 150.0, Some(60.0)), &[60.0, 90.0]);
    // Every weight zero: nothing shrinks, the row overflows by 50.
    assert_close(&two_fits((0.0, 100.0), (0.0, 100.0), 150.0, None), &[100.0, 100.0]);
}

#[test]
fn fills_grow_as_the_adr_tables_say() {
    // 1 with 60 px of padding, and 1, beside fixed(150) in 200: 60 / 0 / 150.
    let mut n = N::row(Style::default(), |r| {
        r.fill(1.0, N::new(padded(30.0), None));
        r.fill(1.0, sized(0.0, 0.0));
        r.fixed(150.0, sized(0.0, 0.0));
    });
    exact(&mut n, 200.0, 10.0);
    assert_close(&widths(&n), &[60.0, 0.0, 150.0]);
    // 0.5 with max(60) and 0.5 in 200: 60 / 140 (Chrome 60 / 100).
    let mut n = N::row(Style::default(), |r| {
        let _ = r.fill(0.5, sized(0.0, 0.0)).max(60.0);
        r.fill(0.5, sized(0.0, 0.0));
    });
    exact(&mut n, 200.0, 10.0);
    assert_close(&widths(&n), &[60.0, 140.0]);
    // 1 with 40 px of padding, and 1: 100 / 100 (a share is the outer size).
    let mut n = N::row(Style::default(), |r| {
        r.fill(1.0, N::new(padded(20.0), None));
        r.fill(1.0, sized(0.0, 0.0));
    });
    exact(&mut n, 200.0, 10.0);
    assert_close(&widths(&n), &[100.0, 100.0]);
    // 1 with max(50), 1 and 2: 50 / 50 / 100, nothing freezes.
    let mut n = N::row(Style::default(), |r| {
        let _ = r.fill(1.0, sized(0.0, 0.0)).max(50.0);
        r.fill(1.0, sized(0.0, 0.0));
        r.fill(2.0, sized(0.0, 0.0));
    });
    exact(&mut n, 200.0, 10.0);
    assert_close(&widths(&n), &[50.0, 50.0, 100.0]);
    // A lone fill(0.5) takes all that is left (Chrome: half).
    let mut n = N::row(Style::default(), |r| {
        r.fill(0.5, sized(0.0, 0.0));
    });
    exact(&mut n, 200.0, 10.0);
    assert_close(&widths(&n), &[200.0]);
}

/// Two fills of `a` and `b` (on empty boxes) in a row `width` wide.
fn two_fills(a: f32, b: f32, width: f32) -> Vec<f32> {
    let mut n = N::row(Style::default(), |r| {
        r.fill(a, sized(0.0, 0.0));
        r.fill(b, sized(0.0, 0.0));
    });
    exact(&mut n, width, 10.0);
    widths(&n)
}

/// Round 1 review (B): a weight's product overflowed to infinity and its
/// share to NaN, and a pass that froze nothing could go round again. A
/// weight is now finite and at most [`gui::layout::engine::MAX_WEIGHT`],
/// shares are in f64, and each pass commits or freezes one.
#[test]
fn an_extreme_weight_is_clamped_and_its_shares_stay_finite() {
    // Equal huge weights share equally.
    assert_close(
        &two_fits((f32::MAX, 80.0), (f32::MAX, 80.0), 100.0, None),
        &[50.0, 50.0],
    );
    assert_close(&two_fills(f32::MAX, f32::MAX, 100.0), &[50.0, 50.0]);
    // Infinity is the largest weight: a million to 1.
    let got = two_fits((f32::INFINITY, 80.0), (1.0, 80.0), 100.0, None);
    assert_close(&got, &[20.000_06, 79.999_94]);
    let got = two_fills(f32::INFINITY, 1.0, 100.0);
    assert_close(&got, &[99.9999, 0.0001]);
    // NaN and a negative weight are 0: that slot keeps its content.
    assert_close(&two_fits((f32::NAN, 80.0), (1.0, 80.0), 100.0, None), &[80.0, 20.0]);
    assert_close(&two_fits((-3.0, 80.0), (1.0, 80.0), 100.0, None), &[80.0, 20.0]);
    assert_close(&two_fills(f32::NAN, 1.0, 100.0), &[0.0, 100.0]);
    assert_close(&two_fills(-1.0, 1.0, 100.0), &[0.0, 100.0]);
    // 0 with 0: no share, nothing grows.
    assert_close(&two_fills(0.0, 0.0, 100.0), &[0.0, 0.0]);
    // The builder keeps the clamped weight, so an unchanged NaN slot is
    // equal to itself and does not lay its row out again.
    let mut n = N::row(Style::default(), |r| {
        r.fit(f32::NAN, sized(10.0, 10.0));
    });
    assert_eq!(n.children[0].item.slot, Slot::Fit(0.0));
    exact(&mut n, 100.0, 10.0);
    assert!(widths(&n).iter().all(|w| w.is_finite()));
}

#[test]
fn an_at_most_row_that_does_not_fit_shrinks_its_fills_from_their_content() {
    // Three one-line fills of 20, 20 and 161 px in 200: 1 px lost between
    // them, 0.80 of it by the long label (sharing 200 by weight would cut
    // it by 94).
    let mut n = N::row(Style::default(), |r| {
        r.fill(1.0, sized(20.0, 10.0));
        r.fill(1.0, sized(20.0, 10.0));
        r.fill(1.0, sized(161.0, 10.0));
    });
    lay_out(&mut n, AvailableSpace::Definite(200.0), AvailableSpace::MaxContent);
    assert_eq!(n.layout().size.width, 200.0);
    let lost = |content: f32| content - content / 201.0;
    assert_close(&widths(&n), &[lost(20.0), lost(20.0), lost(161.0)]);
    // With room, the row hugs and each is its content.
    lay_out(&mut n, AvailableSpace::Definite(300.0), AvailableSpace::MaxContent);
    assert_eq!(n.layout().size.width, 201.0);
    assert_close(&widths(&n), &[20.0, 20.0, 161.0]);
}

/// Each slot's size within its [min, max] under every limit of the row
/// (Exact, AtMost with and without room, Unbounded), and `fixed` held under
/// all of them.
#[test]
fn every_slot_stays_within_its_min_and_max_under_every_limit() {
    let build = || {
        N::row(Style::default(), |r| {
            let _ = r.hug(sized(100.0, 10.0)).max(60.0);
            let _ = r.hug(sized(10.0, 10.0)).min(40.0);
            let _ = r.fit(1.0, sized(10.0, 10.0)).min(80.0);
            let _ = r.fit(1.0, sized(200.0, 10.0)).max(90.0);
            let _ = r.fill(1.0, sized(5.0, 10.0)).min(30.0).max(70.0);
            let _ = r.fixed(25.0, sized(0.0, 10.0)).min(35.0);
            r.fixed(15.0, sized(300.0, 10.0));
        })
    };
    let bounds = [
        (None, Some(60.0)),
        (Some(40.0), None),
        (Some(80.0), None),
        (None, Some(90.0)),
        (Some(30.0), Some(70.0)),
        (Some(35.0), None),
        (Some(15.0), Some(15.0)),
    ];
    for width in [
        AvailableSpace::Definite(1000.0),
        AvailableSpace::Definite(390.0),
        AvailableSpace::Definite(100.0),
        AvailableSpace::MaxContent,
    ] {
        for exact_width in [false, true] {
            let mut n = build();
            if exact_width && let AvailableSpace::Definite(w) = width {
                n.style.size.width = length(w);
            }
            lay_out(&mut n, width, AvailableSpace::MaxContent);
            for (c, (min, max)) in n.children.iter().zip(bounds) {
                let w = c.layout().size.width;
                assert!(
                    min.is_none_or(|m| w >= m - 0.001) && max.is_none_or(|m| w <= m + 0.001),
                    "{width:?} exact {exact_width}: width {w} outside {min:?}..{max:?}: {:?}",
                    widths(&n)
                );
            }
        }
    }
    // Under AtMost, a fit of content 10 with min(80) counts as 80 in the
    // test for room: 60 + 40 + 80 + 90 + 30 + 35 + 15 = 350 fits in 390.
    let mut n = build();
    lay_out(&mut n, AvailableSpace::Definite(390.0), AvailableSpace::MaxContent);
    assert_eq!(n.layout().size.width, 350.0);
}

#[test]
fn a_hug_never_shrinks_and_an_unbounded_row_hugs_its_fills() {
    let mut n = N::row(Style::default(), |r| {
        r.hug(sized(80.0, 10.0));
        r.hug(sized(80.0, 10.0));
        r.fill(1.0, sized(30.0, 10.0));
    });
    exact(&mut n, 100.0, 10.0);
    assert_close(&widths(&n), &[80.0, 80.0, 0.0]);
    let mut n = N::row(Style::default(), |r| {
        r.fixed(40.0, sized(5.0, 10.0));
        r.fill(1.0, text("abc"));
    });
    lay_out(&mut n, AvailableSpace::MaxContent, AvailableSpace::MaxContent);
    assert_close(&widths(&n), &[40.0, 21.0]);
}

#[test]
fn a_column_item_with_no_flex_is_a_hug_and_the_column_overflows() {
    // `min_auto_column`, last column: three of 50 px holding 20 in 100.
    let mut n = N::column(Style::default(), |c| {
        for _ in 0..3 {
            c.hug(sized(10.0, 50.0));
        }
    });
    exact(&mut n, 10.0, 100.0);
    let heights: Vec<f32> = n.children.iter().map(|c| c.layout().size.height).collect();
    assert_close(&heights, &[50.0, 50.0, 50.0]);
}

#[test]
fn spacers_take_no_gap_and_yield_to_fills() {
    let gap = |n: &mut N| {
        n.style.gap = Size {
            width: LengthPercentage::length(10.0),
            height: LengthPercentage::length(10.0),
        };
    };
    let mut n = N::row(Style::default(), |r| {
        r.hug(sized(50.0, 10.0));
        r.spacer();
        r.hug(sized(50.0, 10.0));
    });
    gap(&mut n);
    exact(&mut n, 300.0, 10.0);
    assert_close(&xs(&n), &[0.0, 50.0, 250.0]);
    assert_close(&widths(&n), &[50.0, 190.0, 50.0]);
    let mut n = N::row(Style::default(), |r| {
        r.hug(sized(50.0, 10.0));
        r.spacer();
        r.fill(1.0, sized(0.0, 10.0));
    });
    exact(&mut n, 300.0, 10.0);
    assert_close(&widths(&n), &[50.0, 0.0, 250.0]);
    // Two spacers centre; in a row that is not Exact a spacer is zero.
    let mut n = N::row(Style::default(), |r| {
        r.spacer();
        r.hug(sized(50.0, 10.0));
        r.spacer();
    });
    exact(&mut n, 300.0, 10.0);
    assert_close(&xs(&n), &[0.0, 125.0, 175.0]);
    let mut n = N::row(Style::default(), |r| {
        r.spacer();
        r.hug(sized(50.0, 10.0));
    });
    lay_out(&mut n, AvailableSpace::Definite(300.0), AvailableSpace::MaxContent);
    assert_eq!(n.layout().size.width, 50.0);
}

#[test]
fn reverse_and_right_to_left_place_from_the_other_end() {
    let build = || {
        N::row(Style::default(), |r| {
            r.fixed(10.0, sized(0.0, 10.0));
            r.fixed(20.0, sized(0.0, 10.0));
        })
    };
    let mut n = build().reversed();
    exact(&mut n, 100.0, 10.0);
    assert_close(&xs(&n), &[90.0, 70.0]);
    let mut n = build();
    n.style.direction = taffy::Direction::Rtl;
    exact(&mut n, 100.0, 10.0);
    assert_close(&xs(&n), &[90.0, 70.0]);
    let mut n = build().reversed();
    n.style.direction = taffy::Direction::Rtl;
    exact(&mut n, 100.0, 10.0);
    assert_close(&xs(&n), &[0.0, 10.0]);
}

#[test]
fn a_stack_is_as_large_as_its_largest_sizing_child_and_matches_the_rest() {
    let mut n = N::stack(Style::default(), |s| {
        s.child(
            Place {
                x: Align::Start,
                y: Align::Start,
            },
            sized(40.0, 10.0),
        );
        s.child(
            Place {
                x: Align::End,
                y: Align::Center,
            },
            sized(20.0, 30.0),
        );
        s.matching(sized(5.0, 5.0));
    });
    lay_out(&mut n, AvailableSpace::MaxContent, AvailableSpace::MaxContent);
    assert_eq!(
        n.layout().size,
        Size {
            width: 40.0,
            height: 30.0
        }
    );
    let c = &n.children;
    assert_eq!(c[1].layout().location, Point { x: 20.0, y: 0.0 });
    assert_eq!(c[0].layout().location, Point { x: 0.0, y: 0.0 });
    assert_eq!(
        c[2].layout().size,
        Size {
            width: 40.0,
            height: 30.0
        }
    );
}

#[test]
fn an_overlay_takes_no_space_and_sits_at_its_anchor() {
    let mut n = N::row(Style::default(), |r| {
        r.fixed(100.0, sized(0.0, 40.0));
        r.overlay(
            Anchor {
                x: Edge::End(Offset::px(4.0)),
                y: Edge::Start(Offset::px(2.0)),
            },
            sized(10.0, 10.0),
        );
        r.overlay(Anchor::FILL, sized(0.0, 0.0));
        r.overlay(
            Anchor {
                x: Edge::Start(Offset::fraction(0.25)),
                y: Edge::Center(Offset::ZERO),
            },
            sized(8.0, 8.0),
        );
    });
    lay_out(&mut n, AvailableSpace::MaxContent, AvailableSpace::MaxContent);
    assert_eq!(
        n.layout().size,
        Size {
            width: 100.0,
            height: 40.0
        }
    );
    let c = &n.children;
    assert_eq!(c[1].layout().location, Point { x: 86.0, y: 2.0 });
    assert_eq!(
        c[2].layout().size,
        Size {
            width: 100.0,
            height: 40.0
        }
    );
    assert_eq!(c[3].layout().location, Point { x: 25.0, y: 16.0 });
}

/// Round 1 review (nit): an overlay's margins were dropped. Its anchor now
/// places its margin box, as an absolutely positioned box's.
#[test]
fn an_overlay_is_placed_by_its_margin_box() {
    let margined = |w: f32, m: f32| {
        let mut s = sized(w, w).style;
        s.margin = Rect {
            left: LengthPercentageAuto::length(m),
            right: LengthPercentageAuto::length(m),
            top: LengthPercentageAuto::length(m),
            bottom: LengthPercentageAuto::length(m),
        };
        N::new(s, None)
    };
    let mut n = N::row(Style::default(), |r| {
        r.fixed(100.0, sized(0.0, 40.0));
        r.overlay(
            Anchor {
                x: Edge::End(Offset::ZERO),
                y: Edge::Start(Offset::ZERO),
            },
            margined(10.0, 3.0),
        );
        r.overlay(Anchor::FILL, {
            let mut f = margined(0.0, 5.0);
            f.style.size = Size::auto();
            f
        });
    });
    lay_out(&mut n, AvailableSpace::MaxContent, AvailableSpace::MaxContent);
    let c = &n.children;
    assert_eq!(c[1].layout().location, Point { x: 87.0, y: 3.0 });
    assert_eq!(c[2].layout().location, Point { x: 5.0, y: 5.0 });
    assert_eq!(
        c[2].layout().size,
        Size {
            width: 90.0,
            height: 30.0
        }
    );
}

#[test]
fn a_hugging_column_of_stretched_rows_is_its_widest_row_and_lays_each_out_once() {
    let mut n = N::column(Style::default(), |c| {
        for label in ["Copy", "Paste special", "Cut"] {
            c.hug(N::row(Style::default(), |r| {
                r.fixed(16.0, sized(0.0, 16.0));
                r.fit(1.0, text(label));
            }));
        }
    });
    lay_out(&mut n, AvailableSpace::Definite(300.0), AvailableSpace::MaxContent);
    let wide = 16.0 + 13.0 * 7.0;
    assert_eq!(n.layout().size.width, wide);
    for row in &n.children {
        assert_eq!(row.layout().size.width, wide);
    }
    assert!(check_passes(&n).is_empty(), "{:?}", check_passes(&n));
    // In a narrower parent: 80 px, the labels cut.
    let mut n2 = N::column(Style::default(), |c| {
        for label in ["Copy", "Paste special", "Cut"] {
            c.hug(N::row(Style::default(), |r| {
                r.fixed(16.0, sized(0.0, 16.0));
                r.fit(1.0, text(label));
            }));
        }
    });
    lay_out(&mut n2, AvailableSpace::Definite(80.0), AvailableSpace::MaxContent);
    assert_eq!(n2.layout().size.width, 80.0);
    assert_eq!(n2.children[1].children[1].layout().size.width, 64.0);
}

#[test]
fn a_stretched_child_whose_layout_reads_its_height_gets_the_lines_height() {
    // A row whose height is its content's: a tall text, and a column
    // stretched across it, holding a box aligned to its end.
    let mut n = N::row(Style::default(), |r| {
        r.fixed(14.0, text("a b c"));
        let mut col = N::column(Style::default(), |c| {
            c.hug(sized(5.0, 5.0));
        });
        col.style.justify_content = JustifyContent::END;
        r.fixed(20.0, col);
    });
    lay_out(&mut n, AvailableSpace::MaxContent, AvailableSpace::MaxContent);
    assert_eq!(n.layout().size.height, 60.0);
    assert_eq!(n.children[1].layout().size.height, 60.0);
    assert_eq!(n.children[1].children[0].layout().location.y, 55.0);
    assert!(check_passes(&n).is_empty(), "{:?}", check_passes(&n));
}

// ── The pass bound ───────────────────────────────────────────────────────────

/// Trees of L0's table, typed, and nested hugging columns: every node under
/// a typed parent within two measures and one layout, and a leaf under k
/// hugging columns measured once, not k + 1 times.
#[test]
fn each_node_is_measured_at_most_twice_and_laid_out_once() {
    let mut trees: Vec<(&str, N)> = Vec::new();
    trees.push((
        "a row of 8 text leaves",
        N::row(Style::default(), |r| {
            for i in 0..8 {
                r.fit(1.0, text(&"w ".repeat(i + 1)));
            }
        }),
    ));
    trees.push((
        "4 rows of 4 growing cells, nested",
        N::column(Style::default(), |c| {
            for _ in 0..4 {
                c.hug(N::row(Style::default(), |r| {
                    for j in 0..4 {
                        r.fill(
                            1.0,
                            N::row(Style::default(), |cell| {
                                cell.fit(1.0, text(&"cell ".repeat(j + 1)));
                            }),
                        );
                    }
                }));
            }
        }),
    ));
    let mut nested = text("a paragraph that wraps");
    for _ in 0..4 {
        nested = N::column(Style::default(), |c| {
            c.hug(N::row(Style::default(), |r| {
                r.fit(1.0, nested);
            }));
        });
    }
    trees.push(("a leaf under 4 hugging columns", nested));
    trees.push((
        "an AtMost row of fits and fills stretched in a content-sized line",
        N::row(Style::default(), |r| {
            r.fit(1.0, text("one two three"));
            r.fill(
                2.0,
                N::column(Style::default(), |c| {
                    c.hug(text("x"));
                }),
            );
            let _ = r.hug(text("bounded label")).min(30.0).max(60.0);
        }),
    ));
    for (what, mut tree) in trees {
        for width in [AvailableSpace::Definite(120.0), AvailableSpace::MaxContent] {
            tree.invalidate_all();
            let mut count = Count::default();
            let height = AvailableSpace::MaxContent;
            tree.compute_root(Size { width, height }, &mut count, SEQUENTIAL);
            let faults = check_passes(&tree);
            assert!(faults.is_empty(), "{what} at {width:?}: {faults:?}");
            let leaves = count_leaves(&tree);
            let measured = count.0;
            assert!(
                measured <= 2 * leaves,
                "{what} at {width:?}: {measured} leaf measures for {leaves} leaves"
            );
        }
    }
}

fn count_leaves(n: &N) -> u64 {
    if n.children.is_empty() {
        u64::from(n.leaf.is_some())
    } else {
        n.children.iter().map(count_leaves).sum()
    }
}

/// Clear every cache, as a cold tree has none.
trait InvalidateAll {
    fn invalidate_all(&mut self);
}

impl InvalidateAll for N {
    fn invalidate_all(&mut self) {
        for c in &mut self.children {
            c.invalidate_all();
        }
        self.invalidate();
        self.settle(true, true, Change::Outer);
    }
}

/// A diagnostic parent places its child twice within the same pass.
#[test]
fn the_pass_gate_catches_a_second_layout() {
    let mut n = N::row(Style::default(), |r| {
        r.fill(1.0, text("a b"));
    });
    n.recount();
    n.question_pass(&mut |n| {
        for width in [100.0, 140.0] {
            let p = taffy::LayoutInput {
                run_mode: taffy::RunMode::PerformLayout,
                ..probe(width, 20.0)
            };
            trace_ask(n, p, &mut Count::default());
        }
    });
    if cfg!(debug_assertions) {
        assert!(check_passes(&n).iter().any(|f| f.contains("2 layouts")));
    }
}

/// A CSS parent's min-content probe reaches a typed child (the bridge):
/// counted apart, allowed once per node of the typed subtree, and answered
/// by the ADR's rule (a hug its size, a fit or fill its floor).
#[test]
fn a_css_parent_probes_a_typed_child_once_for_its_min_content() {
    let typed = N::row(Style::default(), |r| {
        r.hug(sized(30.0, 10.0));
        r.fit(1.0, N::new(padded(6.0), None));
        r.fill(1.0, text("long words here"));
    });
    let mut css = N::new(
        Style {
            display: Display::Grid,
            grid_template_columns: vec![minmax(
                taffy::MinTrackSizingFunction::min_content(),
                taffy::MaxTrackSizingFunction::max_content(),
            )],
            ..Style::default()
        },
        None,
    );
    css.children.push(typed);
    css.recount();
    let stats = css.compute_root(
        Size {
            width: AvailableSpace::Definite(10.0),
            height: AvailableSpace::MaxContent,
        },
        &mut Count::default(),
        SEQUENTIAL,
    );
    if cfg!(debug_assertions) {
        assert!(stats.bridged >= 1, "{stats:?}");
    }
    // The grid's column is the row's min-content: 30 + 12 + 0.
    assert_eq!(css.children[0].layout().size.width, 42.0);
    let faults = check_passes(&css);
    assert!(faults.is_empty(), "{faults:?}");
}

/// A typed row's children's flex fields in `Style` are not read: the slot
/// wins, and a CSS container in a slot is an ordinary slot of its parent.
#[test]
fn the_slot_is_the_only_item_parameter_a_typed_row_reads() {
    let mut grower = sized(10.0, 10.0);
    grower.style.flex_grow = 5.0;
    grower.style.flex_basis = length(90.0);
    let mut css = N::new(
        Style {
            display: Display::Flex,
            ..Style::default()
        },
        None,
    );
    css.children.push(text("abc"));
    let mut n = N::row(Style::default(), |r| {
        r.hug(grower);
        r.fill(1.0, css);
    });
    exact(&mut n, 100.0, 20.0);
    assert_close(&widths(&n), &[10.0, 90.0]);
    assert_eq!(n.children[1].children[0].layout().size.width, 21.0);
}

// ── The bridge region (ADR-0027 "Amended (L2 r2, D084)") ────────────────────

fn css_box(style: Style, kids: Vec<N>) -> N {
    let mut n = N::new(style, None);
    n.children = kids;
    n.recount();
    n
}

fn flex_row(kids: Vec<N>) -> N {
    css_box(
        Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            ..Style::default()
        },
        kids,
    )
}

fn flex_column(kids: Vec<N>) -> N {
    css_box(
        Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            ..Style::default()
        },
        kids,
    )
}

/// A grid of one auto track.
fn auto_grid(kids: Vec<N>) -> N {
    css_box(
        Style {
            display: Display::Grid,
            grid_template_columns: vec![auto()],
            ..Style::default()
        },
        kids,
    )
}

/// A typed subtree two levels deep: a row of a hug and a fill holding a
/// stretched column of two texts.
fn typed_part() -> N {
    N::row(Style::default(), |r| {
        r.hug(text("ab cd"));
        r.fill(
            1.0,
            N::column(Style::default(), |c| {
                c.hug(text("one two three"));
                c.hug(text("four"));
            }),
        );
    })
}

/// What the bridge region of `n` ran, read off each node's counters by a
/// walk of its own (not `check_passes`): the most distinct measures of a
/// node there, whether one ran a question twice, the most min-content
/// probes and layouts of one; and the most measures of a node with a
/// typed parent and no CSS above it.
#[derive(Debug, Default, PartialEq)]
struct Region {
    measures: usize,
    repeated: bool,
    min_content: u8,
    layouts: u8,
    strict: usize,
}

fn region(n: &N) -> Region {
    fn go(n: &N, parent_typed: bool, css_above: bool, out: &mut Region) {
        let p = n.passes();
        let typed = n.typed.is_some();
        // The region's root (a typed node under a CSS parent) and every
        // node with a typed parent below a CSS container.
        if css_above && (parent_typed || typed) {
            out.measures = out.measures.max(p.measures());
            out.repeated |= p.repeated();
            out.min_content = out.min_content.max(p.min_content);
            out.layouts = out.layouts.max(p.layouts);
        } else if parent_typed {
            out.strict = out.strict.max(p.measures());
        }
        // A CSS container starts a new region below it.
        let above = if typed { css_above } else { true };
        for c in &n.children {
            go(c, typed, above, out);
        }
    }
    let mut out = Region::default();
    go(n, false, false, &mut out);
    out
}

fn lay_out_at(n: &mut N, width: f32) {
    n.recount();
    lay_out(n, AvailableSpace::Definite(width), AvailableSpace::MaxContent);
}

/// D084's shape `typed > css > typed > css > stretched column`: a node in
/// the region is asked at most three questions in typed limits, each run
/// once, and the strict nodes keep two.
#[test]
fn a_typed_chain_through_two_css_columns_stays_at_three() {
    let mut n = N::row(Style::default(), |r| {
        r.fill(
            1.0,
            flex_column(vec![N::row(Style::default(), |r| {
                r.fill(1.0, flex_column(vec![typed_part()]));
            })]),
        );
    });
    lay_out_at(&mut n, 300.0);
    let faults = check_passes(&n);
    assert!(faults.is_empty(), "{faults:?}");
    if cfg!(debug_assertions) {
        let r = region(&n);
        assert!(r.measures <= 3 && !r.repeated && r.layouts <= 1, "{r:?}");
        assert!(r.strict <= 2, "{r:?}");
    }
}

/// D084's CSS-inside-CSS chains: each node in the region at most four
/// distinct measures, each run once, one min-content probe, one layout.
#[test]
fn css_inside_css_above_a_typed_subtree_stays_at_four() {
    type Make = fn() -> N;
    let chains: Vec<(&str, Make)> = vec![
        ("flex row > flex column > typed", || {
            flex_row(vec![flex_column(vec![typed_part()])])
        }),
        ("grid > flex column > typed", || {
            auto_grid(vec![flex_column(vec![typed_part()])])
        }),
        ("grid > flex row > flex column > typed", || {
            auto_grid(vec![flex_row(vec![flex_column(vec![typed_part()])])])
        }),
        ("typed row > grid > flex row > flex column > typed", || {
            N::row(Style::default(), |r| {
                r.fill(1.0, auto_grid(vec![flex_row(vec![flex_column(vec![typed_part()])])]));
            })
        }),
    ];
    for (name, make) in chains {
        for width in [AvailableSpace::Definite(300.0), AvailableSpace::MaxContent] {
            let mut n = make();
            n.recount();
            lay_out(&mut n, width, AvailableSpace::MaxContent);
            let faults = check_passes(&n);
            assert!(faults.is_empty(), "{name} at {width:?}: {faults:?}");
            if cfg!(debug_assertions) {
                let r = region(&n);
                assert!(
                    r.measures <= 4 && !r.repeated && r.min_content <= 1 && r.layouts <= 1,
                    "{name} at {width:?}: {r:?}"
                );
                assert!(r.strict <= 2, "{name} at {width:?}: {r:?}");
            }
        }
    }
}

/// E2: a CSS parent's min-content probe of a typed subtree runs once a
/// pass and its answer is kept: asked again, it is a cache hit. Since
/// b622107f (ADR-0055 §1) the probe is a read of the node's intrinsic pair,
/// one `W(U x U)` question that answers min-content and max-content
/// together, so no separate min-content run is recorded.
#[test]
fn a_min_content_probe_runs_once_and_is_kept() {
    let mut n = auto_grid(vec![flex_row(vec![flex_column(vec![typed_part()])])]);
    lay_out_at(&mut n, 300.0);
    if cfg!(debug_assertions) {
        let root = &n.children[0].children[0].children[0];
        assert!(root.typed.is_some());
        let p = root.passes();
        assert_eq!(p.min_content, 0, "{p:?}");
        let pairs = p.questions().matches("W(U x U)").count();
        assert_eq!(pairs, 1, "one intrinsic pair: {}", p.questions());
        assert!(!p.repeated(), "{p:?}");
    }
    let faults = check_passes(&n);
    assert!(faults.is_empty(), "{faults:?}");
}

/// `levels` typed columns, each the stretched only child of the one above,
/// over a text.
fn typed_chain(levels: usize) -> N {
    let mut n = text("one two three four");
    for _ in 0..levels {
        let inner = n;
        n = N::column(Style::default(), |c| {
            c.hug(inner);
        });
    }
    n
}

/// The typed node `depth` levels below `n` along first children.
fn level(n: &N, depth: usize) -> &N {
    (0..depth).fold(n, |n, _| &n.children[0])
}

/// D085: below a region's root the count is the root's questions and one
/// more, the same at every depth: a CSS flex column (in a grid, so it
/// sizes itself by its content) over six stretched typed columns.
#[test]
fn a_bridge_regions_count_does_not_grow_with_depth() {
    for width in [AvailableSpace::Definite(300.0), AvailableSpace::MaxContent] {
        let mut n = auto_grid(vec![flex_column(vec![typed_chain(6)])]);
        n.recount();
        lay_out(&mut n, width, AvailableSpace::MaxContent);
        let faults = check_passes(&n);
        assert!(faults.is_empty(), "{width:?}: {faults:?}");
        if cfg!(debug_assertions) {
            let root = level(&n, 2);
            assert!(root.typed.is_some());
            let counts: Vec<usize> = (3..=8).map(|d| level(&n, d).passes().measures()).collect();
            let first = counts[0];
            assert!(first > 0, "{counts:?}");
            assert!(counts.iter().all(|&c| c == first), "{width:?}: {counts:?}");
            assert!(
                first <= root.passes().region() + 1,
                "{width:?}: {counts:?}, root {:?}",
                root.passes()
            );
        }
    }
}

/// The observer keeps a region's runs through in-pass cache clears.
#[test]
fn the_gate_catches_a_node_that_ran_more_than_its_root_was_asked() {
    if !cfg!(debug_assertions) {
        return;
    }
    let mut n = auto_grid(vec![flex_column(vec![typed_chain(3)])]);
    n.recount();
    n.question_pass(&mut |n| {
        let root = &mut n.children[0].children[0];
        for width in 1u16..=12 {
            root.invalidate();
            trace_ask(root, probe(f32::from(width), 100.0), &mut Count::default());
        }
    });
    let faults = check_passes(&n);
    assert!(faults.iter().any(|f| f.starts_with("[0, 0]: ")), "{faults:?}");
    n.question_pass(&mut |n| {
        let below = &mut n.children[0].children[0].children[0];
        for width in 101u16..=112 {
            trace_ask(below, probe(f32::from(width), 100.0), &mut Count::default());
        }
    });
    let faults = check_passes(&n);
    assert!(
        faults.iter().any(|f| f.contains("its region's root asked")),
        "{faults:?}"
    );
}

/// The seeds that found D085's and D086's questions (a CSS container's own
/// `min-width` asked as an `Exact` width; a fit-content width at
/// `AtMost(w)` beside its height at `Exact(w)`, at each width the CSS
/// container is asked; a root's final layout width carried down), kept on
/// every schedule; and two whose roots are asked at four widths
/// (`[B(U), B(=10), B(=298), B(=74)]`: the CSS parent's min-width, its
/// max-content and min-content widths, its final one; D087).
#[test]
fn the_seeds_that_found_d086_stay_in_the_bound() {
    for seed in [25, 64, 136, 271, 415, 625, 835, 880, 1210, 1219, 1225, 1306] {
        for s in FOUR {
            // The trees those rounds found, without D091's kinds.
            assert_eq!(run_with(seed, s, 24, false, false), None, "seed {seed} {s:?}");
        }
    }
}

/// A measure at width `w` (`None`: max-content): both sizes at `Exact(w)`,
/// or `alone`, the width alone at `AtMost(w)`.
fn ask_at(w: Option<f32>, alone: bool) -> taffy::LayoutInput {
    taffy::LayoutInput {
        run_mode: taffy::RunMode::ComputeSize,
        sizing_mode: taffy::SizingMode::InherentSize,
        axis: if alone {
            taffy::RequestedAxis::Horizontal
        } else {
            taffy::RequestedAxis::Both
        },
        known_dimensions: Size {
            width: w.filter(|_| !alone),
            height: None,
        },
        parent_size: Size::NONE,
        available_space: Size {
            width: w.map_or(AvailableSpace::MaxContent, AvailableSpace::Definite),
            height: AvailableSpace::MaxContent,
        },
        vertical_margins_are_collapsible: Line::FALSE,
        known_dimensions_are_definite: Size {
            width: true,
            height: true,
        },
    }
}

/// The gate's bounds, on counters fed by hand (D397, D086). A region's root:
/// any number of finite widths up to the tripwire, a width alone and both
/// sizes at each; a third question at one width (the cell limit) is named.
/// A node below it: the root's questions and one, never fewer than two, and
/// past it the twelfth is seen (kept, not hidden). A strict node: two.
#[test]
fn a_fifth_distinct_measure_is_reported() {
    use gui::layout::engine::{Bound, Passes};
    if !cfg!(debug_assertions) {
        return;
    }
    let mut root = Passes::default();
    for w in [None, Some(24.0), Some(30.0), Some(40.0)] {
        root.record(&ask_at(w, true));
        root.record(&ask_at(w, false));
    }
    assert_eq!(root.measures(), 8);
    assert_eq!(root.fault(Bound::RegionRoot, false), None, "four widths, two at each");
    assert!(root.fault(Bound::Strict, false).is_some(), "eight past the strict two");
    // A fifth width, past D095's count: in the bound now (D397).
    let mut five = root;
    five.record(&ask_at(Some(50.0), false));
    assert_eq!(five.fault(Bound::RegionRoot, false), None, "{}", five.questions());
    // A third question at one width: a width alone at `Exact(24)` beside the
    // one at `AtMost(24)`.
    let mut third = root;
    let mut known = ask_at(Some(24.0), true);
    known.known_dimensions.width = Some(24.0);
    third.record(&known);
    let f = third.fault(Bound::RegionRoot, false);
    assert!(
        f.as_ref()
            .is_some_and(|f| f.contains("a second question of one kind at width 24")),
        "{f:?}"
    );
    // Below a root asked its eight, a probe and a layout: eleven, a width
    // alone and both sizes at each of six widths.
    let mut below = Passes::default();
    for w in 1..=6 {
        below.record(&ask_at(Some(w as f32), false));
        if w < 6 {
            below.record(&ask_at(Some(w as f32), true));
        }
    }
    assert_eq!(below.fault(Bound::Below(10), false), None, "{}", below.questions());
    below.record(&ask_at(Some(6.0), true));
    assert_eq!(below.measures(), 12, "the twelfth is kept apart, not hidden");
    let f = below.fault(Bound::Below(10), false);
    assert!(
        f.as_ref()
            .is_some_and(|f| f.contains("(11 allowed)") && f.contains("W(<=6 x U)")),
        "{f:?}"
    );
    below.record(&ask_at(Some(6.0), true));
    assert!(below.repeated(), "the twelfth run twice is seen: {below:?}");
    // A root asked nothing but its layout: its nodes keep the strict two.
    let mut two = Passes::default();
    two.record(&ask_at(None, true));
    two.record(&ask_at(Some(5.0), false));
    assert_eq!(two.fault(Bound::Below(1), false), None);
    two.record(&ask_at(Some(6.0), false));
    assert!(two.fault(Bound::Below(1), false).is_some());
}

// ── Failure classes ──────────────────────────────────────────────────────────

/// Cache invalidation: a hugging column keeps its rows' width measures; a
/// label growing inside one row must reach the column's width (the
/// measure dropped by the layout marks of its subtree), and a change below
/// 0.5 px on the axis the parent uses must too.
#[test]
fn a_change_inside_drops_the_kept_measures_above_it() {
    for grow_by in ["ab", "abcdefghijklmnop"] {
        let mut n = N::column(Style::default(), |c| {
            c.hug(N::row(Style::default(), |r| {
                r.fit(1.0, text("short"));
            }));
            c.hug(N::row(Style::default(), |r| {
                r.fit(1.0, text("tiny"));
            }));
        });
        lay_out(&mut n, AvailableSpace::Definite(400.0), AvailableSpace::MaxContent);
        n.children[1].children[0].leaf = Some(Leaf::Text(format!("tiny{grow_by}")));
        let reach = n.children[1].children[0].settle(false, true, Change::None);
        let reach = n.children[1].settle(false, false, reach);
        n.settle(false, false, reach);
        lay_out(&mut n, AvailableSpace::Definite(400.0), AvailableSpace::MaxContent);
        let want = (4 + grow_by.len()).max(5) as f32 * 7.0;
        assert_eq!(n.layout().size.width, want, "after growing by {grow_by:?}");
        assert_eq!(n.children[0].layout().size.width, want);
    }
    // Below half a pixel, on the axis the parent uses.
    let mut n = N::row(Style::default(), |r| {
        r.hug(sized(10.0, 10.0));
        r.hug(sized(10.0, 10.0));
    });
    lay_out(&mut n, AvailableSpace::MaxContent, AvailableSpace::MaxContent);
    n.children[0].style.size.width = length(10.3);
    let reach = n.children[0].settle(true, false, Change::None);
    n.settle(false, false, reach);
    lay_out(&mut n, AvailableSpace::MaxContent, AvailableSpace::MaxContent);
    assert_close(&xs(&n), &[0.0, 10.3]);
    assert!((n.layout().size.width - 20.3).abs() < 1e-4);
}

/// Cache invalidation: a slot changed (the parent's item parameter, a
/// change of style of the child) lays the row out again.
#[test]
fn a_changed_slot_lays_its_row_out_again() {
    let mut n = N::row(Style::default(), |r| {
        r.hug(sized(30.0, 10.0));
        r.fill(1.0, sized(0.0, 10.0));
    });
    exact(&mut n, 100.0, 10.0);
    assert_close(&widths(&n), &[30.0, 70.0]);
    n.children[0].item = Item::of(Slot::Fixed(Px::new(50.0)));
    let reach = n.children[0].settle(true, false, Change::None);
    n.settle(false, false, reach);
    exact(&mut n, 100.0, 10.0);
    assert_close(&widths(&n), &[50.0, 50.0]);
    n.typed = Some(Typed::row().reverse());
    n.settle(true, false, Change::None);
    exact(&mut n, 100.0, 10.0);
    assert_close(&xs(&n), &[50.0, 0.0]);
}

/// Panic part-way: a measure panics in the middle of a pass; the next pass,
/// with nothing panicking, lays out as a cold tree does. The same for the
/// same tree as CSS flex boxes: the pass that unwound had cleared the
/// flags of a boundary it was laying out alone and of the root, so a
/// change in a later row was never laid out (seen first in typed trees,
/// owned by the engine's pass, not by either algorithm).
#[test]
fn a_panic_in_a_measure_leaves_the_next_pass_whole() {
    for css in [true, false] {
        panic_part_way(css);
    }
}

#[test]
fn a_panic_part_way_through_the_overflow_walk_leaves_the_next_pass_whole() {
    let _one = PANICKING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let build = |width| {
        let mut tree = N::column(Style::default(), |col| {
            col.fixed(60.0, escaping_rows(3, &[width, 26]));
            col.fixed(20.0, N::new(Style::default(), Some(Leaf::Panic)));
        });
        tree.style.size.width = length(100.0);
        tree.recount();
        tree
    };
    let space = Size {
        width: AvailableSpace::Definite(100.0),
        height: AvailableSpace::MaxContent,
    };
    let mut live = build(36);
    live.compute_root(space, &mut Count::default(), SEQUENTIAL);
    let first = edit_row(&mut live.children[0], 0, "w".repeat(6));
    let second = live.children[1].settle(false, true, Change::None);
    live.settle(false, false, first.max(second));
    PANIC.store(true, Ordering::Relaxed);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        live.compute_root(space, &mut Count::default(), SEQUENTIAL)
    }));
    PANIC.store(false, Ordering::Relaxed);
    assert!(result.is_err());
    assert_eq!(live.children[0].layout().scrollable_overflow_rect.right, 182.0);
    live.compute_root(space, &mut Count::default(), SEQUENTIAL);
    let mut cold = build(6);
    cold.compute_root(space, &mut Count::default(), SEQUENTIAL);
    assert_eq!(boxes(&live), boxes(&cold));
    assert_eq!(overflow_geometry(&live), overflow_geometry(&cold));
}

/// `n` and its subtree as CSS flex boxes instead of typed lines.
fn as_css(n: &mut N) {
    if let Some(t) = n.typed.take() {
        n.style.display = Display::Flex;
        n.style.flex_direction = if t.kind == Kind::Row {
            FlexDirection::Row
        } else {
            FlexDirection::Column
        };
    }
    for c in &mut n.children {
        as_css(c);
    }
}

fn panic_part_way(css: bool) {
    let _one = PANICKING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let build = || {
        let mut n = N::column(Style::default(), |c| {
            for i in 0..6 {
                c.hug(N::row(Style::default(), |r| {
                    r.fit(1.0, text(&"word ".repeat(i + 1)));
                    r.fit(1.0, N::new(Style::default(), Some(Leaf::Panic)));
                    r.fill(1.0, text("tail"));
                }));
            }
        });
        if css {
            as_css(&mut n);
        }
        n.recount();
        n
    };
    let mut live = build();
    lay_out(&mut live, AvailableSpace::Definite(200.0), AvailableSpace::MaxContent);
    // A change, then a pass that panics in a measure.
    live.children[3].children[0].leaf = Some(Leaf::Text("a much longer label now".to_owned()));
    let reach = live.children[3].children[0].settle(false, true, Change::None);
    let reach = live.children[3].settle(false, false, reach);
    live.settle(false, false, reach);
    live.children[2].children[1].invalidate();
    let reach = live.children[2].children[1].settle(true, false, Change::None);
    let reach = live.children[2].settle(false, false, reach);
    live.settle(false, false, reach);
    PANIC.store(true, Ordering::Relaxed);
    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        lay_out(&mut live, AvailableSpace::Definite(200.0), AvailableSpace::MaxContent);
    }));
    PANIC.store(false, Ordering::Relaxed);
    assert!(panicked.is_err(), "the measure panicked");
    lay_out(&mut live, AvailableSpace::Definite(200.0), AvailableSpace::MaxContent);
    let mut cold = build();
    cold.children[3].children[0].leaf = Some(Leaf::Text("a much longer label now".to_owned()));
    cold.recount();
    lay_out(&mut cold, AvailableSpace::Definite(200.0), AvailableSpace::MaxContent);
    assert_eq!(boxes(&live), boxes(&cold), "css {css}");
    assert_eq!(overflow_geometry(&live), overflow_geometry(&cold), "css {css}");
}

#[test]
fn l2f_ratio_block_matches_chrome_in_each_placement() {
    check_ratio_block(
        auto(),
        &[
            (None, 1),
            (Some((Display::Flex, FlexDirection::Column)), 4),
            (Some((Display::Flex, FlexDirection::Row)), 8),
        ],
    );
}

#[test]
fn l2f_ratio_min_height_zero_matches_chrome() {
    check_ratio_block(
        length(0.0),
        &[
            (None, 13),
            (Some((Display::Block, FlexDirection::Column)), 12),
            (Some((Display::Flex, FlexDirection::Column)), 16),
        ],
    );
}

fn ratio_block(min_height: LengthPercentageAuto) -> N {
    let kids = [percent(0.5), length(60.0)].map(|height| {
        N::row(
            Style {
                size: Size {
                    width: length(20.0),
                    height,
                },
                ..Style::default()
            },
            |_| {},
        )
    });
    css_box(
        Style {
            display: Display::Block,
            flex_direction: FlexDirection::Column,
            size: Size {
                width: length(60.0),
                height: auto(),
            },
            min_size: Size {
                width: auto(),
                height: min_height,
            },
            aspect_ratio: Some(2.0),
            ..Style::default()
        },
        Vec::from(kids),
    )
}

fn check_ratio_block(min_height: LengthPercentageAuto, placements: &[(Option<(Display, FlexDirection)>, usize)]) {
    let golden = include_str!("chrome_layout/engine/ratio_block.chrome");
    let rects: Vec<[f32; 4]> = golden
        .lines()
        .filter(|line| line.trim_start().starts_with("div "))
        .map(|line| {
            let mut fields = line.split_whitespace().skip(1);
            std::array::from_fn(|_| fields.next().expect("Chrome coordinate").parse().expect("pixels"))
        })
        .collect();
    let space = Size {
        width: AvailableSpace::Definite(400.0),
        height: AvailableSpace::MaxContent,
    };
    let mut faults = Vec::new();
    for &(parent, first) in placements {
        let block = ratio_block(min_height);
        let mut root = match parent {
            Some((display, flex_direction)) => {
                let parent = css_box(
                    Style {
                        display,
                        flex_direction,
                        ..Style::default()
                    },
                    vec![block],
                );
                // The HTML fixture places each auto-width parent in a 400px block.
                css_box(
                    Style {
                        display: Display::Block,
                        size: Size {
                            width: length(400.0),
                            height: auto(),
                        },
                        ..Style::default()
                    },
                    vec![parent],
                )
            }
            None => block,
        };
        root.compute_root(space, &mut Count::default(), SEQUENTIAL);
        let actual = boxes(if parent.is_some() { &root.children[0] } else { &root });
        let expected = rects[first..first + 3 + usize::from(parent.is_some())]
            .iter()
            .map(|&[x, y, w, h]| [x - rects[first][0], y - rects[first][1], w, h])
            .collect::<Vec<_>>();
        if actual != expected {
            faults.push(format!("fixture box {first}: {actual:?} versus Chrome {expected:?}"));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// Retained CSS boxes with typed children. A cold copy alone shares a
/// missing min:auto check, so judge each step against the two Chrome
/// geometries as well (ratio_block.chrome, boxes 1 and 13).
#[test]
fn class58_ratio_minimum_edits() {
    let space = Size {
        width: AvailableSpace::Definite(800.0),
        height: AvailableSpace::Definite(600.0),
    };
    for schedule in FOUR {
        let mut rng = Rng(58);
        let mut live = ratio_block(auto());
        live.compute_root(space, &mut Count::default(), schedule);
        for step in 0..64 {
            let automatic = rng.below(2) == 0;
            let minimum = if automatic { auto() } else { length(0.0) };
            let display = rng.pick(&[Display::Block, Display::Flex]);
            live.style.display = display;
            live.style.min_size.height = minimum;
            live.settle(true, false, Change::None);
            live.compute_root(space, &mut Count::default(), schedule);
            let mut cold = ratio_block(minimum);
            cold.style.display = display;
            cold.compute_root(space, &mut Count::default(), SEQUENTIAL);
            assert_eq!(boxes(&live), boxes(&cold), "{schedule:?} step {step}");
            assert_eq!(live.layout().size.height, if automatic { 75.0 } else { 30.0 });
            if automatic || display == Display::Block {
                assert_eq!(live.children[0].layout().size.height, 15.0, "{display:?} step {step}");
                assert_eq!(live.children[1].layout().location.y, 15.0);
            }
        }
    }
}

#[test]
fn l2f_hidden_grid_edits_match_a_fresh_tree() {
    let space = Size {
        width: AvailableSpace::Definite(400.0),
        height: AvailableSpace::MaxContent,
    };
    let mut faults = Vec::new();
    for schedule in FOUR {
        let mut rng = Rng(1040);
        let mut hidden = [false; 6];
        let make = |hidden: &[bool; 6]| {
            fixed_grid(
                hidden
                    .iter()
                    .enumerate()
                    .map(|(i, &hide)| {
                        let mut row = label_row(i);
                        if hide {
                            row.style.display = Display::None;
                        }
                        row
                    })
                    .collect(),
            )
        };
        let mut live = make(&hidden);
        live.compute_root(space, &mut Count::default(), schedule);
        for step in 0..16 {
            let i = rng.below(hidden.len());
            hidden[i] = !hidden[i];
            let row = &mut live.children[i];
            row.style.display = if hidden[i] { Display::None } else { Display::Flex };
            let change = row.settle(true, false, Change::None);
            live.settle_child(i, change);
            live.compute_root(space, &mut Count::default(), schedule);
            let mut cold = make(&hidden);
            cold.compute_root(space, &mut Count::default(), SEQUENTIAL);
            for (j, &hide) in hidden.iter().enumerate() {
                if hide {
                    let (a, b) = (&live.children[j], &cold.children[j]);
                    if a.layout() != b.layout() || a.children[0].layout() != b.children[0].layout() {
                        faults.push(format!(
                            "{schedule:?} edit {step} child {j}: live {}, cold {}",
                            a.layout().order,
                            b.layout().order
                        ));
                    }
                }
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

fn boxes(n: &N) -> Vec<[f32; 4]> {
    fn go(n: &N, out: &mut Vec<[f32; 4]>) {
        let l: &Layout = n.layout();
        out.push([l.location.x, l.location.y, l.size.width, l.size.height]);
        for c in &n.children {
            go(c, out);
        }
    }
    let mut out = Vec::new();
    go(n, &mut out);
    out
}

// ── Allocation ───────────────────────────────────────────────────────────────

#[global_allocator]
static HEAP: gui::heap::Counting = gui::heap::COUNTING;

/// Allocations `f` made on this thread (other tests run on other threads).
fn allocs(f: impl FnOnce()) -> u64 {
    let ((), heap) = gui::heap::measure(f);
    heap.expect("the counting allocator is installed").allocations
}

/// A steady frame allocates nothing; a relayout after one label changed
/// allocates the same at 100 and at 1 000 children (the typed row keeps
/// what it needs on the node: no list rebuilt per run, class 13).
#[test]
fn layout_allocates_nothing_steady_and_a_constant_on_change() {
    let mut on_change = Vec::new();
    for n_children in [100_usize, 1000] {
        let mut n = N::column(Style::default(), |c| {
            for i in 0..n_children {
                c.hug(N::row(Style::default(), |r| {
                    r.fixed(16.0, sized(0.0, 16.0));
                    r.fit(1.0, text(&format!("row {i}")));
                    r.fill(1.0, sized(0.0, 0.0));
                }));
            }
        });
        n.style.size.width = length(300.0);
        n.recount();
        let space = (AvailableSpace::Definite(300.0), AvailableSpace::MaxContent);
        lay_out(&mut n, space.0, space.1);
        assert_eq!(allocs(|| lay_out(&mut n, space.0, space.1)), 0, "a steady frame");
        // Warm the path once, then count a change.
        let change = |n: &mut N, label: &str| {
            n.children[7].children[1].leaf = Some(Leaf::Text(label.to_owned()));
            let reach = n.children[7].children[1].settle(false, true, Change::None);
            let reach = n.children[7].settle(false, false, reach);
            n.settle(false, false, reach);
        };
        change(&mut n, "warm");
        lay_out(&mut n, space.0, space.1);
        change(&mut n, "again");
        on_change.push(allocs(|| lay_out(&mut n, space.0, space.1)));
    }
    assert_eq!(
        on_change[0], on_change[1],
        "allocations on a change grow with the children: {on_change:?}"
    );
}

/// L2-COUNTS-A r1 L3 under D441. A fresh tree and a label with
/// two block limits. Masking must save work without more allocations.
#[test]
fn a_first_layout_allocates_no_more_with_recorded_reads() {
    let fresh = || {
        let mut n = N::column(Style::default(), |c| {
            for i in 0..200 {
                c.hug(N::row(Style::default(), |r| {
                    let mut inner = N::row(Style::default(), |r| {
                        r.hug(text(&format!("row {i}")));
                    });
                    inner.style.size = Size {
                        width: length(60.0),
                        height: length(20.0),
                    };
                    // A hugging column asks it its width alone, then both
                    // sizes at the width it took.
                    r.hug(N::column(Style::default(), |c| {
                        c.hug(inner);
                    }));
                    let mut ratio = text("ab cd");
                    ratio.style.aspect_ratio = Some(2.0);
                    ratio.style.size = Size {
                        width: length(40.0),
                        height: auto(),
                    };
                    r.hug(ratio);
                    r.fit(1.0, text("tail"));
                }));
                // Keep natural and imposed B heights in the workload.
                c.fit(
                    1.0,
                    flex_column(vec![N::row(Style::default(), |r| {
                        r.hug(text("stable"));
                    })]),
                );
            }
        });
        n.style.size.width = length(300.0);
        n.recount();
        n
    };
    let first = |p: Precision| {
        with_precision(p, || {
            let mut n = fresh();
            let space = Size {
                width: AvailableSpace::Definite(300.0),
                height: AvailableSpace::MaxContent,
            };
            let mut stats = None;
            let mut label = text("same width");
            label.recount();
            label.trace_questions();
            let mut count = Count::default();
            let a = allocs(|| {
                stats = Some(n.compute_root(space, &mut Count::default(), SEQUENTIAL));
                label.question_pass(&mut |node| {
                    for h in [AvailableSpace::MinContent, AvailableSpace::MaxContent] {
                        let mut p = ask_at(Some(60.), false);
                        p.available_space.height = h;
                        trace_ask(node, p, &mut count);
                    }
                });
            });
            let stats = stats.expect("a layout ran");
            let runs = label.questions().iter().filter(|q| q.ran).count() as u64;
            (a, stats.misses + runs, stats.measures + count.0, n.layout().size)
        })
    };
    // Once to warm what a thread sets up on its first layout.
    first(Precision::Off);
    let (off, off_misses, off_measures, off_size) = first(Precision::Off);
    let (on, on_misses, on_measures, on_size) = first(Precision::On);
    eprintln!(
        "L2A-FIRST-LAYOUT allocations off {off} on {on}, misses off {off_misses} on {on_misses}, \
         measures off {off_measures} on {on_measures}"
    );
    assert_eq!(on_size, off_size);
    assert!(on <= off, "the path allocates more on a first layout: {on} > {off}");
    assert!(
        on_misses < off_misses,
        "the path answers here: {on_misses} >= {off_misses}"
    );
    assert!(on_measures <= off_measures, "{on_measures} > {off_measures}");
}

// ── The generator ────────────────────────────────────────────────────────────

/// A typed tree both sides are built from.
#[derive(Clone, Debug)]
struct Desc {
    overflow: Point<taffy::Overflow>,
    kind: Option<Kind>,
    reverse: bool,
    rtl: bool,
    gap: f32,
    padding: f32,
    align: Align,
    item: Item,
    /// A leaf: text, or a box of its own size.
    text: Option<String>,
    /// Its own size (a leaf's, or a container's, which may be less than
    /// its padding).
    size: Option<(f32, f32)>,
    /// Its size's height is `auto` (its width a length): a ratio leaf so
    /// has its width set and its height from it (issue 91).
    auto_height: bool,
    /// Its own min and max width (its style's, not its slot's).
    minw: Option<f32>,
    maxw: Option<f32>,
    /// A margin on each side (a child of a row or column).
    margin: f32,
    /// `display: none`: no part in its parent's line.
    hidden: bool,
    /// How a row or column places spare room.
    justify: Justify,
    /// A CSS container rather than a typed one: its typed children meet a
    /// CSS parent (the bridge region); the model does not cover it, the
    /// cold rebuild and the pass bound do.
    css: bool,
    /// Which CSS container, where `css`.
    css_kind: Css,
    /// Its aspect ratio (a leaf's, or a CSS container's; D091, rule 6).
    ratio: Option<f32>,
    /// Its own max height (its style's).
    maxh: Option<f32>,
    zero_min_height: bool,
    max_height_percent: Option<f32>,
    /// A text leaf whose width reads its height ([`Leaf::Tall`]).
    tall: bool,
    /// A CSS container aligning its items on their baselines
    /// ([`ratio_wraps`], issue 98 r2).
    baseline: bool,
    /// Its height as a fraction of its parent's (`height: 50%`), which a
    /// row's baseline pass reads ([`ratio_wraps`]).
    percent_height: Option<f32>,
    /// Its text shows in a one-line field ([`Leaf::Field`], [`field_rows`]).
    field: bool,
    /// Its width as a fraction of its parent's, over its `size`.
    percent_width: Option<f32>,
    children: Vec<Desc>,
}

/// The CSS containers a typed subtree meets (D084): flex columns and rows,
/// and a grid of one auto track; and (D091, rule 6) a row-wrap, a
/// column-wrap, a grid of `fr` columns and one of `auto 1fr`.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Css {
    FlexColumn,
    FlexRow,
    Grid,
    RowWrap,
    ColumnWrap,
    FrGrid,
    AutoFrGrid,
    /// A block box (issue 95: its size answers carry its margins); drawn
    /// by [`blocks`] only, so the kinds above keep their draws.
    Block,
    /// A flow root (a block box that is the root of its own context).
    FlowRoot,
    /// A grid 300 wide of a fixed and a `minmax(0, 1fr)` column, which
    /// the engine's own grid takes and batches (grid.rs `accept`; issue
    /// 99), where the others go to Taffy's.
    FixedGrid,
}

const CSS_KINDS: [Css; 7] = [
    Css::FlexColumn,
    Css::FlexRow,
    Css::Grid,
    Css::RowWrap,
    Css::ColumnWrap,
    Css::FrGrid,
    Css::AutoFrGrid,
];

fn css_kind(r: &mut Rng) -> Css {
    r.pick(&[Css::FlexColumn, Css::FlexRow, Css::Grid])
}

/// `inner` under one to three CSS containers, each the only child of the
/// one above: CSS inside CSS above a typed subtree (`grid > flex row >
/// flex column > typed`), in the slot `item` of its parent.
fn css_chain(r: &mut Rng, item: Item, mut inner: Desc) -> Desc {
    inner.css = false;
    inner.item = Item::default();
    inner.margin = 0.0;
    inner.hidden = false;
    for _ in 0..1 + r.below(3) {
        let mut d = Desc {
            kind: Some(Kind::Column),
            css: true,
            css_kind: css_kind(r),
            children: vec![inner],
            ..leaf(r, Item::default())
        };
        d.text = None;
        d.size = None;
        d.minw = None;
        d.maxw = None;
        inner = d;
    }
    inner.item = item;
    inner
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Justify {
    Start,
    Center,
    End,
    Between,
    Around,
    Evenly,
}

/// Whether `c` takes part in its parent's line: not hidden, not an overlay.
fn in_line(c: &Desc) -> bool {
    !c.hidden && !matches!(c.item.slot, Slot::Overlay(_))
}

/// An overlay's place and limits in a box `w` by `h` (no border): its
/// margin box at its anchor, as the ADR's overlay reads.
fn model_overlay(c: &Desc, anchor: Anchor, w: f32, h: f32) -> ((f32, f32), Lim, Lim) {
    let m = 2.0 * c.margin;
    let limit = |e: Edge, len: f32, wraps: bool| match e {
        Edge::Span(a, b) => Lim::Exact((len - off(a, len) - off(b, len) - m).max(0.0)),
        Edge::Start(o) | Edge::End(o) if wraps => Lim::AtMost((len - off(o, len) - m).max(0.0)),
        Edge::Center(_) if wraps => Lim::AtMost((len - m).max(0.0)),
        _ => Lim::Unb,
    };
    let (lw, lh) = (limit(anchor.x, w, true), limit(anchor.y, h, false));
    let (sw, sh) = model(c, lw, lh, (0.0, 0.0), None);
    let at = |e: Edge, len: f32, size: f32| match e {
        Edge::Start(o) | Edge::Span(o, _) => off(o, len),
        Edge::End(o) => len - off(o, len) - size,
        Edge::Center(o) => (len - size) / 2.0 + off(o, len),
    };
    (
        (at(anchor.x, w, sw + m) + c.margin, at(anchor.y, h, sh + m) + c.margin),
        lw,
        lh,
    )
}

/// An offset of a length: its px and its fraction of the length.
fn off(o: Offset, len: f32) -> f32 {
    o.px.get() + o.fraction.get() * len
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }

    fn pick<T: Copy>(&mut self, of: &[T]) -> T {
        of[self.below(of.len())]
    }

    fn maybe(&mut self, of: &[f32]) -> Option<f32> {
        if self.below(3) == 0 { Some(self.pick(of)) } else { None }
    }
}

fn words(r: &mut Rng) -> String {
    let n = 1 + r.below(4);
    (0..n).map(|_| "x".repeat(1 + r.below(7))).collect::<Vec<_>>().join(" ")
}

fn slot(r: &mut Rng, stack: bool) -> Item {
    let slot = if stack {
        match r.below(3) {
            0 => Slot::Matching,
            _ => Slot::Child(Place {
                x: r.pick(&[Align::Start, Align::Center, Align::End]),
                y: r.pick(&[Align::Start, Align::Center, Align::End]),
            }),
        }
    } else {
        match r.below(9) {
            0 | 1 => Slot::Hug,
            2 | 3 => Slot::Fit(r.pick(&[0.0, 0.5, 1.0, 3.0, f32::INFINITY, f32::MAX, f32::NAN, -1.0, 1.0e9])),
            4..=6 => Slot::Fill(r.pick(&[0.5, 1.0, 2.0, 0.0, f32::INFINITY, f32::MAX, f32::NAN, -2.0])),
            7 => Slot::Fixed(Px::new(r.pick(&[0.0, 12.0, 40.0, 90.0]))),
            8 if r.below(3) == 0 => {
                let edge = |r: &mut Rng| {
                    let o = r.pick(&[Offset::ZERO, Offset::px(4.0), Offset::fraction(0.25)]);
                    match r.below(4) {
                        0 => Edge::Start(o),
                        1 => Edge::End(o),
                        2 => Edge::Center(o),
                        _ => Edge::Span(o, Offset::px(2.0)),
                    }
                };
                Slot::Overlay(Anchor { x: edge(r), y: edge(r) })
            }
            _ => Slot::Spacer,
        }
    };
    let bounded = !stack && slot != Slot::Spacer && !matches!(slot, Slot::Overlay(_));
    Item {
        slot,
        min: if bounded {
            r.maybe(&[5.0, 30.0, 70.0]).map(Px::new)
        } else {
            None
        },
        max: if bounded {
            r.maybe(&[20.0, 50.0, 120.0]).map(Px::new)
        } else {
            None
        },
        align: if r.below(3) == 0 {
            Some(r.pick(&[Align::Start, Align::Center, Align::End, Align::Stretch]))
        } else {
            None
        },
    }
}

fn leaf(r: &mut Rng, item: Item) -> Desc {
    let (text, size) = match r.below(3) {
        0 => (
            None,
            Some((r.pick(&[0.0, 10.0, 35.0, 80.0]), r.pick(&[0.0, 8.0, 20.0]))),
        ),
        _ => (Some(words(r)), None),
    };
    Desc {
        overflow: Point {
            x: taffy::Overflow::Visible,
            y: taffy::Overflow::Visible,
        },
        kind: None,
        reverse: false,
        rtl: false,
        gap: 0.0,
        padding: 0.0,
        align: Align::Stretch,
        item,
        text,
        // A spacer has no box of its own to bound (`Lay::spacer` adds none).
        minw: size
            .filter(|_| item.slot != Slot::Spacer)
            .and_then(|_| r.maybe(&[10.0, 40.0])),
        maxw: size
            .filter(|_| item.slot != Slot::Spacer)
            .and_then(|_| r.maybe(&[6.0, 30.0, 90.0])),
        size,
        auto_height: false,
        margin: 0.0,
        hidden: false,
        justify: Justify::Start,
        css: false,
        css_kind: Css::FlexColumn,
        ratio: None,
        maxh: None,
        zero_min_height: false,
        max_height_percent: None,
        tall: false,
        baseline: false,
        percent_height: None,
        field: false,
        percent_width: None,
        children: Vec::new(),
    }
}

fn container(r: &mut Rng, depth: usize, item: Item) -> Desc {
    let kind = r.pick(&[Kind::Row, Kind::Row, Kind::Column, Kind::Column, Kind::Stack]);
    let n = 1 + r.below(4);
    let children = (0..n)
        .map(|_| {
            let item = slot(r, kind == Kind::Stack);
            let mut c = if item.slot == Slot::Spacer || depth == 0 || r.below(3) != 0 {
                leaf(r, item)
            } else if r.below(4) == 0 {
                // CSS inside CSS above a typed subtree, under this typed
                // container (D084's `typed row > grid > flex row > flex
                // column > typed`).
                let inner = container(r, depth - 1, Item::default());
                css_chain(r, item, inner)
            } else {
                container(r, depth - 1, item)
            };
            // Margins and hidden children in a row or column (a spacer has
            // no box).
            if kind != Kind::Stack && item.slot != Slot::Spacer {
                c.margin = r.pick(&[0.0, 0.0, 0.0, 2.0, 5.0]);
                c.hidden = r.below(10) == 0;
            }
            c
        })
        .collect();
    let mut d = Desc {
        kind: Some(kind),
        children,
        ..leaf(r, item)
    };
    d.text = None;
    restyle(r, &mut d);
    // At times a CSS container among the typed ones: a flex column or row,
    // or a grid.
    d.css = depth > 0 && r.below(8) == 0;
    if d.css {
        d.css_kind = css_kind(r);
    }
    d
}

/// The kinds on the way to the node a fault (`[a, b, …]: …`) names.
fn along(d: &Desc, fault: &str) -> String {
    let path = fault.split(']').next().unwrap_or("").trim_start_matches('[');
    let mut at = d;
    let name = |d: &Desc| {
        if d.css {
            format!("{:?}", d.css_kind)
        } else {
            format!("{:?}", d.kind)
        }
    };
    let mut out = vec![name(at)];
    for i in path.split(", ").filter_map(|s| s.parse::<usize>().ok()) {
        at = &at.children[i];
        out.push(format!("{} {:?}", name(at), at.item.slot));
    }
    out.join(" > ")
}

/// Whether a CSS container is anywhere in `d`.
fn has_css(d: &Desc) -> bool {
    d.css || d.children.iter().any(has_css)
}

/// A row or column of 40 to 59 slots, nearly all containers themselves.
fn wide(r: &mut Rng) -> Desc {
    let mut d = container(r, 0, Item::default());
    d.kind = Some(r.pick(&[Kind::Row, Kind::Column]));
    d.size = None;
    d.children = (0..40 + r.below(20))
        .map(|_| {
            let item = slot(r, false);
            if item.slot == Slot::Spacer {
                leaf(r, item)
            } else {
                container(r, 1, item)
            }
        })
        .collect();
    d
}

fn restyle(r: &mut Rng, d: &mut Desc) {
    d.reverse = r.below(4) == 0;
    d.rtl = r.below(5) == 0;
    d.gap = r.pick(&[0.0, 0.0, 4.0, 10.0]);
    d.padding = r.pick(&[0.0, 0.0, 3.0, 8.0]);
    d.align = r.pick(&[Align::Start, Align::Center, Align::End, Align::Stretch, Align::Stretch]);
    // A container's own size, at times below its padding (round 1, C),
    // and its own min and max width.
    d.size = (r.below(6) == 0).then(|| (r.pick(&[4.0, 12.0, 60.0]), r.pick(&[4.0, 30.0])));
    d.minw = r.maybe(&[10.0, 40.0]);
    d.maxw = r.maybe(&[6.0, 30.0, 90.0]);
    d.justify = if r.below(2) == 0 {
        Justify::Start
    } else {
        r.pick(&[
            Justify::Center,
            Justify::End,
            Justify::Between,
            Justify::Around,
            Justify::Evenly,
        ])
    };
}

fn style_of(d: &Desc) -> Style {
    let p = LengthPercentage::length(d.padding);
    Style {
        overflow: d.overflow,
        size: match d.size {
            _ if d.percent_width.is_some() => Size {
                width: d.percent_width.map_or(auto(), percent),
                height: auto(),
            },
            Some((w, _)) if d.percent_height.is_some() => Size {
                width: length(w),
                height: d.percent_height.map_or(auto(), percent),
            },
            None if d.percent_height.is_some() => Size {
                width: auto(),
                height: d.percent_height.map_or(auto(), percent),
            },
            Some((w, h)) => Size {
                width: length(w),
                height: if d.auto_height { auto() } else { length(h) },
            },
            // The engine's grid sizes its columns from a known width.
            None if d.css && d.css_kind == Css::FixedGrid => Size {
                width: length(300.0),
                height: auto(),
            },
            None => Size::auto(),
        },
        min_size: Size {
            width: d.minw.map_or(auto(), length),
            height: if d.zero_min_height { length(0.) } else { auto() },
        },
        max_size: Size {
            width: d.maxw.map_or(auto(), length),
            height: d
                .max_height_percent
                .map_or_else(|| d.maxh.map_or(auto(), length), percent),
        },
        aspect_ratio: d.ratio,
        flex_wrap: match (d.css, d.css_kind) {
            (true, Css::RowWrap | Css::ColumnWrap) => FlexWrap::Wrap,
            _ => FlexWrap::NoWrap,
        },
        padding: Rect {
            left: p,
            right: p,
            top: p,
            bottom: p,
        },
        gap: Size {
            width: LengthPercentage::length(d.gap),
            height: LengthPercentage::length(d.gap),
        },
        align_items: match d.align {
            _ if d.css && d.baseline => AlignItems::BASELINE,
            Align::Start => AlignItems::START,
            Align::Center => AlignItems::CENTER,
            Align::End => AlignItems::END,
            Align::Stretch => AlignItems::STRETCH,
        },
        direction: if d.rtl {
            taffy::Direction::Rtl
        } else {
            taffy::Direction::Ltr
        },
        margin: Rect {
            left: LengthPercentageAuto::length(d.margin),
            right: LengthPercentageAuto::length(d.margin),
            top: LengthPercentageAuto::length(d.margin),
            bottom: LengthPercentageAuto::length(d.margin),
        },
        display: if d.hidden {
            Display::None
        } else if d.css && matches!(d.css_kind, Css::Grid | Css::FrGrid | Css::AutoFrGrid | Css::FixedGrid) {
            Display::Grid
        } else if d.css && d.css_kind == Css::Block {
            Display::Block
        } else if d.css && d.css_kind == Css::FlowRoot {
            Display::FlowRoot
        } else {
            Display::Flex
        },
        flex_direction: if d.css && matches!(d.css_kind, Css::FlexRow | Css::RowWrap) {
            FlexDirection::Row
        } else {
            FlexDirection::Column
        },
        grid_template_columns: match (d.css, d.css_kind) {
            (true, Css::Grid) => vec![auto()],
            (true, Css::FrGrid) => vec![fr(1.0), fr(2.0)],
            (true, Css::AutoFrGrid) => vec![auto(), fr(1.0)],
            (true, Css::FixedGrid) => vec![length(120.0), minmax(length(0.0), fr(1.0))],
            _ => Vec::new(),
        },
        justify_content: match d.justify {
            Justify::Start => JustifyContent::START,
            Justify::Center => JustifyContent::CENTER,
            Justify::End => JustifyContent::END,
            Justify::Between => JustifyContent::SPACE_BETWEEN,
            Justify::Around => JustifyContent::SPACE_AROUND,
            Justify::Evenly => JustifyContent::SPACE_EVENLY,
        },
        ..Style::default()
    }
}

/// `d`'s measure: its text, set as [`Leaf::Tall`] where `tall`, in a
/// [`Leaf::Field`] where `field`.
fn leaf_of(d: &Desc) -> Option<Leaf> {
    d.text.clone().map(|t| match d {
        _ if d.field => Leaf::Field,
        _ if d.tall => Leaf::Tall(t),
        _ => Leaf::Text(t),
    })
}

fn build(d: &Desc) -> N {
    let mut n = N::new(style_of(d), leaf_of(d));
    n.item = d.item;
    n.typed = d.kind.filter(|_| !d.css).map(|k| Typed {
        kind: k,
        reverse: d.reverse,
    });
    n.children = d.children.iter().map(build).collect();
    n
}

fn space(r: &mut Rng) -> Size<AvailableSpace> {
    Size {
        width: r.pick(&[
            AvailableSpace::Definite(60.0),
            AvailableSpace::Definite(150.0),
            AvailableSpace::Definite(400.0),
            AvailableSpace::MaxContent,
        ]),
        height: r.pick(&[AvailableSpace::Definite(300.0), AvailableSpace::MaxContent]),
    }
}

// ── The model: the ADR's rules read independently ────────────────────────────

/// A limit, as the ADR's protocol names them.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Lim {
    Exact(f32),
    AtMost(f32),
    Unb,
}

impl Lim {
    fn inside(self, by: f32) -> Self {
        match self {
            Self::Exact(v) => Self::Exact((v - by).max(0.0)),
            Self::AtMost(v) => Self::AtMost((v - by).max(0.0)),
            Self::Unb => Self::Unb,
        }
    }
    fn exact(self) -> Option<f32> {
        if let Self::Exact(v) = self { Some(v) } else { None }
    }
}

/// The model's boxes for `d` laid out at `(w, h)` with its corner at `at`,
/// in document order (itself first); returns its size.
fn model(d: &Desc, w: Lim, h: Lim, at: (f32, f32), out: Option<&mut Vec<[f32; 4]>>) -> (f32, f32) {
    // A hidden box and all in it: nothing, where its parent is.
    if d.hidden {
        fn zeros(d: &Desc, at: (f32, f32), out: &mut Vec<[f32; 4]>) {
            out.push([at.0, at.1, 0.0, 0.0]);
            for c in &d.children {
                zeros(c, at, out);
            }
        }
        if let Some(out) = out {
            zeros(d, at, out);
        }
        return (0.0, 0.0);
    }
    // Its own size, from what it is given or its own style, within its own
    // min and max and never less than its padding (CSS's box model); a
    // width it is not given is at most its max.
    let pb = 2.0 * d.padding;
    let (lo, hi) = (d.minw, d.maxw);
    let within = |v: f32| {
        let v = hi.map_or(v, |m| v.min(m));
        lo.map_or(v, |m| v.max(m))
    };
    let w = match (w, d.size) {
        (Lim::Exact(v), _) | (_, Some((v, _))) => Lim::Exact(within(v).max(pb)),
        (Lim::AtMost(v), None) => Lim::AtMost(hi.map_or(v, |m| v.min(m))),
        (Lim::Unb, None) => hi.map_or(Lim::Unb, Lim::AtMost),
    };
    let h = match (h, d.size) {
        (Lim::Exact(v), _) | (_, Some((_, v))) => Lim::Exact(v.max(pb)),
        (other, None) => other,
    };
    let mut kids = Vec::new();
    let size = model_inner(d, w, h, out.is_some().then_some(&mut kids));
    let size = (
        if w.exact().is_some() {
            size.0
        } else {
            within(size.0).max(pb)
        },
        size.1,
    );
    if let Some(out) = out {
        out.push([at.0, at.1, size.0, size.1]);
        for (child, (cx, cy), cw, ch) in kids {
            model(child, cw, ch, (at.0 + cx, at.1 + cy), Some(out));
        }
    }
    size
}

type Placed<'a> = (&'a Desc, (f32, f32), Lim, Lim);

fn model_inner<'a>(d: &'a Desc, w: Lim, h: Lim, place: Option<&mut Vec<Placed<'a>>>) -> (f32, f32) {
    let p = d.padding;
    let Some(kind) = d.kind else {
        if let Some((sw, sh)) = d.size {
            return (w.exact().unwrap_or(sw), h.exact().unwrap_or(sh));
        }
        let Some(t) = &d.text else {
            return (w.exact().unwrap_or(0.0), h.exact().unwrap_or(0.0));
        };
        let width = match w {
            Lim::Exact(v) => v,
            Lim::AtMost(v) => text_size(t, AvailableSpace::Definite(v)).width,
            Lim::Unb => text_size(t, AvailableSpace::MaxContent).width,
        };
        let height = h
            .exact()
            .unwrap_or_else(|| text_size(t, AvailableSpace::Definite(width)).height);
        return (width, height);
    };
    if d.children.is_empty() {
        return (w.exact().unwrap_or(2.0 * p), h.exact().unwrap_or(2.0 * p));
    }
    if kind == Kind::Stack {
        return model_stack(d, w, h, place);
    }
    let x = kind == Kind::Row;
    let along = |s: (f32, f32)| if x { s.0 } else { s.1 };
    let across = |s: (f32, f32)| if x { s.1 } else { s.0 };
    let ask = |c: &Desc, m: Lim, k: Lim| {
        if x {
            model(c, m, k, (0.0, 0.0), None)
        } else {
            model(c, k, m, (0.0, 0.0), None)
        }
    };
    let (om, oc) = if x { (w, h) } else { (h, w) };
    // A height is the content's unless known (an AtMost height is none).
    let oc = if !x {
        oc
    } else if let Lim::AtMost(_) = oc {
        Lim::Unb
    } else {
        oc
    };
    let om = if x {
        om
    } else if let Lim::AtMost(_) = om {
        Lim::Unb
    } else {
        om
    };
    let main = om.inside(2.0 * p);
    let mut cross = oc.inside(2.0 * p);
    let n = d.children.len();
    // Hidden children and overlays take no part in the line; a margin
    // (`m` a side) is around a child's box, along and across.
    let real = d
        .children
        .iter()
        .filter(|c| in_line(c) && c.item.slot != Slot::Spacer)
        .count();
    let gaps = d.gap * real.saturating_sub(1) as f32;
    let margins: f32 = d.children.iter().filter(|c| in_line(c)).map(|c| 2.0 * c.margin).sum();
    let stretch = |c: &Desc| c.item.align.unwrap_or(d.align) == Align::Stretch && c.size.is_none();
    // A column of unknown width is its widest child's, within an AtMost.
    if !x && cross.exact().is_none() {
        let widest = d
            .children
            .iter()
            .filter(|c| in_line(c) && c.item.slot != Slot::Spacer)
            .map(|c| {
                let m = if let Slot::Fixed(px) = c.item.slot {
                    Lim::Exact(clamp(px.get(), &c.item))
                } else {
                    Lim::Unb
                };
                model(c, Lim::Unb, m, (0.0, 0.0), None).0 + 2.0 * c.margin
            })
            .fold(0.0_f32, f32::max);
        let inner = if let Lim::AtMost(v) = cross {
            widest.min(v)
        } else {
            widest
        };
        // Its width is then its own: within its min and max, at least its
        // padding.
        let outer = d.maxw.map_or(inner + 2.0 * p, |m| (inner + 2.0 * p).min(m));
        let outer = d.minw.map_or(outer, |m| outer.max(m)).max(2.0 * p);
        cross = Lim::Exact(outer - 2.0 * p);
    }
    let cross_of = |c: &Desc| -> Lim {
        let m = 2.0 * c.margin;
        match cross {
            Lim::Exact(v) if stretch(c) => Lim::Exact((v - m).max(0.0)),
            Lim::Exact(v) | Lim::AtMost(v) => {
                if x {
                    Lim::Unb
                } else {
                    Lim::AtMost((v - m).max(0.0))
                }
            }
            Lim::Unb => Lim::Unb,
        }
    };
    // Main sizes; `None`: a fill sharing an Exact row.
    let mut size: Vec<Option<f32>> = vec![None; n];
    let mut content = vec![0.0_f32; n];
    let mut laid_unbounded = vec![false; n];
    // A size along the line as the child takes it: within its slot's min
    // and max, then (in a row) its own min and max width, which the child
    // applies to any size it is given; at least its padding.
    let fit = |c: &Desc, v: f32| {
        let v = clamp(v, &c.item);
        let v = if x {
            let v = c.maxw.map_or(v, |m| v.min(m));
            c.minw.map_or(v, |m| v.max(m))
        } else {
            v
        };
        v.max(2.0 * c.padding)
    };
    for (i, c) in d.children.iter().enumerate() {
        if !in_line(c) {
            size[i] = Some(0.0);
            continue;
        }
        let bounded = c.item.min.is_some() || c.item.max.is_some() || (x && (c.minw.is_some() || c.maxw.is_some()));
        size[i] = match c.item.slot {
            Slot::Fixed(px) => Some(fit(c, px.get())),
            Slot::Spacer => Some(0.0),
            Slot::Fill(_) if main.exact().is_some() => None,
            s => {
                content[i] = fit(c, along(ask(c, Lim::Unb, cross_of(c))));
                let measured = matches!(s, Slot::Fit(_))
                    || (matches!(s, Slot::Fill(_)) && matches!(main, Lim::AtMost(_)))
                    || bounded;
                laid_unbounded[i] = !measured;
                Some(content[i])
            }
        };
    }
    let sum = |size: &[Option<f32>]| size.iter().flatten().sum::<f32>() + gaps + margins;
    let floor = |c: &Desc| fit(c, 0.0);
    let inner_main = match main {
        Lim::Exact(v) => {
            let total = sum(&size);
            if total > v {
                model_shrink(d, &mut size, &content, total - v, |s| matches!(s, Slot::Fit(_)), floor);
            }
            let left = (v - sum(&size)).max(0.0);
            model_grow(d, &mut size, left, fit);
            let spare = v - sum(&size);
            let spacers = d
                .children
                .iter()
                .filter(|c| in_line(c) && c.item.slot == Slot::Spacer)
                .count();
            if spare > 0.0 && spacers > 0 {
                for (i, c) in d.children.iter().enumerate() {
                    if in_line(c) && c.item.slot == Slot::Spacer {
                        size[i] = Some(spare / spacers as f32);
                    }
                }
            }
            v
        }
        Lim::AtMost(v) => {
            let total = sum(&size);
            if total > v {
                model_shrink(
                    d,
                    &mut size,
                    &content,
                    total - v,
                    |s| matches!(s, Slot::Fit(_) | Slot::Fill(_)),
                    floor,
                );
                v
            } else {
                total
            }
        }
        Lim::Unb => sum(&size),
    };
    let size: Vec<f32> = size.into_iter().map(|s| s.unwrap_or(0.0)).collect();
    let main_limit = |i: usize| {
        if laid_unbounded[i] {
            Lim::Unb
        } else {
            Lim::Exact(size[i])
        }
    };
    let crosses: Vec<f32> = d
        .children
        .iter()
        .enumerate()
        .map(|(i, c)| {
            if c.item.slot == Slot::Spacer || !in_line(c) {
                0.0
            } else {
                across(ask(c, main_limit(i), cross_of(c)))
            }
        })
        .collect();
    let line = d
        .children
        .iter()
        .zip(&crosses)
        .filter(|(c, _)| in_line(c) && c.item.slot != Slot::Spacer)
        .fold(0.0_f32, |m, (c, &v)| m.max(v + 2.0 * c.margin));
    let inner_cross = match cross {
        Lim::Exact(v) => v,
        Lim::AtMost(v) => line.min(v),
        Lim::Unb => line,
    };
    let outer_main = om.exact().unwrap_or_else(|| {
        // A row's width is its own: within its min and max.
        let o = inner_main + 2.0 * p;
        if x {
            let o = d.maxw.map_or(o, |m| o.min(m));
            d.minw.map_or(o, |m| o.max(m)).max(2.0 * p)
        } else {
            o
        }
    });
    let outer_cross = oc.exact().unwrap_or(inner_cross + 2.0 * p);
    if let Some(place) = place {
        let flip = d.reverse ^ (x && d.rtl);
        // Spare room along the line, by the container's justification.
        let used: f32 = size.iter().sum::<f32>() + gaps + margins;
        let spare = (outer_main - 2.0 * p - used).max(0.0);
        let k = real as f32;
        let (lead, between) = if spare <= 0.0 || real == 0 {
            (0.0, 0.0)
        } else {
            match d.justify {
                Justify::Start => (0.0, 0.0),
                Justify::End => (spare, 0.0),
                Justify::Center => (spare / 2.0, 0.0),
                Justify::Between if real > 1 => (0.0, spare / (k - 1.0)),
                Justify::Between => (0.0, 0.0),
                Justify::Around => (spare / k / 2.0, spare / k),
                Justify::Evenly => (spare / (k + 1.0), spare / (k + 1.0)),
            }
        };
        let mut o = lead;
        let mut first = true;
        let mut placed: Vec<Option<Placed<'a>>> = vec![None; n];
        for (i, c) in d.children.iter().enumerate() {
            if !in_line(c) {
                continue;
            }
            if c.item.slot != Slot::Spacer {
                if !first {
                    o += d.gap + between;
                }
                first = false;
            }
            let m = c.margin;
            let at = o + m;
            o = at + size[i] + m;
            let pos_main = if flip { outer_main - p - at - size[i] } else { p + at };
            let (cl, cs) = if c.item.slot == Slot::Spacer {
                (Lim::Exact(0.0), 0.0)
            } else if stretch(c) {
                let room = (inner_cross - 2.0 * m).max(0.0);
                // Across a column, its own min and max width bound it.
                let own = if x {
                    room
                } else {
                    let v = c.maxw.map_or(room, |mx| room.min(mx));
                    c.minw.map_or(v, |mn| v.max(mn))
                };
                (Lim::Exact(room), own.max(2.0 * c.padding))
            } else {
                (cross_of(c), crosses[i])
            };
            let mut a = c.item.align.unwrap_or(d.align);
            if !x && d.rtl {
                a = match a {
                    Align::Start | Align::Stretch => Align::End,
                    Align::End => Align::Start,
                    Align::Center => Align::Center,
                };
            }
            let free = inner_cross - cs - 2.0 * m;
            let pos_cross = p
                + m
                + match a {
                    Align::Start | Align::Stretch => 0.0,
                    Align::Center => free / 2.0,
                    Align::End => free,
                };
            let (pos, lw, lh) = if x {
                ((pos_main, pos_cross), main_limit(i), cl)
            } else {
                ((pos_cross, pos_main), cl, main_limit(i))
            };
            placed[i] = Some((c, pos, lw, lh));
        }
        let (ow, oh) = if x {
            (outer_main, outer_cross)
        } else {
            (outer_cross, outer_main)
        };
        for (i, c) in d.children.iter().enumerate() {
            if c.hidden {
                placed[i] = Some((c, (0.0, 0.0), Lim::Exact(0.0), Lim::Exact(0.0)));
            } else if let Slot::Overlay(anchor) = c.item.slot {
                let (pos, lw, lh) = model_overlay(c, anchor, ow, oh);
                placed[i] = Some((c, pos, lw, lh));
            }
        }
        place.extend(placed.into_iter().flatten());
    }
    if x {
        (outer_main, outer_cross)
    } else {
        (outer_cross, outer_main)
    }
}

fn model_stack<'a>(d: &'a Desc, w: Lim, h: Lim, place: Option<&mut Vec<Placed<'a>>>) -> (f32, f32) {
    let p = d.padding;
    let iw = w.inside(2.0 * p);
    let ih = if let Lim::Exact(v) = h {
        Lim::Exact((v - 2.0 * p).max(0.0))
    } else {
        Lim::Unb
    };
    let cw = match iw {
        Lim::Exact(v) | Lim::AtMost(v) => Lim::AtMost(v),
        Lim::Unb => Lim::Unb,
    };
    let sizes: Vec<(f32, f32)> = d
        .children
        .iter()
        .map(|c| {
            if c.item.slot == Slot::Matching {
                (0.0, 0.0)
            } else {
                model(c, cw, Lim::Unb, (0.0, 0.0), None)
            }
        })
        .collect();
    let widest = sizes.iter().map(|s| s.0).fold(0.0_f32, f32::max);
    let tallest = sizes.iter().map(|s| s.1).fold(0.0_f32, f32::max);
    let inner_w = match iw {
        Lim::Exact(v) => v,
        Lim::AtMost(v) => widest.min(v),
        Lim::Unb => widest,
    };
    // Its width is its own (within its min and max) before it places.
    let inner_w = if iw.exact().is_some() {
        inner_w
    } else {
        let o = d.maxw.map_or(inner_w + 2.0 * p, |m| (inner_w + 2.0 * p).min(m));
        d.minw.map_or(o, |m| o.max(m)).max(2.0 * p) - 2.0 * p
    };
    let inner_h = ih.exact().unwrap_or(tallest);
    if let Some(place) = place {
        for (c, s) in d.children.iter().zip(&sizes) {
            if c.item.slot == Slot::Matching {
                place.push((c, (p, p), Lim::Exact(inner_w), Lim::Exact(inner_h)));
                continue;
            }
            let Slot::Child(at) = c.item.slot else { continue };
            let px = if d.rtl {
                match at.x {
                    Align::Start | Align::Stretch => Align::End,
                    Align::End => Align::Start,
                    Align::Center => Align::Center,
                }
            } else {
                at.x
            };
            let off = |a: Align, free: f32| match a {
                Align::Start | Align::Stretch => 0.0,
                Align::Center => free / 2.0,
                Align::End => free,
            };
            place.push((
                c,
                (p + off(px, inner_w - s.0), p + off(at.y, inner_h - s.1)),
                cw,
                Lim::Unb,
            ));
        }
    }
    (
        w.exact().unwrap_or(inner_w + 2.0 * p),
        h.exact().unwrap_or(inner_h + 2.0 * p),
    )
}

fn clamp(v: f32, item: &Item) -> f32 {
    let v = item.max.map_or(v, |m| v.min(m.get()));
    item.min.map_or(v, |m| v.max(m.get()))
}

/// The ADR's weight rule, kept here apart from the engine's: NaN and a
/// negative weight are 0, a larger one than a million is a million.
fn weight(item: &Item) -> f64 {
    match item.slot {
        Slot::Fit(w) | Slot::Fill(w) if w > 0.0 => f64::from(w.min(1.0e6)),
        _ => 0.0,
    }
}

/// "How fits shrink", as the ADR's pseudocode reads.
fn model_shrink(
    d: &Desc,
    size: &mut [Option<f32>],
    content: &[f32],
    mut deficit: f32,
    pick: impl Fn(Slot) -> bool,
    floor: impl Fn(&Desc) -> f32,
) {
    let mut unfrozen: Vec<usize> = (0..d.children.len())
        .filter(|&i| pick(d.children[i].item.slot) && in_line(&d.children[i]) && size[i].is_some())
        .collect();
    while deficit > 0.0 && !unfrozen.is_empty() {
        let total: f64 = unfrozen
            .iter()
            .map(|&i| weight(&d.children[i].item) * f64::from(content[i]))
            .sum();
        if total == 0.0 {
            return;
        }
        let target = |i: usize| {
            (f64::from(content[i]) - f64::from(deficit) * weight(&d.children[i].item) * f64::from(content[i]) / total)
                as f32
        };
        let below: Vec<usize> = unfrozen
            .iter()
            .copied()
            .filter(|&i| target(i) < floor(&d.children[i]))
            .collect();
        if below.is_empty() {
            for &i in &unfrozen {
                size[i] = Some(target(i));
            }
            return;
        }
        for &i in &below {
            let f = floor(&d.children[i]);
            size[i] = Some(f);
            deficit -= content[i] - f;
        }
        unfrozen.retain(|i| !below.contains(i));
    }
}

/// "How fills grow", as the ADR's pseudocode reads.
fn model_grow(d: &Desc, size: &mut [Option<f32>], mut left: f32, fit: impl Fn(&Desc, f32) -> f32) {
    let mut unfrozen: Vec<usize> = (0..d.children.len()).filter(|&i| size[i].is_none()).collect();
    while !unfrozen.is_empty() {
        let total: f64 = unfrozen.iter().map(|&i| weight(&d.children[i].item)).sum();
        let share = |i: usize| {
            if total > 0.0 {
                (f64::from(left) * weight(&d.children[i].item) / total) as f32
            } else {
                0.0
            }
        };
        let sized = |i: usize| {
            let c = &d.children[i];
            let s = share(i);
            fit(c, s)
        };
        let excess: f32 = unfrozen.iter().map(|&i| sized(i) - share(i)).sum();
        let clamped: Vec<usize> = unfrozen
            .iter()
            .copied()
            .filter(|&i| {
                let (s, z) = (share(i), sized(i));
                if excess > 0.0 {
                    z > s
                } else if excess < 0.0 {
                    z < s
                } else {
                    z != s
                }
            })
            .collect();
        if clamped.is_empty() {
            for &i in &unfrozen {
                size[i] = Some(sized(i));
            }
            return;
        }
        let mut took = 0.0;
        for &i in &clamped {
            size[i] = Some(sized(i));
            took += sized(i);
        }
        left = (left - took).max(0.0);
        unfrozen.retain(|i| !clamped.contains(i));
    }
}

fn model_boxes(d: &Desc, space: Size<AvailableSpace>) -> Vec<[f32; 4]> {
    let lim = |s: AvailableSpace| match s {
        AvailableSpace::Definite(v) => Lim::AtMost(v),
        _ => Lim::Unb,
    };
    let mut out = Vec::new();
    model(d, lim(space.width), lim(space.height), (0.0, 0.0), Some(&mut out));
    out
}

/// Absolute boxes of the engine's tree, in document order.
fn engine_boxes(n: &N) -> Vec<[f32; 4]> {
    fn go(n: &N, at: (f32, f32), out: &mut Vec<[f32; 4]>) {
        let l = n.layout();
        let (x, y) = (at.0 + l.location.x, at.1 + l.location.y);
        out.push([x, y, l.size.width, l.size.height]);
        for c in &n.children {
            go(c, (x, y), out);
        }
    }
    let mut out = Vec::new();
    let l = n.layout();
    out.push([0.0, 0.0, l.size.width, l.size.height]);
    for c in &n.children {
        go(c, (0.0, 0.0), &mut out);
    }
    out
}

/// CSS Overflow 3, using only the fixture's intrinsic content and cold boxes.
fn model_overflow(n: &N, d: &Desc) -> Result<Rect<f32>, String> {
    use taffy::Overflow::{Clip, Visible};
    let mut rect = Rect::ZERO;
    if d.hidden {
        return Ok(rect);
    }
    let layout = n.layout();
    if n.children.is_empty() {
        if let Some(s) = d.text.as_deref() {
            let width = AvailableSpace::Definite(layout.size.width);
            let size = if d.tall {
                tall_size(
                    s,
                    Size::NONE,
                    Size {
                        width,
                        height: AvailableSpace::Definite(layout.size.height),
                    },
                )
            } else {
                text_size(s, width)
            };
            rect.right = size.width;
            rect.bottom = size.height;
        }
        // The generator's leaves have no padding, borders or scrollbar gutters.
        rect.right = rect.right.max(layout.size.width);
        rect.bottom = rect.bottom.max(layout.size.height);
    } else {
        let reverse_x = !d.css && d.reverse && d.kind == Some(Kind::Row);
        let reverse_y = !d.css && d.reverse && d.kind == Some(Kind::Column);
        for (child, desc) in n.children.iter().zip(&d.children) {
            if desc.hidden {
                continue;
            }
            let mut inner = model_overflow(child, desc)?;
            let l = child.layout();
            // Chrome's scroll_descendant_rtl: the left edge is the end in
            // RTL. A child whose writing direction differs reaches toward
            // the other end, even when its own box fits.
            let x = if d.rtl {
                layout.size.width - (l.location.x + l.size.width)
            } else {
                l.location.x
            };
            if d.rtl != desc.rtl {
                (inner.left, inner.right) = (l.size.width - inner.right, l.size.width - inner.left);
            }
            let scroll = !matches!(d.overflow.x, Visible | Clip) || !matches!(d.overflow.y, Visible | Clip);
            if scroll && !matches!(desc.item.slot, Slot::Overlay(_)) {
                // CSS Overflow 3 §2.2: only the in-flow margin bounds get
                // end padding. The generated boxes have uniform margins.
                rect = rect.union(Rect {
                    left: if reverse_x {
                        x - desc.margin.max(-l.size.width) - d.padding
                    } else {
                        x - desc.margin.max(0.)
                    },
                    right: if reverse_x {
                        x + l.size.width + desc.margin.max(0.)
                    } else {
                        x + (l.size.width + desc.margin).max(0.) + d.padding
                    },
                    top: if reverse_y {
                        l.location.y - desc.margin.max(-l.size.height) - d.padding
                    } else {
                        l.location.y - desc.margin.max(0.)
                    },
                    bottom: if reverse_y {
                        l.location.y + l.size.height + desc.margin.max(0.)
                    } else {
                        l.location.y + (l.size.height + desc.margin).max(0.) + d.padding
                    },
                });
            }
            let passes = matches!(desc.overflow.x, Visible | Clip) && matches!(desc.overflow.y, Visible | Clip);
            let pass_x = passes && desc.overflow.x == Visible;
            let pass_y = passes && desc.overflow.y == Visible;
            let width = if pass_x {
                l.size.width.max(inner.right)
            } else {
                l.size.width
            };
            let height = if pass_y {
                l.size.height.max(inner.bottom)
            } else {
                l.size.height
            };
            if width <= 0.0 || height <= 0.0 {
                continue;
            }
            let right = x + width;
            let bottom = l.location.y + height;
            let unreachable_x = if reverse_x {
                x + if pass_x { inner.left.min(0.) } else { 0. } >= layout.size.width
            } else {
                right <= 0.
            };
            let unreachable_y = if reverse_y {
                l.location.y + if pass_y { inner.top.min(0.) } else { 0. } >= layout.size.height
            } else {
                bottom <= 0.
            };
            if scroll && (unreachable_x || unreachable_y) {
                continue;
            }
            rect.left = rect.left.min(x + if pass_x { inner.left.min(0.0) } else { 0.0 });
            rect.top = rect
                .top
                .min(l.location.y + if pass_y { inner.top.min(0.0) } else { 0.0 });
            rect.right = rect.right.max(right);
            rect.bottom = rect.bottom.max(bottom);
        }
    }
    if rect != layout.scrollable_overflow_rect {
        return Err(format!(
            "overflow model {rect:?}, cold {:?}, box {:?}, desc {d:?}",
            layout.scrollable_overflow_rect, layout.size
        ));
    }
    Ok(rect)
}

fn differ(a: &[[f32; 4]], b: &[[f32; 4]]) -> Option<usize> {
    if a.len() != b.len() {
        return Some(usize::MAX);
    }
    a.iter()
        .zip(b)
        .position(|(x, y)| x.iter().zip(y).any(|(u, v)| (u - v).abs() > 0.01))
}

/// Each slot's main size within its [min, max] (spacers and stacks aside).
fn slot_faults(n: &N, d: &Desc, out: &mut Vec<String>) {
    if d.hidden {
        return;
    }
    if let Some(t) = n.typed
        && t.kind != Kind::Stack
    {
        for (c, cd) in n.children.iter().zip(&d.children) {
            let s = if t.kind == Kind::Row {
                c.layout().size.width
            } else {
                c.layout().size.height
            };
            let i = c.item;
            // A box with an aspect ratio sizes the slot's axis from its
            // other one (CSS Sizing 4: its ratio, and its min and max
            // transferred through it), so the slot's bounds are not its
            // own; the cold rebuild referees it.
            if matches!(i.slot, Slot::Spacer | Slot::Overlay(_)) || cd.hidden || cd.ratio.is_some() {
                continue;
            }
            // The minimum wins over the maximum, as in CSS, and a box's
            // padding over both. In a row, the child's own min and max
            // width then bound what the slot gave (it resolves its own
            // size), its min winning.
            let pb = 2.0 * cd.padding;
            let own = |v: f32| {
                if t.kind == Kind::Row {
                    let v = cd.maxw.map_or(v, |m| v.min(m));
                    cd.minw.map_or(v, |m| v.max(m))
                } else {
                    // Its own max height (D091's typed `max-height`).
                    cd.maxh.map_or(v, |m| v.min(m))
                }
            };
            let slot_lo = i.min.map_or(0.0, Px::get);
            let slot_hi = i.max.map_or(f32::INFINITY, Px::get).max(slot_lo);
            let lo = own(slot_lo).max(pb);
            let hi = own(slot_hi).max(lo);
            if s < lo - 0.01 || s > hi + 0.01 {
                out.push(format!(
                    "{i:?} sized {s} in a {:?} (bounds {lo}..{hi}): child {:?} css {} {:?} size {:?} min/max width {:?}/{:?} \
                     max height {:?} ratio {:?} tall {} text {:?} padding {}, {} children",
                    t.kind,
                    cd.kind,
                    cd.css,
                    cd.css_kind,
                    cd.size,
                    cd.minw,
                    cd.maxw,
                    cd.maxh,
                    cd.ratio,
                    cd.tall,
                    cd.text,
                    cd.padding,
                    cd.children.len()
                ));
            }
        }
    }
    for (c, cd) in n.children.iter().zip(&d.children) {
        slot_faults(c, cd, out);
    }
}

fn paths(d: &Desc, at: &mut Vec<usize>, leaves: &mut Vec<Vec<usize>>, boxes: &mut Vec<Vec<usize>>) {
    if d.kind.is_some() {
        boxes.push(at.clone());
    } else if !at.is_empty() {
        leaves.push(at.clone());
    }
    for (i, c) in d.children.iter().enumerate() {
        at.push(i);
        paths(c, at, leaves, boxes);
        at.pop();
    }
}

fn desc_at<'a>(d: &'a mut Desc, path: &[usize]) -> &'a mut Desc {
    match path.split_first() {
        None => d,
        Some((&i, rest)) => desc_at(&mut d.children[i], rest),
    }
}

/// Apply the description at `path` to `ours`, settling up the path as the
/// tree's owner does.
fn change(n: &mut N, path: &[usize], d: &Desc, style: bool) -> Change {
    match path.split_first() {
        None => {
            n.style = style_of(d);
            n.leaf = leaf_of(d);
            n.item = d.item;
            n.typed = d.kind.filter(|_| !d.css).map(|k| Typed {
                kind: k,
                reverse: d.reverse,
            });
            n.settle(style, !style, Change::None)
        }
        Some((&i, rest)) => {
            let reach = change(&mut n.children[i], rest, &d.children[i], style);
            n.settle(false, false, reach)
        }
    }
}

/// Seed `seed`'s tree and space.
fn seeded(seed: u64) -> (Desc, Size<AvailableSpace>) {
    let (_, desc, space) = seeded_with(seed, true);
    (desc, space)
}

/// D091's kinds (rule 6) over a tree that has a CSS container (the model
/// covers none of them), drawn from a generator of their own so the
/// seeds' trees are otherwise the ones earlier rounds pinned: ratio leaves
/// and texts whose width reads their height, CSS containers of every
/// kind, some with a ratio, and typed max heights.
fn exotic(e: &mut Rng, d: &mut Desc) {
    if d.children.is_empty() {
        match e.below(8) {
            0 if d.text.is_some() => d.tall = true,
            1 => {
                d.ratio = Some(e.pick(&[0.5, 1.0, 2.0]));
                // A box: at times its width set, its height its ratio's
                // (issue 91: its width reads no height in its inherent
                // size, and does in its content size).
                d.auto_height = d.size.is_some() && e.below(2) == 0;
            }
            _ => {}
        }
    } else if d.css {
        if e.below(2) == 0 {
            d.css_kind = e.pick(&CSS_KINDS);
        }
        if e.below(5) == 0 {
            d.ratio = Some(e.pick(&[0.5, 2.0]));
        }
    } else if e.below(4) == 0 {
        d.maxh = Some(e.pick(&[15.0, 40.0, 120.0]));
    }
    for c in &mut d.children {
        exotic(e, c);
    }
}

/// A CSS container of at least 16 typed children, more than
/// [`BATCH_NODES`] nodes in all: a CSS parent's batch reaches typed
/// subtrees (D091, rule 6).
fn css_wide(e: &mut Rng) -> Desc {
    let mut d = Desc {
        kind: Some(Kind::Column),
        css: true,
        css_kind: e.pick(&CSS_KINDS),
        ..leaf(e, Item::default())
    };
    d.text = None;
    d.size = None;
    d.minw = None;
    d.maxw = None;
    while d.children.len() < 16 || nodes(&d) <= 140 {
        let depth = 1 + e.below(2);
        let mut c = container(e, depth, Item::default());
        c.css = false;
        d.children.push(c);
    }
    d
}

/// Block boxes in a tree that has a CSS container (issue 95), from a
/// generator of their own: some CSS containers become blocks, flow roots
/// or grids the engine's own grid takes (issue 99: its batches); some
/// children of a row, a column or a CSS container are wrapped in a block
/// or flow root with a margin (its size answers carry it, which the cache
/// dropped until issue 95); and some empty blocks are put in (one
/// collapses through at a zero height).
fn blocks(b: &mut Rng, d: &mut Desc) {
    for c in &mut d.children {
        blocks(b, c);
    }
    if d.children.is_empty() {
        return;
    }
    if d.css {
        match b.below(8) {
            0 => d.css_kind = Css::Block,
            1 => d.css_kind = Css::FlowRoot,
            2 | 3 => d.css_kind = Css::FixedGrid,
            _ => {}
        }
    }
    if d.kind == Some(Kind::Stack) && !d.css {
        return;
    }
    for c in &mut d.children {
        if c.item.slot == Slot::Spacer || matches!(c.item.slot, Slot::Overlay(_)) || b.below(5) != 0 {
            continue;
        }
        let mut inner = std::mem::replace(c, leaf(b, Item::default()));
        let item = std::mem::take(&mut inner.item);
        let hidden = std::mem::take(&mut inner.hidden);
        let margin = std::mem::take(&mut inner.margin);
        *c = Desc {
            kind: Some(Kind::Column),
            css: true,
            css_kind: b.pick(&[Css::Block, Css::Block, Css::FlowRoot]),
            item,
            hidden,
            margin: margin.max(b.pick(&[1.0, 3.0])),
            children: vec![inner],
            ..leaf(b, Item::default())
        };
        c.text = None;
        c.size = None;
        c.minw = None;
        c.maxw = None;
    }
    if b.below(4) == 0 {
        let at = b.below(d.children.len() + 1);
        let mut empty = leaf(b, Item::of(Slot::Hug));
        empty.text = None;
        empty.size = None;
        empty.minw = None;
        empty.maxw = None;
        empty.css = true;
        empty.css_kind = Css::Block;
        d.children.insert(at, empty);
    }
}

/// Wraps whose ratio sizes their height (issue 98), from a generator of
/// their own: some CSS containers become a row-wrap or a column-wrap whose
/// style sets a width of 40, 60 or 120 and leaves the height to a ratio of
/// 2 or 4, so a child taller than that height (a line of text is 20)
/// makes the wrap grow and its lines break elsewhere.
fn ratio_wraps(q: &mut Rng, d: &mut Desc) {
    for c in &mut d.children {
        ratio_wraps(q, c);
    }
    if !d.css || d.children.is_empty() || q.below(2) != 0 {
        return;
    }
    d.css_kind = q.pick(&[Css::RowWrap, Css::ColumnWrap, Css::FlexRow]);
    d.ratio = Some(q.pick(&[2.0, 4.0]));
    d.size = Some((q.pick(&[40.0, 60.0, 120.0]), 0.0));
    d.auto_height = true;
    // Keep the original ratio seeds stable. The separate baseline
    // range also puts multiple baseline-aligned children on one line.
    // One child at least is `50%` tall, beside a box 40 or 80 tall that
    // outgrows most of the ratio's heights (10 to 60).
    if d.css_kind == Css::FlexRow && q.below(2) == 0 {
        d.baseline = true;
        let first = q.below(d.children.len());
        for (i, c) in d.children.iter_mut().enumerate() {
            if i == first || q.below(2) == 0 {
                c.percent_height = Some(0.5);
            }
        }
        let mut tall = leaf(q, Item::default());
        tall.text = None;
        tall.size = Some((10.0, q.pick(&[40.0, 80.0])));
        tall.minw = None;
        tall.maxw = None;
        let at = q.below(d.children.len() + 1);
        d.children.insert(at, tall);
        // A block gives the row the height it measured.
        let mut row = d.clone();
        row.item = Item::default();
        d.css_kind = Css::Block;
        d.ratio = None;
        d.size = None;
        d.auto_height = false;
        d.baseline = false;
        d.minw = None;
        d.maxw = None;
        d.maxh = None;
        d.margin = 0.0;
        d.children = vec![row];
    }
}

/// The nodes `d` builds.
fn nodes(d: &Desc) -> usize {
    1 + d.children.iter().map(nodes).sum::<usize>()
}

/// The layout engine's batch threshold (`BATCH_NODES`, engine/mod.rs).
const BATCH_NODES: usize = 128;

/// Seed `seed`'s tree and space, and the generator as it is left for the
/// edits; `extended`: with D091's kinds ([`exotic`], [`css_wide`]).
fn seeded_with(seed: u64, extended: bool) -> (Rng, Desc, Size<AvailableSpace>) {
    let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    if seed >= FIELD_EDITS {
        let desc = field_rows(&mut r);
        let space = space(&mut r);
        return (r, desc, space);
    }
    if seed >= RATIO_EDITS {
        let mut make = |size| Desc {
            size: Some(size),
            text: None,
            minw: None,
            maxw: None,
            ..leaf(&mut r, Item::of(Slot::Hug))
        };
        let mut first = make((20., 10.));
        first.percent_height = Some(0.5);
        let second = make((60., 60.));
        let mut item = make((60., 0.));
        item.auto_height = true;
        item.ratio = Some(2.);
        item.kind = Some(Kind::Column);
        item.css = true;
        item.css_kind = Css::Block;
        item.children = vec![first, second];
        let mut parent = make((400., 100.));
        parent.kind = Some(Kind::Row);
        parent.css = true;
        parent.css_kind = Css::Block;
        parent.children = vec![item];
        let space = Size {
            width: AvailableSpace::Definite(800.),
            height: AvailableSpace::Definite(600.),
        };
        return (r, parent, space);
    }
    if seed >= SCROLL_SEEDS {
        let label = Desc {
            text: Some("w".repeat(45 + r.below(24))),
            size: None,
            minw: None,
            maxw: None,
            ..leaf(&mut r, Item::of(Slot::Hug))
        };
        let row = Desc {
            kind: Some(Kind::Row),
            text: None,
            size: None,
            minw: None,
            maxw: None,
            rtl: r.below(2) == 0,
            children: vec![label],
            ..leaf(&mut r, Item::of(Slot::Fixed(Px::new(100.))))
        };
        let scroller = Desc {
            kind: Some(Kind::Row),
            text: None,
            size: Some((200., 100.)),
            minw: None,
            maxw: None,
            rtl: r.below(2) == 0,
            padding: r.pick(&[3., 8., 10.]),
            children: vec![row],
            overflow: Point {
                x: taffy::Overflow::Scroll,
                y: taffy::Overflow::Hidden,
            },
            ..leaf(&mut r, Item::default())
        };
        let space = space(&mut r);
        return (r, scroller, space);
    }
    let item = Item::default();
    // One seed in five a tree above the parallel batch size (128 nodes) of
    // non-leaf fits, fills and hugs (round 1, A): the parallel schedule
    // batches its typed parents' questions.
    let mut desc = if seed.is_multiple_of(5) {
        wide(&mut r)
    } else {
        container(&mut r, 2, item)
    };
    // CSS containers in one seed in three: the model checks the others.
    if seed % 3 != 1 {
        fn typed_only(d: &mut Desc) {
            d.css = false;
            d.children.iter_mut().for_each(typed_only);
        }
        typed_only(&mut desc);
    } else if r.below(3) == 0 {
        // The whole tree under CSS inside CSS (`grid > flex row > flex
        // column > typed`): the region's root meets a CSS container that
        // sizes itself by its content.
        desc = css_chain(&mut r, Item::default(), desc);
    }
    let space = space(&mut r);
    if extended {
        let mut e = Rng(seed.wrapping_mul(0xD1B5_4A32_D192_ED03) | 1);
        // One seed in seven a CSS parent of many typed children above the
        // batch threshold, under the whole tree's root or beside it.
        if seed % 7 == 3 {
            let mut wide = css_wide(&mut e);
            if e.below(2) == 0 {
                desc.item = Item::default();
                wide.children.push(desc);
            }
            desc = wide;
        }
        // A ratio seed's tree is under CSS (issue 98's wraps need some).
        let mut q = Rng(seed.wrapping_mul(0x9FB2_1C65_1E98_DF25) | 1);
        if seed >= RATIO_SEEDS && !has_css(&desc) {
            desc = css_chain(&mut q, Item::default(), desc);
        }
        if has_css(&desc) {
            exotic(&mut e, &mut desc);
            // Block boxes and the engine's grid in the seeds of their own
            // range, so a seed below it keeps the tree earlier rounds
            // pinned (review L2-COUNTS-B r1, B3).
            if (BLOCK_SEEDS..RATIO_SEEDS).contains(&seed) {
                let mut b = Rng(seed.wrapping_mul(0xA24B_AED4_963E_E407) | 1);
                blocks(&mut b, &mut desc);
            }
            if (RATIO_SEEDS..BASELINE_SEEDS).contains(&seed) {
                ratio_wraps(&mut q, &mut desc);
            }
            if seed >= BASELINE_SEEDS {
                baseline_rows(&mut q, &mut desc);
            }
        }
    }
    (r, desc, space)
}

/// The first seed of [`blocks`]' range: far above any count of seeds a
/// run asks for, so the seeds below it keep their trees.
const BLOCK_SEEDS: u64 = 1_000_000;

/// Context, ratio and limit edits for D433, separate from the original seeds.
const RATIO_EDITS: u64 = 5_000_000;

/// One-line fields and what their percentage width compresses (D573), of
/// their own as [`RATIO_EDITS`]' trees are.
const FIELD_EDITS: u64 = 6_000_000;

/// Words, a field and words in a box beside a fixed one, in a box: what an
/// app's settings row is. [`run_traced`] edits the field and both boxes.
fn field_rows(r: &mut Rng) -> Desc {
    let mut make = |text: Option<&str>, size: Option<(f32, f32)>| Desc {
        text: text.map(str::to_owned),
        size,
        minw: None,
        maxw: None,
        ..leaf(r, Item::of(Slot::Hug))
    };
    let mut field = make(Some("field"), None);
    field.field = true;
    field.percent_width = Some(1.0);
    let words = [make(Some("ask me"), None), make(Some("gb"), None)];
    let (fixed, bare) = (make(None, Some((60.0, 10.0))), make(None, None));
    let row = |children| Desc {
        kind: Some(Kind::Row),
        css: true,
        css_kind: Css::FlexRow,
        gap: 8.0,
        children,
        ..bare.clone()
    };
    let [before, after] = words;
    row(vec![row(vec![before, field, after]), fixed])
}

#[test]
fn field_edits_match_a_cold_rebuild() {
    let mut compressed = 0;
    for seed in FIELD_EDITS..FIELD_EDITS + 8 {
        if let Some(fault) = four_schedules(seed, 64, Judge::All) {
            panic!("{fault}");
        }
        let (desc, space) = seeded(seed);
        let mut n = build(&desc);
        n.recount();
        n.compute_root(space, &mut Count::default(), SEQUENTIAL);
        compressed += usize::from(n.children[0].children[1].layout().size.width < 140.0);
    }
    assert!(compressed > 0, "a field gets narrower than its own 140 px");
}

#[test]
fn class58_generator_ratio_edits() {
    for seed in RATIO_EDITS..RATIO_EDITS + 8 {
        if let Some(fault) = four_schedules(seed, 64, Judge::All) {
            panic!("{fault}");
        }
    }
}

/// Keep the original ratio and block trees stable. The baseline range
/// adds wraps and rows stretched past their measured height (issue 1031).
const RATIO_SEEDS: u64 = 2_000_000;

/// The seeds a generator test runs for a count of `n`: the first `n`,
/// whose trees earlier rounds pinned, `n / 2` with block boxes
/// ([`BLOCK_SEEDS`]: about as many such trees as one in two of the first
/// `n` held), and `n / 4` with wraps a ratio sizes ([`RATIO_SEEDS`]).
fn generator_seeds(n: u64) -> impl Iterator<Item = u64> + Clone {
    (0..n)
        .chain(BLOCK_SEEDS..BLOCK_SEEDS.saturating_add(n / 2))
        .chain(RATIO_SEEDS..RATIO_SEEDS.saturating_add(n / 4))
        .chain(BASELINE_SEEDS..BASELINE_SEEDS.saturating_add(n / 4))
        .chain(SCROLL_SEEDS..SCROLL_SEEDS.saturating_add(n / 8))
        .chain(RATIO_EDITS..RATIO_EDITS.saturating_add(n / 8))
        .chain(FIELD_EDITS..FIELD_EDITS.saturating_add(n / 8))
}

/// The first seed of [`baseline_rows`]' range (issue 1031), above the
/// ratio seeds' range, so the seeds below it keep their trees.
const BASELINE_SEEDS: u64 = 3_000_000;
const SCROLL_SEEDS: u64 = 4_000_000;

/// The shapes from issues 1031 and 1084 have a generator of their
/// own: some CSS containers become rows that align their items on their
/// baselines, with some `50%` tall children beside a box 40 or 80 tall.
/// Either a wrap 60 or 120 wide (at times sized by a ratio of 2) whose
/// items 10 to 20 wide put two baseline items or more on a line, whose
/// line heights need their baselines (Codex's repro); or a row of one line
/// with no ratio and no block around it, which a parent that stretches or
/// fills it lays out at a height other than the one it measured (the
/// no-ratio repro). Every node may be laid out once per pass ([`check_passes`]).
fn baseline_rows(q: &mut Rng, d: &mut Desc) {
    for c in &mut d.children {
        baseline_rows(q, c);
    }
    if !d.css || d.children.is_empty() || q.below(2) != 0 {
        return;
    }
    d.baseline = true;
    let first = q.below(d.children.len());
    for (i, c) in d.children.iter_mut().enumerate() {
        if i == first || q.below(2) == 0 {
            c.percent_height = Some(0.5);
        }
    }
    let mut tall = leaf(q, Item::default());
    tall.text = None;
    tall.size = Some((10.0, q.pick(&[40.0, 80.0])));
    tall.minw = None;
    tall.maxw = None;
    let at = q.below(d.children.len() + 1);
    d.children.insert(at, tall);
    if q.below(2) == 0 {
        d.css_kind = Css::RowWrap;
        d.size = Some((q.pick(&[60.0, 120.0]), 0.0));
        d.auto_height = true;
        d.ratio = (q.below(2) == 0).then_some(2.0);
        // Items narrow enough that a line holds two or more.
        for c in &mut d.children {
            c.size = c.size.map(|(_, h)| (q.pick(&[10.0, 20.0]), h));
            c.maxw = Some(20.0);
            c.minw = None;
        }
    } else {
        d.css_kind = Css::FlexRow;
        d.ratio = None;
        d.size = None;
        d.auto_height = false;
    }
}

/// The kinds [`kinds`] counts.
const KINDS: usize = 19;

/// How many times each of D091's kinds occurs in `d` (rule 6): ratio
/// leaves, CSS ratios, row-wraps, column-wraps, `fr` grids, `auto 1fr`
/// grids, typed max widths, typed max heights, texts whose width reads
/// their height, CSS parents of 16 typed children above the batch
/// threshold, and (issue 91) ratio leaves whose style sets their width as
/// a length and leaves their height to the ratio; and ([`blocks`], issues
/// 95 and 99) blocks or flow roots with a margin holding a child, empty
/// blocks, such a block among the children of a parent above the batch
/// threshold, and grids of the engine's own above it; and
/// ([`ratio_wraps`], issue 98) a wrap whose ratio sizes its height from the
/// width its style sets, and a single-line row so sized aligning on
/// baselines with a `50%` tall child; and ([`baseline_rows`]) a
/// baseline wrap with two items or more and a `50%` one, and a one-line
/// baseline row with no ratio and a `50%` child.
fn kinds(d: &Desc, out: &mut [usize; KINDS]) {
    let typed = !d.css && !d.children.is_empty();
    let block = |c: &Desc| c.css && matches!(c.css_kind, Css::Block | Css::FlowRoot);
    let wide = d.children.len() >= 2 && nodes(d) > BATCH_NODES;
    let hits = [
        d.children.is_empty() && d.ratio.is_some(),
        d.css && d.ratio.is_some(),
        d.css && d.css_kind == Css::RowWrap,
        d.css && d.css_kind == Css::ColumnWrap,
        d.css && d.css_kind == Css::FrGrid,
        d.css && d.css_kind == Css::AutoFrGrid,
        typed && d.maxw.is_some(),
        typed && d.maxh.is_some(),
        d.tall,
        d.css && d.children.iter().filter(|c| !c.css && !c.children.is_empty()).count() >= 16 && nodes(d) > BATCH_NODES,
        d.children.is_empty() && d.ratio.is_some() && d.auto_height,
        block(d) && d.margin > 0.0 && !d.children.is_empty(),
        block(d) && d.children.is_empty(),
        wide && d
            .children
            .iter()
            .any(|c| block(c) && c.margin > 0.0 && !c.children.is_empty()),
        wide && d.css && d.css_kind == Css::FixedGrid,
        d.css
            && matches!(d.css_kind, Css::RowWrap | Css::ColumnWrap)
            && d.ratio.is_some()
            && d.auto_height
            && !d.children.is_empty(),
        d.css && d.baseline && d.ratio.is_some() && d.children.iter().any(|c| c.percent_height.is_some()),
        // D402 ([`baseline_rows`]): a baseline wrap whose narrow items put
        // two on a line, one `50%` tall; and a one-line baseline row with no
        // ratio and no block around it, one `50%` tall.
        d.css
            && d.baseline
            && d.css_kind == Css::RowWrap
            && d.children.iter().filter(|c| !c.hidden).count() >= 2
            && d.children.iter().any(|c| c.percent_height.is_some()),
        d.css
            && d.baseline
            && d.css_kind == Css::FlexRow
            && d.ratio.is_none()
            && d.children.iter().any(|c| c.percent_height.is_some()),
    ];
    for (n, hit) in out.iter_mut().zip(hits) {
        *n += usize::from(hit);
    }
    for c in &d.children {
        kinds(c, out);
    }
}

/// Whether [`check_passes`] can see anything: `Passes` is counted in debug
/// builds only (release keeps zeros), so in release the pass bound and the
/// one-layout gate are skipped, and say so (review r1, N2).
const LAYOUTS_COUNTED: bool = cfg!(debug_assertions);

/// Recognize a second layout in either the pass or generator diagnostic.
fn laid_past(fault: &str) -> bool {
    fault.contains("layouts (1 allowed)")
}

/// This thread's [`Precision`] put back when dropped.
struct PrecisionGuard(Precision);

impl Drop for PrecisionGuard {
    fn drop(&mut self) {
        set_precision(self.0);
    }
}

/// `f` run with this thread's cache [`Precision`] at `p` (a sequential
/// schedule's: everything on this thread).
fn with_precision<R>(p: Precision, f: impl FnOnce() -> R) -> R {
    let _back = PrecisionGuard(set_precision(p));
    f()
}

fn run(seed: u64, schedule: Schedule, steps: usize, broken: bool) -> Option<String> {
    run_with(seed, schedule, steps, broken, true)
}

fn run_with(seed: u64, schedule: Schedule, steps: usize, broken: bool, extended: bool) -> Option<String> {
    run_traced(seed, schedule, steps, broken, extended, Judge::All, &mut Vec::new())
}

/// What one pass of the live tree did: its misses and every node's
/// counters, in preorder.
type Step = (u64, Vec<gui::layout::engine::Passes>);

/// How a generator run judges its steps.
#[derive(Clone, Copy, PartialEq)]
enum Judge {
    /// Not at all: only traced, for G4's own proof.
    Off,
    /// Every check, the whole pass bound.
    All,
}

/// `seed` on `schedule` for `steps` edits, every step judged as `judge`
/// says; `trace` gets each pass of the live tree (the first tree's, then
/// each edit's), which [`four_schedules`] compares across the schedules
/// (G4, D399).
fn run_traced(
    seed: u64,
    schedule: Schedule,
    steps: usize,
    broken: bool,
    extended: bool,
    judge: Judge,
    trace: &mut Vec<Step>,
) -> Option<String> {
    let (mut r, mut desc, mut space) = seeded_with(seed, extended);
    let mut ours = build(&desc);
    ours.recount();
    let report_edges = std::env::var_os("IMA_EDGE").is_some();
    if report_edges {
        ours.trace_questions();
    }
    let check = |ours: &N, desc: &Desc, space: Size<AvailableSpace>, what: &str| -> Option<String> {
        if let Some(fault) = check_passes(ours).first() {
            return Some(format!("seed {seed} {what}: live {fault} ({})", along(desc, fault)));
        }
        let live = engine_boxes(ours);
        let mut cold = build(desc);
        cold.recount();
        // Class 11. The cold rebuild compares all seven fields,
        // independent of the bitmask recorded by the live run.
        with_precision(Precision::Off, || {
            cold.compute_root(space, &mut Count::default(), SEQUENTIAL);
        });
        let (live_overflow, cold_overflow) = (overflow_geometry(ours), overflow_geometry(&cold));
        if live_overflow != cold_overflow {
            let at = live_overflow.iter().zip(&cold_overflow).position(|(a, b)| a != b);
            let rects = at.map(|i| (live_overflow[i], cold_overflow[i]));
            let boxes = differ(&live, &engine_boxes(&cold));
            let all: Vec<usize> = (0..live_overflow.len())
                .filter(|&i| live_overflow[i] != cold_overflow[i])
                .collect();
            return Some(format!(
                "seed {seed} {what}: scrollable overflow differs from cold at node {at:?} (preorder): {rects:?}, \
                 at nodes {all:?}, boxes differ at {boxes:?}\n{desc:?}"
            ));
        }
        if !has_css(desc)
            && let Err(error) = model_overflow(&cold, desc)
        {
            return Some(format!("seed {seed} {what}: {error}"));
        }
        if let Some(i) = differ(&live, &engine_boxes(&cold)) {
            let path = node_paths(ours).get(i).cloned().unwrap_or_default();
            return Some(format!(
                "seed {seed} {what}: box {i} differs from a cold rebuild: node {path:?} live {:?} cold {:?} ({})",
                live.get(i),
                engine_boxes(&cold).get(i),
                along(desc, &format!("{path:?}")),
            ));
        }
        let mut model = model_boxes(desc, space);
        if broken {
            // A deliberately broken variant: the model's first child moved.
            if let Some(b) = model.get_mut(1) {
                b[0] += 1.0;
            }
        }
        // A CSS container is the cold rebuild's and the bound's to check.
        if (!has_css(desc) || broken)
            && let Some(i) = differ(&live, &model)
        {
            return Some(format!(
                "seed {seed} {what}: box {i} engine {:?}, model {:?} in {space:?}\n{desc:?}",
                live.get(i),
                model.get(i)
            ));
        }
        let mut faults = Vec::new();
        slot_faults(ours, desc, &mut faults);
        if !faults.is_empty() {
            return Some(format!("seed {seed} {what}: slots outside their bounds: {faults:?}"));
        }
        // The bound on a cold pass, sequential and in this schedule (a
        // parallel batch is only questions the parent asks). Both traces
        // describe one complete pass of the same tree.
        let mut fresh = build(desc);
        let report_ima = std::env::var_os("IMA_REPORT").is_some();
        if report_ima || report_edges {
            fresh.trace_questions();
        }
        fresh.recount();
        fresh.compute_root(space, &mut Count::default(), schedule);
        if report_edges {
            edge_report(&fresh, desc, seed, what, schedule, "fresh");
            edge_report(ours, desc, seed, what, schedule, "live");
        }
        if report_ima {
            let mut counts = [0; 3];
            ima_report_node(&fresh, desc, &mut counts);
            eprintln!("IMA {seed} {what} {schedule:?} {counts:?}");
            if counts != [0; 3] {
                return Some(format!(
                    "seed {seed} {what} {schedule:?} layouts/repeats/merges {counts:?}"
                ));
            }
        }
        if let Some(i) = differ(&engine_boxes(&fresh), &engine_boxes(&cold)) {
            return Some(format!("seed {seed} {what}: box {i} differs between schedules"));
        }
        for (n, which) in [(&fresh, "cold, this schedule"), (&cold, "cold")] {
            let passes = check_passes(n);
            if !passes.is_empty() {
                let along: Vec<String> = passes.iter().map(|p| along(desc, p)).collect();
                return Some(format!(
                    "seed {seed} {what}: the pass bound ({which}, {schedule:?}) in {space:?}: {passes:?}\n{along:?}\n{desc:?}"
                ));
            }
        }
        None
    };
    let stats = ours.compute_root(space, &mut Count::default(), schedule);
    trace.push((stats.misses, work(&ours)));
    if judge != Judge::Off
        && let Some(d) = check(&ours, &desc, space, "cold")
    {
        return Some(d);
    }
    let (mut leaves, mut boxes) = (Vec::new(), Vec::new());
    paths(&desc, &mut Vec::new(), &mut leaves, &mut boxes);
    let labels: Vec<_> = leaves
        .iter()
        .filter(|p| p.len() >= 2 && desc_at(&mut desc, p).text.is_some())
        .collect();
    for step in 0..steps {
        let what = match r.below(if extended { 12 } else { 8 }) {
            _ if seed >= FIELD_EDITS => {
                use Css::{Block, FlexColumn, FlexRow, Grid, RowWrap};
                let edit = r.below(4);
                match edit {
                    0 => space = self::space(&mut r),
                    1 => {
                        desc.css_kind = r.pick(&[Block, FlexColumn, FlexRow, RowWrap, Grid]);
                        change(&mut ours, &[], &desc, true);
                    }
                    2 => {
                        let inner = &mut desc.children[0];
                        inner.css = r.below(4) != 0;
                        inner.css_kind = r.pick(&[Block, FlexColumn, FlexRow, RowWrap, Grid]);
                        change(&mut ours, &[0], &desc, true);
                    }
                    _ => {
                        let field = &mut desc.children[0].children[1];
                        field.field = r.below(4) != 0;
                        field.percent_width = r.pick(&[None, Some(0.5), Some(1.0), Some(1.0)]);
                        field.minw = r.pick(&[None, Some(0.0), Some(90.0)]);
                        field.maxw = r.pick(&[None, None, Some(60.0)]);
                        field.padding = r.pick(&[0.0, 12.0]);
                        change(&mut ours, &[0, 1], &desc, true);
                    }
                }
                format!("step {step} (field, edit {edit})")
            }
            _ if seed >= RATIO_EDITS => {
                desc.css_kind = r.pick(&[Css::Block, Css::FlexColumn, Css::FlexRow, Css::RowWrap, Css::Grid]);
                let item = &mut desc.children[0];
                item.css_kind = r.pick(&[Css::Block, Css::FlexColumn, Css::FlexRow, Css::Grid]);
                item.ratio = r.pick(&[None, Some(2.), Some(4.)]);
                item.zero_min_height = r.below(2) == 0;
                item.maxw = r.pick(&[None, Some(60.), Some(40.)]);
                item.maxh = r.pick(&[None, Some(20.), Some(75.)]);
                item.max_height_percent = r.pick(&[None, Some(0.2), Some(0.75)]);
                change(&mut ours, &[0], &desc, true);
                change(&mut ours, &[], &desc, true);
                format!("step {step} (ratio and context)")
            }
            0 => {
                space = self::space(&mut r);
                format!("step {step} (space {space:?})")
            }
            1 | 2 => {
                let path = boxes[r.below(boxes.len())].clone();
                let d = desc_at(&mut desc, &path);
                restyle(&mut r, d);
                if r.below(3) == 0 {
                    // Another kind of line; a stack keeps its slots.
                    d.kind = Some(match d.kind {
                        Some(Kind::Row) => Kind::Column,
                        Some(Kind::Column) => Kind::Row,
                        k => k.unwrap_or(Kind::Row),
                    });
                }
                change(&mut ours, &path, &desc, true);
                format!("step {step} (container at {path:?})")
            }
            3 | 4 if !leaves.is_empty() => {
                let path = leaves[r.below(leaves.len())].clone();
                let (parent, _) = path.split_at(path.len() - 1);
                let stack = desc_at(&mut desc, parent).kind == Some(Kind::Stack);
                let d = desc_at(&mut desc, &path);
                if d.item.slot != Slot::Spacer {
                    let new = slot(&mut r, stack);
                    if new.slot != Slot::Spacer {
                        d.item = new;
                    }
                }
                change(&mut ours, &path, &desc, true);
                format!("step {step} (slot at {path:?})")
            }
            8 if !labels.is_empty() => {
                let path = labels[r.below(labels.len())];
                desc_at(&mut desc, path).text = Some(words(&mut r));
                change(&mut ours, path, &desc, false);
                // As in a retained layer: its label has a pending check
                // when both the row and the row's parent lose their caches.
                let row = &path[..path.len() - 1];
                let parent = &row[..row.len() - 1];
                for p in [row, parent] {
                    restyle(&mut r, desc_at(&mut desc, p));
                    change(&mut ours, p, &desc, true);
                }
                format!("step {step} (label at {path:?} and parent invalidation)")
            }
            kind @ (9 | 10) if !labels.is_empty() => {
                // Shrink the furthest-reaching label, including ties.
                let grow = kind == 9;
                let path = if grow {
                    labels[r.below(labels.len())]
                } else {
                    labels
                        .iter()
                        .copied()
                        .max_by(|a, b| {
                            let edge = |path: &[usize]| {
                                let n = path.iter().fold(&ours, |n, &i| &n.children[i]);
                                let d = path.iter().fold(&desc, |d, &i| &d.children[i]);
                                let l = n.layout();
                                let text = d.text.as_deref().unwrap_or_default();
                                let size = if d.tall {
                                    tall_size(
                                        text,
                                        Size::NONE,
                                        Size {
                                            width: AvailableSpace::Definite(l.size.width),
                                            height: AvailableSpace::Definite(l.size.height),
                                        },
                                    )
                                } else {
                                    text_size(text, AvailableSpace::Definite(l.size.width))
                                };
                                l.location.x + l.size.width.max(size.width)
                            };
                            edge(a).total_cmp(&edge(b))
                        })
                        .expect("at least one label")
                };
                desc_at(&mut desc, path).text = Some(if grow { "w".repeat(90) } else { "i".into() });
                change(&mut ours, path, &desc, false);
                format!("step {step} (escaping label at {path:?}, grow={grow})")
            }
            11 => {
                use taffy::Overflow::{Clip, Hidden, Visible};
                let path = &boxes[r.below(boxes.len())];
                let choices = [Visible, Clip, Hidden];
                desc_at(&mut desc, path).overflow = Point {
                    x: r.pick(&choices),
                    y: r.pick(&choices),
                };
                change(&mut ours, path, &desc, true);
                format!("step {step} (clip at {path:?})")
            }
            _ if !leaves.is_empty() => {
                let path = leaves[r.below(leaves.len())].clone();
                let d = desc_at(&mut desc, &path);
                if d.text.is_some() {
                    d.text = Some(words(&mut r));
                } else if d.size.is_some() {
                    d.size = Some((r.pick(&[0.0, 10.0, 35.3, 80.0]), r.pick(&[0.0, 8.0, 20.0])));
                }
                let style = d.size.is_some();
                change(&mut ours, &path, &desc, style);
                format!("step {step} (leaf at {path:?})")
            }
            _ => format!("step {step} (nothing)"),
        };
        let stats = ours.compute_root(space, &mut Count::default(), schedule);
        trace.push((stats.misses, work(&ours)));
        if judge != Judge::Off
            && let Some(d) = check(&ours, &desc, space, &what)
        {
            return Some(d);
        }
    }
    None
}

/// `seed` run on the four schedules (ADR-0039, D3): the first failure of
/// any, else where a step's misses or a node's counters differ from the
/// sequential run's at that step (G4, D399), with the node's questions on
/// both sides. `judge`: how each run's steps are judged too.
fn four_schedules(seed: u64, steps: usize, judge: Judge) -> Option<String> {
    let mut first: Option<Vec<Step>> = None;
    for s in FOUR {
        let mut trace = Vec::new();
        if let Some(f) = run_traced(seed, s, steps, false, true, judge, &mut trace) {
            return Some(f);
        }
        let Some(seq) = &first else {
            first = Some(trace);
            continue;
        };
        if trace.len() != seq.len() {
            return Some(format!(
                "seed {seed} {s:?}: {} passes, sequential {}",
                trace.len(),
                seq.len()
            ));
        }
        let (desc, _) = seeded(seed);
        for (step, ((misses, work), (misses0, work0))) in trace.iter().zip(seq).enumerate() {
            let at = if step == 0 {
                "cold".to_owned()
            } else {
                format!("step {}", step - 1)
            };
            if let Some(i) = (0..work.len().max(work0.len())).find(|&i| work.get(i) != work0.get(i)) {
                let path = node_paths(&build(&desc)).get(i).cloned().unwrap_or_default();
                let ran = |w: &[gui::layout::engine::Passes]| {
                    w.get(i).map(|p| {
                        format!(
                            "{} (measures {}, probes {}, layouts {})",
                            p.questions(),
                            p.measures(),
                            p.min_content,
                            p.layouts
                        )
                    })
                };
                return Some(format!(
                    "seed {seed} {at}: {s:?}: node {i} (preorder; {path:?} in the first tree) ran {:?}, sequential {:?}",
                    ran(work),
                    ran(work0)
                ));
            }
            if misses != misses0 {
                return Some(format!(
                    "seed {seed} {at}: {s:?}: {misses} misses, sequential {misses0}"
                ));
            }
        }
    }
    None
}

#[test]
fn typed_trees_match_a_cold_rebuild_and_the_model_after_every_edit() {
    let seeds = std::env::var("TYPED_SEEDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(if cfg!(debug_assertions) { 300 } else { 1500 });
    let steps = std::env::var("TYPED_STEPS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(24);
    // `TYPED_FROM=n TYPED_SEEDS=n+1` repeats seed `n` (a block seed too).
    let from = std::env::var("TYPED_FROM")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    if from == 0 {
        // Each of D091's kinds occurs over the seeds (rule 6).
        let mut seen = [0_usize; KINDS];
        for seed in generator_seeds(seeds) {
            kinds(&seeded(seed).0, &mut seen);
        }
        eprintln!("kinds over {seeds} seeds and their block seeds, {steps} steps, 4 schedules: {seen:?}");
        assert!(
            seen.iter().all(|&n| n > 0),
            "a kind never occurs over {seeds} seeds: {seen:?}"
        );
    }
    let mut run_seeds: Vec<u64> = if from >= BLOCK_SEEDS {
        (from..seeds).collect()
    } else {
        generator_seeds(seeds).filter(|&s| s >= from).collect()
    };
    // Disjoint deterministic shards for the fresh-subtree replay.
    if let Ok(shard) = std::env::var("TYPED_SHARD") {
        let (index, total) = shard.split_once('/').expect("zero-based index/count");
        let index: usize = index.parse().expect("index");
        let total: usize = total.parse().expect("count");
        assert!(index < total);
        run_seeds = run_seeds.into_iter().skip(index).step_by(total).collect();
    }
    eprintln!("{} seeds on 4 schedules, {steps} steps, every check", run_seeds.len());
    // `TYPED_ALL=1` lists every seed that fails, not only the first.
    let all = std::env::var_os("TYPED_ALL").is_some();
    let failed: Vec<String> = run_seeds
        .into_iter()
        .filter_map(|seed| four_schedules(seed, steps, Judge::All))
        .inspect(|f| {
            if all {
                eprintln!("FAILED {}", f.lines().take(2).collect::<Vec<_>>().join(" | "));
            }
        })
        .take(if all { usize::MAX } else { 1 })
        .collect();
    if !LAYOUTS_COUNTED {
        eprintln!(
            "pass bound and per-node G4 skipped: a release build counts nothing per node (Passes is debug only); \
             misses are compared"
        );
    }
    assert!(failed.is_empty(), "{}", failed.join("\n\n"));
}

/// Inject placement into provisional baseline requests on the original
/// seeds. The observer must see the extra work even with identical boxes.
#[test]
fn baseline_generator_catches_provisional_placement() {
    let old = set_layout_baseline_probe(true);
    let caught =
        (BASELINE_SEEDS..BASELINE_SEEDS + 75).find_map(|seed| run(seed, SEQUENTIAL, 0, false).filter(|f| laid_past(f)));
    set_layout_baseline_probe(old);
    assert!(caught.is_some() || !LAYOUTS_COUNTED);
}

/// Issue 1084, including the repeated 15 px proposal in the ratio range.
#[test]
fn issue_1084_baseline_rows_lay_each_node_out_once() {
    let failed: Vec<String> = std::iter::once(2_000_009)
        .chain(BASELINE_SEEDS..BASELINE_SEEDS + 75)
        .filter_map(|seed| four_schedules(seed, 24, Judge::All))
        .collect();
    assert!(
        failed.is_empty(),
        "{} seeds fail:\n{}",
        failed.len(),
        failed.join("\n\n")
    );
}

/// The referee's proof: a model moved by one pixel is caught on every seed.
#[test]
fn the_generator_catches_a_broken_model() {
    for seed in 0..20 {
        assert!(
            run(seed, SEQUENTIAL, 0, true).is_some(),
            "seed {seed}: a broken model passed"
        );
    }
}

/// A parallel pass guesses a child's measure for its siblings: under a
/// typed parent only for siblings it asks the same (equal slot and style),
/// not for every sibling in the same kind of slot (`fixed(16)` and
/// `fixed(24)` are asked at different heights), else the guess is a
/// measure the parent never asked, past the bound.
#[test]
fn a_parallel_guess_is_only_a_question_the_typed_parent_asks() {
    // A column the row measures both ways: its rows asked at its width,
    // stretched (Exact) or, aligned to the start, at most it (AtMost).
    let column = N::column(Style::default(), |c| {
        for i in 0..48 {
            let s = c.hug(N::row(Style::default(), |r| {
                for j in 0..3 {
                    r.fit(1.0, text(&"w ".repeat(1 + (i + j) % 4)));
                }
            }));
            if i % 2 == 1 {
                let _ = s.align(Align::Start);
            }
        }
    });
    let mut n = N::row(Style::default(), |r| {
        r.fit(1.0, column);
    });
    n.recount();
    n.compute_root(
        Size {
            width: AvailableSpace::Definite(300.0),
            height: AvailableSpace::MaxContent,
        },
        &mut Count::default(),
        Schedule {
            parallel: true,
            reverse: false,
        },
    );
    let faults = check_passes(&n);
    assert!(faults.is_empty(), "{faults:?}");
}

const PARALLEL: Schedule = Schedule {
    parallel: true,
    reverse: false,
};

/// Round 1 review (A, Claude's repro): 40 fits of columns of 4 fixed
/// leaves, each column its own content. A child's miss put its question
/// (its exact main size) to every sibling not yet asked: one guessed
/// measure per sibling per miss, quadratic and past the bound. A typed
/// parent now batches only the questions it is about to ask.
#[test]
fn a_typed_parent_batches_only_its_own_questions() {
    let build = || {
        let mut n = N::row(Style::default(), |r| {
            for i in 0..40 {
                r.fit(
                    1.0,
                    N::column(Style::default(), |c| {
                        for _ in 0..4 {
                            c.fixed(10.0, sized(5.0 + i as f32, 10.0));
                        }
                    }),
                );
            }
        });
        n.recount();
        n
    };
    let space = Size {
        width: AvailableSpace::Definite(300.0),
        height: AvailableSpace::MaxContent,
    };
    let mut seq = build();
    seq.compute_root(space, &mut Count::default(), SEQUENTIAL);
    let mut par = build();
    let stats = par.compute_root(space, &mut Count::default(), PARALLEL);
    let faults = check_passes(&par);
    assert!(faults.is_empty(), "{faults:?}");
    assert_eq!(boxes(&par), boxes(&seq));
    // And it is still parallel: its batches went to the pool.
    assert!(stats.jobs > 0, "no batch ran: {stats:?}");
}

/// Round 1 review (A, Codex's repro): a row 800 wide of 48 fits, each a
/// row of 3 `fixed(i)` leaves; sequential and parallel both keep the bound.
#[test]
fn a_wide_row_of_fitting_rows_keeps_the_bound_on_both_schedules() {
    for schedule in [SEQUENTIAL, PARALLEL] {
        let mut n = N::row(Style::default(), |r| {
            for i in 0..48 {
                r.fit(
                    1.0,
                    N::row(Style::default(), |r| {
                        for j in 0..3 {
                            r.fixed((i + j) as f32, sized(4.0, 10.0));
                        }
                    }),
                );
            }
        });
        n.recount();
        n.compute_root(
            Size {
                width: AvailableSpace::Definite(800.0),
                height: AvailableSpace::MaxContent,
            },
            &mut Count::default(),
            schedule,
        );
        let faults = check_passes(&n);
        assert!(faults.is_empty(), "{schedule:?}: {faults:?}");
    }
}

/// Seed 0's tree, the generator's first find: a capped fill in a column
/// in a column was measured both ways at an unbounded height, then again
/// at the height shared out to it (three measures, one more per depth).
/// Its width is the one it has at any height: kept from the first.
#[test]
fn a_capped_fill_under_nested_columns_is_measured_twice() {
    let mut n = N::row(Style::default(), |r| {
        let mut outer = N::column(padded(8.0), |c| {
            let mut inner = N::column(padded(3.0), |c| {
                let _ = c.fill(0.5, sized(10.0, 0.0)).max(50.0);
            })
            .reversed();
            inner.item = Item::of(Slot::Fill(2.0));
            inner.item.max = Some(Px::new(20.0));
            let _ = c.fill(2.0, inner).max(20.0);
        });
        outer.style.align_items = AlignItems::CENTER;
        let _ = r.fill(2.0, outer).align(Align::Center);
        let _ = r.fit(1.0, text("xxxxx xxxxxxx")).min(70.0).max(20.0);
    });
    n.style.align_items = AlignItems::END;
    // What each node's answers read, as a built tree learns it.
    n.recount();
    lay_out(&mut n, AvailableSpace::Definite(400.0), AvailableSpace::MaxContent);
    let faults = check_passes(&n);
    assert!(faults.is_empty(), "{faults:?}");
}

/// Seed 113's tree: a hugging row of two fills, stretched across its
/// parent's line, was laid out at its content's width as an exact one, and
/// shared it out by weight (106 / 106) instead of hugging (177 / 35).
#[test]
fn a_hugging_row_of_fills_is_laid_out_as_it_was_measured() {
    let mut n = N::row(Style::default(), |r| {
        r.hug(N::row(Style::default(), |r| {
            r.fill(2.0, text("xxxxxxx xxxx"));
            r.fill(2.0, sized(35.0, 20.0));
        }));
    });
    lay_out(&mut n, AvailableSpace::Definite(150.0), AvailableSpace::MaxContent);
    assert_close(&widths(&n.children[0]), &[84.0, 35.0]);
}

/// Seed 67's tree: a box given less than its padding is as large as its
/// padding (CSS's box model), and placed by that size: in a right-to-left
/// column it overflows to the left.
#[test]
fn a_box_is_never_given_less_than_its_padding() {
    let mut n = N::column(Style::default(), |c| {
        c.fixed(2.0, N::new(padded(5.0), None));
        c.hug(N::column(padded(3.0), |c| {
            c.hug(sized(0.0, 0.0));
        }));
    });
    exact(&mut n, 4.0, 40.0);
    assert_eq!(n.children[0].layout().size.height, 2.0);
    assert_eq!(n.children[0].layout().size.width, 10.0);
    assert_eq!(n.children[1].layout().size.width, 6.0);
    n.style.direction = taffy::Direction::Rtl;
    n.settle(true, false, Change::None);
    exact(&mut n, 4.0, 40.0);
    assert_eq!(n.children[1].layout().location.x, -2.0);
}

/// `Lay` as a closure builds: a row whose slots carry parameters.
/// Round 1 review (C): a hugging row 10 wide with 20 px of padding was
/// measured at 20 and laid out at 10, its own width taken as it was; the
/// next slot sat at 10, inside it. A box's outer size is now resolved in
/// one place (`frame`), whatever gives it: at least its padding.
#[test]
fn a_hug_narrower_than_its_padding_takes_its_padding() {
    let mut n = N::row(Style::default(), |r| {
        let style = Style {
            size: Size {
                width: length(10.0),
                height: Dimension::auto(),
            },
            padding: Rect {
                left: LengthPercentage::length(20.0),
                right: LengthPercentage::length(0.0),
                top: LengthPercentage::length(0.0),
                bottom: LengthPercentage::length(0.0),
            },
            ..Style::default()
        };
        r.hug(N::row(style, |r| r.spacer()));
        r.fixed(1.0, sized(1.0, 1.0));
    });
    exact(&mut n, 100.0, 10.0);
    assert_close(&widths(&n), &[20.0, 1.0]);
    assert_close(&xs(&n), &[0.0, 20.0]);
    assert!(check_passes(&n).is_empty(), "{:?}", check_passes(&n));
}

/// A child's own min and max (its style's) bound it under an exact size
/// from a typed parent too, as CSS bounds a flex item's: the line plans
/// with them, so the next slot is placed after the box the child is.
#[test]
fn a_childs_own_min_and_max_bound_it_under_a_typed_parent() {
    let bounded = |min: Option<f32>, max: Option<f32>| {
        let mut s = Style::default();
        if let Some(m) = min {
            s.min_size.width = length(m);
        }
        if let Some(m) = max {
            s.max_size.width = length(m);
            s.max_size.height = length(m);
        }
        N::new(s, None)
    };
    // fixed(50) of a box at most 30 wide: 30, the next at 30.
    let mut n = N::row(Style::default(), |r| {
        r.fixed(50.0, bounded(None, Some(30.0)));
        r.fixed(5.0, sized(5.0, 5.0));
    });
    exact(&mut n, 100.0, 10.0);
    assert_close(&widths(&n), &[30.0, 5.0]);
    assert_close(&xs(&n), &[0.0, 30.0]);
    // Two fills, the first at least 80 wide: 80 and 20.
    let mut n = N::row(Style::default(), |r| {
        r.fill(1.0, bounded(Some(80.0), None));
        r.fill(1.0, sized(0.0, 0.0));
    });
    exact(&mut n, 100.0, 10.0);
    assert_close(&widths(&n), &[80.0, 20.0]);
    // Stretched across a column, a box at most 30 wide and high: 30 x 30
    // under a fixed(50).
    let mut n = N::column(Style::default(), |c| {
        c.fixed(50.0, bounded(None, Some(30.0)));
        c.fixed(5.0, sized(5.0, 5.0));
    });
    exact(&mut n, 100.0, 100.0);
    let b = boxes(&n);
    assert_eq!(b[1], [0.0, 0.0, 30.0, 30.0]);
    assert_eq!(b[2][1], 30.0);
    // A typed child bounds itself the same way, given an exact size.
    let mut own = padded(0.0);
    own.max_size.width = length(30.0);
    let mut n = N::row(Style::default(), |r| {
        r.fill(1.0, N::row(own, |r| r.spacer()));
        r.hug(sized(5.0, 5.0));
    });
    exact(&mut n, 100.0, 10.0);
    assert_close(&widths(&n), &[30.0, 5.0]);
    assert_close(&xs(&n), &[0.0, 30.0]);
}

#[test]
fn lay_builds_slots_with_their_parameters() {
    let mut lay: Lay<Row, N> = Lay::new();
    let _ = lay.fit(2.0, text("a")).min(3.0).max(9.0).align(Align::Center);
    lay.spacer();
    lay.overlay(Anchor::FILL, text("b"));
    let entries = lay.into_entries();
    assert_eq!(entries.len(), 3);
    assert_eq!(
        entries[0].0,
        Item {
            slot: Slot::Fit(2.0),
            min: Some(Px::new(3.0)),
            max: Some(Px::new(9.0)),
            align: Some(Align::Center)
        }
    );
    assert_eq!(entries[1].0, Item::of(Slot::Spacer));
    assert!(entries[1].1.is_none());
}

// ── Round 4 (D091, ADR-0039): the work is the parent's questions ────────────

/// `{parallel, reverse}`, all four (ADR-0039, D3).
const FOUR: [Schedule; 4] = [
    SEQUENTIAL,
    PARALLEL,
    Schedule {
        parallel: false,
        reverse: true,
    },
    Schedule {
        parallel: true,
        reverse: true,
    },
];

/// Every node's counters, in preorder.
fn work(n: &N) -> Vec<gui::layout::engine::Passes> {
    fn go(n: &N, out: &mut Vec<gui::layout::engine::Passes>) {
        out.push(n.passes());
        for c in &n.children {
            go(c, out);
        }
    }
    let mut out = Vec::new();
    go(n, &mut out);
    out
}

/// The paths of `n`'s nodes, in the preorder [`work`] lists them.
fn node_paths(n: &N) -> Vec<Vec<usize>> {
    fn go(n: &N, at: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
        out.push(at.clone());
        for (i, c) in n.children.iter().enumerate() {
            at.push(i);
            go(c, at, out);
            at.pop();
        }
    }
    let mut out = Vec::new();
    go(n, &mut Vec::new(), &mut out);
    out
}

/// `make`'s tree laid out cold in `space` on each of the four schedules:
/// where the boxes, a node's counters or the misses differ from the
/// sequential pass's, what differs. Also the jobs the parallel passes sent.
fn same_work(make: &dyn Fn() -> N, space: Size<AvailableSpace>) -> (Option<String>, u64) {
    let mut first: Option<(u64, Vec<gui::layout::engine::Passes>, Vec<[f32; 4]>)> = None;
    let mut jobs = 0;
    for s in FOUR {
        let mut n = make();
        n.recount();
        let stats = n.compute_root(space, &mut Count::default(), s);
        jobs += stats.jobs;
        let (w, b) = (work(&n), boxes(&n));
        let Some((misses, w0, b0)) = &first else {
            first = Some((stats.misses, w, b));
            continue;
        };
        if let Some(i) = differ(b0, &b) {
            return (Some(format!("{s:?}: box {i} differs from the sequential pass")), jobs);
        }
        if let Some(i) = (0..w.len()).find(|&i| w[i] != w0[i]) {
            let path = &node_paths(&n)[i];
            return (
                Some(format!(
                    "{s:?}: node {path:?} ran {} (measures {}, probes {}, layouts {}), sequential {} \
                     (measures {}, probes {}, layouts {})",
                    w[i].questions(),
                    w[i].measures(),
                    w[i].min_content,
                    w[i].layouts,
                    w0[i].questions(),
                    w0[i].measures(),
                    w0[i].min_content,
                    w0[i].layouts,
                )),
                jobs,
            );
        }
        if stats.misses != *misses {
            return (
                Some(format!("{s:?}: {} misses, sequential {misses}", stats.misses)),
                jobs,
            );
        }
    }
    (None, jobs)
}

/// A CSS flex row of `n` typed rows of 8 `fixed` leaves, the leaves of
/// each row of other widths than its neighbours'.
fn css_row_of_typed_rows(n: usize) -> N {
    flex_row(
        (0..n)
            .map(|i| {
                N::row(Style::default(), |r| {
                    for j in 0..8 {
                        r.fixed(((i + j) % 16 + 1) as f32, sized(4.0, 10.0));
                    }
                })
            })
            .collect(),
    )
}

/// Round 3 review (Codex's repro, issue 88): a CSS row's miss put that
/// child's question to every sibling (`speculate`), so in parallel child
/// 0 was measured 17 times among 16 and 33 among 32, against 2 in
/// sequence. A CSS parent now batches only what it asks next.
#[test]
fn a_css_row_of_typed_rows_measures_each_child_as_often_in_parallel() {
    let space = Size {
        width: AvailableSpace::Definite(500.0),
        height: AvailableSpace::MaxContent,
    };
    for count in [16, 32] {
        let make = || css_row_of_typed_rows(count);
        let (differs, jobs) = same_work(&make, space);
        assert_eq!(differs, None, "{count} rows");
        assert!(jobs > 0, "{count} rows: no batch went to the pool");
        let mut n = make();
        n.recount();
        n.compute_root(space, &mut Count::default(), PARALLEL);
        assert!(check_passes(&n).is_empty(), "{count}: {:?}", check_passes(&n));
        if cfg!(debug_assertions) {
            let p = n.children[0].passes();
            assert_eq!(p.measures(), 2, "{count} rows: child 0 ran {}", p.questions());
        }
    }
}

/// 16 CSS columns of their own widths, 8 texts each, in a CSS row: each
/// column is asked its own questions (its height at its own width), and
/// none is asked a sibling's.
#[test]
fn a_css_row_asks_each_css_child_only_its_own_questions_in_parallel() {
    let make = || {
        flex_row(
            (0..16)
                .map(|i| {
                    css_box(
                        Style {
                            display: Display::Flex,
                            flex_direction: FlexDirection::Column,
                            size: Size {
                                width: length(20.0 + 7.0 * i as f32),
                                height: auto(),
                            },
                            ..Style::default()
                        },
                        (0..8).map(|j| text(&"ab ".repeat(1 + (i + j) % 5))).collect(),
                    )
                })
                .collect(),
        )
    };
    for width in [AvailableSpace::Definite(900.0), AvailableSpace::MaxContent] {
        let space = Size {
            width,
            height: AvailableSpace::MaxContent,
        };
        let (differs, jobs) = same_work(&make, space);
        assert_eq!(differs, None, "{width:?}");
        assert!(jobs > 0, "{width:?}: no batch went to the pool");
    }
}

/// Failure class 1 in a parallel batch: a measure panics in one of the
/// typed rows a CSS row put to the pool, so its siblings may be left
/// holding questions the batch put to them. The next pass starts cold:
/// its work and boxes are a fresh tree's, on the parallel schedule.
#[test]
fn a_panic_in_a_batched_child_leaves_the_next_pass_a_cold_one() {
    let space = Size {
        width: AvailableSpace::Definite(500.0),
        height: AvailableSpace::MaxContent,
    };
    let make = || {
        flex_row(
            (0..16)
                .map(|i| {
                    N::row(Style::default(), |r| {
                        for j in 0..8 {
                            r.fixed(((i + j) % 16 + 1) as f32, sized(4.0, 10.0));
                        }
                        if i == 5 {
                            r.fit(1.0, N::new(Style::default(), Some(Leaf::Panic)));
                        }
                    })
                })
                .collect(),
        )
    };
    let _one = PANICKING.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    let mut live = make();
    PANIC.store(true, Ordering::Relaxed);
    let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        live.compute_root(space, &mut Count::default(), PARALLEL);
    }));
    PANIC.store(false, Ordering::Relaxed);
    assert!(panicked.is_err(), "the measure panicked");
    let stats = live.compute_root(space, &mut Count::default(), PARALLEL);
    assert!(stats.jobs > 0, "no batch went to the pool");
    let mut cold = make();
    let fresh = cold.compute_root(space, &mut Count::default(), PARALLEL);
    assert_eq!(differ(&boxes(&live), &boxes(&cold)), None);
    assert_eq!(stats.misses, fresh.misses, "misses after the panic");
    let (w, w0) = (work(&live), work(&cold));
    if let Some(i) = (0..w.len()).find(|&i| w[i] != w0[i]) {
        panic!(
            "node {:?} ran {}, a fresh tree {}",
            node_paths(&live)[i],
            w[i].questions(),
            w0[i].questions()
        );
    }
}

/// ADR-0039 D3 on the generator's trees: every node's counters and the
/// misses are the same on all four schedules (and so are the boxes).
#[test]
fn work_is_the_same_on_every_schedule() {
    let seeds: u64 = std::env::var("TYPED_SEEDS")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(if cfg!(debug_assertions) { 300 } else { 1500 });
    let mut jobs = 0;
    for seed in generator_seeds(seeds) {
        let (desc, space) = seeded(seed);
        let (differs, sent) = same_work(&|| build(&desc), space);
        jobs += sent;
        assert_eq!(differs, None, "seed {seed} in {space:?}\n{desc:?}");
    }
    assert!(jobs > 0, "no seed sent a batch to the pool");
}

/// The generator's proof for issue 95: with size answers that carry
/// margins dropped as Taffy's cache drops them (`set_drop_margin_answers`,
/// on the calling thread: the sequential schedule's, and the root's
/// batches), a batched one runs again at the parent's turn and some seed's
/// work differs between the schedules. Before the generator had block
/// boxes ([`blocks`]) no seed did (`work_is_the_same_on_every_schedule`
/// passed on the engine that dropped them).
#[test]
fn the_schedule_generator_catches_a_batched_answer_the_cache_does_not_keep() {
    let back = set_drop_margin_answers(true);
    let caught: Vec<u64> = (BLOCK_SEEDS..BLOCK_SEEDS + 150)
        .filter(|&seed| {
            let (desc, space) = seeded(seed);
            same_work(&|| build(&desc), space).0.is_some()
        })
        .collect();
    set_drop_margin_answers(back);
    eprintln!("seeds caught: {caught:?}");
    assert!(!caught.is_empty(), "a broken batch passed on 150 block seeds");
}

/// Rule 2: a typed node's key is the limit its `frame()` reads. With a
/// `max-width` of 100, asked at most 300 and then at most 400 it is asked
/// the same (at most 100): one question, run once.
#[test]
fn two_widths_clamped_to_one_max_are_one_question() {
    let make = || {
        N::row(
            Style {
                max_size: Size {
                    width: length(100.0),
                    height: auto(),
                },
                ..Style::default()
            },
            |r| {
                r.hug(text("ab cd ef gh"));
                r.fit(
                    1.0,
                    N::column(Style::default(), |c| {
                        c.hug(text("one two three four five"));
                    }),
                );
            },
        )
    };
    let mut n = make();
    n.recount();
    let at = |w: f32| Size {
        width: AvailableSpace::Definite(w),
        height: AvailableSpace::MaxContent,
    };
    // A node's counters hold one pass (issue 1087, 6a899f9c): laid out
    // once in the first, not at all in the second.
    n.compute_root(at(300.0), &mut Count::default(), SEQUENTIAL);
    let first = boxes(&n);
    if cfg!(debug_assertions) {
        assert_eq!(n.passes().layouts, 1, "{:?}", n.passes());
    }
    let stats = n.compute_root(at(400.0), &mut Count::default(), SEQUENTIAL);
    assert_eq!(boxes(&n), first);
    assert_eq!(stats.misses, 0, "asked again at most 400: {stats:?}");
    if cfg!(debug_assertions) {
        assert_eq!(n.passes().layouts, 0, "{:?}", n.passes());
    }
    // And under a CSS row that measures it at two widths its max clamps
    // to one.
    let mut css = css_box(
        Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::START,
            ..Style::default()
        },
        vec![make()],
    );
    css.recount();
    // One measure (at most 100) and one layout over both passes: in the
    // first pass, as the counters hold one pass (issue 1087). Beside it the
    // column asks the item's intrinsic pair once, `W(U x U)` (b622107f,
    // ADR-0055 §1: a width-alone question is a read of the pair).
    css.compute_root(at(300.0), &mut Count::default(), SEQUENTIAL);
    assert!(check_passes(&css).is_empty(), "{:?}", check_passes(&css));
    if cfg!(debug_assertions) {
        let p = css.children[0].passes();
        assert_eq!(p.questions(), "[B(<=100 x U) -> 100, W(U x U) -> 0]");
        assert_eq!(p.measures(), 2, "{}", p.questions());
        assert_eq!(p.layouts, 1, "{p:?}");
    }
    css.compute_root(at(400.0), &mut Count::default(), SEQUENTIAL);
    assert!(check_passes(&css).is_empty(), "{:?}", check_passes(&css));
    if cfg!(debug_assertions) {
        let p = css.children[0].passes();
        assert_eq!(p.measures(), 0, "{}", p.questions());
        assert_eq!(p.layouts, 0, "{p:?}");
    }
}

/// D397 (c), the referee's proof on counters fed by hand: a node at a
/// region root or below it asked at `Unbounded` and eight finite widths
/// passes; a ninth finite width (a deliberately broken trace past the
/// tripwire) is caught, at the root and below it, and named.
#[test]
fn the_tripwire_catches_a_ninth_finite_width() {
    use gui::layout::engine::{Bound, Passes};
    if !cfg!(debug_assertions) {
        return;
    }
    for bound in [Bound::RegionRoot, Bound::Below(100)] {
        let mut eight = Passes::default();
        eight.record(&ask_at(None, false));
        for w in 1..=ROOT_FINITE_CEILING {
            eight.record(&ask_at(Some(10.0 * w as f32), false));
        }
        assert_eq!(eight.fault(bound, false), None, "{bound:?}: {}", eight.questions());
        let mut ninth = eight;
        ninth.record(&ask_at(Some(95.0), false));
        let f = ninth.fault(bound, false);
        assert!(
            f.as_ref()
                .is_some_and(|f| f.contains("9 finite widths, past the tripwire of 8")),
            "{bound:?}: {f:?}"
        );
    }
}

/// A min-content probe of the width alone, at height `h` (`None`: unbounded).
fn probe_at(h: Option<f32>) -> taffy::LayoutInput {
    let mut i = ask_at(None, true);
    i.available_space.width = AvailableSpace::MinContent;
    i.known_dimensions.height = h;
    if let Some(h) = h {
        i.available_space.height = AvailableSpace::Definite(h);
    }
    i
}

/// Rule 4 as D095 corrects it and D397 counts it: a probe per distinct
/// height, once, and the tripwire of [`ROOT_FINITE_CEILING`] finite heights
/// among a node's measures and probes together, below a root and at one (a
/// CSS column gives its item heights the item never answered, so no anchor
/// is asked); a strict node has none.
#[test]
fn a_ninth_finite_height_measured_or_probed_is_a_fault() {
    use gui::layout::engine::{Bound, Passes};
    if !cfg!(debug_assertions) {
        return;
    }
    for bound in [Bound::RegionRoot, Bound::Below(4)] {
        let mut p = Passes::default();
        p.record(&ask_at(None, true));
        p.record(&probe_at(None));
        assert_eq!(p.fault(bound, false), None, "{bound:?}");
        // Measured at one height, probed at seven more: eight finite heights.
        let mut at = ask_at(Some(40.0), false);
        at.known_dimensions.height = Some(45.0);
        p.record(&at);
        let mut ok = p;
        for h in 1..ROOT_FINITE_CEILING {
            ok.record(&probe_at(Some(40.0 + 10.0 * h as f32)));
        }
        assert_eq!(ok.fault(bound, false), None, "{bound:?}: {}", ok.questions());
        // Twice at one: a repeat.
        let mut twice = ok;
        twice.record(&probe_at(Some(50.0)));
        assert!(twice.fault(bound, false).is_some(), "{bound:?}");
        // A ninth finite height.
        let mut ninth = ok;
        ninth.record(&probe_at(Some(200.0)));
        let f = ninth.fault(bound, false);
        assert!(
            f.as_ref()
                .is_some_and(|f| f.contains("9 finite heights measured and probed, past the tripwire")),
            "{bound:?}: {f:?}"
        );
    }
    let mut strict = Passes::default();
    strict.record(&probe_at(None));
    assert!(strict.fault(Bound::Strict, false).is_some());
}

/// D397 (c) counts finite heights: a min-content height is a keyword, not a
/// size, so eight finite heights and a probe and a measure at the
/// min-content height stay under the tripwire (L2F-GATES r1 review, Codex 4:
/// they were counted as a ninth).
#[test]
fn a_min_content_height_is_not_a_finite_height() {
    use gui::layout::engine::{Bound, Passes};
    if !cfg!(debug_assertions) {
        return;
    }
    for bound in [Bound::RegionRoot, Bound::Below(4)] {
        let mut eight = Passes::default();
        eight.record(&ask_at(None, true));
        for h in 0..ROOT_FINITE_CEILING {
            eight.record(&probe_at(Some(40.0 + 10.0 * h as f32)));
        }
        assert_eq!(eight.fault(bound, false), None, "{bound:?}: {}", eight.questions());
        let mut min = eight;
        let mut probe = probe_at(None);
        probe.available_space.height = AvailableSpace::MinContent;
        min.record(&probe);
        let mut measure = ask_at(Some(40.0), false);
        measure.available_space.height = AvailableSpace::MinContent;
        min.record(&measure);
        assert_eq!(min.fault(bound, false), None, "{bound:?}: {}", min.questions());
        // A ninth finite height is still one.
        let mut ninth = min;
        ninth.record(&probe_at(Some(200.0)));
        let f = ninth.fault(bound, false);
        assert!(
            f.as_ref()
                .is_some_and(|f| f.contains("9 finite heights measured and probed, past the tripwire")),
            "{bound:?}: {f:?}"
        );
    }
}

/// Rule 1 as D095 corrects it: a strict node is asked at `Unbounded` and
/// at most two finite heights (its parent's share in its measure pass and
/// in its layout pass), a width alone and both sizes at each; a third
/// finite height, or a second width alone at one, is a fault.
#[test]
fn a_strict_node_at_a_third_finite_height_is_a_fault() {
    use gui::layout::engine::{Bound, Passes};
    if !cfg!(debug_assertions) {
        return;
    }
    let at = |w: Option<f32>, h: Option<f32>, alone: bool| {
        let mut i = ask_at(w, alone);
        i.known_dimensions.height = h;
        i
    };
    let mut two = Passes::default();
    for h in [None, Some(20.0), Some(30.0)] {
        two.record(&at(None, h, true));
        two.record(&at(Some(10.0), h, false));
    }
    assert_eq!(two.fault(Bound::Strict, true), None, "{}", two.questions());
    let mut third = two;
    third.record(&at(Some(10.0), Some(40.0), false));
    let f = third.fault(Bound::Strict, true);
    assert!(f.as_ref().is_some_and(|f| f.contains("3 finite heights")), "{f:?}");
    let mut crowded = two;
    crowded.record(&at(Some(12.0), Some(20.0), false));
    let f = crowded.fault(Bound::Strict, true);
    assert!(f.as_ref().is_some_and(|f| f.contains("second question")), "{f:?}");
}

/// Issue 96 counts one finite height. D441 distinguishes two B
/// proposals if the algorithm inspected whether the height was imposed.
/// A repeat of either is still a fault. Probes retain their height rule.
#[test]
fn an_at_most_and_a_known_height_are_distinct_when_observed() {
    use gui::layout::engine::{Bound, Passes};
    if !cfg!(debug_assertions) {
        return;
    }
    let both = |h: f32, known: bool| {
        let mut i = ask_at(Some(10.0), false);
        i.available_space.height = AvailableSpace::Definite(h);
        i.known_dimensions.height = known.then_some(h);
        i
    };
    for reads in [false, true] {
        let mut p = Passes::default();
        p.record(&both(10.0, false));
        p.record(&both(10.0, true));
        for h in [10.0, 20.0, 30.0] {
            p.record(&probe_at(Some(h)));
        }
        assert_eq!(p.measures(), 2, "two observed proposals: {}", p.questions());
        let q = p.questions();
        assert!(q.contains("<=10") && q.contains("x =10"), "both kinds kept: {q}");
        assert!(!p.repeated(), "one run per projection: {}", p.questions());
        p.record(&both(10., true));
        assert!(p.repeated());
        let f = p.fault(Bound::Below(3), reads);
        assert!(
            f.as_ref().is_some_and(|f| f.contains("one run twice")),
            "reads {reads}: {f:?}"
        );
    }
    // A probe at a known and at an at-most height of one value: one height
    // probed twice.
    let mut probes = Passes::default();
    probes.record(&probe_at(Some(10.0)));
    let mut at_most = probe_at(None);
    at_most.available_space.height = AvailableSpace::Definite(10.0);
    probes.record(&at_most);
    let f = probes.fault(Bound::Below(3), false);
    assert!(
        f.as_ref().is_some_and(|f| f.contains("one height probed twice")),
        "{f:?}: {}",
        probes.questions()
    );
    // The height a run answered is noted on its key either way.
    let mut answered = Passes::default();
    let asked = both(10.0, false);
    answered.record(&asked);
    answered.answered(&asked, 7.0);
    assert!(answered.questions().contains("-> 7"), "{}", answered.questions());
}

/// ADR-0039 rule 3 holds next to issue 96: the questions kept for the
/// schedule referee keep their height kind. Two schedules, one asking a
/// node both sizes at `AtMost(10)` and one at `Exact(10)`, each answered
/// 10 and in budget, ran different questions and are told apart (review
/// L2-COUNTS-B r1: merging the kinds where a run is kept made them equal).
#[test]
fn two_schedules_that_asked_one_height_in_two_kinds_are_told_apart() {
    use gui::layout::engine::{Bound, Passes};
    if !cfg!(debug_assertions) {
        return;
    }
    let trace = |known: bool| {
        let mut i = ask_at(Some(40.0), false);
        i.available_space.height = AvailableSpace::Definite(10.0);
        i.known_dimensions.height = known.then_some(10.0);
        let mut p = Passes::default();
        p.record(&i);
        p.answered(&i, 10.0);
        assert_eq!(p.fault(Bound::Strict, false), None, "{}", p.questions());
        p
    };
    let (at_most, exact) = (trace(false), trace(true));
    assert_ne!(at_most, exact, "{} and {}", at_most.questions(), exact.questions());
    assert!(at_most.questions().contains("<=10"), "{}", at_most.questions());
    // A probe at either kind of one height: two traces told apart too.
    let probe = |known: bool| {
        let mut i = probe_at(known.then_some(10.0));
        i.available_space.height = AvailableSpace::Definite(10.0);
        let mut p = Passes::default();
        p.record(&i);
        p
    };
    assert_ne!(probe(false), probe(true), "{}", probe(false).questions());
}

/// D397 (b), the referee's proof on counters fed by hand: at a region root
/// and below it a (width, height) cell holds one width alone and one
/// both-sizes measure. A second width alone at one width (`AtMost(24)` and
/// `Exact(24)`, a deliberately broken trace) is caught at both; where the
/// node's width reads its height the height is part of the cell, so a width
/// alone at one width and two heights is two cells, and where it does not
/// it is one, caught.
#[test]
fn the_cell_limit_catches_a_second_question_of_one_kind_in_a_cell() {
    use gui::layout::engine::{Bound, Passes};
    if !cfg!(debug_assertions) {
        return;
    }
    let at = |h: Option<f32>| {
        let mut i = ask_at(Some(24.0), true);
        i.known_dimensions.height = h;
        i
    };
    for bound in [Bound::RegionRoot, Bound::Below(100)] {
        let mut one = Passes::default();
        one.record(&ask_at(Some(24.0), true));
        one.record(&ask_at(Some(24.0), false));
        assert_eq!(one.fault(bound, false), None, "{bound:?}: {}", one.questions());
        let mut second = one;
        let mut known = ask_at(Some(24.0), true);
        known.known_dimensions.width = Some(24.0);
        second.record(&known);
        let f = second.fault(bound, false);
        assert!(
            f.as_ref()
                .is_some_and(|f| f.contains("a second question of one kind at width 24")),
            "{bound:?}: {f:?}"
        );
        let mut heights = Passes::default();
        heights.record(&at(Some(10.0)));
        heights.record(&at(Some(20.0)));
        assert_eq!(heights.fault(bound, true), None, "{bound:?}: {}", heights.questions());
        let f = heights.fault(bound, false);
        assert!(
            f.as_ref().is_some_and(|f| f.contains("a second question of one kind")),
            "{bound:?}: {f:?}"
        );
    }
}

/// Issue 1088. The two H questions differ under (a). It is the
/// width-only cell in (b) that merges them.
#[test]
fn baseline_height_probes_collide_only_under_rule_b() {
    use gui::layout::engine::{Bound, Passes};
    if !cfg!(debug_assertions) {
        return;
    }
    let mut p = ask_at(None, false);
    p.axis = taffy::RequestedAxis::Vertical;
    let mut runs = Passes::default();
    runs.record(&p);
    p.available_space.height = AvailableSpace::MinContent;
    runs.record(&p);
    assert!(!runs.repeated());
    assert!(
        runs.fault(Bound::RegionRoot, false)
            .is_some_and(|f| f.contains("a second question"))
    );
    assert_eq!(runs.fault(Bound::RegionRoot, true), None);
}

/// D430. The projected B key preserves the kind of width and every
/// height a baseline reads. A repeated proposal still fails both gates.
#[test]
fn baseline_cells_use_the_projected_proposal() {
    use gui::layout::engine::{Bound, Passes};
    if !cfg!(debug_assertions) {
        return;
    }
    let mut p = ask_at(Some(56.0), false);
    let mut runs = Passes::default();
    for h in [None, Some(76.0), Some(38.0)] {
        p.known_dimensions.height = h;
        runs.record(&p);
    }
    p.known_dimensions.width = None;
    runs.record(&p);
    for bound in [Bound::RegionRoot, Bound::Below(1)] {
        assert_eq!(runs.fault(bound, true), None, "{}", runs.questions());
        assert!(runs.fault(bound, false).is_some());
    }
    runs.record(&p);
    assert!(runs.repeated());
    baseline_edits::projected_repeat_is_live_only_when_raw_inputs_differ();
}

/// A leaf whose width is its ratio times the height it is given.
fn ratio_leaf() -> N {
    N::new(
        Style {
            aspect_ratio: Some(2.0),
            ..Style::default()
        },
        Some(Leaf::Text("ab cd".to_owned())),
    )
}

fn wrap_row(kids: Vec<N>) -> N {
    css_box(
        Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            flex_wrap: FlexWrap::Wrap,
            ..Style::default()
        },
        kids,
    )
}

/// Round 3 review (Claude's repro, issue 90): a typed root whose width
/// reads its height (a ratio leaf below it; a wrap) was probed at its
/// min-content twice, at `Unbounded` and at a known height, past the one
/// allowed. Each probe is at its own height now, and that height one it
/// was asked: the gate passes on every schedule.
#[test]
fn a_typed_root_whose_width_reads_its_height_keeps_its_probes_at_its_heights() {
    type Make = fn() -> N;
    fn capped(inner: N) -> N {
        flex_row(vec![css_box(
            Style {
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                max_size: Size {
                    width: auto(),
                    height: length(45.0),
                },
                ..Style::default()
            },
            vec![inner],
        )])
    }
    let shapes: Vec<(&str, Make)> = vec![
        ("flex row > flex column(max-height 45) > typed row > ratio leaf", || {
            capped(N::row(Style::default(), |r| {
                r.hug(ratio_leaf());
            }))
        }),
        (
            "flex row > flex column(max-height 45) > typed stack > ratio leaf",
            || {
                capped(N::stack(Style::default(), |s| {
                    s.matching(ratio_leaf());
                }))
            },
        ),
        ("grid(auto 1fr) > [text, column > typed row > wrap]", || {
            css_box(
                Style {
                    display: Display::Grid,
                    grid_template_columns: vec![auto(), fr(1.0)],
                    ..Style::default()
                },
                vec![
                    text("a label"),
                    flex_column(vec![N::row(Style::default(), |r| {
                        r.fill(1.0, wrap_row(vec![text("one two"), text("three"), text("four five")]));
                    })]),
                ],
            )
        }),
    ];
    for (name, make) in shapes {
        for width in [AvailableSpace::Definite(300.0), AvailableSpace::MaxContent] {
            for height in [AvailableSpace::Definite(200.0), AvailableSpace::MaxContent] {
                let space = Size { width, height };
                for s in FOUR {
                    let mut n = make();
                    n.recount();
                    n.compute_root(space, &mut Count::default(), s);
                    let faults = check_passes(&n);
                    assert!(faults.is_empty(), "{name} in {space:?} {s:?}: {faults:?}");
                }
                assert_eq!(same_work(&make, space).0, None, "{name} in {space:?}");
            }
        }
    }
}

/// Every row-wrap and column-wrap in `d`, as standalone descriptions.
fn wraps(d: &Desc, out: &mut Vec<Desc>) {
    if d.css && !d.hidden && matches!(d.css_kind, Css::RowWrap | Css::ColumnWrap) {
        let mut w = d.clone();
        w.item = Item::default();
        w.margin = 0.0;
        out.push(w);
    }
    for c in &d.children {
        wraps(c, out);
    }
}

/// Rule 5's referee, independent of the flag's computation: for each
/// generated wrap whose flag (`flag`) says its width reads no height, its
/// width as a fresh tree (nothing cached) laid out at three known heights,
/// in two widths of space, must be one width. Where it is not, what was
/// found.
fn wrap_referee(seeds: u64, flag: &dyn Fn(&N, &Desc) -> bool) -> (Option<String>, usize) {
    let mut checked = 0;
    for seed in 0..seeds {
        let mut found = Vec::new();
        wraps(&seeded(seed).0, &mut found);
        for w in found {
            let mut n = build(&w);
            n.recount();
            if flag(&n, &w) {
                continue;
            }
            checked += 1;
            for width in [AvailableSpace::MaxContent, AvailableSpace::Definite(100.0)] {
                let at: Vec<f32> = [15.0, 45.0, 300.0]
                    .iter()
                    .map(|&h| {
                        let mut n = build(&w);
                        n.style.size.height = length(h);
                        n.recount();
                        n.compute_root(
                            Size {
                                width,
                                height: AvailableSpace::Definite(h),
                            },
                            &mut Count::default(),
                            SEQUENTIAL,
                        );
                        n.layout().size.width
                    })
                    .collect();
                if at.iter().any(|&x| (x - at[0]).abs() > 0.01) {
                    return (
                        Some(format!(
                            "seed {seed}: a {:?} said to read no height is {at:?} wide at heights 15, 45, 300 in {width:?}\n{w:?}",
                            w.css_kind
                        )),
                        checked,
                    );
                }
            }
        }
    }
    (None, checked)
}

/// Rule 5: a wrap whose flag says its width reads no height has one width
/// at every height (the referee, on the generator's wraps).
#[test]
fn a_wrap_said_to_read_no_height_has_one_width_at_every_height() {
    let seeds = if cfg!(debug_assertions) { 600 } else { 3000 };
    let (found, checked) = wrap_referee(seeds, &|n, _| n.width_reads_height());
    assert_eq!(found, None);
    assert!(checked > 20, "only {checked} wraps read no height");
}

/// The referee's proof: told that every column-wrap reads no height (a
/// deliberately broken flag), it finds one whose width does.
#[test]
fn the_wrap_referee_catches_a_column_wrap_said_to_read_no_height() {
    let broken = |n: &N, d: &Desc| d.css_kind != Css::ColumnWrap && n.width_reads_height();
    let (found, _) = wrap_referee(600, &broken);
    assert!(
        found.as_ref().is_some_and(|f| f.contains("ColumnWrap")),
        "a broken flag passed: {found:?}"
    );
}

/// Every leaf with a ratio in `d`, as standalone descriptions.
fn ratio_leaves(d: &Desc, out: &mut Vec<Desc>) {
    if d.children.is_empty() && d.ratio.is_some() && !d.hidden {
        let mut l = d.clone();
        l.item = Item::default();
        l.margin = 0.0;
        out.push(l);
    }
    for c in &d.children {
        ratio_leaves(c, out);
    }
}

/// Issue 91's referee, independent of the flags' computation: for each
/// generated ratio leaf whose flag for a sizing mode (`flags`: its
/// inherent size's, its content size's) says its width reads no height,
/// its width as the leaf's own algorithm (`compute_leaf`, no cache) gives
/// it, asked its width alone at three known heights in that mode in two
/// widths of space, must be one width. Where it is not, what was found;
/// and how many leaves were checked in each mode.
fn leaf_referee(seeds: u64, flags: &dyn Fn(&N, &Desc) -> (bool, bool)) -> (Option<String>, [usize; 2]) {
    let mut checked = [0; 2];
    for seed in 0..seeds {
        let mut found = Vec::new();
        ratio_leaves(&seeded(seed).0, &mut found);
        for l in found {
            let mut n = build(&l);
            n.recount();
            let (inherent, content) = flags(&n, &l);
            let style = style_of(&l);
            let leaf = leaf_of(&l);
            for (i, (reads, mode)) in [
                (inherent, taffy::SizingMode::InherentSize),
                (content, taffy::SizingMode::ContentSize),
            ]
            .into_iter()
            .enumerate()
            {
                if reads {
                    continue;
                }
                checked[i] += 1;
                for width in [AvailableSpace::MaxContent, AvailableSpace::Definite(100.0)] {
                    let at: Vec<f32> = [15.0, 45.0, 300.0]
                        .iter()
                        .map(|&h| {
                            let input = taffy::LayoutInput {
                                run_mode: taffy::RunMode::ComputeSize,
                                sizing_mode: mode,
                                axis: taffy::RequestedAxis::Horizontal,
                                known_dimensions: Size {
                                    width: None,
                                    height: Some(h),
                                },
                                known_dimensions_are_definite: Size {
                                    width: true,
                                    height: true,
                                },
                                parent_size: Size::NONE,
                                available_space: Size {
                                    width,
                                    height: AvailableSpace::Definite(h),
                                },
                                vertical_margins_are_collapsible: Line::FALSE,
                            };
                            gui::layout::engine::compute_leaf(
                                input,
                                &style,
                                |_, _| 0.0,
                                false,
                                |known, available| {
                                    leaf.as_ref().map_or(Measured::size(Size::ZERO), |m| {
                                        m.measure(&mut Count::default(), known, available)
                                    })
                                },
                            )
                            .size
                            .width
                        })
                        .collect();
                    if at.iter().any(|&x| (x - at[0]).abs() > 0.01) {
                        return (
                            Some(format!(
                                "seed {seed}: a ratio leaf said to read no height in {mode:?} is {at:?} wide at \
                                 heights 15, 45, 300 in {width:?}\n{l:?}"
                            )),
                            checked,
                        );
                    }
                }
            }
        }
    }
    (None, checked)
}

/// Issue 91: a ratio leaf whose style sets its width as a length reads no
/// height for its width in a question of its inherent size, and every leaf
/// a flag says reads none has one width at every height in that mode (the
/// referee, on the generator's ratio leaves).
#[test]
fn a_ratio_leaf_said_to_read_no_height_has_one_width_at_every_height() {
    let seeds = if cfg!(debug_assertions) { 600 } else { 3000 };
    let (found, checked) = leaf_referee(seeds, &|n, _| (n.width_reads_height(), n.content_width_reads_height()));
    assert_eq!(found, None);
    assert!(
        checked[0] > 20,
        "only {} ratio leaves read no height in their inherent size",
        checked[0]
    );
}

/// The referee's proof: told that a ratio leaf with a length width reads
/// no height in its content size too (a deliberately broken flag: its
/// style's size is not read there), it finds one whose width does.
#[test]
fn the_leaf_referee_catches_a_content_size_said_to_read_no_height() {
    let broken = |n: &N, _: &Desc| (n.width_reads_height(), n.width_reads_height());
    let (found, _) = leaf_referee(600, &broken);
    assert!(
        found.as_ref().is_some_and(|f| f.contains("ContentSize")),
        "a broken flag passed: {found:?}"
    );
}

/// Issue 91: a ratio leaf with a length width under a typed row below a
/// CSS container is held to the strict per-height counts (its width reads
/// no height there), passes them, and its boxes equal a cold rebuild.
#[test]
fn a_ratio_leaf_with_a_length_width_passes_the_strict_counts() {
    let make = || {
        flex_row(vec![N::row(Style::default(), |r| {
            r.fill(
                1.0,
                N::new(
                    Style {
                        aspect_ratio: Some(2.0),
                        size: Size {
                            width: length(40.0),
                            height: auto(),
                        },
                        ..Style::default()
                    },
                    Some(Leaf::Text("ab cd".to_owned())),
                ),
            );
            r.hug(text("x y"));
        })])
    };
    for width in [AvailableSpace::Definite(300.0), AvailableSpace::MaxContent] {
        for height in [AvailableSpace::Definite(200.0), AvailableSpace::MaxContent] {
            let space = Size { width, height };
            for s in FOUR {
                let mut n = make();
                n.recount();
                assert!(!n.children[0].children[0].width_reads_height());
                assert!(n.children[0].children[0].content_width_reads_height());
                n.compute_root(space, &mut Count::default(), s);
                let faults = check_passes(&n);
                assert!(faults.is_empty(), "{space:?} {s:?}: {faults:?}");
                let mut cold = make();
                cold.recount();
                with_precision(Precision::Off, || {
                    cold.compute_root(space, &mut Count::default(), SEQUENTIAL);
                });
                assert_eq!(engine_boxes(&n), engine_boxes(&cold), "{space:?} {s:?}");
            }
            assert_eq!(same_work(&make, space).0, None, "{space:?}");
        }
    }
}

/// Rule 5: a row-wrap of texts reads no height for its width (the
/// single-line row's rule): a typed root above it is probed at its
/// min-content once, not once per height.
#[test]
fn a_wrap_row_of_text_reads_no_height_for_its_width() {
    let make = || {
        flex_row(vec![N::row(Style::default(), |r| {
            r.fill(1.0, wrap_row(vec![text("one two"), text("three four"), text("five")]));
        })])
    };
    let wrap = |n: &N| -> bool { n.children[0].children[0].width_reads_height() };
    let mut n = make();
    n.recount();
    n.compute_root(
        Size {
            width: AvailableSpace::Definite(120.0),
            height: AvailableSpace::Definite(200.0),
        },
        &mut Count::default(),
        SEQUENTIAL,
    );
    assert!(!wrap(&n), "a row-wrap of texts reads no height for its width");
    assert!(check_passes(&n).is_empty(), "{:?}", check_passes(&n));
    if cfg!(debug_assertions) {
        let p = n.children[0].passes();
        assert!(p.min_content <= 1, "{p:?}");
    }
}

// ── The bridge region scales (D105) ──────────────────────────────────────────

/// What a cold pass of a tree costs per node on `schedule`: cache misses
/// (runs of a node's algorithm) and leaf measures, each over the nodes.
fn per_node(mut n: N, schedule: Schedule) -> (f64, f64, u64, u64, u32) {
    n.recount();
    let nodes = n.count();
    let stats = n.compute_root(
        Size {
            width: AvailableSpace::Definite(400.0),
            height: AvailableSpace::MaxContent,
        },
        &mut Count::default(),
        schedule,
    );
    let per = |v: u64| v as f64 / f64::from(nodes);
    (
        per(stats.misses),
        per(stats.measures),
        stats.misses,
        stats.measures,
        nodes,
    )
}

/// Text `i` of a shape: lengths vary, so siblings are asked apart.
fn label(i: usize) -> String {
    "word ".repeat(1 + i % 7)
}

/// A named shape built `n` siblings wide.
type Shape = (&'static str, fn(usize) -> N);

/// The bridge region's shapes, `n` siblings wide: typed under CSS and CSS
/// under typed, rows and columns, and the block column with a margin of
/// the r4 review (a batched block's answer carries its margin).
fn wide_shapes() -> Vec<Shape> {
    vec![
        ("css column > typed rows", |n| {
            flex_column(
                (0..n)
                    .map(|i| {
                        N::row(Style::default(), |r| {
                            r.hug(text(&label(i)));
                            r.fill(1.0, text(&label(i + 3)));
                        })
                    })
                    .collect(),
            )
        }),
        ("css row > typed columns", |n| {
            flex_row(
                (0..n)
                    .map(|i| {
                        N::column(Style::default(), |c| {
                            c.hug(text(&label(i)));
                            c.hug(text(&label(i + 1)));
                        })
                    })
                    .collect(),
            )
        }),
        ("grid > typed rows", |n| {
            auto_grid(
                (0..n)
                    .map(|i| {
                        N::row(Style::default(), |r| {
                            r.fit(1.0, text(&label(i)));
                        })
                    })
                    .collect(),
            )
        }),
        ("typed column > css rows", |n| {
            N::column(Style::default(), |c| {
                for i in 0..n {
                    c.hug(flex_row(vec![text(&label(i)), text(&label(i + 2))]));
                }
            })
        }),
        ("typed row > css columns", |n| {
            N::row(Style::default(), |r| {
                for i in 0..n {
                    r.fit(1.0, flex_column(vec![text(&label(i)), text(&label(i + 4))]));
                }
            })
        }),
        // The r4 review (Claude): a typed root measured at 4 finite widths.
        ("grid(auto 1fr) > row-wrap > typed rows", |n| {
            css_box(
                Style {
                    display: Display::Grid,
                    grid_template_columns: vec![auto(), fr(1.0)],
                    ..Style::default()
                },
                vec![
                    text("side"),
                    css_box(
                        Style {
                            display: Display::Flex,
                            flex_wrap: FlexWrap::Wrap,
                            ..Style::default()
                        },
                        (0..n)
                            .map(|i| {
                                N::row(Style::default(), |r| {
                                    r.fit(1.0, text(&label(i)));
                                })
                            })
                            .collect(),
                    ),
                ],
            )
        }),
        // The r4 review (Claude): a typed root laid out twice in one pass.
        ("column-wrap with aspect-ratio > typed rows", |n| {
            css_box(
                Style {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Column,
                    flex_wrap: FlexWrap::Wrap,
                    aspect_ratio: Some(2.0),
                    ..Style::default()
                },
                (0..n)
                    .map(|i| {
                        N::row(Style::default(), |r| {
                            r.hug(text(&label(i)));
                        })
                    })
                    .collect(),
            )
        }),
        ("css column > blocks with margin-top 1 > typed rows", |n| {
            flex_column(
                (0..n)
                    .map(|i| {
                        css_box(
                            Style {
                                display: Display::Block,
                                margin: Rect {
                                    left: zero(),
                                    right: zero(),
                                    top: length(1.0),
                                    bottom: zero(),
                                },
                                ..Style::default()
                            },
                            vec![N::row(Style::default(), |r| {
                                r.hug(text(&label(i)));
                            })],
                        )
                    })
                    .collect(),
            )
        }),
    ]
}

/// A chain `depth` levels deep, typed and CSS levels alternating from
/// `typed_first`, each level holding a text beside the next; each CSS level is
/// built by `css` from the level below and a side text.
fn chain_of(depth: usize, typed_first: bool, css: fn(Vec<N>) -> N) -> N {
    labelled_chain(depth, typed_first, css, label)
}

fn labelled_chain(depth: usize, typed_first: bool, css: fn(Vec<N>) -> N, label: fn(usize) -> String) -> N {
    let mut n = text(&label(depth));
    for level in 0..depth {
        let typed = (level % 2 == 0) == typed_first;
        let side = text(&label(level));
        n = if typed {
            N::row(Style::default(), |r| {
                r.hug(side);
                r.fill(1.0, n);
            })
        } else {
            css(vec![n, side])
        };
    }
    n
}

/// A grid of `auto 1fr` columns.
fn auto_fr_grid(kids: Vec<N>) -> N {
    css_box(
        Style {
            display: Display::Grid,
            grid_template_columns: vec![auto(), fr(1.0)],
            ..Style::default()
        },
        kids,
    )
}

/// A grid of `1fr 2fr` columns.
fn fr_grid(kids: Vec<N>) -> N {
    css_box(
        Style {
            display: Display::Grid,
            grid_template_columns: vec![fr(1.0), fr(2.0)],
            ..Style::default()
        },
        kids,
    )
}

/// A flex column with `aspect-ratio: 2`.
fn ratio_column(kids: Vec<N>) -> N {
    css_box(
        Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            aspect_ratio: Some(2.0),
            ..Style::default()
        },
        kids,
    )
}

/// A named CSS level of a [`chain_of`].
type CssLevel = (&'static str, fn(Vec<N>) -> N);

/// The seed scan's chain shapes (D397 (d), docs/m10/l2-counts-c-seedscan.txt),
/// each CSS level of a [`chain_of`]: a grid with `auto` or `fr` tracks over
/// a flex chain, a flex-only chain three deep, a wrap (the CSS ratio is
/// [`RATIO_CHAIN`], issue 1085).
fn scan_chains() -> Vec<CssLevel> {
    vec![
        ("grid(auto 1fr) > flex column > flex column", |kids| {
            auto_fr_grid(vec![flex_column(vec![flex_column(kids)])])
        }),
        ("fr grid > flex row > flex column", |kids| {
            fr_grid(vec![flex_row(vec![flex_column(kids)])])
        }),
        ("flex column > flex row > flex column", |kids| {
            flex_column(vec![flex_row(vec![flex_column(kids)])])
        }),
        ("row-wrap", wrap_row),
    ]
}

/// The seed scan's chain with a CSS ratio above (D397 (d)), apart from
/// [`scan_chains`]: its work per node grows with depth (issue 1085,
/// [`issue_1085_a_css_ratio_chain_keeps_constant_work_per_node_in_depth`]).
const RATIO_CHAIN: CssLevel = ("flex column with aspect-ratio > flex column", |kids| {
    ratio_column(vec![flex_column(kids)])
});

#[test]
fn ima_trace_steady_pass_has_no_questions() {
    let mut tree = chain_of(8, false, RATIO_CHAIN.1);
    let mut traced = chain_of(8, false, RATIO_CHAIN.1);
    let space = Size {
        width: AvailableSpace::Definite(400.0),
        height: AvailableSpace::MaxContent,
    };
    tree.recount();
    traced.recount();
    traced.trace_questions();
    let run = |n: &mut N| n.compute_root(space, &mut Count::default(), SEQUENTIAL);
    assert_eq!(run(&mut tree), run(&mut traced));
    assert_eq!(engine_boxes(&tree), engine_boxes(&traced));
    assert!(tree.questions().is_empty());
    if cfg!(debug_assertions) {
        assert_eq!(tree.passes().layouts, 1);
    } else {
        assert_eq!(tree.edge_work(), (0, 0));
    }
    assert_eq!(
        traced
            .questions()
            .iter()
            .filter(|q| q.ran && q.kind() == QuestionKind::Layout)
            .count(),
        1
    );
    assert!(traced.children[0].questions().iter().any(|q| q.caller.is_some()));
    assert_eq!(run(&mut traced).calls, 0);
    assert_eq!(run(&mut tree).calls, 0);
    assert!(traced.questions().is_empty());
    assert_eq!(tree.passes().layouts, 0);
}

fn probe(w: f32, h: f32) -> taffy::LayoutInput {
    taffy::LayoutInput {
        run_mode: taffy::RunMode::ComputeSize,
        axis: taffy::RequestedAxis::Both,
        sizing_mode: taffy::SizingMode::InherentSize,
        known_dimensions: Size {
            width: Some(w),
            height: None,
        },
        available_space: Size {
            width: AvailableSpace::Definite(w),
            height: AvailableSpace::Definite(h),
        },
        ..taffy::LayoutInput::HIDDEN
    }
}

fn ima_answer(mut node: N, p: taffy::LayoutInput) -> ima::Cold {
    ima_answer_on(&mut node, p, true)
}

fn ima_answer_on(node: &mut N, p: taffy::LayoutInput, lines: bool) -> ima::Cold {
    let output = cold_answer(node, p, lines, &mut Count::default());
    let mut boxes = Vec::new();
    if p.run_mode != taffy::RunMode::ComputeSize {
        placement_bits(&node.children, &mut boxes);
    }
    ima::Cold { output, boxes }
}

fn placement_bits(nodes: &[N], out: &mut Vec<u32>) {
    for child in nodes {
        let l = child.layout();
        out.push(l.order);
        out.extend(
            [
                l.location.x,
                l.location.y,
                l.size.width,
                l.size.height,
                l.scrollbar_size.width,
                l.scrollbar_size.height,
            ]
            .map(f32::to_bits),
        );
        for r in [l.margin, l.border, l.padding, l.scrollable_overflow_rect] {
            out.extend([r.left, r.right, r.top, r.bottom].map(f32::to_bits));
        }
        let (x, y) = child.scroll_reversed();
        out.extend([u32::from(x), u32::from(y)]);
        placement_bits(&child.children, out);
    }
}

fn ima_leaf(variant: TraceVariant, asks: &[taffy::LayoutInput]) -> ima::Findings {
    let make = || text("one two three four");
    let mut n = make();
    n.recount();
    n.trace_questions();
    n.trace_variant(variant);
    n.question_pass(&mut |n| {
        for &p in asks {
            trace_ask(n, p, &mut Count::default());
        }
    });
    ima::inspect(n.questions(), |p, lines| ima_answer_on(&mut make(), p, lines))
}

fn review_answers(make: impl Fn() -> N, asks: &[taffy::LayoutInput]) -> ima::Findings {
    let mut n = make();
    n.recount();
    n.trace_questions();
    n.question_pass(&mut |n| {
        for &p in asks {
            trace_ask(n, p, &mut Count::default());
        }
    });
    ima::inspect(n.questions(), |p, lines| ima_answer_on(&mut make(), p, lines))
}

#[test]
fn ima_trace_review_hidden_placement() {
    let make = || flex_column(vec![sized(50.0, 10.0)]);
    let result = review_answers(make, &[taffy::LayoutInput::HIDDEN]);
    assert_eq!(result.merges, 0, "{result:?}");
}

#[test]
fn ima_trace_review_derived_hit() {
    let base = taffy::LayoutInput {
        known_dimensions: Size {
            width: None,
            height: None,
        },
        available_space: Size {
            width: AvailableSpace::MaxContent,
            height: AvailableSpace::MaxContent,
        },
        ..probe(400.0, 100.0)
    };
    let mut fixed = base;
    fixed.known_dimensions.height = Some(20.0);
    for (mode, expected) in [(Precision::On, 0), (Precision::Broken, 1)] {
        let make = || N::new(Style::default(), Some(Leaf::Tall("ab cd ef gh".into())));
        with_precision(mode, || {
            let result = review_answers(make, &[base, fixed]);
            assert_eq!(result.merges, expected, "{result:?}");

            // Seed 250 introduces the same derived hit after a horizontal
            // question and a both-axis probe with zero available width.
            let horizontal = taffy::LayoutInput {
                axis: taffy::RequestedAxis::Horizontal,
                ..base
            };
            let mut at_zero = base;
            at_zero.available_space.width = AvailableSpace::Definite(0.0);
            let at_height = taffy::LayoutInput {
                known_dimensions: fixed.known_dimensions,
                ..at_zero
            };
            let result = review_answers(make, &[horizontal, at_zero, at_height]);
            assert_eq!(result.merges, expected, "seed 250: {result:?}");

            // The entry may have been populated before tracing this pass.
            let mut n = make();
            n.recount();
            n.question_pass(&mut |n| {
                trace_ask(n, base, &mut Count::default());
            });
            n.trace_questions();
            n.question_pass(&mut |n| {
                trace_ask(n, fixed, &mut Count::default());
            });
            let [hit] = n.questions() else { panic!("one delivery") };
            assert_eq!(hit.ran, expected == 0);
            if !hit.ran {
                assert!(same_request(&hit.source, &base));
                assert_eq!(f32::from_bits(hit.answer.size[0]), 21.0);
            }
            let result = ima::inspect(n.questions(), |p, lines| ima_answer_on(&mut make(), p, lines));
            assert_eq!(result.merges, expected, "{result:?}");
        });
    }
}

#[test]
fn ima_trace_review_sound_width_probe() {
    let width = |h| taffy::LayoutInput {
        axis: taffy::RequestedAxis::Horizontal,
        known_dimensions: Size {
            width: None,
            height: Some(h),
        },
        ..probe(50.0, h)
    };
    let result = review_answers(|| sized(50.0, 10.0), &[width(100.0), width(200.0)]);
    assert_eq!(result.merges, 0, "{result:?}");
}

fn intrinsic_input(width: AvailableSpace, height: f32) -> taffy::LayoutInput {
    taffy::LayoutInput {
        axis: taffy::RequestedAxis::Horizontal,
        known_dimensions: Size::NONE,
        available_space: Size {
            width,
            height: AvailableSpace::Definite(height),
        },
        ..probe(0., height)
    }
}

fn intrinsic_runs(n: &N) -> (usize, usize) {
    let mut pairs = 0_usize;
    let mut others = 0;
    for q in n.questions().iter().filter(|q| q.ran) {
        if q.raw.axis == taffy::RequestedAxis::Horizontal && q.raw.run_mode == taffy::RunMode::ComputeSize {
            pairs += 1;
        } else {
            others += 1;
        }
    }
    let mut extra = pairs.saturating_sub(1);
    for child in &n.children {
        let (duplicates, sizes) = intrinsic_runs(child);
        extra += duplicates;
        others += sizes;
    }
    (extra, others)
}

// Vary keyword order, available height and fit width independently. A
// fresh subtree would have the same wrong cost, so count executions too.
fn intrinsic_generator(variant: TraceVariant) -> (usize, usize) {
    use AvailableSpace::{Definite, MaxContent, MinContent};
    let mut faults = (0, 0);
    for seed in 1..=12 {
        let mut rng = Rng(seed);
        let floor = rng.below(10) as f32;
        let mut tree = css_box(
            Style {
                display: Display::Block,
                ..padded(2.)
            },
            vec![
                N::row(Style::default(), |r| {
                    r.hug(text("ab cd"));
                    r.fit(1., text("one two")).min(floor);
                }),
                sized(15., 20.),
            ],
        );
        tree.recount();
        tree.trace_questions();
        tree.trace_variant(variant);
        let mut probes = [(MinContent, 39. + floor), (MaxContent, 88.), (Definite(60.), 60.)];
        probes.rotate_left(rng.below(3));
        tree.question_pass(&mut |n| {
            for (i, (space, expected)) in probes.into_iter().enumerate() {
                let p = intrinsic_input(space, 20. * i as f32);
                assert_eq!(trace_ask(n, p, &mut Count::default()).size.width, expected);
            }
        });
        assert!(tree.questions().iter().any(|q| q.ran));
        let (extra, sizes) = intrinsic_runs(&tree);
        faults.0 += extra;
        faults.1 += sizes;
    }
    faults
}

#[test]
fn intrinsic_pair_runs_once_across_keywords_and_heights() {
    assert_eq!(intrinsic_generator(TraceVariant::Normal), (0, 0));
}

#[test]
fn intrinsic_generator_catches_layout_and_height_key() {
    assert!(intrinsic_generator(TraceVariant::IntrinsicHeight).0 > 0);
    assert!(intrinsic_generator(TraceVariant::IntrinsicLayout).1 > 0);
}

#[test]
fn intrinsic_keyword_is_exact_before_measure_lookup() {
    let mut n = typed_part();
    n.recount();
    n.trace_questions();
    n.question_pass(&mut |n| {
        let p = taffy::LayoutInput {
            axis: taffy::RequestedAxis::Both,
            ..intrinsic_input(AvailableSpace::MinContent, 80.)
        };
        let first = trace_ask(n, p, &mut Count::default());
        let second = trace_ask(n, probe(35., 80.), &mut Count::default());
        assert_eq!(first.size, second.size);
        assert_eq!(first.baselines, second.baselines);
        assert!(!n.questions().last().expect("exact delivery").ran);
    });
}

#[test]
fn intrinsic_pair_invalidates_on_a_descendant_edit() {
    let mut n = typed_part();
    n.recount();
    let ask = |n: &mut N| {
        n.trace_questions();
        n.question_pass(&mut |n| {
            for space in [AvailableSpace::MaxContent, AvailableSpace::MinContent] {
                trace_ask(n, intrinsic_input(space, 0.), &mut Count::default());
            }
        });
        assert_eq!(intrinsic_runs(n), (0, 0));
        n.questions()
            .iter()
            .map(|q| f32::from_bits(q.answer.size[0]))
            .collect::<Vec<_>>()
    };
    assert_eq!(ask(&mut n), [126., 35.]);
    n.children[0].leaf = Some(Leaf::Text("x".into()));
    let change = n.children[0].settle(false, true, Change::None);
    n.settle_child(0, change);
    assert_eq!(ask(&mut n), [98., 7.]);
}

#[test]
fn intrinsic_flex_contributions_resolve_before_placement() {
    for wrap in [FlexWrap::NoWrap, FlexWrap::Wrap] {
        let mut n = css_box(
            Style {
                display: Display::Flex,
                flex_direction: FlexDirection::Row,
                flex_wrap: wrap,
                gap: Size {
                    width: length(5.),
                    height: length(0.),
                },
                ..Style::default()
            },
            vec![text("ab cd"), text("abc def")],
        );
        n.trace_questions();
        n.question_pass(&mut |n| {
            let min = if wrap == FlexWrap::Wrap { 21. } else { 40. };
            for (space, expected) in [(AvailableSpace::MinContent, min), (AvailableSpace::MaxContent, 89.)] {
                assert_eq!(
                    trace_ask(n, intrinsic_input(space, 30.), &mut Count::default())
                        .size
                        .width,
                    expected
                );
            }
            assert_eq!(intrinsic_runs(n), (0, 0));
            let place = taffy::LayoutInput {
                axis: taffy::RequestedAxis::Both,
                run_mode: taffy::RunMode::PerformLayout,
                ..intrinsic_input(AvailableSpace::MaxContent, 30.)
            };
            assert_eq!(trace_ask(n, place, &mut Count::default()).size.width, 89.);
            assert_eq!(
                n.questions().last().expect("placed").projected.known_dimensions.width,
                Some(89.)
            );
        });
    }
}

#[test]
fn intrinsic_width_never_asks_for_a_line_height() {
    let mut n = flex_column(vec![typed_part(), text("ab cd")]);
    n.recount();
    n.trace_questions();
    n.question_pass(&mut |n| {
        let p = intrinsic_input(AvailableSpace::MaxContent, 100.);
        assert_eq!(trace_ask(n, p, &mut Count::default()).size.width, 126.);
    });
    assert_eq!(intrinsic_runs(&n), (0, 0));
}

#[test]
fn intrinsic_wrapping_column_sums_line_widths_at_its_own_height() {
    let mut n = css_box(
        Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            flex_wrap: FlexWrap::Wrap,
            gap: Size {
                width: length(4.),
                height: length(0.),
            },
            ..Style::default()
        },
        vec![sized(20., 20.), sized(30., 20.)],
    );
    n.trace_questions();
    n.question_pass(&mut |n| {
        for (height, widest) in [(25., 54.), (40., 30.), (25., 54.)] {
            for (space, expected) in [(AvailableSpace::MinContent, 30.), (AvailableSpace::MaxContent, widest)] {
                let mut p = intrinsic_input(space, 100.);
                p.known_dimensions.height = Some(height);
                assert_eq!(trace_ask(n, p, &mut Count::default()).size.width, expected);
            }
        }
        assert_eq!(n.questions().iter().filter(|q| q.ran).count(), 2);
        for child in &n.children {
            assert!(child.questions().iter().all(|q| q.kind() != QuestionKind::Layout));
        }
    });
}

#[test]
fn intrinsic_inline_uses_the_corresponding_atomic_contribution() {
    struct Inline;
    impl Measure for Inline {
        type Cx = Count;
        fn measure(&self, _: &mut Count, _: Size<Option<f32>>, space: Size<AvailableSpace>) -> Measured {
            text_size("abc def", space.width).into()
        }
        fn measure_inline(
            &self,
            _: &mut Count,
            _: Size<Option<f32>>,
            _: Size<AvailableSpace>,
            boxes: &[gui::layout::engine::InlineBox],
        ) -> Measured {
            Size {
                width: boxes[0].width,
                height: 20.,
            }
            .into()
        }
    }
    let mut n = Node::<Style, _>::new(Style::default(), Some(Inline));
    n.children.push(Node::new(Style::default(), Some(Inline)));
    n.recount();
    n.trace_questions();
    n.question_pass(&mut |n| {
        for (space, expected) in [(AvailableSpace::MinContent, 21.), (AvailableSpace::MaxContent, 49.)] {
            assert_eq!(
                trace_ask(n, intrinsic_input(space, 0.), &mut Count::default())
                    .size
                    .width,
                expected
            );
        }
        assert_eq!(n.children[0].questions().iter().filter(|q| q.ran).count(), 1);
        assert!(
            n.children[0]
                .questions()
                .iter()
                .all(|q| q.kind() == QuestionKind::Intrinsic)
        );
    });
}

#[test]
fn intrinsic_grid_columns_skip_baseline_placement() {
    let mut n = css_box(
        Style {
            display: Display::Grid,
            align_items: AlignItems::BASELINE,
            grid_template_columns: vec![auto(), auto()],
            ..Style::default()
        },
        vec![text("abc def"), text("ab")],
    );
    n.recount();
    n.trace_questions();
    n.question_pass(&mut |n| {
        for (space, expected) in [(AvailableSpace::MinContent, 35.), (AvailableSpace::MaxContent, 63.)] {
            assert_eq!(
                trace_ask(n, intrinsic_input(space, 0.), &mut Count::default())
                    .size
                    .width,
                expected
            );
        }
    });
    assert_eq!(intrinsic_runs(&n), (0, 0));
}

#[test]
fn intrinsic_block_uses_height_only_when_a_child_consumes_it() {
    for tall in [false, true] {
        let leaf = if tall {
            Leaf::Tall("ab cd ef gh".into())
        } else {
            Leaf::Text("ab cd ef gh".into())
        };
        let mut n = css_box(
            Style {
                display: Display::Block,
                ..Style::default()
            },
            vec![N::new(
                Style {
                    size: Size {
                        width: auto(),
                        height: percent(1.),
                    },
                    ..Style::default()
                },
                Some(leaf),
            )],
        );
        n.recount();
        n.trace_questions();
        n.question_pass(&mut |n| {
            for h in [20., 80., 20.] {
                let mut p = intrinsic_input(AvailableSpace::MaxContent, h);
                p.known_dimensions.height = Some(h);
                let expected = if tall { if h == 20. { 84. } else { 21. } } else { 77. };
                assert_eq!(trace_ask(n, p, &mut Count::default()).size.width, expected);
            }
        });
        assert_eq!(n.questions().iter().filter(|q| q.ran).count(), if tall { 2 } else { 1 });
    }
}

#[test]
fn ima_trace_review_observer_modes() {
    let mut n = text("word");
    n.recount();
    n.trace_questions();
    let a = probe(400.0, 100.0);
    let b = taffy::LayoutInput {
        sizing_mode: taffy::SizingMode::ContentSize,
        ..a
    };
    n.question_pass(&mut |n| {
        for p in [a, b] {
            trace_ask(n, p, &mut Count::default());
        }
        assert!(matches!(n.questions(), [x, y] if x.ran && y.ran
            && same_request(&x.raw, &a) && same_request(&y.raw, &b)));
        // Only debug builds keep the legacy D397 counters. The trace
        // records actual requests and executions in both profiles.
        if cfg!(debug_assertions) {
            assert_eq!(n.passes().measures(), 2);
            assert_eq!(n.passes().fault(gui::layout::engine::Bound::Strict, false), None);
        }
        trace_ask(n, a, &mut Count::default());
        assert!(!n.passes().repeated());
        assert!(!n.questions()[2].ran, "a mode switch may not evict a probe");
    });
}

#[test]
fn ima_trace_review_distinct_available_widths() {
    let mut n = text("word");
    n.recount();
    n.trace_questions();
    n.trace_variant(TraceVariant::Uncached);
    let a = probe(40.0, 100.0);
    let mut b = a;
    b.available_space.width = AvailableSpace::Definite(80.0);
    // D430: the cold observer judges raw identities. The live D397
    // cell deliberately merges available widths under a known width.
    with_precision(Precision::Off, || {
        n.question_pass(&mut |n| {
            for p in [a, b] {
                trace_ask(n, p, &mut Count::default());
            }
            assert!(matches!(n.questions(), [x, y] if x.ran && y.ran
                && same_request(&x.raw, &a) && same_request(&y.raw, &b)
                && !same_request(&x.raw, &y.raw)));
            if cfg!(debug_assertions) {
                assert_eq!(n.passes().measures(), 2);
                assert!(!n.passes().repeated());
            }
            trace_ask(n, a, &mut Count::default());
            assert!(matches!(n.questions(), [x, _, z] if z.ran && same_request(&x.raw, &z.raw)));
            if cfg!(debug_assertions) {
                assert!(n.passes().repeated());
            }
        })
    });
}

#[test]
fn ima_trace_review_integer_resolution() {
    for noisy in [8, 16, 32, 64] {
        let samples = [8, 16, 32, 64].map(|d| (d, d as u32, 5 + 30 * d + usize::from(d == noisy)));
        let (_, per_node, marginal) = ima::complexity(&samples);
        assert!(per_node <= 0.0 && marginal <= 0.0, "{samples:?} {per_node} {marginal}");
    }
}

#[test]
fn ima_trace_variant_drop_read_width() {
    let asks = [probe(35.0, 100.0), probe(175.0, 100.0)];
    assert_eq!(ima_leaf(TraceVariant::Normal, &asks).merges, 0);
    assert_eq!(ima_leaf(TraceVariant::DropWidth, &asks).merges, 2);
}

#[test]
fn ima_trace_variant_eviction() {
    let asks = [probe(35.0, 100.0), probe(175.0, 100.0), probe(35.0, 100.0)];
    assert_eq!(ima_leaf(TraceVariant::Normal, &asks).repeats, 0);
    assert_eq!(ima_leaf(TraceVariant::Evict, &asks).repeats, 1);
}

#[test]
fn ima_trace_variant_unused_height() {
    let asks = [probe(35.0, 100.0), probe(35.0, 200.0)];
    assert_eq!(ima_leaf(TraceVariant::Normal, &asks).splits, 0);
    assert_eq!(ima_leaf(TraceVariant::KeyHeight, &asks).splits, 1);
}

#[test]
fn baseline_proposals_preserve_lines_without_placing_children() {
    // Class 35. Distances from the border edge, computed without layout.
    let lined = || N::new(Style::default(), Some(Leaf::Lined(7.0)));
    let style = Style {
        padding: Rect {
            top: length(3.0),
            ..Rect::zero()
        },
        ..Style::default()
    };
    let mut proposal = probe(80.0, 40.0);
    proposal.known_dimensions.height = Some(40.0);
    let mut faults = Vec::new();
    for (name, mut node, first) in [
        ("leaf", N::new(style.clone(), Some(Leaf::Lined(7.0))), 8.0),
        (
            "typed column",
            N::column(style.clone(), |c| {
                c.hug(lined());
            }),
            8.0,
        ),
        (
            "typed row",
            N::row(style.clone(), |r| {
                r.hug(lined());
            }),
            8.0,
        ),
        (
            "block",
            css_box(
                Style {
                    display: Display::Block,
                    ..style.clone()
                },
                vec![lined()],
            ),
            8.0,
        ),
        ("flex", css_box(style.clone(), vec![lined()]), 8.0),
        (
            "grid",
            css_box(
                Style {
                    display: Display::Grid,
                    ..style
                },
                vec![lined()],
            ),
            8.0,
        ),
    ] {
        node.recount();
        node.trace_questions();
        node.question_pass(&mut |n| {
            for _ in 0..2 {
                let out = trace_ask(n, proposal, &mut Count::default());
                if out.baselines.first != Some(first) || name == "leaf" && out.baselines.last != Some(10.0) {
                    faults.push(format!("{name}: {:?}", out.baselines));
                }
            }
        });
        assert!(
            node.children
                .iter()
                .all(|c| c.questions().iter().all(|q| q.kind() != QuestionKind::Layout))
        );
    }
    assert!(faults.is_empty(), "{faults:?}");
}

/// A neighbour establishes the line height after the first measurement.
/// Class 35 checks the resolved proposal independently of the dry pass.
#[test]
fn baseline_after_stretch_uses_the_resolved_line_height() {
    let make = || {
        N::row(Style::default(), |row| {
            row.hug(N::column(
                Style {
                    justify_content: JustifyContent::CENTER,
                    ..Style::default()
                },
                |col| {
                    col.hug(N::new(Style::default(), Some(Leaf::Lined(7.0))));
                },
            ));
            row.hug(sized(10.0, 40.0));
        })
    };
    let mut p = probe(80.0, 40.0);
    p.available_space.height = AvailableSpace::MaxContent;
    let measured = ima_answer(make(), p).output;
    p.run_mode = taffy::RunMode::PerformLayout;
    let placed = ima_answer(make(), p).output;
    assert_eq!(placed.baselines.first, Some(21.0));
    assert_eq!(measured.baselines, placed.baselines);
}

/// The same width says nothing about the offset of a centred child.
#[test]
fn baseline_at_a_new_height_must_match_a_fresh_measure() {
    let make = || {
        N::column(
            Style {
                justify_content: JustifyContent::CENTER,
                ..Style::default()
            },
            |c| {
                c.hug(N::new(Style::default(), Some(Leaf::Lined(7.0))));
            },
        )
    };
    let mut a = probe(80.0, 40.0);
    a.known_dimensions.height = Some(20.0);
    let mut b = a;
    b.known_dimensions.height = Some(40.0);
    assert_eq!(ima_answer(make(), b).output.baselines.first, Some(21.0));
    for (mode, expected) in [(Precision::On, 0), (Precision::Broken, 2)] {
        let f = with_precision(mode, || review_answers(make, &[a, b, b]));
        assert_eq!(f.merges, expected, "{mode:?}: {f:?}");
        assert_eq!(f.splits, 0, "different lines are distinct answers: {f:?}");
    }
}

#[test]
fn baseline_generator_catches_a_dropped_answer() {
    let mut rng = Rng(3_000_028);
    for _ in 0..24 {
        let last = rng.pick(&[6.0, 7.0, 8.0]);
        let make = || N::new(Style::default(), Some(Leaf::Lined(last)));
        let p = probe(rng.pick(&[8.0, 16.0, 24.0]), 20.0);
        for (variant, expected) in [(TraceVariant::Normal, 0), (TraceVariant::DropBaseline, 1)] {
            let mut n = make();
            n.recount();
            n.trace_questions();
            n.trace_variant(variant);
            n.question_pass(&mut |n| {
                trace_ask(n, p, &mut Count::default());
                trace_ask(n, p, &mut Count::default());
            });
            let f = ima::inspect(n.questions(), |p, lines| ima_answer_on(&mut make(), p, lines));
            assert_eq!(f.merges, expected, "{f:?}");
        }
    }
}

#[test]
fn baseline_grid_shims_measure_items_before_placement() {
    let mut grid = css_box(
        Style {
            display: Display::Grid,
            grid_template_columns: vec![length(40.0), length(40.0)],
            align_items: AlignItems::BASELINE,
            ..Style::default()
        },
        vec![sized(20.0, 20.0), N::new(Style::default(), Some(Leaf::Lined(7.0)))],
    );
    grid.trace_questions();
    exact(&mut grid, 80.0, 40.0);
    assert_eq!(grid.children[1].layout().location.y + 5.0, 20.0);
    for c in &grid.children {
        assert_eq!(
            c.questions()
                .iter()
                .filter(|q| q.kind() == QuestionKind::Layout)
                .count(),
            1
        );
    }
}

#[test]
fn ima_trace_variant_baseline_layout() {
    let back = set_layout_baseline_probe(true);
    let [(_, mut n), _] = baseline_repros(true);
    n.trace_questions();
    n.recount();
    n.compute_root(ima_space(), &mut Count::default(), SEQUENTIAL);
    fn max_layouts(n: &N) -> usize {
        let layouts = n
            .questions()
            .iter()
            .filter(|q| q.ran && q.raw.run_mode == taffy::RunMode::PerformLayout)
            .count();
        n.children.iter().map(max_layouts).fold(layouts, usize::max)
    }
    set_layout_baseline_probe(back);
    assert!(max_layouts(&n) > 1);
}

fn ima_sample(mut n: N, depth: usize, extra: bool, schedule: Schedule) -> (usize, u32, usize) {
    fn work(n: &mut N, extra: usize) -> usize {
        if let Some(raw) = n.questions().last().map(|q| q.raw) {
            for _ in 0..extra {
                trace_ask(n, raw, &mut Count::default());
            }
        }
        n.questions().len() + n.children.iter_mut().map(|c| work(c, extra)).sum::<usize>()
    }
    n.recount();
    n.trace_questions();
    let mut questions = 0;
    n.question_pass(&mut |n| {
        n.trace_root(ima_space(), &mut Count::default(), schedule);
        questions = work(n, if extra { depth / 16 } else { 0 });
    });
    (depth, n.count(), questions)
}

#[test]
fn ima_trace_fixed_columns_keep_the_same_marginal_work() {
    let column = |kids| {
        css_box(
            Style {
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                size: Size {
                    width: length(400.0),
                    height: length(48.0),
                },
                ..Style::default()
            },
            kids,
        )
    };
    let samples = ima_depth_samples(column, true, false, SEQUENTIAL);
    let (total, per_node, marginal) = ima::complexity(&samples);
    assert!(
        per_node == 0.0 && marginal == 0.0,
        "fixed columns {samples:?}: {total}, {per_node}, {marginal}"
    );
}

#[test]
fn ima_trace_sibling_slope() {
    let samples = [10, 100, 1000].map(|width| {
        let n = flex_column((0..width).map(|_| text("word")).collect());
        ima_sample(n, width, false, SEQUENTIAL)
    });
    let (slope, per_node, growth) = ima::complexity(&samples);
    eprintln!(
        "siblings {samples:?}, questions per added node {slope}, per-node slope {per_node}, marginal growth {growth}"
    );
    assert!(per_node == 0.0 && growth == 0.0);
}

fn ima_depth_samples(level: fn(Vec<N>) -> N, typed_first: bool, extra: bool, s: Schedule) -> [(usize, u32, usize); 4] {
    [8, 16, 32, 64].map(|d| {
        ima_sample(
            labelled_chain(d, typed_first, level, |_| "word".to_owned()),
            d,
            extra,
            s,
        )
    })
}

#[test]
fn ima_trace_1085_marginal_slope() {
    let samples = ima_depth_samples(RATIO_CHAIN.1, false, false, SEQUENTIAL);
    let (slope, per_node, growth) = ima::complexity(&samples);
    eprintln!(
        "1085 {samples:?}, questions per added node {slope}, per-node slope {per_node}, marginal growth {growth}"
    );
    assert!(per_node <= 0.0 && growth <= 0.0);
}

#[test]
fn ima_trace_variant_extra_question_per_sixteen_levels() {
    for extra in [false, true] {
        let samples = ima_depth_samples(flex_column, true, extra, SEQUENTIAL);
        let (total, per_node, growth) = ima::complexity(&samples);
        eprintln!("samples {samples:?}, total slope {total}, per-node slope {per_node}, marginal growth {growth}");
        assert_eq!(per_node > 0.0 || growth > 0.0, extra);
    }
}

#[test]
fn ima_trace_replays_below_a_fixed_ancestor() {
    let mut child = leaf(&mut Rng(91), Item::default());
    child.tall = true;
    child.size = None;
    let mut fixed = child.clone();
    fixed.tall = false;
    fixed.size = Some((100.0, 20.0));
    fixed.children = vec![child.clone()];
    let mut grid = child.clone();
    grid.tall = false;
    grid.css = true;
    grid.css_kind = Css::AutoFrGrid;
    grid.children = vec![child, fixed];
    for schedule in FOUR {
        let mut tree = build(&grid);
        tree.recount();
        tree.trace_questions();
        tree.compute_root(ima_space(), &mut Count::default(), schedule);
        let mut counts = [0; 3];
        ima_report_node(&tree, &grid, &mut counts);
        assert_eq!(counts, [0; 3]);
    }
}

#[test]
fn ima_trace_observes_worker_questions_and_steady_children() {
    for schedule in FOUR {
        let mut n = flex_column(typed_rows(100));
        n.trace_questions();
        n.recount();
        let stats = n.compute_root(ima_space(), &mut Count::default(), schedule);
        let pass = n.questions()[0].pass;
        fn observe(n: &N, pass: u64, ids: &mut std::collections::BTreeSet<u64>) -> (usize, usize) {
            let events = n.questions();
            if let Some(first) = events.first() {
                assert!(ids.insert(first.node));
                assert!(events.iter().all(|q| q.node == first.node && q.pass == pass));
            }
            n.children.iter().map(|c| observe(c, pass, ids)).fold(
                (events.len(), events.iter().filter(|q| q.ran).count()),
                |(calls, runs), (c, r)| (calls + c, runs + r),
            )
        }
        assert_eq!(
            observe(&n, pass, &mut Default::default()),
            (stats.calls as usize, stats.misses as usize)
        );
        n.compute_root(ima_space(), &mut Count::default(), schedule);
        assert_eq!(observe(&n, pass, &mut Default::default()), (0, 0));
    }
}

fn assert_ima_imports(source: &str) {
    // Any path to the private engine modules (including an aliased import)
    // has one of these identifiers. Comments and strings are not paths.
    struct Imports;
    impl<'ast> syn::visit::Visit<'ast> for Imports {
        fn visit_ident(&mut self, name: &'ast syn::Ident) {
            assert!(
                !matches!(
                    name.to_string().as_str(),
                    "cache"
                        | "typed"
                        | "gui"
                        | "Key"
                        | "TraceKey"
                        | "Passes"
                        | "Stats"
                        | "Asks"
                        | "Count"
                        | "Counters"
                        | "key"
                        | "ROOT_FINITE_CEILING"
                ) && !name.to_string().starts_with("check_passes"),
                "referee dependency {name}"
            );
        }
    }
    syn::visit::Visit::visit_file(&mut Imports, &syn::parse_file(source).expect("referee module"));
}

#[test]
fn ima_trace_referee_imports() {
    assert_ima_imports(include_str!("typed_layout/ima.rs"));
    assert_ima_imports(include_str!("typed_layout/edge.rs"));
}

#[test]
fn ima_trace_review_lint_super_imports() {
    for item in [
        "Key",
        "TraceKey",
        "Passes",
        "check_passes",
        "Stats",
        "Asks",
        "Count",
        "ROOT_FINITE_CEILING",
    ] {
        let source = format!("use super::{{{item} as Alias}};");
        assert!(
            std::panic::catch_unwind(|| assert_ima_imports(&source)).is_err(),
            "{source}"
        );
    }
}

fn ima_report_node(n: &N, d: &Desc, counts: &mut [usize; 3]) {
    let f = ima::inspect(n.questions(), |p, lines| ima_answer_on(&mut build(d), p, lines));
    counts[0] += usize::from(f.layouts > 1);
    counts[1] += f.repeats;
    counts[2] += f.merges;
    for (c, desc) in n.children.iter().zip(&d.children) {
        ima_report_node(c, desc, counts);
    }
}

#[test]
fn intrinsic_row_wrap_and_flow_root_replay_exactly() {
    for (seed, kind) in [(1, Css::RowWrap), (1_000_000, Css::FlowRoot)] {
        let (d, space) = seeded(seed);
        for s in FOUR {
            let mut n = build(&d);
            n.recount();
            n.trace_questions();
            n.compute_root(space, &mut Count::default(), s);
            fn contains(n: &N, d: &Desc, kind: Css) -> bool {
                d.css && d.css_kind == kind && !n.questions().is_empty()
                    || n.children
                        .iter()
                        .zip(&d.children)
                        .any(|(c, item)| contains(c, item, kind))
            }
            assert!(contains(&n, &d, kind), "{seed} lost {kind:?}");
            let mut counts = [0; 3];
            ima_report_node(&n, &d, &mut counts);
            assert_eq!(counts, [0; 3], "seed {seed} {s:?}");
        }
    }
}

#[test]
fn ima_trace_seeded_model_report() {
    let mut counts = [0; 3];
    for seed in generator_seeds(8) {
        let (desc, space) = seeded(seed);
        for s in FOUR {
            let mut n = build(&desc);
            n.recount();
            n.trace_questions();
            n.compute_root(space, &mut Count::default(), s);
            ima_report_node(&n, &desc, &mut counts);
        }
    }
    assert_eq!(counts[0], 0, "a node ran layout twice");
    assert_eq!(counts[1], 0, "a projected measure ran twice");
    assert_eq!(counts[2], 0, "an answer differs from fresh replay");
}

fn ima_space() -> Size<AvailableSpace> {
    Size {
        width: AvailableSpace::Definite(400.0),
        height: AvailableSpace::MaxContent,
    }
}

#[test]
fn ima_trace_ratio_chain_diagnosis() {
    fn dump(n: &N, depth: usize, level: usize, side: bool) {
        let mut counts = [0; 4];
        let mut actual_requests = 0;
        let mut seen = Vec::new();
        for q in n.questions() {
            let p = q.raw;
            let split = seen.iter().any(|earlier: &&Question| {
                let mut other = earlier.raw;
                if other.available_space.height == p.available_space.height {
                    return false;
                }
                other.available_space.height = p.available_space.height;
                other == p && earlier.answer == q.answer
            });
            let (class, origin) = if split {
                (2, "M3")
            } else if q.intrinsic_origin {
                (0, "M1")
            } else if p.run_mode == taffy::RunMode::PerformLayout
                || p.known_dimensions.width == Some(n.layout().size.width)
                // A measure with a keyword can resolve to the final width.
                // Judge that from the delivered answer and the final box.
                || (p.axis == taffy::RequestedAxis::Both
                    && p.known_dimensions.width.is_none()
                    && !matches!(p.available_space.width, AvailableSpace::Definite(_))
                    && q.answer.size[0] == n.layout().size.width.to_bits())
            {
                (3, "actual")
            } else {
                panic!("unclassified {depth} {level} {q:?} final {}", n.layout().size.width);
            };
            // A hit at the final proposal is still a real final-width
            // request. Keep it when comparing the two sides of the crossover.
            actual_requests += usize::from(!q.intrinsic_origin);
            if q.ran {
                counts[class] += 1;
                seen.push(q);
            }
            eprintln!("ASK {depth} {level} {origin} ran={} side={side} {p:?}", q.ran);
        }
        eprintln!(
            "DIAG {depth} {level} final {} {counts:?} final-context asks {actual_requests} side={side}",
            n.layout().size.width
        );
        let spine = n
            .children
            .iter()
            .enumerate()
            .max_by_key(|(_, c)| c.count())
            .map(|(i, _)| i);
        for (i, c) in n.children.iter().enumerate() {
            dump(c, depth, level + 1, side || Some(i) != spine);
        }
    }
    for depth in [8, 12, 16, 20, 24] {
        let mut n = labelled_chain(depth, false, RATIO_CHAIN.1, |_| "word".to_owned());
        n.recount();
        n.trace_questions();
        n.compute_root(ima_space(), &mut Count::default(), SEQUENTIAL);
        dump(&n, depth, 0, false);
    }
}

/// The seed scan's shapes `n` siblings wide (D397 (d)): typed rows under
/// each of [`scan_chains`]' CSS chains.
fn scan_shapes() -> Vec<Shape> {
    vec![
        ("grid(auto 1fr) > flex column > flex column > typed rows", |n| {
            auto_fr_grid(vec![text("side"), flex_column(vec![flex_column(typed_rows(n))])])
        }),
        ("fr grid > flex row > flex column > typed rows", |n| {
            fr_grid(vec![text("side"), flex_row(vec![flex_column(typed_rows(n))])])
        }),
        ("flex column > flex row > flex column > typed rows", |n| {
            flex_column(vec![flex_row(vec![flex_column(typed_rows(n))])])
        }),
        ("flex column with aspect-ratio > flex column > typed rows", |n| {
            ratio_column(vec![flex_column(typed_rows(n))])
        }),
        ("row-wrap > column-wrap > typed rows", |n| {
            wrap_row(vec![css_box(
                Style {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Column,
                    flex_wrap: FlexWrap::Wrap,
                    ..Style::default()
                },
                typed_rows(n),
            )])
        }),
    ]
}

/// `n` typed rows of a fitting text and a hugging one.
fn typed_rows(n: usize) -> Vec<N> {
    (0..n)
        .map(|i| {
            N::row(Style::default(), |r| {
                r.fit(1.0, text(&label(i)));
                r.hug(text(&label(i + 2)));
            })
        })
        .collect()
}

/// The factor the per-node work may grow by from 10 to 1 000 siblings (the
/// depth half is [`TAIL`], D403): per-node misses and measures stay within it, so
/// the bridge region's work is linear in its nodes (D105). A guessed
/// question a parent never asks (the old `speculate`) grows the work per
/// node with the siblings, and goes past it.
const SCALE: f64 = 1.5;

// ── Widths under an auto-1fr grid and a row-wrap (issue 97) ─────────────────

/// Issue 97 (the L2 r4 review) found a typed root under `grid(auto 1fr) >
/// row-wrap` asked at four finite widths, past D095's three. On this tree
/// no such root is: the scaling test's shape asks each root `W(U)`, one
/// `B(=w)` and its min-content (its 3.48 -> 3.50 misses a node from 10 to
/// 1 000 is the fixed cost above the rows spread thinner, 7 misses a row
/// and its text at both sizes), so this holds the bound and cannot be shown
/// red here. It covers the shape with roots of each kind (rows with fits,
/// fills and hugs, columns, stacks) of seeded texts, beside side texts of
/// seeded lengths, at seeded widths and heights, on the four schedules.
/// The deeper chains that still ask a fourth width (Taffy's grid track
/// sizing above a CSS chain) are an architect's issue (D095's revisit
/// clause; issue 1027, docs/m10/l2-counts-c-seedscan.txt).
#[test]
fn a_typed_root_under_an_auto_fr_grid_and_a_row_wrap_keeps_to_three_finite_widths() {
    let mut x: u64 = 0x2545_F491_4F6C_DD1D;
    let mut rnd = |m: u64| {
        x = x
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (x >> 33) % m
    };
    let cases = if cfg!(debug_assertions) { 400 } else { 2_000 };
    let mut faults = Vec::new();
    for case in 0..cases {
        let side = "ab ".repeat(1 + rnd(8) as usize);
        let roots: Vec<(u64, String, String)> = (0..1 + rnd(4))
            .map(|_| {
                (
                    rnd(5),
                    "word ".repeat(1 + rnd(6) as usize),
                    "xy ".repeat(1 + rnd(6) as usize),
                )
            })
            .collect();
        let make = || {
            let kids = roots
                .iter()
                .map(|(kind, t, t2)| match kind {
                    0 => N::row(Style::default(), |r| {
                        r.fit(1.0, text(t));
                    }),
                    1 => N::row(Style::default(), |r| {
                        r.fill(1.0, text(t));
                        r.hug(text(t2));
                    }),
                    2 => N::column(Style::default(), |c| {
                        c.hug(text(t));
                        c.fill(1.0, text(t2));
                    }),
                    3 => N::row(Style::default(), |r| {
                        r.hug(text(t));
                        r.fit(1.0, text(t2));
                    }),
                    _ => N::stack(Style::default(), |s| {
                        s.child(
                            Place {
                                x: Align::Start,
                                y: Align::Start,
                            },
                            text(t),
                        );
                    }),
                })
                .collect();
            css_box(
                Style {
                    display: Display::Grid,
                    grid_template_columns: vec![auto(), fr(1.0)],
                    ..Style::default()
                },
                vec![text(&side), wrap_row(kids)],
            )
        };
        let width = match rnd(3) {
            0 => AvailableSpace::Definite(10.0 + rnd(390) as f32),
            1 => AvailableSpace::MaxContent,
            _ => AvailableSpace::MinContent,
        };
        let height = match rnd(2) {
            0 => AvailableSpace::MaxContent,
            _ => AvailableSpace::Definite(10.0 + rnd(300) as f32),
        };
        let space = Size { width, height };
        // Each fourth case on all four schedules, the rest sequentially.
        let schedules: &[Schedule] = if case % 4 == 0 { &FOUR } else { &[SEQUENTIAL] };
        for &s in schedules {
            let mut n = make();
            n.recount();
            n.compute_root(space, &mut Count::default(), s);
            faults.extend(
                check_passes(&n)
                    .into_iter()
                    .map(|f| format!("case {case} {space:?} {s:?}: {f}")),
            );
        }
    }
    for n in [3, 10, 60] {
        for s in FOUR {
            let tree = wide_shapes()
                .into_iter()
                .find(|(name, _)| name.starts_with("grid(auto 1fr)"))
                .map(|(_, make)| make(n));
            let Some(mut tree) = tree else {
                faults.push("the scaling test's shape is gone".to_owned());
                continue;
            };
            tree.recount();
            tree.compute_root(
                Size {
                    width: AvailableSpace::Definite(400.0),
                    height: AvailableSpace::MaxContent,
                },
                &mut Count::default(),
                s,
            );
            faults.extend(check_passes(&tree).into_iter().map(|f| format!("{n} wide {s:?}: {f}")));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

// ── A ratio's first run lays nothing out it does not keep (issue 98) ────────

/// A wrap of `direction` with `aspect-ratio: 2` and a width of `width`,
/// holding typed rows each hugging a box of a size of `kids`: the ratio
/// gives a height of `width / 2`, which a kid taller than it outgrows, and
/// at the taller height the lines break elsewhere.
fn ratio_wrap(direction: FlexDirection, width: f32, kids: &[(f32, f32)]) -> N {
    css_box(
        Style {
            display: Display::Flex,
            flex_direction: direction,
            flex_wrap: FlexWrap::Wrap,
            aspect_ratio: Some(2.0),
            size: Size {
                width: length(width),
                height: auto(),
            },
            ..Style::default()
        },
        kids.iter()
            .map(|&(w, h)| {
                N::row(Style::default(), |r| {
                    r.hug(sized(w, h));
                })
            })
            .collect(),
    )
}

/// Issue 98 (the L2 r4 review): a wrap whose ratio sizes its height ran
/// its algorithm at the ratio's height and again at its content's, and
/// in a final layout the first run laid the children out at lines that do
/// not stand: a typed root under it was laid out twice in one pass. The
/// first run measures at the ratio's height. Each child is placed once. The
/// boxes are the ones the two runs gave (taken on HEAD before the fix),
/// and the work is the same on every schedule.
#[test]
fn a_wrap_whose_content_outgrows_its_ratio_lays_each_child_out_once() {
    // The boxes in preorder (wrap, then each row and its box), as HEAD gave
    // them before the fix: a column of 40 is 60 tall (the tall kid), its
    // first line holding the two short rows stretched to 30, a row of 40 is
    // 80 tall (two lines).
    let want = |direction: FlexDirection, width: f32| -> Vec<[f32; 4]> {
        let column = direction == FlexDirection::Column;
        // Two column lines of 30 and 20 share what is left of the width.
        let share = ((width - 50.0) / 2.0).max(0.0);
        match (column, width) {
            (true, w) => vec![
                [0.0, 0.0, w, 60.0],
                [0.0, 0.0, 30.0 + share, 20.0],
                [0.0, 0.0, 30.0, 20.0],
                [0.0, 20.0, 30.0 + share, 20.0],
                [0.0, 0.0, 10.0, 20.0],
                [30.0 + share, 0.0, 20.0 + share, 60.0],
                [0.0, 0.0, 20.0, 60.0],
            ],
            (false, 40.0) => vec![
                [0.0, 0.0, 40.0, 80.0],
                [0.0, 0.0, 30.0, 20.0],
                [0.0, 0.0, 30.0, 20.0],
                [30.0, 0.0, 10.0, 20.0],
                [0.0, 0.0, 10.0, 20.0],
                [0.0, 20.0, 20.0, 60.0],
                [0.0, 0.0, 20.0, 60.0],
            ],
            (false, w) => vec![
                [0.0, 0.0, w, 60.0],
                [0.0, 0.0, 30.0, 60.0],
                [0.0, 0.0, 30.0, 20.0],
                [30.0, 0.0, 10.0, 60.0],
                [0.0, 0.0, 10.0, 20.0],
                [40.0, 0.0, 20.0, 60.0],
                [0.0, 0.0, 20.0, 60.0],
            ],
        }
    };
    let faults = ratio_wrap_faults(&want);
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// A parent put around a tree.
type Wrap = fn(N) -> N;

/// [`ratio_wrap`]'s shapes at widths 40, 60 and 100, each alone (its boxes
/// `want`) and measured first under a flex column, a flex row and a typed
/// column (compared against the two-placement variant,
/// [`set_layout_ratio_probe`], which lays out more, not elsewhere), laid out
/// cold on the four schedules: where a box differs, a node breaks the pass
/// bound, or the schedules' work differs.
fn ratio_wrap_faults(want: &dyn Fn(FlexDirection, f32) -> Vec<[f32; 4]>) -> Vec<String> {
    let space = Size {
        width: AvailableSpace::Definite(400.0),
        height: AvailableSpace::MaxContent,
    };
    let kids = [(30.0, 20.0), (10.0, 20.0), (20.0, 60.0)];
    let parents: [(&str, Wrap); 4] = [
        ("alone", |n| n),
        ("flex column", |n| flex_column(vec![n])),
        ("flex row", |n| flex_row(vec![n])),
        ("typed column", |n| {
            N::column(Style::default(), |c| {
                c.hug(n);
            })
        }),
    ];
    let mut faults = Vec::new();
    for direction in [FlexDirection::Column, FlexDirection::Row] {
        for width in [40.0, 60.0, 100.0] {
            for (parent, wrap) in parents {
                let make = || wrap(ratio_wrap(direction, width, &kids));
                let at = format!("{direction:?} {width} under {parent}");
                let expected = if parent == "alone" {
                    want(direction, width)
                } else {
                    let back = set_layout_ratio_probe(true);
                    let mut n = make();
                    n.recount();
                    n.compute_root(space, &mut Count::default(), SEQUENTIAL);
                    set_layout_ratio_probe(back);
                    boxes(&n)
                };
                for s in FOUR {
                    let mut n = make();
                    n.recount();
                    n.compute_root(space, &mut Count::default(), s);
                    if boxes(&n) != expected {
                        faults.push(format!("{at} {s:?}: boxes {:?}, want {expected:?}", boxes(&n)));
                    }
                    faults.extend(check_passes(&n).into_iter().map(|f| format!("{at} {s:?}: {f}")));
                }
                if let Some(d) = same_work(&make, space).0 {
                    faults.push(format!("{at}: {d}"));
                }
            }
        }
    }
    faults
}

/// A row with `aspect-ratio: 2` 60 wide (30 tall by its ratio) aligning
/// typed rows 20 wide on their baselines, of the heights `heights` (each
/// hugging a box 5 by 5): a `50%` one reads the row's height.
fn baseline_ratio_row(wrap: bool, widths: f32, heights: &[Dimension]) -> N {
    css_box(
        Style {
            size: Size {
                width: length(60.0),
                height: auto(),
            },
            aspect_ratio: Some(2.0),
            flex_wrap: if wrap { FlexWrap::Wrap } else { FlexWrap::NoWrap },
            align_items: AlignItems::BASELINE,
            ..Style::default()
        },
        heights
            .iter()
            .map(|&height| {
                N::row(
                    Style {
                        size: Size {
                            width: length(widths),
                            height,
                        },
                        ..Style::default()
                    },
                    |r| {
                        r.hug(sized(5.0, 5.0));
                    },
                )
            })
            .collect(),
    )
}

/// Issue 98. A percentage child keeps the initial basis through placement.
/// Compare all four schedules against the two-placement variant.
#[test]
fn a_baseline_row_whose_content_outgrows_its_ratio_lays_each_child_out_once() {
    let space = Size {
        width: AvailableSpace::Definite(400.0),
        height: AvailableSpace::MaxContent,
    };
    let parents: [(&str, Wrap); 4] = [
        ("alone", |n| n),
        ("flex column", |n| flex_column(vec![n])),
        ("flex row", |n| flex_row(vec![n])),
        ("typed column", |n| {
            N::column(Style::default(), |c| {
                c.hug(n);
            })
        }),
    ];
    // A single line; a wrap whose items 40 wide each take a line of their own.
    let shapes: [(&str, bool, f32); 2] = [("one line", false, 20.0), ("wrap, a line each", true, 40.0)];
    let mut faults = Vec::new();
    for (shape, wrap, widths) in shapes {
        for (order, heights) in [
            ("50% first", [percent(0.5), length(60.0)]),
            ("50% last", [length(60.0), percent(0.5)]),
        ] {
            for (parent, around) in parents {
                let make = || around(baseline_ratio_row(wrap, widths, &heights));
                let at = format!("{shape}, {order}, under {parent}");
                let back = set_layout_ratio_probe(true);
                let mut whole = make();
                whole.recount();
                whole.compute_root(space, &mut Count::default(), SEQUENTIAL);
                set_layout_ratio_probe(back);
                for s in FOUR {
                    let mut n = make();
                    n.recount();
                    n.compute_root(space, &mut Count::default(), s);
                    if boxes(&n) != boxes(&whole) {
                        faults.push(format!(
                            "{at} {s:?}: boxes {:?}, whole run {:?}",
                            boxes(&n),
                            boxes(&whole)
                        ));
                    }
                    faults.extend(check_passes(&n).into_iter().map(|f| format!("{at} {s:?}: {f}")));
                }
                if let Some(d) = same_work(&make, space).0 {
                    faults.push(format!("{at}: {d}"));
                }
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// Issue 1031. A percentage item under a stretched row and under a
/// ratio wrap with two baseline items, in both sibling orders.
fn baseline_repros(first: bool) -> [(&'static str, N); 2] {
    let heights = if first {
        [percent(0.5), length(60.0)]
    } else {
        [length(60.0), percent(0.5)]
    };
    let unsized_row = css_box(
        Style {
            align_items: AlignItems::BASELINE,
            ..Style::default()
        },
        baseline_ratio_row(false, 20.0, &heights).children,
    );
    [
        ("flex column > baseline row", flex_column(vec![unsized_row])),
        (
            "baseline wrap with a ratio, two baseline items on a line",
            baseline_ratio_row(true, 20.0, &heights),
        ),
    ]
}

/// Both siblings are placed once even when the final height changes.
#[test]
fn a_baseline_item_that_reads_the_rows_height_is_laid_out_once() {
    let space = Size {
        width: AvailableSpace::Definite(400.0),
        height: AvailableSpace::MaxContent,
    };
    let mut faults = Vec::new();
    for first in [true, false] {
        let (pct, fixed) = if first { (0, 1) } else { (1, 0) };
        for (i, (name, _)) in baseline_repros(first).into_iter().enumerate() {
            let make = || {
                baseline_repros(first)
                    .into_iter()
                    .nth(i)
                    .map(|(_, n)| n)
                    .expect("a repro")
            };
            for s in FOUR {
                let mut n = make();
                n.recount();
                n.compute_root(space, &mut Count::default(), s);
                faults.extend(check_passes(&n).into_iter().map(|f| format!("{name} {s:?}: {f}")));
                if LAYOUTS_COUNTED {
                    // The first repro's row is under a flex column.
                    let row = if i == 0 { &n.children[0] } else { &n };
                    let layouts = [row.children[pct].passes().layouts, row.children[fixed].passes().layouts];
                    if layouts != [1, 1] {
                        faults.push(format!(
                            "{name} {s:?}: [50%, 60] laid out {layouts:?} times, want [1, 1]"
                        ));
                    }
                }
            }
            if let Some(d) = same_work(&make, space).0 {
                faults.push(format!("{name}: {d}"));
            }
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// [`baseline_ratio_row`]`(wrap, 20, [50%, 60])` with a third item, a
/// typed row 20 wide and `50%` tall aligned to the start, not on its
/// baseline: it reads the row's height, as the first does, but takes no
/// part in the baseline pass.
fn baseline_row_with_a_start_item(wrap: bool) -> N {
    let mut n = baseline_ratio_row(wrap, 20.0, &[percent(0.5), length(60.0)]);
    n.children.push(N::row(
        Style {
            size: Size {
                width: length(20.0),
                height: percent(0.5),
            },
            align_self: Some(AlignSelf::FLEX_START),
            ..Style::default()
        },
        |r| {
            r.hug(sized(5.0, 5.0));
        },
    ));
    n
}

/// [`baseline_ratio_row`]`(wrap, 20, [50%, 60])` with a third item taken
/// out of flow (`position: absolute`, `50%` tall, on the row's baseline by
/// its `align-items`): flex drops it from its items before the baseline
/// pass (Taffy's `generate_anonymous_flex_items`).
fn baseline_row_with_an_absolute_item(wrap: bool) -> N {
    let mut n = baseline_ratio_row(wrap, 20.0, &[percent(0.5), length(60.0)]);
    n.children.push(N::row(
        Style {
            position: taffy::Position::Absolute,
            size: Size {
                width: length(20.0),
                height: percent(0.5),
            },
            ..Style::default()
        },
        |r| {
            r.hug(sized(5.0, 5.0));
        },
    ));
    n
}

/// An absolutely positioned `50%` child of a baseline row takes no part in
/// the baseline pass, so [`check_passes`] holds it to one layout. In one
/// pass the engine as built lays it out once, on the four schedules. Over
/// two passes at different widths, the absolute child runs once per pass
/// even though its cache survives both (issue 1087).
#[test]
fn an_out_of_flow_child_of_a_baseline_row_is_held_to_one_layout() {
    if !LAYOUTS_COUNTED {
        eprintln!("skipped: a release build counts no layouts");
        return;
    }
    let space = Size {
        width: AvailableSpace::Definite(400.0),
        height: AvailableSpace::MaxContent,
    };
    for wrap in [false, true] {
        // A new width changes the absolute item without clearing its cache.
        let mut row = css_box(
            Style {
                align_items: AlignItems::BASELINE,
                flex_wrap: if wrap { FlexWrap::Wrap } else { FlexWrap::NoWrap },
                ..Style::default()
            },
            baseline_row_with_an_absolute_item(wrap).children,
        );
        for item in &mut row.children {
            item.style.size.width = percent(0.1);
        }
        row.recount();
        for width in [400.0, 300.0] {
            let at = Size {
                width: AvailableSpace::Definite(width),
                ..space
            };
            row.compute_root(at, &mut Count::default(), SEQUENTIAL);
        }
        let layouts: Vec<u8> = row.children.iter().map(|c| c.passes().layouts).collect();
        assert_eq!(layouts[2], 1, "wrap {wrap}: absolute layouts in the second pass");
        let faults = check_passes(&row);
        assert!(
            faults.is_empty(),
            "wrap {wrap}: a previous pass leaked into this one: {faults:?}"
        );
        for s in FOUR {
            let mut n = baseline_row_with_an_absolute_item(wrap);
            n.recount();
            n.compute_root(space, &mut Count::default(), s);
            assert_eq!(n.children[2].passes().layouts, 1, "wrap {wrap} {s:?}");
            assert_eq!(check_passes(&n), Vec::<String>::new(), "wrap {wrap} {s:?}");
        }
    }
}

/// The initial basis now survives content growth. The second placement
/// would hit the first placement's cache at precisely the same proposal.
/// Make the broken variant execute both requests for the pass referee.
fn expose_provisional_placement(row: &mut N) {
    for item in &mut row.children {
        item.trace_variant(TraceVariant::Uncached);
    }
}

/// D418 holds both the aligned and unaligned child to one layout.
#[test]
fn the_gate_catches_both_items_of_a_baseline_row_laid_out_twice() {
    if !LAYOUTS_COUNTED {
        eprintln!("skipped: a release build counts no layouts, so no referee here can see a second one");
        return;
    }
    let space = Size {
        width: AvailableSpace::Definite(400.0),
        height: AvailableSpace::MaxContent,
    };
    for wrap in [false, true] {
        let mut built = baseline_row_with_a_start_item(wrap);
        built.recount();
        built.compute_root(space, &mut Count::default(), SEQUENTIAL);
        assert_eq!(
            check_passes(&built),
            Vec::<String>::new(),
            "wrap {wrap}, the engine as built"
        );
        let back = set_layout_ratio_probe(true);
        let mut n = baseline_row_with_a_start_item(wrap);
        expose_provisional_placement(&mut n);
        n.recount();
        n.compute_root(space, &mut Count::default(), SEQUENTIAL);
        set_layout_ratio_probe(back);
        let faults = check_passes(&n);
        for index in [0, 2] {
            assert!(
                faults
                    .iter()
                    .any(|f| f.starts_with(&format!("[{index}]: ")) && laid_past(f)),
                "wrap {wrap}: {faults:?}"
            );
        }
    }
}

/// The referees' proof: with the first run at a ratio's size run whole
/// again ([`set_layout_ratio_probe`], a deliberately broken variant, on the
/// calling thread), the shape test finds a node laid out twice, and so
/// does the generator on its ratio seeds.
#[test]
fn the_referees_catch_a_ratio_run_that_lays_out_what_it_drops() {
    if !LAYOUTS_COUNTED {
        eprintln!("skipped: a release build counts no layouts, so no referee here can see a second one");
        return;
    }
    let back = set_layout_ratio_probe(true);
    let shapes = ratio_wrap_faults(&|direction, width| {
        let mut n = ratio_wrap(direction, width, &[(30.0, 20.0), (10.0, 20.0), (20.0, 60.0)]);
        n.recount();
        n.compute_root(
            Size {
                width: AvailableSpace::Definite(400.0),
                height: AvailableSpace::MaxContent,
            },
            &mut Count::default(),
            SEQUENTIAL,
        );
        boxes(&n)
    });
    let generator =
        (RATIO_SEEDS..RATIO_SEEDS + 75).find_map(|seed| run(seed, SEQUENTIAL, 24, false).filter(|f| laid_past(f)));
    // Both the aligned item and its start-aligned sibling expose
    // provisional placement on a ratio row.
    let mut baseline_row = baseline_row_with_a_start_item(false);
    expose_provisional_placement(&mut baseline_row);
    baseline_row.recount();
    baseline_row.compute_root(
        Size {
            width: AvailableSpace::Definite(400.0),
            height: AvailableSpace::MaxContent,
        },
        &mut Count::default(),
        SEQUENTIAL,
    );
    let baseline_shape = check_passes(&baseline_row);
    let baseline_seeds = (RATIO_SEEDS..RATIO_SEEDS + 400)
        .filter(|&seed| {
            let mut k = [0; KINDS];
            kinds(&seeded(seed).0, &mut k);
            k[16] > 0 && k[15] == 0
        })
        .find_map(|seed| {
            fn expose(n: &mut N) {
                if n.style.aspect_ratio.is_some() && n.style.align_items == AlignItems::BASELINE {
                    expose_provisional_placement(n);
                }
                for child in &mut n.children {
                    expose(child);
                }
            }
            let (desc, space) = seeded(seed);
            let mut tree = build(&desc);
            expose(&mut tree);
            tree.recount();
            tree.compute_root(space, &mut Count::default(), SEQUENTIAL);
            check_passes(&tree).into_iter().find(|f| laid_past(f))
        });
    set_layout_ratio_probe(back);
    assert!(
        shapes.iter().any(|f| laid_past(f)),
        "a broken ratio run passed the shape test: {shapes:?}"
    );
    assert!(generator.is_some(), "a broken ratio run passed the generator");
    assert!(
        baseline_shape.iter().any(|f| laid_past(f)),
        "a broken ratio run passed the baseline row: {baseline_shape:?}"
    );
    assert!(
        baseline_seeds.is_some(),
        "a broken ratio run passed the generator's baseline rows"
    );
}

/// Issue 1033's generator seeds: edits under a row that aligns its items on
/// their baselines left an item at a stale baseline (live != cold). Seed
/// 2000032 failed at step 11 and 2000062 at step 22. A boundary was laid out
/// alone with a new first baseline, and its parent's answer, built on the
/// old one, stood ([`a_boundary_whose_baseline_moves_moves_what_aligns_on_it`]).
#[test]
fn edits_under_a_baseline_row_match_a_cold_rebuild() {
    let failed: Vec<String> = [2_000_032, 2_000_062]
        .into_iter()
        .flat_map(|seed| FOUR.iter().filter_map(move |&s| run(seed, s, 24, false)))
        .collect();
    assert!(failed.is_empty(), "{}", failed.join("\n\n"));
}

/// A row aligning on baselines `[box 20 x 10, flex column 100 x 100]`, the
/// flex column holding a typed column 100 x 100 that centres a flex column
/// of a label padded `top` px above, or (`first`) starts a flex column of a
/// box 10 x 10 and that one. The outer flex column fixes the typed column's
/// size and asks it nothing else, so the typed column is a relayout
/// boundary; its first baseline (its first child's bottom edge plus where
/// it is placed) is the outer flex column's, which the row aligns the box
/// on. With `first` a label that grows moves no baseline.
fn baseline_over_a_boundary(top: f32, first: bool) -> N {
    let square = Size {
        width: length(100.0),
        height: length(100.0),
    };
    let mut centred = N::column(
        Style {
            size: square,
            min_size: Size {
                width: length(0.0),
                height: length(0.0),
            },
            ..Style::default()
        },
        |c| {
            if first {
                c.hug(flex_column(vec![sized(10.0, 10.0)]));
            }
            let mut label = flex_column(vec![text("aaaa")]);
            label.style.padding.top = LengthPercentage::length(top);
            c.hug(label);
        },
    );
    centred.style.justify_content = if first {
        JustifyContent::START
    } else {
        JustifyContent::CENTER
    };
    let mut block = css_box(
        Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            size: square,
            ..Style::default()
        },
        vec![centred],
    );
    // A directly built tree skips settle. Start the parent's first
    // use record as a newly settled container would.
    block.invalidate();
    let mut row = css_box(
        Style {
            display: Display::Flex,
            align_items: AlignItems::BASELINE,
            ..Style::default()
        },
        vec![sized(20.0, 10.0), block],
    );
    row.recount();
    row
}

/// [`baseline_over_a_boundary`] laid out on `s`, its label's flex column
/// then restyled from no padding to 20 px above (a style change reaches
/// its parent, here the boundary, as `Change::Outer`): the faults (live
/// against a cold rebuild, a steady pass that lays out), and the edit
/// pass's misses.
fn boundary_baseline_edit(first: bool, s: Schedule) -> (Vec<String>, u64) {
    let space = Size {
        width: AvailableSpace::Definite(400.0),
        height: AvailableSpace::MaxContent,
    };
    let mut faults = Vec::new();
    let mut live = baseline_over_a_boundary(0.0, first);
    live.compute_root(space, &mut Count::default(), s);
    let centred = &mut live.children[1].children[0];
    if !centred.is_boundary() {
        faults.push(format!(
            "{s:?}: the typed column is no relayout boundary: {}",
            centred.passes().questions()
        ));
    }
    let at = centred.children.len() - 1;
    let label = &mut centred.children[at];
    label.style.padding.top = LengthPercentage::length(20.0);
    let change = label.settle(true, false, Change::None);
    let change = centred.settle_child(at, change);
    let change = live.children[1].settle_child(0, change);
    live.settle_child(1, change);
    let misses = live.compute_root(space, &mut Count::default(), s).misses;
    let mut cold = baseline_over_a_boundary(20.0, first);
    cold.compute_root(space, &mut Count::default(), s);
    if boxes(&live) != boxes(&cold) {
        faults.push(format!(
            "first {first}, {s:?}: live {:?}, cold {:?}",
            boxes(&live),
            boxes(&cold)
        ));
    }
    if live.compute_root(space, &mut Count::default(), s).calls != 0 {
        faults.push(format!("first {first}, {s:?}: a steady pass laid something out"));
    }
    (faults, misses)
}

/// Issue 1033, failure class 26 (a second path to one judgement): a node
/// changed inside is laid out again and its answers compared with the old
/// ones, and its parent lays out again when one differs, but a relayout
/// boundary laid out alone compared nothing, as if its parent read only
/// the size it fixed. Its parent reads its first baseline too (its own is
/// its first child's), so a label padded 20 px above moved the boundary's
/// baseline 60 -> 70 and left the box the row aligns on it 10 px high (y
/// 50, cold 60). Live equals a cold rebuild on the four schedules. And
/// where the label grows below a first child that sets the baseline, the boundary
/// still stops the change: its edit costs what it cost before the fix
/// (Flutter's rule, box.dart:2845-2856, sends every node whose baseline
/// was read to its parent; here only a changed answer goes).
#[test]
fn a_boundary_whose_baseline_moves_moves_what_aligns_on_it() {
    let mut faults = Vec::new();
    for s in FOUR {
        faults.extend(boundary_baseline_edit(false, s).0);
        let (stays, misses) = boundary_baseline_edit(true, s);
        faults.extend(stays);
        let back = set_boundary_size_only(true);
        let (_, alone) = boundary_baseline_edit(true, s);
        set_boundary_size_only(back);
        if misses != alone {
            faults.push(format!(
                "{s:?}: a baseline that stays went up: {misses} misses, {alone} laid out alone"
            ));
        }
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// The referee proof for issue 1033: the broken variant, a boundary judged
/// by the size its parent fixed only ([`set_boundary_size_only`], the rule
/// before the fix), is caught by the cold rebuild on the class test's shape
/// and by the generator on a baseline-row seed. Sequential only: the
/// variant is set on this thread, not on the pool's.
#[test]
fn the_referees_catch_a_boundary_judged_by_its_size_only() {
    let back = set_boundary_size_only(true);
    let shape = boundary_baseline_edit(false, SEQUENTIAL).0;
    let caught = (RATIO_SEEDS..RATIO_SEEDS + 100)
        .find(|&seed| run(seed, SEQUENTIAL, 24, false).is_some_and(|f| !f.contains("the pass bound")));
    set_boundary_size_only(back);
    assert!(
        shape.iter().any(|f| f.contains("live")),
        "a boundary judged by its size passed the shape: {shape:?}"
    );
    assert!(caught.is_some(), "a boundary judged by its size passed the generator");
}

/// Which rule judges a relayout boundary laid out alone, for the cost
/// tests: what its parent read (the fix), the size alone (before issue
/// 1033: what costs must equal where nothing read moved), or the whole
/// answer (BASELINE-STALE r1, the broken variant they must catch).
#[derive(Clone, Copy, Debug, PartialEq)]
enum Rule {
    Read,
    SizeOnly,
    Whole,
}

fn with_rule<R>(rule: Rule, f: impl FnOnce() -> R) -> R {
    let size = set_boundary_size_only(rule == Rule::SizeOnly);
    let whole = set_boundary_whole_answer(rule == Rule::Whole);
    let out = f();
    set_boundary_size_only(size);
    set_boundary_whole_answer(whole);
    out
}

/// Review r1 (Codex), F1 and F2: a typed row 20 tall of `n` leaves in
/// fixed slots 10 wide (each a relayout boundary), laid out 400 wide, then
/// `resize`d to 500 (a question its children answer as before, read by
/// none of them), then leaf 1's last baseline set to `last` (6 is no
/// change): the edit's (calls, misses), and whether live equals a cold
/// rebuild.
fn fixed_row_edit(rule: Rule, resize: bool, last: f32, n: usize) -> ((u64, u64), bool) {
    with_rule(rule, || {
        let make = |at: f32| {
            let mut row = N::row(Style::default(), |r| {
                for i in 0..n {
                    r.fixed(
                        10.0,
                        N::new(Style::default(), Some(Leaf::Lined(if i == 1 { at } else { 6.0 }))),
                    );
                }
            });
            row.style.size.height = length(20.0);
            row.recount();
            row
        };
        let space = |width| Size {
            width: AvailableSpace::Definite(width),
            height: AvailableSpace::Definite(20.0),
        };
        let mut live = make(6.0);
        live.compute_root(space(400.0), &mut Count::default(), SEQUENTIAL);
        let width = if resize { 500.0 } else { 400.0 };
        live.compute_root(space(width), &mut Count::default(), SEQUENTIAL);
        assert!(live.children[1].is_boundary(), "leaf 1 is a relayout boundary");
        live.children[1].leaf = Some(Leaf::Lined(last));
        let change = live.children[1].settle(false, true, Change::None);
        live.settle_child(1, change);
        let stats = live.compute_root(space(width), &mut Count::default(), SEQUENTIAL);
        let mut cold = make(last);
        cold.compute_root(space(width), &mut Count::default(), SEQUENTIAL);
        ((stats.calls, stats.misses), boxes(&live) == boxes(&cold))
    })
}

/// Review r1 (Claude's NIT, the same root as F2): a CSS flex column of `n`
/// typed rows 300 x 20, each a relayout boundary hugging a [`Leaf::Lined`]
/// box, then row `at`'s box padded 2 px above (a style change, so the row
/// lays out alone): its first baseline moves 5 -> 7 and its size stays.
/// The column's own baseline is its first row's, so a middle row's move is
/// read by nobody. The edit's (calls, misses), and whether live equals a
/// cold rebuild.
fn list_row_edit(rule: Rule, n: usize, at: usize) -> ((u64, u64), bool) {
    with_rule(rule, || {
        let make = |padded: Option<usize>| {
            let rows = (0..n)
                .map(|i| {
                    let mut leaf = N::new(Style::default(), Some(Leaf::Lined(6.0)));
                    if padded == Some(i) {
                        leaf.style.padding.top = LengthPercentage::length(2.0);
                    }
                    N::row(
                        Style {
                            size: Size {
                                width: length(300.0),
                                height: length(20.0),
                            },
                            min_size: Size {
                                width: length(0.0),
                                height: length(0.0),
                            },
                            ..Style::default()
                        },
                        |r| {
                            r.hug(leaf);
                        },
                    )
                })
                .collect();
            let mut list = flex_column(rows);
            list.recount();
            list
        };
        let space = Size {
            width: AvailableSpace::Definite(300.0),
            height: AvailableSpace::MaxContent,
        };
        let mut live = make(None);
        live.compute_root(space, &mut Count::default(), SEQUENTIAL);
        assert!(live.children[at].is_boundary(), "row {at} is a relayout boundary");
        let row = &mut live.children[at];
        row.children[0].style.padding.top = LengthPercentage::length(2.0);
        let change = row.children[0].settle(true, false, Change::None);
        let change = row.settle_child(0, change);
        live.settle_child(at, change);
        let stats = live.compute_root(space, &mut Count::default(), SEQUENTIAL);
        let mut cold = make(Some(at));
        cold.compute_root(space, &mut Count::default(), SEQUENTIAL);
        ((stats.calls, stats.misses), boxes(&live) == boxes(&cold))
    })
}

/// Review r1, F1, F2 and Claude's NIT: a boundary's change goes up only as
/// far as its parent read it. Where nothing read moved, the edit costs
/// exactly what the rule before issue 1033 cost (which judged the size
/// alone): after a resize its parent read nothing of (F1), a last baseline
/// no container reads (F2), and a middle row's first baseline under a list
/// that reads only its first row's (n 100 and 1000). Live equals a cold
/// rebuild in each, and where the first row's baseline moves, the change
/// goes up. The whole-answer rule (r1's) is caught by every cost case.
#[test]
fn a_boundary_change_goes_up_only_as_far_as_its_parent_read_it() {
    let mut faults = Vec::new();
    let mut judge = |what: String, run: &dyn Fn(Rule) -> ((u64, u64), bool)| {
        let (read, right) = run(Rule::Read);
        let (old, _) = run(Rule::SizeOnly);
        let (whole, _) = run(Rule::Whole);
        if !right {
            faults.push(format!("{what}: live differs from a cold rebuild"));
        }
        if read != old {
            faults.push(format!("{what}: (calls, misses) {read:?}, before issue 1033 {old:?}"));
        }
        if whole == read {
            faults.push(format!(
                "{what}: the whole-answer rule {whole:?} costs no more, so it is not caught"
            ));
        }
    };
    judge("F1, a resize, no change".into(), &|rule| {
        fixed_row_edit(rule, true, 6.0, 1000)
    });
    judge("F2, a last baseline".into(), &|rule| {
        fixed_row_edit(rule, false, 7.0, 1000)
    });
    for n in [100, 1000] {
        judge(format!("a middle row of {n}"), &|rule| list_row_edit(rule, n, n / 2));
    }
    // The first row's baseline is the list's: read, so the change goes up.
    let ((first, _), right) = list_row_edit(Rule::Read, 100, 0);
    let ((alone, _), _) = list_row_edit(Rule::SizeOnly, 100, 0);
    if !right || first <= alone {
        faults.push(format!(
            "the first row: live equals cold {right}, {first} calls against {alone} laid out alone"
        ));
    }
    assert!(faults.is_empty(), "{}", faults.join("\n"));
}

/// The bridge region's per-node faults (D095, reported only under D105)
/// over a wide range of generator seeds, cold and sequential: what
/// docs/m10/l2-counts-c-seedscan.txt lists (issue 1027). Ignored: a scan,
/// not a gate (`cargo test --test typed_layout bridge_region_seed_scan --
/// --ignored --nocapture`).
#[test]
#[ignore = "a scan for issue 1027, not a gate"]
fn bridge_region_seed_scan() {
    let mut kinds = std::collections::BTreeMap::<String, usize>::new();
    for seed in (0..20_000).chain(BLOCK_SEEDS..BLOCK_SEEDS + 4_000) {
        let (d, space) = seeded(seed);
        let mut n = build(&d);
        n.recount();
        n.compute_root(space, &mut Count::default(), SEQUENTIAL);
        let (_, bridge) = check_passes_split(&n);
        for b in &bridge {
            let kind: String = b.split(':').nth(1).unwrap_or("").chars().take(60).collect();
            *kinds.entry(kind).or_default() += 1;
            eprintln!("seed {seed} {space:?}: {b}\n{}", along(&d, b));
        }
    }
    eprintln!("bridge-region faults by kind: {kinds:#?}");
}

#[test]
fn the_bridge_region_scales_by_a_constant_factor() {
    let mut worst: Vec<String> = Vec::new();
    let mut fail = Vec::new();
    for s in FOUR {
        for (name, make) in wide_shapes().into_iter().chain(scan_shapes()) {
            let (small, big) = (per_node(make(10), s), per_node(make(1000), s));
            let misses = big.0 / small.0;
            let measures = big.1 / small.1;
            let line = format!(
                "{name}, {s:?}, 10 vs 1000: misses/node {:.2} -> {:.2} (x{misses:.2}), measures/node {:.2} -> \
                 {:.2} (x{measures:.2}); misses {} / {} nodes -> {} / {} nodes",
                small.0, big.0, small.1, big.1, small.2, small.4, big.2, big.4
            );
            if misses > SCALE || measures > SCALE {
                fail.push(line.clone());
            }
            worst.push(line);
        }
        // D403: the depth chains, the flex column of D105 and the seed
        // scan's CSS levels (D397 (d)), judged by their tail.
        // The CSS ratio chain typed first is gated; css first it is issue
        // 1085's (ignored below).
        let levels = std::iter::once(("flex column", flex_column as fn(Vec<N>) -> N))
            .chain(scan_chains())
            .flat_map(|level| [(level, true), (level, false)])
            .chain(std::iter::once((RATIO_CHAIN, true)));
        for ((css, level), typed_first) in levels {
            if std::env::var_os("IMA_REPORT").is_some() {
                let samples = ima_depth_samples(level, typed_first, false, s);
                eprintln!(
                    "IMA {css} typed-first={typed_first} {s:?} {samples:?} slopes {:?}",
                    ima::complexity(&samples)
                );
            }
            let (line, past) = depth_tail(css, level, typed_first, s);
            if past {
                fail.push(line.clone());
            }
            worst.push(line);
        }
    }
    for line in &worst {
        eprintln!("{line}");
    }
    assert!(
        fail.is_empty(),
        "past x{SCALE} in siblings or x{TAIL} in a chain's tail:\n{}",
        fail.join("\n")
    );
}

/// The factor per-node work may grow by from depth 12 to depth 24 of a
/// chain (D403): both depths are multiples of every chain's period, so like
/// phases are compared, and past the fixed top cost a shallow tree spreads
/// over few nodes (issue 97's dilution), work per node is constant in depth.
const TAIL: f64 = 1.05;

/// A chain of `css` levels from `typed_first`, judged by its tail (D403):
/// its line (the 2-to-20 ratio recorded, not gated) and whether misses or
/// measures per node at depth 24 are past [`TAIL`] times those at depth 12.
fn depth_tail(css: &str, level: fn(Vec<N>) -> N, typed_first: bool, s: Schedule) -> (String, bool) {
    let order = if typed_first {
        "typed > css > ... chain"
    } else {
        "css > typed > ... chain"
    };
    let at = |d: usize| per_node(chain_of(d, typed_first, level), s);
    let ((m2, n2, ..), (m12, n12, ..), (m20, ..), (m24, n24, ..)) = (at(2), at(12), at(20), at(24));
    let (misses, measures) = (m24 / m12, n24 / n12);
    let line = format!(
        "{order} of {css}, {s:?}: misses/node depth 12 {m12:.2} -> 24 {m24:.2} (x{misses:.2}), measures/node \
         {n12:.2} -> {n24:.2} (x{measures:.2}); recorded: depth 2 {m2:.2} -> 20 {m20:.2} (x{:.2}), measures/node \
         depth 2 {n2:.2}",
        m20 / m2
    );
    (line, misses > TAIL || measures > TAIL)
}

/// Issue 1085 (L2F-RATIO-DEPTH's red test, D403): a chain whose CSS levels
/// are a flex column with an aspect ratio over a flex column, CSS level
/// first, grows its work per node with depth (6.05 misses a node at depth
/// 8, 6.92 at 20, 7.30 at 24), past the tail rule on every schedule. Typed
/// first it passes, and [`the_bridge_region_scales_by_a_constant_factor`]
/// gates it.
#[test]
fn issue_1085_a_css_ratio_chain_keeps_constant_work_per_node_in_depth() {
    let mut fail = Vec::new();
    for s in FOUR {
        let (line, past) = depth_tail(RATIO_CHAIN.0, RATIO_CHAIN.1, false, s);
        let samples = ima_depth_samples(RATIO_CHAIN.1, false, false, s);
        let (total, per_node, marginal) = ima::complexity(&samples);
        eprintln!("{line}; IMA {samples:?}, slopes {total} {per_node} {marginal}");
        if past || per_node > 0.0 || marginal > 0.0 {
            fail.push(line);
        }
    }
    assert!(fail.is_empty(), "past x{TAIL}:\n{}", fail.join("\n"));
}

// ── A size answer is kept with its margins (issue 95) ───────────────────────

/// A box of `display` (a block or a flow root) holding `kids`, with the
/// margins `(top, bottom)` above and below.
fn block(display: Display, (top, bottom): (f32, f32), kids: Vec<N>) -> N {
    css_box(
        Style {
            display,
            margin: Rect {
                left: zero(),
                right: zero(),
                top: length(top),
                bottom: length(bottom),
            },
            ..Style::default()
        },
        kids,
    )
}

/// A grid 400 wide of a fixed and a `minmax(0, 1fr)` column: one the
/// engine's own grid takes (grid.rs `accept`), which batches its cells'
/// questions.
fn fixed_grid(kids: Vec<N>) -> N {
    css_box(
        Style {
            display: Display::Grid,
            size: Size {
                width: length(400.0),
                height: auto(),
            },
            grid_template_columns: vec![length(120.0), minmax(length(0.0), fr(1.0))],
            ..Style::default()
        },
        kids,
    )
}

/// A typed row of one hugging text, other for each `i`.
fn label_row(i: usize) -> N {
    N::row(Style::default(), |r| {
        r.hug(text(&label(i)));
    })
}

/// Shapes, each above the batch threshold, whose children's size answers
/// carry margins, which Taffy's cache drops (its cache.rs:320-330), as
/// this one did until issue 95: a block with a vertical
/// margin under a CSS or typed parent or a grid of the engine's own, a
/// flow root with one, and an empty block that collapses through at a
/// zero height.
fn unkept_shapes() -> Vec<Shape> {
    vec![
        ("css column > blocks with margin-top 1 > typed rows", |n| {
            flex_column(
                (0..n)
                    .map(|i| block(Display::Block, (1.0, 0.0), vec![label_row(i)]))
                    .collect(),
            )
        }),
        ("css column > flow roots with margin-bottom 2 > typed rows", |n| {
            flex_column(
                (0..n)
                    .map(|i| block(Display::FlowRoot, (0.0, 2.0), vec![label_row(i)]))
                    .collect(),
            )
        }),
        ("typed row > filling blocks with margins 3 > typed rows", |n| {
            N::row(Style::default(), |r| {
                for i in 0..n {
                    r.fill(1.0, block(Display::Block, (3.0, 3.0), vec![label_row(i)]));
                }
            })
        }),
        ("fixed grid > blocks with margin-top 1 > typed rows", |n| {
            fixed_grid(
                (0..n)
                    .map(|i| block(Display::Block, (1.0, 0.0), vec![label_row(i)]))
                    .collect(),
            )
        }),
        // A typed column asked its empty blocks `W(U x U)` as a size
        // question; since b622107f (ADR-0055 §1) that is a read of the
        // block's intrinsic pair, kept apart from size answers, so the
        // empty block's batched size question is a CSS column's.
        ("css column > empty blocks beside typed rows", |n| {
            flex_column(
                (0..n)
                    .flat_map(|i| [label_row(i), block(Display::Block, (0.0, 0.0), Vec::new())])
                    .collect(),
            )
        }),
    ]
}

/// Issue 95 (the r4 review, Codex): a batched block's size answer carries
/// its margin, so the cache did not keep it and the parent's turn ran the
/// block again: 3.67 misses a node in parallel against 3.00 in sequence.
/// The cache now keeps a size answer with its margins (`SizeAnswer`), so a
/// batched answer is the one the parent's turn finds (ADR-0039), and the
/// work is the same on every schedule (failure class 4).
#[test]
fn a_batched_size_answer_with_margins_is_found_at_the_parents_turn() {
    let space = Size {
        width: AvailableSpace::Definite(400.0),
        height: AvailableSpace::MaxContent,
    };
    for (name, make) in unkept_shapes() {
        for n in [60, 200] {
            let (differs, _) = same_work(&|| make(n), space);
            assert_eq!(differs, None, "{name}, {n} wide");
        }
    }
}

/// The referee's proof: with such answers dropped again as Taffy drops
/// them (`set_drop_margin_answers`, a deliberately broken cache, on the
/// calling thread), the schedules' work differs on every one of these
/// shapes.
#[test]
fn the_schedule_referee_catches_a_batched_answer_the_cache_does_not_keep() {
    let space = Size {
        width: AvailableSpace::Definite(400.0),
        height: AvailableSpace::MaxContent,
    };
    let back = set_drop_margin_answers(true);
    let missed: Vec<&str> = unkept_shapes()
        .into_iter()
        .filter(|(_, make)| same_work(&|| make(60), space).0.is_none())
        .map(|(name, _)| name)
        .collect();
    set_drop_margin_answers(back);
    assert!(missed.is_empty(), "a broken cache passed on {missed:?}");
}

/// Issue 95's sequential side (found on a seed of the generator once it
/// had blocks: a block under a typed column, itself hugged by a column,
/// was asked `W(U x U)` twice): a size answer that carries margins was not
/// kept, so a parent asking a block the same size question twice ran it
/// twice on every schedule. On the shapes and on the generator's trees,
/// every node runs each question once.
#[test]
fn a_size_answer_with_margins_is_run_once() {
    fn twice(n: &N, at: &mut Vec<usize>, out: &mut Vec<String>) {
        if n.passes().repeated() {
            out.push(format!("{at:?}: {}", n.passes().questions()));
        }
        for (i, c) in n.children.iter().enumerate() {
            at.push(i);
            twice(c, at, out);
            at.pop();
        }
    }
    // The runs a node made are counted in debug builds only (release keeps
    // `Passes` empty, `LAYOUTS_COUNTED`): there is nothing to see in release.
    if !LAYOUTS_COUNTED {
        return;
    }
    let repeats = |mut n: N, space: Size<AvailableSpace>, s: Schedule| {
        n.recount();
        n.compute_root(space, &mut Count::default(), s);
        let mut out = Vec::new();
        twice(&n, &mut Vec::new(), &mut out);
        out
    };
    let space = Size {
        width: AvailableSpace::Definite(400.0),
        height: AvailableSpace::MaxContent,
    };
    for (name, make) in unkept_shapes() {
        for s in FOUR {
            let out = repeats(make(20), space, s);
            assert!(out.is_empty(), "{name} {s:?}: {out:?}");
        }
    }
    let seeds = BLOCK_SEEDS..BLOCK_SEEDS + 100;
    for seed in seeds.clone() {
        let (desc, space) = seeded(seed);
        for s in FOUR {
            let out = repeats(build(&desc), space, s);
            assert!(out.is_empty(), "seed {seed} {s:?}: {out:?}");
        }
    }
    // The proof: with such answers dropped (`set_drop_margin_answers`),
    // some seed's sequential pass runs a question twice.
    let back = set_drop_margin_answers(true);
    let caught = seeds
        .filter(|&seed| {
            let (desc, space) = seeded(seed);
            !repeats(build(&desc), space, SEQUENTIAL).is_empty()
        })
        .count();
    set_drop_margin_answers(back);
    assert!(caught > 0, "a broken cache ran no question twice");
}

/// G4's proof (D399): with size answers that carry margins dropped on the
/// calling thread (`set_drop_margin_answers`, a deliberately broken cache:
/// the sequential schedule drops them, a pool thread's batch does not), the
/// generator's comparison of the four schedules' passes finds a block seed
/// whose misses or counters differ from the sequential run's.
#[test]
fn the_generator_catches_work_that_differs_between_schedules() {
    let back = set_drop_margin_answers(true);
    let caught = (BLOCK_SEEDS..BLOCK_SEEDS + 150)
        .find_map(|seed| four_schedules(seed, 24, Judge::Off).filter(|f| f.contains(", sequential ")));
    set_drop_margin_answers(back);
    eprintln!(
        "caught: {}",
        caught
            .as_deref()
            .unwrap_or("nothing")
            .chars()
            .take(300)
            .collect::<String>()
    );
    assert!(caught.is_some(), "a broken cache passed G4 on 150 block seeds");
}

/// D397 (a), the referee's proof through the generator: with size answers
/// that carry margins dropped (`set_drop_margin_answers`, a deliberately
/// broken cache), the generator's gate (`check_passes`, failing it again
/// by D399) finds a node that ran a question twice on some block seed's
/// first tree; on the engine as built those seeds pass.
#[test]
fn the_generator_catches_a_question_run_twice() {
    if !LAYOUTS_COUNTED {
        eprintln!("skipped: a release build counts no questions per node");
        return;
    }
    let back = set_drop_margin_answers(true);
    let faults: Vec<(u64, String)> = (BLOCK_SEEDS..BLOCK_SEEDS + 100)
        .filter_map(|seed| run(seed, SEQUENTIAL, 0, false).map(|f| (seed, f)))
        .collect();
    set_drop_margin_answers(back);
    // D397 (a), a question run twice, and (b), a second of one kind in a
    // cell, each caught on an engine variant, not only on hand-fed counters.
    for rule in ["(one run twice)", "(a second question of one kind at "] {
        let Some((seed, fault)) = faults.iter().find(|(_, f)| f.contains(rule)) else {
            panic!("a broken cache passed the generator's gate {rule} on 100 block seeds");
        };
        eprintln!(
            "{rule} seed {seed} caught: {}",
            fault.lines().next().unwrap_or_default()
        );
        assert_eq!(
            run(*seed, SEQUENTIAL, 0, false),
            None,
            "seed {seed} on the engine as built"
        );
    }
}

/// A kept size answer does not hide a margin change: an empty block whose
/// top margin changes inside a block of zero height moves what follows
/// it, the inner block's size unchanged, live as cold. Its parent is
/// measured (a flex column asks it a size), so the inner block keeps size
/// answers that carry the margin, and `verify` judges them whole (its
/// final layout's answer, which carries the margins too, is judged after
/// them).
#[test]
fn a_margin_change_under_a_block_of_the_same_size_moves_what_follows() {
    let build = |top: f32| {
        let empty = block(Display::Block, (top, 0.0), Vec::new());
        let inner = block(Display::Block, (0.0, 0.0), vec![empty]);
        let outer = block(Display::Block, (0.0, 0.0), vec![inner, label_row(3)]);
        let mut root = flex_column(vec![outer, label_row(4)]);
        root.recount();
        root
    };
    let space = Size {
        width: AvailableSpace::Definite(200.0),
        height: AvailableSpace::MaxContent,
    };
    for s in FOUR {
        let mut live = build(5.0);
        live.compute_root(space, &mut Count::default(), s);
        for top in [12.0, 12.0, 0.0, 7.0] {
            let empty = &mut live.children[0].children[0].children[0];
            empty.style.margin.top = length(top);
            let change = empty.settle(true, false, Change::None);
            let change = live.children[0].children[0].settle(false, false, change);
            let change = live.children[0].settle(false, false, change);
            live.settle(false, false, change);
            live.compute_root(space, &mut Count::default(), s);
            let mut cold = build(top);
            cold.compute_root(space, &mut Count::default(), s);
            assert_eq!(differ(&boxes(&live), &boxes(&cold)), None, "{s:?}, top {top}");
        }
    }
}

/// Issue 99 (the r4 review, Claude, PLAUSIBLE): the engine's grid puts its
/// cells' final layouts ahead in parallel, then places them in turn, and
/// gives up on the first cell whose layout brings up an out-of-flow box
/// (grid.rs `place`, for Taffy's grid): the cells after it would have run
/// for a question no one asks. `accept` takes no grid with a cell that has
/// a positioned box inside (`subtree_has_positioned`), so that happens only
/// if the count is stale. A positioned box deep in a cell, there from the
/// start or put there by a live edit, and taken out again, leaves the work
/// the same on every schedule (each schedule's live tree against the
/// sequential one's) and the boxes those of a cold rebuild. Forced (with
/// `accept`'s check removed, by hand), `place` gives up at the positioned
/// cell after the batch and the work is still the same (641 misses on each
/// schedule): Taffy's grid, which then runs, asks the cells the final
/// layouts the batch put, and finds them cached.
#[test]
fn a_grid_batch_runs_only_the_cells_it_places() {
    let space = Size {
        width: AvailableSpace::Definite(500.0),
        height: AvailableSpace::MaxContent,
    };
    // Cell `i` of 40: a static flex column holding a static one of a
    // typed row and a leaf, set absolute where `absolute` holds `i`: its
    // containing block is the grid, so it comes up through the cell.
    let make = |absolute: &[usize]| {
        fixed_grid(
            (0..40)
                .map(|i| {
                    let mut deep = text(&label(i + 2));
                    if absolute.contains(&i) {
                        deep.style.position = Position::Absolute;
                    }
                    let mut inner = flex_column(vec![label_row(i), deep]);
                    inner.style.position = Position::Static;
                    let mut cell = flex_column(vec![inner, label_row(i + 1)]);
                    cell.style.position = Position::Static;
                    cell
                })
                .collect(),
        )
    };
    let edits: [&[usize]; 4] = [&[], &[0], &[3, 20], &[]];
    let (differs, jobs) = same_work(&|| make(&[]), space);
    assert_eq!(differs, None);
    assert!(jobs > 0, "the grid sent no batch");
    for at in &edits[1..3] {
        assert_eq!(same_work(&|| make(at), space).0, None, "{at:?} from the start");
    }
    let mut first: Option<Vec<u64>> = None;
    for s in FOUR {
        let mut live = make(&[]);
        live.compute_root(space, &mut Count::default(), s);
        let mut misses = Vec::new();
        for (from, to) in edits.iter().zip(&edits[1..]) {
            for i in from.iter().chain(to.iter()) {
                let set = to.contains(i);
                let cell = &mut live.children[*i];
                let deep = &mut cell.children[0].children[1];
                deep.style.position = if set { Position::Absolute } else { Position::Relative };
                let change = deep.settle(true, false, Change::None);
                let change = cell.children[0].settle(false, false, change);
                let change = cell.settle(false, false, change);
                live.settle(false, false, change);
            }
            misses.push(live.compute_root(space, &mut Count::default(), s).misses);
            let mut cold = make(to);
            cold.compute_root(space, &mut Count::default(), SEQUENTIAL);
            assert_eq!(differ(&boxes(&live), &boxes(&cold)), None, "{s:?} at {to:?}");
        }
        match &first {
            None => first = Some(misses),
            Some(m) => assert_eq!(&misses, m, "{s:?}: misses after each edit, sequential's"),
        }
    }
}

/// A margin costs no work: a column of blocks with a top margin runs as
/// many algorithms and sends as many jobs as the same column without one,
/// on every schedule (before, the margin made each block's size answer one
/// the cache dropped).
#[test]
fn a_block_with_a_vertical_margin_does_the_work_of_one_without() {
    let space = Size {
        width: AvailableSpace::Definite(400.0),
        height: AvailableSpace::MaxContent,
    };
    let column = |margin: f32| {
        flex_column(
            (0..200)
                .map(|i| block(Display::Block, (margin, 0.0), vec![label_row(i)]))
                .collect(),
        )
    };
    for s in FOUR {
        let work = |margin: f32| {
            let mut n = column(margin);
            n.recount();
            let stats = n.compute_root(space, &mut Count::default(), s);
            (stats.misses, stats.jobs)
        };
        assert_eq!(work(1.0), work(0.0), "{s:?}: (misses, jobs) with a margin, without");
    }
}

fn edge_probe_runs(requests: &[taffy::LayoutInput]) -> Vec<taffy::LayoutInput> {
    let mut n = text("a");
    n.recount();
    n.trace_questions();
    n.question_pass(&mut |node| {
        for &p in requests {
            trace_ask(node, p, &mut Count::default());
        }
    });
    n.questions().iter().filter(|q| q.ran).map(|q| q.projected).collect()
}

#[test]
fn edge_doubling_widths() {
    let mut w = vec![1.0];
    let mut parent = None;
    for depth in 1..=5 {
        let p: Vec<_> = w.iter().map(|&v| probe(v, 40.)).collect();
        let child = edge::work(&edge_probe_runs(&p));
        if let Some(before) = parent {
            assert_eq!(
                edge::fault(before, child, (1, 1)),
                (depth >= 3).then_some("E1"),
                "depth {depth}"
            );
        }
        parent = Some(child);
        w = w.iter().flat_map(|&v| [2. * v, 2. * v + 1.]).collect();
    }
}

#[test]
fn edge_doubling_heights() {
    // A literal h, h+1 starting at the incoming height has overlapping
    // siblings. Use disjoint adjacent pairs for the doubling case.
    for double in [true, false] {
        let mut heights = vec![1.0];
        let mut parent = None;
        for depth in 0..=5 {
            let p: Vec<_> = heights
                .iter()
                .map(|&v| {
                    let mut a = probe(40., v);
                    a.known_dimensions.height = Some(v);
                    a
                })
                .collect();
            let child = edge::work(&edge_probe_runs(&p));
            if let Some(before) = parent {
                assert_eq!(
                    edge::fault(before, child, (1, 1)),
                    (double && depth >= 3).then_some("E2"),
                    "depth {depth}"
                );
            }
            parent = Some(child);
            heights = heights
                .iter()
                .flat_map(|&v| {
                    let h = if double { 2. * v } else { v };
                    [h, h + 1.]
                })
                .collect();
        }
    }
}

#[test]
fn edge_referee_catches_a_missing_column_probe() {
    fn caught(n: &N, d: &Desc) -> bool {
        let parent = edge_work(n, d);
        n.children.iter().zip(&d.children).any(|(c, desc)| {
            (!d.css
                && d.kind == Some(Kind::Column)
                && edge::fault(parent, edge_work(c, desc), edge::terms(d).1).is_none()
                && edge::fault(parent, edge_work(c, desc), (1, 0)) == Some("E2"))
                || caught(c, desc)
        })
    }
    assert!(generator_seeds(300).any(|seed| {
        let (d, s) = seeded(seed);
        let mut n = build(&d);
        n.recount();
        n.trace_questions();
        n.compute_root(s, &mut Count::default(), SEQUENTIAL);
        caught(&n, &d)
    }));
}

/// Adapt public observer events to the independent referee. Never count
/// the second request of a batched measure when it hits on the caller.
fn edge_runs<'a>(n: &'a N, d: &Desc) -> Vec<&'a Question> {
    n.questions()
        .iter()
        .filter(|q| q.ran && edge::counts(d, q.raw))
        .collect()
}

fn edge_work(n: &N, d: &Desc) -> edge::Work {
    let ran: Vec<_> = edge_runs(n, d).iter().map(|q| q.projected).collect();
    let w = edge::work(&ran);
    assert_eq!(n.edge_work(), (w.w, w.q), "{:?} {ran:?}", edge::terms(d));
    w
}

fn edge_list(n: &N, d: &Desc) -> String {
    fn show(p: taffy::LayoutInput) -> String {
        let number = |v: Option<f32>| v.map_or_else(|| "-".to_owned(), |x| x.to_string());
        let axis = |known: Option<f32>, space: AvailableSpace| {
            let limit = match space {
                AvailableSpace::Definite(v) => v.to_string(),
                AvailableSpace::MinContent => "min".to_owned(),
                AvailableSpace::MaxContent => "U".to_owned(),
            };
            known.map_or_else(|| format!("<{limit}"), |v| format!("={v}/{limit}"))
        };
        let mode = match (p.run_mode, p.axis) {
            (taffy::RunMode::PerformLayout, _) => "L",
            (taffy::RunMode::PerformHiddenLayout, _) => "H",
            (_, taffy::RequestedAxis::Both) => "B",
            (_, taffy::RequestedAxis::Vertical) => "V",
            _ => "I",
        };
        let definite = p.known_dimensions_are_definite;
        let margins = p.vertical_margins_are_collapsible;
        let flags = [
            p.sizing_mode == taffy::SizingMode::ContentSize,
            definite.width,
            definite.height,
            margins.start,
            margins.end,
        ]
        .map(u8::from);
        format!(
            "{mode}({},{},{},{},{}{}{}{}{})",
            axis(p.known_dimensions.width, p.available_space.width),
            axis(p.known_dimensions.height, p.available_space.height),
            number(p.parent_size.width),
            number(p.parent_size.height),
            flags[0],
            flags[1],
            flags[2],
            flags[3],
            flags[4]
        )
    }
    edge_runs(n, d)
        .into_iter()
        .map(|q| {
            let owner = q.caller.map_or_else(|| "root".to_owned(), show);
            let [w, h] = q.answer.size.map(f32::from_bits);
            format!("{owner}→{}[{w},{h}]", show(q.projected))
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn edge_report(n: &N, d: &Desc, seed: u64, step: &str, s: Schedule, tree: &str) {
    let mut totals = [0usize; 3];
    let mut path = Vec::new();
    let named = matches!(seed, 2000001 | 3000000 | 45 | 250 | 25)
        && step == "cold"
        && !s.parallel
        && !s.reverse
        && tree == "fresh";
    let selected = std::env::var("IMA_EDGE").ok().as_deref() == Some(&format!("seed {seed}"));
    let mut report = |parent: &N, p: &Desc, child: &N, c: &Desc, wp: edge::Work, wc: edge::Work, path: &[usize]| {
        let (name, terms) = edge::terms(p);
        totals[0] += 1;
        let failure = edge::fault(wp, wc, terms);
        if let Some(law) = failure {
            totals[1] += usize::from(law.contains("E1"));
            totals[2] += usize::from(law.contains("E2"));
        }
        if selected || failure.is_some() || (named && wc.q >= 3) {
            println!(
                "EDGE {} {name} {} {tree} {seed} {step} {s:?} {path:?} ({},{})→({},{}) P=[{}] c=[{}]",
                failure.unwrap_or("named"),
                edge::terms(c).0,
                wp.w,
                wp.q,
                wc.w,
                wc.q,
                edge_list(parent, p),
                edge_list(child, c)
            );
        }
    };
    type Report<'a> = dyn FnMut(&N, &Desc, &N, &Desc, edge::Work, edge::Work, &[usize]) + 'a;
    fn walk(n: &N, d: &Desc, wp: edge::Work, path: &mut Vec<usize>, report: &mut Report<'_>) {
        assert_eq!(n.children.len(), d.children.len());
        for (i, (child, c)) in n.children.iter().zip(&d.children).enumerate() {
            let wc = edge_work(child, c);
            path.push(i);
            report(n, d, child, c, wp, wc, path);
            walk(child, c, wc, path, report);
            path.pop();
        }
    }
    walk(n, d, edge_work(n, d), &mut path, &mut report);
    println!("EDGES {tree} {} {} {}", totals[0], totals[1], totals[2]);
}

/// D440 revisit 1. The sibling exposes the row's basis before shrink.
/// The first child's percentage padding exposes the final width. Both
/// change with the outer width. Goldens from typed_layout/edge_chrome.html.
#[test]
fn edge_flex_auto_basis_and_definite_height() {
    let block = |w, h| {
        css_box(
            Style {
                size: Size {
                    width: length(w),
                    height: length(h),
                },
                ..Style::default()
            },
            vec![],
        )
    };
    for [w, h, row_h, sibling_h, wrap_w, pad, filler_w] in [
        [160., 105., 70., 35., 100., 50., 60.],
        [140., 105., 69., 36., 90., 45., 50.],
        [160., 180., 120., 60., 80., 40., 80.],
        [140., 180., 115., 60., 70., 35., 70.],
    ] {
        let mut first = block(40., 0.);
        first.style.padding.top = LengthPercentage::percent(0.5);
        let wrap = css_box(
            Style {
                display: Display::Flex,
                flex_grow: 1.,
                flex_direction: FlexDirection::Column,
                flex_wrap: FlexWrap::Wrap,
                size: Size {
                    width: auto(),
                    height: percent(1.),
                },
                ..Style::default()
            },
            vec![first, block(40., 40.), block(40., 40.)],
        );
        let mut filler = block(40., 1.);
        filler.style.flex_grow = 1.;
        let mut line = flex_row(vec![wrap, filler]);
        line.style.min_size.height = length(0.);
        let mut sibling = block(10., 60.);
        sibling.style.min_size.height = length(0.);
        let mut outer = flex_column(vec![line, sibling]);
        outer.style.size = Size {
            width: length(w),
            height: length(h),
        };
        outer.recount();
        outer.trace_questions();
        outer.compute_root(Size::MAX_CONTENT, &mut Count::default(), SEQUENTIAL);
        let row = &outer.children[0];
        let item = &row.children[0];
        assert_close(
            &[
                row.layout().size.height,
                outer.children[1].layout().size.height,
                item.layout().size.width,
                item.children[0].layout().size.height,
                row.children[1].layout().size.width,
            ],
            &[row_h, sibling_h, wrap_w, pad, filler_w],
        );
        let runs = |n: &N| {
            n.questions()
                .iter()
                .filter(|q| q.ran)
                .map(|q| q.projected)
                .collect::<Vec<_>>()
        };
        let parent = edge::work(&runs(row));
        let questions = runs(item);
        let child = edge::work(&questions);
        assert_eq!(row.edge_work(), (parent.w, parent.q));
        assert_eq!(item.edge_work(), (child.w, child.q));
        let widths: Vec<_> = questions.iter().filter_map(|p| p.known_dimensions.width).collect();
        assert_close(&widths, &[w / 2., wrap_w]);
        // Both horizontal requests form lines in this wrapping column.
        // The two concrete widths coincide only in the unshrunk controls.
        assert_eq!(parent, edge::Work { w: 1, q: 2 });
        assert_eq!(
            child,
            edge::Work {
                w: if h == 105. { 3 } else { 2 },
                q: 4
            }
        );
        assert_eq!(edge::fault(parent, child, edge::FLEX_ROW), (h == 105.).then_some("E1"));
    }
}
