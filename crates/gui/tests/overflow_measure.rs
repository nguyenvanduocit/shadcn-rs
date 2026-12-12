//! ADR-0042 counts for edits to one mounted label in an eager column.
#![expect(clippy::expect_used, reason = "fixed test fixture")]
use gui::layout::engine::{Change, Measure, MeasureReads, Measured, Node, Schedule, Stats, Worker};
use taffy::prelude::*;

#[global_allocator]
static HEAP: gui::heap::Counting = gui::heap::COUNTING;

struct Label(&'static str);
struct Context;
impl Worker for Context {
    fn with_worker<R>(f: impl FnOnce(&mut Self) -> R) -> R {
        f(&mut Self)
    }
}
impl Measure for Label {
    type Cx = Context;
    fn reads(&self) -> MeasureReads {
        MeasureReads::TEXT
    }
    fn measure(&self, _: &mut Context, _: Size<Option<f32>>, _: Size<AvailableSpace>) -> Measured {
        Size {
            width: f32::from(u16::try_from(self.0.len()).expect("short fixture label")) * 7.0,
            height: 20.0,
        }
        .into()
    }
}
type N = Node<taffy::Style<String>, Label>;

fn sized(width: f32, height: f32) -> N {
    N::new(
        Style {
            size: Size {
                width: length(width),
                height: length(height),
            },
            ..Style::default()
        },
        None,
    )
}

fn siblings(n: usize, first: N, position: Position) -> N {
    let mut node = N::new(
        Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            position,
            size: Size {
                width: length(100.0),
                height: auto(),
            },
            ..Style::default()
        },
        None,
    );
    node.children.push(first);
    node.children.extend((1..n).map(|_| sized(10.0, 1.0)));
    node
}

fn positioned_list(n: usize, label: &'static str, adornment: bool) -> N {
    positioned_column(n, n, label, adornment)
}

fn positioned_column(n: usize, unrelated: usize, label: &'static str, adornment: bool) -> N {
    let mut column = N::column(Style::default(), |slots| {
        for i in 0..n {
            let label = if i == 0 {
                label
            } else if i == 1 && !adornment {
                "abcdefghijklmnopqrstuvwxyz"
            } else {
                "row 500"
            };
            let leaf = N::new(Style::default(), Some(Label(label)));
            let row = if i == 0 && adornment {
                let mut row = N::new(
                    Style {
                        display: Display::Block,
                        ..Style::default()
                    },
                    None,
                );
                let mut icon = sized(8.0, 8.0);
                icon.style.position = Position::Absolute;
                row.children = vec![icon, leaf];
                row
            } else {
                N::row(Style::default(), |slots| {
                    slots.hug(leaf);
                })
            };
            slots.fixed(20.0, row);
        }
    });
    column.style.size.width = length(if adornment { 300.0 } else { 100.0 });
    if !adornment {
        column.style.position = Position::Absolute;
    }
    let mut root = siblings(
        unrelated,
        siblings(unrelated, column, Position::Static),
        Position::Relative,
    );
    root.recount();
    root
}

fn geometry(n: &N) -> Vec<taffy::Layout> {
    fn collect(n: &N, out: &mut Vec<taffy::Layout>) {
        out.push(*n.layout());
        for child in &n.children {
            collect(child, out);
        }
    }
    let mut out = Vec::new();
    collect(n, &mut out);
    out
}

fn static_rows(n: usize, position: Position, label: &'static str, icon_width: f32) -> N {
    let mut root = N::column(Style::default(), |slots| {
        for i in 0..n {
            let mut row = N::new(
                Style {
                    display: Display::Block,
                    position: Position::Static,
                    ..Style::default()
                },
                None,
            );
            let mut icon = sized(if i == 0 { icon_width } else { 8.0 }, 8.0);
            icon.style.position = position;
            icon.style.inset.right = length(0.0);
            row.children = vec![
                icon,
                N::new(Style::default(), Some(Label(if i == 0 { label } else { "abcd" }))),
            ];
            slots.fixed(20.0, row);
        }
    });
    root.style.position = Position::Static;
    root.style.size.width = length(300.0);
    root.recount();
    root
}

