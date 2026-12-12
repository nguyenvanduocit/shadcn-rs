//! What a node's cache answers at a known height (issues 91 and 92, D372).
//!
//! - **91.** A leaf whose style sets its width as a length has that width
//!   in a question of its inherent size, at any height its ratio would
//!   otherwise turn into a width: its width reads no height there. In a
//!   question of its content size (Taffy's flex and grid probes) its style
//!   size is not read and the ratio turns a known height into its width:
//!   there it reads the height.
//! - **92.** A both-sizes size question at a known height, on a node whose
//!   width reads no height and whose answer has the height it is given, is
//!   answered from an answer at the same width limit without a run: its
//!   width is that answer's, its height the one known (the seed-250 shape,
//!   `W(U)`, `B(<=0 x U)`, `B(<=0 x =h)`: the third is a hit). A node whose
//!   width reads its height never is.
//!
//! Each answer is judged against the same question put to a fresh node
//! (an empty cache: its own algorithm runs).

#![expect(
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::cast_precision_loss,
    reason = "a test: small numbers"
)]

use taffy::prelude::{TaffyMaxContent, auto, length};
use taffy::{AvailableSpace, LayoutInput, LayoutOutput, LengthPercentage, Line, Rect, RequestedAxis, RunMode, Size};
use taffy::{SizingMode, Style};

use super::{Align, Measure, MeasureReads, Measured, Node, Place, RunStats, Schedule, compute};

