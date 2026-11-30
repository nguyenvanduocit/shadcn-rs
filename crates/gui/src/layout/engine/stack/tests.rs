//! Parallel planning (ADR-0039, amended by D098): what a blank column plans
//! on the layout pool (its items resolved, their probes worked out) is what
//! it plans in sequence, slot for slot.

#![expect(
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::cast_precision_loss,
    reason = "a test fixture: small numbers"
)]

use taffy::prelude::FlexDirection;
use taffy::{AvailableSpace, Display, Overflow, Point, Rect, Size};

use crate::layout::boxstyle::{BoxStyle, Len};
use crate::layout::engine::{Measure, MeasureReads, Measured, Node, Schedule};

/// Text measured at 7 px a character, 20 px a line, wrapped to the width.
#[derive(Debug)]
struct Text(usize);

impl Measure for Text {
    type Cx = ();
    fn reads(&self) -> MeasureReads {
        MeasureReads::TEXT
    }
    fn measure(&self, (): &mut (), known: Size<Option<f32>>, available: Size<AvailableSpace>) -> Measured {
        let full = self.0 as f32 * 7.0;
        let width = known.width.unwrap_or(match available.width {
            AvailableSpace::Definite(w) => full.min(w),
            AvailableSpace::MinContent => 7.0_f32.min(full),
            AvailableSpace::MaxContent => full,
        });
        let lines = if width > 0.0 {
            (full / width).ceil().max(1.0)
        } else {
            1.0
        };
        Measured::size(Size {
            width,
            height: known.height.unwrap_or(lines * 20.0),
        })
    }
}

type Tree = Node<BoxStyle, Text>;

fn with(style: BoxStyle, children: Vec<Tree>) -> Tree {
    let mut n = Node::new(style.settled(), None);
    n.children = children;
    n
}

/// Row `i`: a flex row of three texts, its style one of the cases the
/// column's planning works out differently (an automatic minimum, a set
/// one, a scroll container's zero, a definite basis, a margin).
fn row(i: usize) -> Tree {
    let mut s = BoxStyle {
        display: Display::Flex,
        padding: Rect {
            left: 4.0,
            right: 4.0,
            top: 2.0,
            bottom: 2.0,
        },
        ..BoxStyle::default()
    };
    match i % 5 {
        1 => s.min_size.height = Len::Px(30.0),
        2 => {
            s.overflow = Point {
                x: Overflow::Visible,
                y: Overflow::Scroll,
            };
        }
        3 => s.flex_basis = Len::Px(24.0),
        4 => s.margin.left = Len::Px(16.0),
        _ => {}
    }
    let texts = [3 + i % 7, 40 + i % 90, 1 + i % 3]
        .into_iter()
        .map(|n| Node::new(BoxStyle::default().settled(), Some(Text(n))))
        .collect();
    with(s, texts)
}

fn column(rows: usize) -> Tree {
    with(
        BoxStyle {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            // The stack takes a column of known width.
            size: Size {
                width: Len::Px(1200.0),
                height: Len::Auto,
            },
            ..BoxStyle::default()
        },
        (0..rows).map(row).collect(),
    )
}

/// The column's kept entries, laid out cold on `schedule`: each entry's
/// items, the probes its last fill planned, and the pass's misses (the
/// work, the same on every schedule: ADR-0039, rule 3).
fn planned(schedule: Schedule) -> (Vec<String>, String, u64) {
    let mut t = column(5000);
    t.recount();
    let stats = t.compute_root(
        Size {
            width: AvailableSpace::Definite(1200.0),
            height: AvailableSpace::MaxContent,
        },
        &mut (),
        schedule,
    );
    let memo = t.stack.as_ref().expect("a column of 5 000 keeps its items");
    let items = memo.entries.iter().map(|e| format!("{:?}", e.items)).collect();
    (items, format!("{:?}", memo.asks), stats.misses)
}

#[test]
fn a_blank_column_plans_on_the_pool_what_it_plans_in_sequence() {
    // A blank column of 5 000 rows on a parallel schedule plans on the pool
    // (`fill`: a batch runs, the entry is blank, PLAN_ITEMS or more): a
    // pool that skips its last chunk fails here.
    let pool = planned(Schedule {
        parallel: true,
        reverse: false,
    });
    let reversed = planned(Schedule {
        parallel: true,
        reverse: true,
    });
    let here = planned(Schedule::default());
    assert!(!here.1.is_empty() && here.0.len() == 1, "one entry, probes kept");
    assert_eq!(
        pool, here,
        "planned on the pool, the items and probes are the sequential ones"
    );
    assert_eq!(reversed, here, "and on the reversed schedule");
}