fn icb_space(width: f32) -> Size<AvailableSpace> {
    Size {
        width: AvailableSpace::Definite(width),
        height: AvailableSpace::Definite(600.0),
    }
}

fn icb_rename(n: usize, position: Position, schedule: Schedule) -> (Stats, u64) {
    let space = icb_space(300.0);
    let mut live = static_rows(n, position, "abcd", 8.0);
    live.compute_root(space, &mut Context, schedule);
    let row = live.children.first_mut().expect("fixture row");
    let label = row.children.get_mut(1).expect("label after the icon");
    label.leaf = Some(Label("abcdef"));
    let change = label.settle(false, true, Change::None);
    let change = row.settle_child(1, change);
    live.settle_child(0, change);
    let (stats, heap) = gui::heap::measure(|| live.compute_root(space, &mut Context, schedule));
    let mut cold = static_rows(n, position, "abcdef", 8.0);
    cold.compute_root(space, &mut Context, Schedule::default());
    assert_eq!(geometry(&live), geometry(&cold));
    assert_eq!(live.hoisted(), cold.hoisted());
    (stats, heap.expect("counting allocator").allocations)
}

#[test]
fn static_rows_with_absolute_icons() {
    for position in [Position::Absolute, Position::Fixed] {
        let counts = [100, 1000, 10_000].map(|n| {
            let (s, _) = icb_rename(n, position, Schedule::default());
            (s.calls, s.misses, s.overflow_walk)
        });
        assert!(
            counts.iter().all(|&(calls, misses, _)| calls <= 4 && misses <= 2),
            "{position:?} {counts:?}"
        );
        assert_eq!(counts, [counts[0]; 3]);
    }
}

#[test]
fn initial_containing_block_repositions_a_resized_icon_and_tracks_viewport_size() {
    for position in [Position::Absolute, Position::Fixed] {
        let mut live = static_rows(3, position, "abcd", 8.0);
        live.compute_root(icb_space(300.0), &mut Context, Schedule::default());
        let row = &mut live.children[0];
        row.children[0].style.size.width = length(24.0);
        let change = row.children[0].settle(true, false, Change::None);
        let change = row.settle_child(0, change);
        live.settle_child(0, change);
        for width in [300.0, 400.0] {
            live.compute_root(icb_space(width), &mut Context, Schedule::default());
            let mut cold = static_rows(3, position, "abcd", 24.0);
            cold.compute_root(icb_space(width), &mut Context, Schedule::default());
            assert_eq!(geometry(&live), geometry(&cold));
            assert_eq!(live.hoisted(), cold.hoisted());
            assert_eq!(live.children[0].children[0].layout().location.x, width - 24.0);
        }
    }
}

/// Issue 1116. Vary the number of siblings and the replacement label.
/// Only the changed label and its fixed row should miss, even when that
/// label used to supply the hoisted column's rightmost edge.
#[test]
fn hoisted_shrink_keeps_the_fixed_row_budget() {
    let mut seed = 1116_u32;
    for i in 0..16 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let n = if i == 0 {
            100
        } else {
            usize::try_from(seed % 100).expect("small fixture").saturating_add(2)
        };
        let new = if i == 0 || seed & 1 == 0 {
            "short"
        } else {
            "replacement"
        };
        let mut live = positioned_list(n, "abcdefghijklmnopqrstuvwxyz0123456789", false);
        let space = Size {
            width: AvailableSpace::Definite(300.),
            height: AvailableSpace::MaxContent,
        };
        let schedule = Schedule {
            parallel: seed & 2 != 0,
            reverse: seed & 4 != 0,
        };
        live.compute_root(space, &mut Context, schedule);
        let wrapper = &mut live.children[0];
        let column = &mut wrapper.children[0];
        let row = &mut column.children[0];
        let leaf = &mut row.children[0];
        leaf.leaf = Some(Label(new));
        let change = leaf.settle(false, true, Change::None);
        let change = row.settle_child(0, change);
        let change = column.settle_child(0, change);
        let change = wrapper.settle_child(0, change);
        live.settle_child(0, change);
        let s = live.compute_root(space, &mut Context, schedule);
        let mut cold = positioned_list(n, new, false);
        cold.compute_root(space, &mut Context, Schedule::default());
        assert_eq!(geometry(&live), geometry(&cold));
        assert_eq!(live.layout().scrollable_overflow_rect.right, 182.);
        assert!(s.calls <= 4 && s.misses <= 2, "{n} {schedule:?} {s:?}");
    }
}