/// Text 7 px a character and 20 px a line, wrapped at spaces (its width
/// reads no height), or set in columns as tall as the height it is given
/// holds (its width reads it).
enum Leaf {
    Words(&'static str),
    Tall(&'static str),
}

impl Leaf {
    fn words(s: &str, width: AvailableSpace) -> Size<f32> {
        let longest = s.split(' ').map(str::len).max().unwrap_or(0) as f32 * 7.0;
        let all = s.len() as f32 * 7.0;
        let width = match width {
            AvailableSpace::MinContent => longest,
            AvailableSpace::MaxContent => all,
            AvailableSpace::Definite(w) => w.min(all).max(longest),
        };
        let lines = if all > width + 0.01 { 2.0 } else { 1.0 };
        Size {
            width,
            height: if s.is_empty() { 0.0 } else { lines * 20.0 },
        }
    }
}

impl Measure for Leaf {
    type Cx = ();

    fn reads(&self) -> MeasureReads {
        match self {
            Self::Words(_) => MeasureReads::TEXT,
            Self::Tall(_) => MeasureReads::ALL,
        }
    }

    fn measure(&self, (): &mut (), known: Size<Option<f32>>, available: Size<AvailableSpace>) -> Measured {
        match self {
            Self::Words(s) => Self::words(s, known.width.map_or(available.width, AvailableSpace::Definite)).into(),
            Self::Tall(s) => {
                let words = s.split(' ').count().max(1);
                let height = known.height.or(match available.height {
                    AvailableSpace::Definite(h) => Some(h),
                    _ => None,
                });
                let per = height.map_or(words, |h| ((h / 20.0).floor() as usize).clamp(1, words));
                Size {
                    width: known.width.unwrap_or(words.div_ceil(per) as f32 * 21.0),
                    height: known.height.unwrap_or(per as f32 * 20.0),
                }
                .into()
            }
        }
    }
}

type N = Node<Style<String>, Leaf>;

/// A named node maker.
type Shape = (&'static str, fn() -> N);

/// A named node maker and the known height it is asked at.
type ShapeAt = (&'static str, f32, fn() -> N);

/// A size question: `axis`, at a width `width` gives, at a known height
/// `known` (else unbounded), in `mode`.
fn ask(axis: RequestedAxis, width: AvailableSpace, known: Option<f32>, mode: SizingMode) -> LayoutInput {
    LayoutInput {
        run_mode: RunMode::ComputeSize,
        sizing_mode: mode,
        axis,
        known_dimensions: Size {
            width: None,
            height: known,
        },
        known_dimensions_are_definite: Size {
            width: true,
            height: true,
        },
        parent_size: Size::NONE,
        available_space: Size {
            width,
            height: known.map_or(AvailableSpace::MaxContent, AvailableSpace::Definite),
        },
        vertical_margins_are_collapsible: Line::FALSE,
    }
}

/// The seed-250 shape (issue 92): `W(U)`, `B(<=0 x U)`, `B(<=0 x =h)`.
fn seed_250(h: f32) -> [LayoutInput; 3] {
    let inherent = SizingMode::InherentSize;
    [
        ask(RequestedAxis::Horizontal, AvailableSpace::MaxContent, None, inherent),
        ask(RequestedAxis::Both, AvailableSpace::Definite(0.0), None, inherent),
        ask(RequestedAxis::Both, AvailableSpace::Definite(0.0), Some(h), inherent),
    ]
}

fn settled(mut n: N) -> N {
    n.recount();
    n
}

/// `questions` put to `make()` in turn: each answer, and the runs of its
/// own algorithm each took (0: a hit).
fn put(make: &dyn Fn() -> N, questions: &[LayoutInput]) -> Vec<(LayoutOutput, u64)> {
    let mut n = settled(make());
    let mut stats = RunStats::default();
    questions
        .iter()
        .map(|q| {
            let before = stats.misses;
            let out = compute(&mut n, *q, None, &mut (), Schedule::default(), &mut stats);
            (out, stats.misses - before)
        })
        .collect()
}

/// What a fresh node (nothing cached) answers `q`.
fn fresh(make: &dyn Fn() -> N, q: LayoutInput) -> LayoutOutput {
    let mut n = settled(make());
    compute(&mut n, q, None, &mut (), Schedule::default(), &mut RunStats::default())
}

/// Every answer `put` gave equals a fresh node's to the same question, in
/// its size and in what a parent reads of margins.
fn assert_fresh(make: &dyn Fn() -> N, questions: &[LayoutInput], got: &[(LayoutOutput, u64)], what: &str) {
    for (q, (out, _)) in questions.iter().zip(got) {
        let want = fresh(make, *q);
        assert_eq!(out.size, want.size, "{what}: {q:?}");
        if q.axis == RequestedAxis::Both {
            assert_eq!(out.baselines, want.baselines, "{what}: {q:?}");
        }
        assert_eq!(
            out.margins_can_collapse_through, want.margins_can_collapse_through,
            "{what}: {q:?}"
        );
    }
}

fn words(s: &'static str) -> N {
    N::new(Style::default(), Some(Leaf::Words(s)))
}

/// A leaf with a ratio whose style sets its width as a length.
fn ratio_with_width() -> N {
    N::new(
        Style {
            size: Size {
                width: length(40.0),
                height: auto(),
            },
            ..super::ratio::test_style(Style::default(), 2.0)
        },
        Some(Leaf::Words("ab cd")),
    )
}

/// Issue 92, gate (2): on a typed row of text and on a text leaf, the
/// third question of the seed-250 shape is a hit, the width of the
/// answer at `<=0` and the height known; the node ran one measure less.
#[test]
fn the_third_question_of_the_seed_250_shape_is_a_hit() {
    let shapes: [Shape; 3] = [
        ("typed row of text", || {
            N::row(Style::default(), |r| {
                r.hug(words("ab cd"));
            })
        }),
        ("typed column of text", || {
            N::column(Style::default(), |c| {
                c.hug(words("ab cd ef"));
            })
        }),
        ("text leaf", || words("ab cd")),
    ];
    for (name, make) in shapes {
        assert!(!settled(make()).width_reads_height, "{name}: its width reads no height");
        let questions = seed_250(30.0);
        let got = put(&make, &questions);
        assert_fresh(&make, &questions, &got, name);
        // Runs of its own algorithm and of its children's.
        let misses: Vec<u64> = got.iter().map(|(_, m)| *m).collect();
        assert!(misses[0] > 0 && misses[1] > 0, "{name}: {misses:?}");
        assert_eq!(misses[2], 0, "{name}: the third question is a hit");
        assert_eq!(got[2].0.size.width, got[1].0.size.width, "{name}");
        assert_eq!(got[2].0.size.height, 30.0, "{name}");
        if cfg!(debug_assertions) {
            let mut n = settled(make());
            let mut stats = RunStats::default();
            for q in questions {
                compute(&mut n, q, None, &mut (), Schedule::default(), &mut stats);
            }
            assert_eq!(n.passes().measures(), 2, "{name}: {}", n.passes().questions());
        }
    }
}

/// D430. In the original seed-250 column a fill takes its height from
/// its parent. Only the hugging column above keeps the D372 shortcut.
#[test]
fn baseline_path_through_a_fill_keeps_the_proposed_height() {
    let make: fn() -> N = || {
        N::column(Style::default(), |c| {
            c.fill(1.0, words("ab cd ef"));
        })
    };
    let column = settled(make());
    assert!(!column.width_reads_height && column.baseline_reads_height);
    let questions = seed_250(30.0);
    let got = put(&make, &questions);
    assert_fresh(&make, &questions, &got, "fill");
    assert!(got[2].1 > 0);
}

/// A node whose width reads its height never takes the path: each of the
/// three runs, and each answer is a fresh node's.
#[test]
fn a_node_whose_width_reads_its_height_runs_each_question() {
    let shapes: [Shape; 3] = [
        ("tall text", || {
            N::new(Style::default(), Some(Leaf::Tall("ab cd ef gh")))
        }),
        ("ratio leaf", || {
            N::new(
                Style {
                    ..super::ratio::test_style(Style::default(), 2.0)
                },
                Some(Leaf::Words("ab cd")),
            )
        }),
        ("typed row of tall text", || {
            N::row(Style::default(), |r| {
                r.hug(N::new(Style::default(), Some(Leaf::Tall("ab cd ef gh"))));
            })
        }),
    ];
    for (name, make) in shapes {
        assert!(settled(make()).width_reads_height, "{name}: its width reads its height");
        let questions = seed_250(30.0);
        let got = put(&make, &questions);
        assert_fresh(&make, &questions, &got, name);
        assert!(got.iter().all(|(_, m)| *m > 0), "{name}: each question runs");
    }
}

/// A leaf whose answer is not the height it is given (vertical padding
/// floors it; a min or max height clamps it) runs the question, and a
/// known height of zero, where an empty leaf's margins collapse through
/// it, is never answered from a size.
#[test]
fn a_leaf_whose_height_is_not_the_known_one_runs_the_question() {
    let shapes: [ShapeAt; 4] = [
        ("padded text", 2.0, || {
            N::new(
                Style {
                    padding: Rect {
                        left: LengthPercentage::length(0.0),
                        right: LengthPercentage::length(0.0),
                        top: LengthPercentage::length(3.0),
                        bottom: LengthPercentage::length(3.0),
                    },
                    ..Style::default()
                },
                Some(Leaf::Words("ab cd")),
            )
        }),
        ("text with a min height", 10.0, || {
            N::new(
                Style {
                    min_size: Size {
                        width: auto(),
                        height: length(25.0),
                    },
                    ..Style::default()
                },
                Some(Leaf::Words("ab cd")),
            )
        }),
        ("text with a max height", 30.0, || {
            N::new(
                Style {
                    max_size: Size {
                        width: auto(),
                        height: length(12.0),
                    },
                    ..Style::default()
                },
                Some(Leaf::Words("ab cd")),
            )
        }),
        ("empty text at a zero height", 0.0, || words("")),
    ];
    for (name, h, make) in shapes {
        let questions = seed_250(h);
        let got = put(&make, &questions);
        assert_fresh(&make, &questions, &got, name);
        assert_eq!(got[2].1, 1, "{name}: the question at a known height runs");
    }
}

/// The root box's width of a row in a row around a typed row or stack of
/// exact width 16_000_001 and left padding 0.5, the inner one laid out once
/// before in another parent if `primed` (its width-only answer cached).
fn padded_exact_width(stack: bool, primed: bool) -> f32 {
    let layout = |root: &mut N| {
        root.recount();
        root.compute_root(Size::MAX_CONTENT, &mut (), Schedule::default());
        root.layout().size.width
    };
    let style = Style::<String> {
        size: Size {
            width: length(16_000_001.0),
            height: length(30.0),
        },
        padding: Rect {
            left: LengthPercentage::length(0.5),
            right: LengthPercentage::length(0.0),
            top: LengthPercentage::length(0.0),
            bottom: LengthPercentage::length(0.0),
        },
        ..Style::default()
    };
    let leaf = N::new(Style::default(), None);
    let mut child = if stack {
        N::stack(style, |s| {
            s.child(
                Place {
                    x: Align::Start,
                    y: Align::Start,
                },
                leaf,
            );
        })
    } else {
        N::row(style, |r| {
            r.hug(leaf);
        })
    };
    if primed {
        let mut warm = N::row(Style::default(), |r| {
            r.fit(1.0, child);
        });
        layout(&mut warm);
        child = warm.children.pop().expect("the warm row's child");
    }
    let middle = N::row(Style::default(), |r| {
        r.hug(child);
    });
    let mut root = N::row(Style::default(), |r| {
        r.hug(middle);
    });
    layout(&mut root)
}

/// L2-COUNTS-A r1 L1 (Codex's repro): a typed row's or stack's width alone
/// at an exact outer width is that width, not the width less its padding
/// and plus it again in f32, so a both-sizes answer taken from it at a
/// known height has the width a fresh layout gives.
#[test]
fn an_exact_width_with_a_fractional_padding_is_answered_exactly() {
    for stack in [false, true] {
        let previous = super::cache::set_precision(super::cache::Precision::Off);
        let cold = padded_exact_width(stack, false);
        let primed_off = padded_exact_width(stack, true);
        super::cache::set_precision(previous);
        assert_eq!(cold, 16_000_001.0, "stack {stack}");
        assert_eq!(primed_off, cold, "stack {stack}");
        assert_eq!(padded_exact_width(stack, true), cold, "stack {stack}: the path on");
    }
}

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }

    fn pick<T: Copy>(&mut self, of: &[T]) -> T {
        of[self.below(of.len())]
    }
}

/// A seeded node: a leaf of a kind the flags tell apart (text, tall text;
/// a ratio; its width a length or not; a min or max height, vertical
/// padding, a min width a ratio carries), at times hidden, at times under a
/// typed row, column or stack, which may have a fractional padding and an
/// exact width that padding does not survive in f32.
fn node(r: &mut Rng) -> N {
    let leaf = if r.below(3) == 0 {
        Leaf::Tall("aa bb cc dd ee")
    } else {
        Leaf::Words("ab cd efg")
    };
    let mut style = Style::<String>::default();
    if r.below(2) == 0 {
        style = super::ratio::test_style(style, r.pick(&[0.5, 2.0]));
    }
    if r.below(2) == 0 {
        style.size.width = length(r.pick(&[0.0, 24.0, 40.0]));
    }
    if r.below(4) == 0 {
        style.min_size.height = length(r.pick(&[5.0, 25.0]));
    }
    if r.below(4) == 0 {
        style.max_size.height = length(r.pick(&[12.0, 50.0]));
    }
    if r.below(4) == 0 {
        style.min_size.width = length(r.pick(&[10.0, 60.0]));
    }
    if r.below(4) == 0 {
        style.padding.top = LengthPercentage::length(r.pick(&[0.0, 3.0]));
    }
    if r.below(8) == 0 {
        style.display = taffy::Display::None;
    }
    let l = N::new(style, Some(leaf));
    // A typed parent, at times with fractional padding and an exact width
    // (its style's, or the question's) where taking the padding off and
    // putting it back in f32 does not give the width back (L2-COUNTS-A r1
    // L1: 1.9 - 0.3 + 0.3, 1.9 - 0.7 + 0.7, 16_000_001 - 0.5 + 0.5).
    let mut outer = Style::<String>::default();
    if r.below(2) == 0 {
        outer.padding.left = LengthPercentage::length(r.pick(&[0.3, 0.5, 0.7]));
        outer.padding.right = LengthPercentage::length(r.pick(&[0.0, 0.0, 0.5]));
        if r.below(2) == 0 {
            outer.size.width = length(r.pick(&[1.9, 16_000_001.0]));
        }
        if r.below(2) == 0 {
            outer.size.height = length(30.0);
        }
    }
    match r.below(5) {
        0 => N::row(outer, |row| {
            row.hug(l);
        }),
        1 => N::column(outer, |c| {
            c.fill(1.0, l);
        }),
        2 => N::stack(outer, |s| {
            s.child(
                Place {
                    x: Align::Start,
                    y: Align::Start,
                },
                l,
            );
        }),
        _ => l,
    }
}

/// A seeded question: a width alone or both sizes, at a width unbounded,
/// at most one or exactly one, at a height unbounded or known (zero too),
/// in `mode`.
fn question(r: &mut Rng, mode: SizingMode) -> LayoutInput {
    let axis = r.pick(&[RequestedAxis::Horizontal, RequestedAxis::Both]);
    // Zero, minus zero and NaN too (failure class 5): none is a height an
    // answer is taken at.
    let known = r.pick(&[
        None,
        None,
        Some(0.0),
        Some(-0.0),
        Some(f32::NAN),
        Some(10.0),
        Some(30.0),
        Some(60.0),
    ]);
    let (width, known_width) = match r.below(7) {
        0 => (AvailableSpace::MaxContent, None),
        1 => (AvailableSpace::Definite(0.0), None),
        2 => (AvailableSpace::Definite(30.0), None),
        3 => (AvailableSpace::Definite(100.0), None),
        4 => (AvailableSpace::Definite(30.0), Some(30.0)),
        // Widths a fractional padding taken off and put back does not give
        // back in f32.
        5 => (AvailableSpace::Definite(1.9), Some(1.9)),
        _ => (AvailableSpace::Definite(16_000_001.0), Some(16_000_001.0)),
    };
    let mut q = ask(axis, width, known, mode);
    q.known_dimensions.width = known_width;
    q
}

/// The question generator: seeded nodes, each put a seeded sequence of
/// questions, each answer judged against a fresh node's run with D372's
/// path off (the referee: every question runs, nothing is cached), in its
/// size (a width alone: its width) and its margins. The first that differs.
fn questions_match_fresh(seeds: u64) -> Option<String> {
    for seed in 0..seeds {
        let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mode = if r.below(4) == 0 {
            SizingMode::ContentSize
        } else {
            SizingMode::InherentSize
        };
        let questions: Vec<LayoutInput> = (0..8).map(|_| question(&mut r, mode)).collect();
        let mut m = Rng(seed.wrapping_mul(0xD1B5_4A32_D192_ED03) | 1);
        let mut n = settled(node(&mut m));
        let mut stats = RunStats::default();
        for (i, q) in questions.iter().enumerate() {
            let got = compute(&mut n, *q, None, &mut (), Schedule::default(), &mut stats);
            let mut f = settled(node(&mut Rng(seed.wrapping_mul(0xD1B5_4A32_D192_ED03) | 1)));
            let previous = super::cache::set_precision(super::cache::Precision::Off);
            let want = compute(&mut f, *q, None, &mut (), Schedule::default(), &mut RunStats::default());
            super::cache::set_precision(previous);
            // Bits, so a NaN answer equals a NaN answer.
            let bits = |s: Size<f32>| (s.width.to_bits(), s.height.to_bits());
            let same = if q.axis == RequestedAxis::Horizontal {
                got.size.width.to_bits() == want.size.width.to_bits()
            } else {
                let lines = |o: &LayoutOutput| [o.baselines.first, o.baselines.last].map(|b| b.map(f32::to_bits));
                bits(got.size) == bits(want.size)
                    && lines(&got) == lines(&want)
                    && got.margins_can_collapse_through == want.margins_can_collapse_through
            };
            if !same {
                return Some(format!(
                    "seed {seed}, question {i} {q:?}: {:?} where a fresh node gives {:?} (flags {}, {}, {}); \
                     questions {questions:?}",
                    got.size, want.size, n.width_reads_height, n.content_width_reads_height, n.known_height,
                ));
            }
        }
    }
    None
}

/// Gate (1) on the cache's own questions: every answer equals a fresh
/// node's.
#[test]
fn seeded_questions_get_a_fresh_nodes_answers() {
    assert_eq!(questions_match_fresh(4000), None);
}

/// The generator's proof: the path taken also on a node whose width reads
/// its height (a deliberately broken variant) is caught.
#[test]
fn the_question_generator_catches_a_known_height_answer_where_the_width_reads_the_height() {
    let previous = super::cache::set_precision(super::cache::Precision::Broken);
    let found = questions_match_fresh(4000);
    super::cache::set_precision(previous);
    assert!(found.is_some(), "a broken known-height answer passed");
}

/// Issue 91: a leaf with a ratio whose style sets its width as a length
/// reads no height for its width in a question of its inherent size, so
/// the seed-250 shape's third question is a hit there; in one of its
/// content size the ratio turns each known height into a width, so each
/// width alone at a known height is its own answer.
#[test]
fn a_ratio_leaf_with_a_length_width_reads_no_height_in_its_inherent_size_only() {
    let make: fn() -> N = ratio_with_width;
    assert!(
        !settled(make()).width_reads_height,
        "a length width is its width at any height"
    );
    let questions = seed_250(30.0);
    let got = put(&make, &questions);
    assert_fresh(&make, &questions, &got, "inherent size");
    assert_eq!(got[2].1, 0, "the third question is a hit");
    // Its content size: its width at a known height 10 is 20, at 30 is 60.
    let content = |h: f32| {
        ask(
            RequestedAxis::Horizontal,
            AvailableSpace::MaxContent,
            Some(h),
            SizingMode::ContentSize,
        )
    };
    let questions = [content(10.0), content(30.0), content(10.0)];
    let got = put(&make, &questions);
    assert_fresh(&make, &questions, &got, "content size");
    assert_ne!(got[0].0.size.width, got[1].0.size.width, "the ratio reads the height");
    assert_eq!(got[2].1, 0, "a question asked before is a hit");
}
