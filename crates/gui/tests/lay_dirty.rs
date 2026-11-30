//! ADR-0042 dirty-child discovery and recovery.
use gui::layout::engine::{Change, Measure, MeasureReads, Measured, Node, Schedule};
use taffy::prelude::*;

struct Label(u16);

impl Measure for Label {
    type Cx = ();
    fn reads(&self) -> MeasureReads {
        assert_ne!(self.0, u16::MAX - 1, "injected settle panic");
        MeasureReads::TEXT
    }
    fn measure(&self, _: &mut (), _: Size<Option<f32>>, _: Size<AvailableSpace>) -> Measured {
        assert_ne!(self.0, u16::MAX, "injected measure panic");
        Size {
            width: f32::from(self.0),
            height: 20.0,
        }
        .into()
    }
}

type Tree = Node<Style<String>, Label>;

fn tree(widths: &[u16]) -> Tree {
    let mut root = Tree::column(Style::default(), |slots| {
        for &width in widths {
            slots.fixed(
                20.0,
                Tree::row(Style::default(), |row| {
                    row.hug(Tree::new(Style::default(), Some(Label(width))));
                }),
            );
        }
    });
    root.style.size.width = length(300.0);
    root.recount();
    root
}

fn run(tree: &mut Tree) -> u64 {
    tree.compute_root(Size::MAX_CONTENT, &mut (), Schedule::default())
        .scanned
}

#[expect(clippy::indexing_slicing, reason = "fixture rows each contain one label")]
fn edit(root: &mut Tree, index: usize, width: u16) {
    let row = &mut root.children[index];
    row.children[0].leaf = Some(Label(width));
    let child = row.children[0].settle(false, true, Change::None);
    let change = row.settle_child(0, child);
    root.settle_child(index, change);
}

fn check(root: &Tree, cold: &Tree) {
    assert_eq!(root.layout(), cold.layout());
    assert_eq!(root.children.len(), cold.children.len());
    for (a, b) in root.children.iter().zip(&cold.children) {
        check(a, b);
    }
}

#[test]
fn mounted_binding_discovers_only_its_row() {
    mounted_binding(false);
}

#[test]
fn one_offstage_sibling_keeps_discovery_bounded() {
    mounted_binding(true);
}

fn mounted_binding(offstage: bool) {
    use gui::layout::{LayoutTree, UiState};
    use gui::prelude::*;
    let mut expected = None;
    for n in [100, 1000, 10_000] {
        let width = gui::reactive::Signal::new(20.0);
        let root = gui::column(|col| {
            for i in 0..n {
                if offstage && i == 0 {
                    col.fixed(20.0, gui::div().display(gui::Display::None));
                    continue;
                }
                col.fixed(
                    20.0,
                    gui::row(|row| {
                        if i == n / 2 {
                            row.hug(gui::div().named("edited").width(move || width.get()).height(10.0));
                        } else {
                            row.hug(gui::div().size(10.0));
                        }
                    }),
                );
            }
        })
        .into_element();
        let mut tree = LayoutTree::new();
        let mut motion = gui::Motion::default();
        let mut text = gui::text::TextSystem::new();
        let state = UiState::default();
        tree.layout(&root, 300.0, 600.0, &state, &mut motion, &mut text);
        width.set(42.0);
        let frame = tree.layout(&root, 300.0, 600.0, &state, &mut motion, &mut text);
        assert_eq!(
            frame
                .nodes
                .iter()
                .find(|n| n.name == Some("edited"))
                .map(|n| n.bounds(gui::inspect::OUTSIDE).width),
            Some(42.0)
        );
        let stats = tree.stats();
        let counts = (stats.scanned, stats.calls, stats.misses, stats.overflow_walk);
        if offstage {
            eprintln!("one offstage sibling, {n} rows: {counts:?} (scans, calls, misses, overflow walk)");
        }
        assert_eq!(*expected.get_or_insert(counts), counts);
    }
}

#[test]
fn dirty_discovery_is_independent_of_row_count() {
    let counts = [100, 1_000, 10_000].map(|n| {
        let mut root = tree(&vec![20; n]);
        run(&mut root);
        edit(&mut root, n / 2, 35);
        run(&mut root)
    });
    assert_eq!(counts, [counts[0]; 3]);
}

#[test]
fn unwind_recovers_pending_rows_before_the_next_edit() {
    let mut root = tree(&[20; 100]);
    run(&mut root);
    edit(&mut root, 91, u16::MAX);
    edit(&mut root, 42, 72);
    assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(&mut root))).is_err());
    edit(&mut root, 91, 27);
    run(&mut root);
    let mut widths = [20; 100];
    widths[91] = 27;
    widths[42] = 72;
    let mut cold = tree(&widths);
    run(&mut cold);
    check(&root, &cold);
    edit(&mut root, 4, 37);
    assert!(run(&mut root) < 100);
}

#[test]
fn interrupted_settle_can_retry_with_another_row_pending() {
    let mut widths = [20; 100];
    let mut root = tree(&widths);
    run(&mut root);
    edit(&mut root, 91, 54);
    assert!(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| edit(&mut root, 43, u16::MAX - 1))).is_err());
    edit(&mut root, 43, 67);
    assert!(run(&mut root) < 100);
    widths[91] = 54;
    widths[43] = 67;
    let mut cold = tree(&widths);
    run(&mut cold);
    check(&root, &cold);
}

#[test]
fn reorder_then_edit_uses_current_slots() {
    let mut widths = [20; 100];
    let mut root = tree(&widths);
    run(&mut root);
    edit(&mut root, 92, 320);
    widths[92] = 320;
    root.children.swap(5, 92);
    widths.swap(5, 92);
    root.settle(false, true, Change::Outer);
    edit(&mut root, 92, 31);
    widths[92] = 31;
    run(&mut root);
    let mut cold = tree(&widths);
    run(&mut cold);
    check(&root, &cold);
    edit(&mut root, 5, 50);
    assert!(run(&mut root) < 100);
}