#[test]
#[ignore = "score.py --measure"]
fn initial_containing_block_edits() {
    let mut expected = None;
    let mut rows = Vec::new();
    let mut scan = None;
    for n in [100, 1000, 10_000] {
        for parallel in [false, true] {
            for reverse in [false, true] {
                let (s, alloc) = icb_rename(n, Position::Absolute, Schedule { parallel, reverse });
                let counts = (s.calls, s.misses, s.overflow_walk, alloc);
                assert!(s.calls <= 4 && s.misses <= 2, "{s:?}");
                assert_eq!(*expected.get_or_insert(counts), counts);
                assert_eq!(*scan.get_or_insert(s.scanned), s.scanned);
                assert!(s.scanned <= u64::try_from(n).expect("row count").saturating_add(2));
            }
        }
        rows.push((n, scan.expect("four schedules")));
    }
    let (calls, misses, walk, alloc) = expected.expect("three sizes");
    println!();
    for (n, scan) in rows {
        println!(
            "LAYOUT-MEASURE initial containing block rename n={n}: layout_calls {calls} layout_misses {misses} overflow_walk {walk} layout_scan {scan} alloc {alloc}"
        );
    }
}

#[test]
#[ignore = "score.py --measure"]
fn hoisted_edits() {
    for (case, before, after, adornment) in [
        ("hoisted shrink", "abcdefghijklmnopqrstuvwxyz0123456789", "short", false),
        ("adorned same-width", "row 500", "row 501", true),
        ("adorned in-box", "row 500", "an edited row label", true),
    ] {
        let mut expected = None;
        let mut rows = Vec::new();
        let mut scan = None;
        for n in [100, 1000, 10_000] {
            for parallel in [false, true] {
                for reverse in [false, true] {
                    let schedule = Schedule { parallel, reverse };
                    let mut live = positioned_list(n, before, adornment);
                    let space = Size {
                        width: AvailableSpace::Definite(300.0),
                        height: AvailableSpace::MaxContent,
                    };
                    live.compute_root(space, &mut Context, schedule);
                    if !adornment {
                        assert_eq!(live.layout().scrollable_overflow_rect.right, 252.0);
                    }
                    let wrapper = &mut live.children[0];
                    let column = &mut wrapper.children[0];
                    let row = &mut column.children[0];
                    let leaf = &mut row.children[usize::from(adornment)];
                    leaf.leaf = Some(Label(after));
                    let change = leaf.settle(false, true, Change::None);
                    let change = row.settle_child(usize::from(adornment), change);
                    let change = column.settle_child(0, change);
                    let change = wrapper.settle_child(0, change);
                    live.settle_child(0, change);
                    let (s, heap) = gui::heap::measure(|| live.compute_root(space, &mut Context, schedule));
                    let mut cold = positioned_list(n, after, adornment);
                    cold.compute_root(space, &mut Context, Schedule::default());
                    assert_eq!(geometry(&live), geometry(&cold));
                    if !adornment {
                        assert_eq!(live.layout().scrollable_overflow_rect.right, 182.0);
                        assert_eq!(s.placements, 1, "{case}: {s:?}");
                        assert_eq!(s.overflow_walk, 2, "column and containing block");
                    }
                    let counts = (
                        s.calls,
                        s.misses,
                        s.overflow_walk,
                        heap.expect("counting allocator").allocations,
                    );
                    let budget = if case == "adorned same-width" { (2, 1) } else { (4, 2) };
                    assert!(s.calls <= budget.0 && s.misses <= budget.1, "{case}: {s:?}");
                    assert_eq!(*expected.get_or_insert(counts), counts, "{case}: {schedule:?} {n}");
                    assert_eq!(*scan.get_or_insert(s.scanned), s.scanned);
                }
            }
            rows.push((n, scan.expect("four schedules")));
        }
        let (calls, misses, walk, alloc) = expected.expect("three sizes");
        for (n, scan) in rows {
            println!(
                "LAYOUT-MEASURE {case} n={n}: layout_calls {calls} layout_misses {misses} overflow_walk {walk} layout_scan {scan} alloc {alloc}"
            );
        }
    }
}

#[test]
fn static_position_move_survives_an_intermediate_cache_hit() {
    fn fixture(n: usize, height: f32) -> N {
        let mut source = sized(100.0, 80.0);
        source.style.display = Display::Block;
        source.style.position = Position::Static;
        let mut leaf = sized(16.0, 6.0);
        leaf.style.position = Position::Absolute;
        // Keep both in-flow baselines fixed while the cut between the two
        // spacers moves. The absolute box takes its static position at the cut.
        source.children = vec![
            sized(20.0, 1.0),
            sized(20.0, height),
            leaf,
            sized(20.0, 40.0 - height),
            sized(20.0, 1.0),
        ];
        let mut root = siblings(n, siblings(n, source, Position::Static), Position::Relative);
        root.recount();
        root
    }
    let mut expected = None;
    for n in [100, 1000] {
        let mut live = fixture(n, 10.0);
        let space = icb_space(300.0);
        live.compute_root(space, &mut Context, Schedule::default());
        let wrapper = &mut live.children[0];
        let source = &mut wrapper.children[0];
        source.children[1].style.size.height = length(29.0);
        source.children[3].style.size.height = length(11.0);
        let first = source.children[1].settle(true, false, Change::None);
        let second = source.children[3].settle(true, false, Change::None);
        let first = source.settle_child(1, first);
        let change = first.max(source.settle_child(3, second));
        let change = wrapper.settle_child(0, change);
        live.settle_child(0, change);
        let s = live.compute_root(space, &mut Context, Schedule::default());
        let mut cold = fixture(n, 29.0);
        cold.compute_root(space, &mut Context, Schedule::default());
        assert_eq!(cold.children[0].children[0].children[2].layout().location.y, 30.0);
        assert_eq!(geometry(&live), geometry(&cold));
        let wrapper_run = live.children[0].run();
        live.invalidate();
        live.compute_root(space, &mut Context, Schedule::default());
        assert_eq!(wrapper_run, live.children[0].run());
        assert_eq!(geometry(&live), geometry(&cold));
        let counts = (s.calls, s.misses, s.overflow_walk, s.scanned);
        assert_eq!(*expected.get_or_insert(counts), counts);
    }
}

#[test]
fn positioned_column_resize_changes_only_its_rows() {
    let space = icb_space(300.0);
    for n in [100usize, 1_000, 10_000] {
        let mut expected = None;
        for unrelated in [1, n] {
            let mut live = positioned_column(n, unrelated, "short", false);
            live.compute_root(space, &mut Context, Schedule::default());
            let before = live.children[0].children[0]
                .children
                .iter()
                .map(|c| c.layout().size)
                .collect::<Vec<_>>();
            let wrapper = &mut live.children[0];
            let col = &mut wrapper.children[0];
            col.style.size.width = length(220.0);
            let change = col.settle(true, false, Change::None);
            let change = wrapper.settle_child(0, change);
            live.settle_child(0, change);
            let s = live.compute_root(space, &mut Context, Schedule::default());
            let mut cold = positioned_column(n, unrelated, "short", false);
            cold.children[0].children[0].style.size.width = length(220.0);
            cold.recount();
            cold.compute_root(space, &mut Context, Schedule::default());
            assert_eq!(geometry(&live), geometry(&cold));
            assert!(
                before
                    .iter()
                    .zip(&cold.children[0].children[0].children)
                    .all(|(size, c)| *size != c.layout().size)
            );
            let counts = (s.calls, s.misses, s.overflow_walk, s.scanned);
            assert_eq!(*expected.get_or_insert(counts), counts);
            assert!(s.calls <= 10 * u64::try_from(n).expect("fixture rows") + 10);
        }
    }
}

#[test]
#[ignore = "score.py --measure"]
fn positioned_size_change() {
    // The absolute leaf has no descendants. Only unrelated siblings scale.
    fn fixture(n: usize, width: f32) -> N {
        let mut leaf = sized(width, 8.0);
        leaf.style.position = Position::Absolute;
        let mut root = siblings(n, siblings(n, leaf, Position::Static), Position::Relative);
        root.recount();
        root
    }
    let mut expected = None;
    for n in [100, 1_000, 10_000] {
        for parallel in [false, true] {
            for reverse in [false, true] {
                let schedule = Schedule { parallel, reverse };
                let space = icb_space(300.0);
                let mut live = fixture(n, 220.0);
                live.compute_root(space, &mut Context, schedule);
                let wrapper = &mut live.children[0];
                let leaf = &mut wrapper.children[0];
                leaf.style.size.width = length(140.0);
                let change = leaf.settle(true, false, Change::None);
                let change = wrapper.settle_child(0, change);
                live.settle_child(0, change);
                let s = live.compute_root(space, &mut Context, schedule);
                let mut cold = fixture(n, 140.0);
                cold.compute_root(space, &mut Context, Schedule::default());
                assert_eq!(geometry(&live), geometry(&cold));
                assert_eq!(live.layout().scrollable_overflow_rect.right, 140.0);
                let counts = (s.calls, s.misses, s.overflow_walk, s.scanned);
                assert_eq!(*expected.get_or_insert(counts), counts);
                if !parallel && !reverse {
                    println!(
                        "\nLAYOUT-MEASURE positioned leaf shrink among unrelated siblings n={n}: layout_calls {} layout_misses {} overflow_walk {} layout_scan {}",
                        s.calls, s.misses, s.overflow_walk, s.scanned
                    );
                }
            }
        }
    }
}

#[test]
#[ignore = "score.py --measure"]
fn row_edits() {
    const WIDE: &str = "an unbroken label that extends beyond the fixed row width";
    for (case, before, after) in [
        ("in-box rename", "row 500", "an edited row label"),
        ("escaping shrink", WIDE, "row 500"),
        ("same-width rename", "row 500", "row 501"),
    ] {
        let mut expected = None;
        let mut results = Vec::new();
        let mut scan = None;
        for n in [100usize, 1_000, 10_000] {
            for parallel in [false, true] {
                for reverse in [false, true] {
                    let schedule = Schedule { parallel, reverse };
                    let mut tree = N::column(Style::default(), |slots| {
                        for i in 0..n {
                            slots.fixed(
                                20.0,
                                N::row(Style::default(), |row| {
                                    row.hug(N::new(
                                        Style::default(),
                                        Some(Label(if i == n / 2 { before } else { "row 500" })),
                                    ));
                                }),
                            );
                        }
                    });
                    tree.style.size.width = length(300.0);
                    tree.recount();
                    let space = Size {
                        width: AvailableSpace::Definite(300.0),
                        height: AvailableSpace::MaxContent,
                    };
                    tree.compute_root(space, &mut Context, schedule);
                    let row = &mut tree.children[n / 2];
                    row.children[0].leaf = Some(Label(after));
                    let change = row.children[0].settle(false, true, Change::None);
                    let change = row.settle_child(0, change);
                    tree.settle_child(n / 2, change);
                    let (s, heap) = gui::heap::measure(|| tree.compute_root(space, &mut Context, schedule));
                    let counts = (
                        s.calls,
                        s.misses,
                        s.overflow_walk,
                        heap.expect("counting allocator").allocations,
                    );
                    match case {
                        "in-box rename" => assert!(s.calls <= 4 && s.misses <= 2),
                        "same-width rename" => assert!(s.calls <= 2 && s.misses <= 1),
                        _ => {}
                    }
                    assert_eq!(*expected.get_or_insert(counts), counts, "{case} {n} {schedule:?}");
                    assert_eq!(*scan.get_or_insert(s.scanned), s.scanned, "{case} {n} {schedule:?}");
                    assert!(s.scanned <= u64::try_from(n).expect("row count").saturating_add(1));
                }
            }
            results.push((n, scan.expect("four schedules")));
        }
        let (calls, misses, walk, alloc) = expected.expect("three sizes");
        // The quiet test runner can leave its previous progress dot on this line.
        println!();
        for (n, scan) in results {
            println!(
                "LAYOUT-MEASURE {case} n={n}: layout_calls {calls} layout_misses {misses} overflow_walk {walk} layout_scan {scan} alloc {alloc}"
            );
        }
    }
}
