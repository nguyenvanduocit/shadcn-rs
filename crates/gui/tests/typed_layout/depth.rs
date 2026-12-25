//! D449 pins the domain in which D446 compares work along a repeated chain.
use super::*;

#[path = "membrane.rs"]
mod membrane;

const PERIOD: usize = 16;
const BLOCKS: usize = 8; // D446 buffers the first two blocks and the last.
const DEPTH: usize = PERIOD * BLOCKS;
const PINNED: [AvailableSpace; 2] = [AvailableSpace::MaxContent, AvailableSpace::Definite(0.)];

/// Count the requests received by the nodes on the main path, hits
/// included. Side words and the terminating word are not chain levels.
fn work(mut n: &N) -> [usize; BLOCKS] {
    std::array::from_fn(|_| {
        let mut count = 0;
        for _ in 0..PERIOD {
            count += n.questions().len();
            n = &n.children[0];
        }
        count
    })
}

fn rises(totals: [usize; BLOCKS]) -> usize {
    totals[2..=6].windows(2).filter(|pair| pair[1] > pair[0]).count()
}

fn grows(totals: [usize; BLOCKS]) -> bool {
    rises(totals) >= 2
}

#[test]
fn block_resolution() {
    assert!(!grows([0, 1, 2, 2, 3, 3, 3, 4]));
    assert!(grows([0, 1, 2, 2, 3, 3, 4, 4]));
}

#[derive(Clone, Copy, Debug)]
enum Broken {
    PerBlock,
    SameKind,
    Width,
    Height,
}

fn mutation(broken: Broken) {
    for schedule in FOUR {
        let mut failures = vec![];
        for width in PINNED {
            let mut n = text("word");
            for i in (0..DEPTH).rev() {
                n = if i % 2 == 0 {
                    flex_row(vec![n])
                } else {
                    flex_column(vec![n])
                };
                // Branch once in each repeated block. Forward through its
                // other levels, so actual 2^r distinct probes stay small.
                n.trace_variant(match broken {
                    Broken::PerBlock => TraceVariant::Repeat(((i + 1) / PERIOD) as u8),
                    // The alternating row/column chain has i/2 ancestors
                    // of this node's kind at zero-based depth i.
                    Broken::SameKind => TraceVariant::Repeat((i / 2) as u8),
                    Broken::Width if i % PERIOD == 0 => TraceVariant::BranchWidth,
                    Broken::Height if i % PERIOD == 0 => TraceVariant::BranchHeight,
                    _ => TraceVariant::Repeat(0),
                });
            }
            n.recount();
            n.trace_questions();
            n.compute_root(Size { width, ..ima_space() }, &mut Count::default(), schedule);
            let mut seen = Lengths::default();
            seen.tree(&n);
            assert!(seen.valid(), "{broken:?} {width:?} {schedule:?} {seen:?}");
            let totals = work(&n);
            if std::env::var_os("IMA_REPORT").is_some() {
                println!("R5 mutation {broken:?} {width:?} {schedule:?} {totals:?}");
            }
            if !grows(totals) {
                failures.push((width, totals));
            }
        }
        assert!(failures.is_empty(), "{broken:?} escaped {schedule:?} {failures:?}");
    }
}

#[test]
fn catches_branching_width() {
    mutation(Broken::Width)
}
#[test]
fn catches_branching_height() {
    mutation(Broken::Height)
}
#[test]
fn catches_extra_per_block() {
    mutation(Broken::PerBlock)
}
#[test]
fn catches_extra_per_same_kind_ancestor() {
    mutation(Broken::SameKind)
}

// Every typed kind and every CSS kind in Desc. The final three
// variants edit the main child or the container, not a detached leaf.
#[derive(Debug, Clone, Copy)]
enum Level {
    Typed(Kind),
    Css(Css),
    Ratio,
    Baseline,
    Percent,
}
const LEVELS: [Level; 16] = [
    Level::Typed(Kind::Row),
    Level::Typed(Kind::Column),
    Level::Typed(Kind::Stack),
    Level::Css(Css::FlexRow),
    Level::Css(Css::FlexColumn),
    Level::Css(Css::RowWrap),
    Level::Css(Css::ColumnWrap),
    Level::Css(Css::Grid),
    Level::Css(Css::FrGrid),
    Level::Css(Css::AutoFrGrid),
    Level::Css(Css::FixedGrid),
    Level::Css(Css::Block),
    Level::Css(Css::FlowRoot),
    Level::Ratio,
    Level::Baseline,
    Level::Percent,
];

#[derive(Debug, Clone, Copy)]
struct Layer {
    level: Level,
    item: Item,
    align: Align,
    gap: f32,
    padding: f32,
}

const CHILD: Slot = Slot::Child(Place {
    x: Align::Start,
    y: Align::Start,
});

impl Layer {
    fn pair(level: Level) -> Self {
        let slot = match level {
            Level::Typed(Kind::Stack) => CHILD,
            Level::Typed(_) => Slot::Fill(1.),
            _ => Slot::Hug,
        };
        Self {
            level,
            item: Item::of(slot),
            align: Align::Stretch,
            gap: 0.,
            padding: 0.,
        }
    }

    fn draw(r: &mut Rng) -> Self {
        let level = r.pick(&LEVELS);
        let mut layer = Self::pair(level);
        if let Level::Typed(k) = level {
            // Keep the long branch in flow. A spacer would drop the suffix.
            let item = slot(r, k == Kind::Stack);
            if !matches!(item.slot, Slot::Overlay(_) | Slot::Spacer) {
                layer.item = item;
            }
        }
        layer.align = r.pick(&[Align::Stretch, Align::Start, Align::Center, Align::End]);
        layer.gap = r.pick(&[0., 0., 4., 10.]);
        layer.padding = r.pick(&[0., 0., 3., 8.]);
        layer
    }
}

fn prefix(layers: &[Layer]) -> Desc {
    let label = Desc {
        text: Some("word".to_owned()),
        size: None,
        minw: None,
        maxw: None,
        ..leaf(&mut Rng(1), Item::default())
    };
    let mut current = label.clone();
    for &layer in layers.iter().rev() {
        let mut side = label.clone();
        let mut d = Desc {
            text: None,
            align: layer.align,
            padding: layer.padding,
            gap: layer.gap,
            ..label.clone()
        };
        current.item = layer.item;
        d.css = true;
        match layer.level {
            Level::Typed(k) => {
                d.css = false;
                d.kind = Some(k);
                if k == Kind::Stack {
                    side.item = Item::of(CHILD);
                }
            }
            Level::Css(k) => d.css_kind = k,
            Level::Ratio => {
                d.css_kind = Css::FlexColumn;
                d.ratio = Some(2.);
            }
            Level::Baseline => {
                d.css_kind = Css::FlexRow;
                d.baseline = true;
            }
            Level::Percent => {
                d.css_kind = Css::FlexRow;
                current.percent_height = Some(0.5);
            }
        }
        d.children = vec![current, side];
        current = d;
    }
    current
}

fn report_edges(name: &str, width: AvailableSpace, layers: &[Layer], n: &N, desc: &Desc) {
    let profile = |node: &N| {
        let mut counts = [0; 6];
        for q in node.questions() {
            let i = match q.kind() {
                QuestionKind::Intrinsic => 0,
                QuestionKind::Measure => 2,
                QuestionKind::Layout => 4,
            };
            counts[i] += 1;
            counts[i + 1] += usize::from(q.ran);
        }
        counts
    };
    let mut parent = n;
    let mut d = desc;
    for (i, layer) in layers.iter().enumerate() {
        let c = &parent.children[0];
        let item = &d.children[0];
        println!(
            "R5 edge\t{name}\t{width:?}\t{i}\t{:?}\t{:?}\t{:?}\t{:?}\t{:?}\t{:?}\t{}\t{}",
            layer,
            edge_work(parent, d),
            edge_work(c, item),
            profile(parent),
            profile(c),
            profile(&parent.children[1]),
            edge_list(parent, d),
            edge_list(c, item)
        );
        parent = c;
        d = item;
    }
}

const OUTSIDE: &str = include_str!("../../../../docs/m10/ima-edge-d449.tsv");
const WIDTHS: [AvailableSpace; 3] = [PINNED[0], PINNED[1], AvailableSpace::Definite(400.)];

fn row(name: &str, width: AvailableSpace) -> String {
    match name.strip_prefix("seed ") {
        Some(seed) => format!("-\t{seed}\t{width:?}"),
        None => format!("{name}\t-\t{width:?}"),
    }
}

fn pinned_outside(name: &str, width: AvailableSpace) -> bool {
    let id = row(name, width);
    OUTSIDE.lines().skip(1).any(|line| line == id)
}

#[test]
fn domain_pins_are_unique_and_reachable() {
    let mut ids = std::collections::BTreeSet::new();
    let pairs = LEVELS.into_iter().flat_map(|a| LEVELS.map(|b| format!("{a:?}/{b:?}")));
    let seeds = generator_seeds(300).map(|s| format!("seed {s}"));
    for name in pairs.chain(seeds) {
        for width in WIDTHS {
            assert!(ids.insert(row(&name, width)));
        }
    }
    assert_eq!(ids.len(), (256 + 674) * WIDTHS.len());
    let mut pins = OUTSIDE.lines();
    assert_eq!(pins.next(), Some("pair\tseed\twidth"));
    for id in pins {
        assert!(ids.remove(id), "stale or duplicate domain pin {id}");
    }
}

// All trees start empty. A run must still have its own slot at the end
// of this pass even if no later request would expose its eviction.
fn retained(n: &N) -> bool {
    let runs = |kind| n.questions().iter().filter(|q| q.ran && q.kind() == kind).count();
    runs(QuestionKind::Measure) == n.measure_entries() && runs(QuestionKind::Intrinsic) == n.intrinsic_entries()
}

#[test]
fn catches_eviction_without_a_reask() {
    for variant in [TraceVariant::Normal, TraceVariant::Evict] {
        let mut n = text("one two three four");
        n.trace_questions();
        n.trace_variant(variant);
        n.question_pass(&mut |n| {
            for w in [35., 175.] {
                trace_ask(n, probe(w, 100.), &mut Count::default());
            }
        });
        assert_eq!(retained(&n), variant == TraceVariant::Normal);
    }
}

// Replay every raw proposal, including hits, on an independent subtree.
// The replay memoizes exact child inputs only. It has no projected cache.
fn audit(n: &N, fresh: &mut N, case: &str, level: usize) {
    let findings = ima::inspect(n.questions(), |p, lines| ima_answer_on(fresh, p, lines));
    assert!(
        findings.layouts <= 1 && findings.repeats == 0 && findings.merges == 0,
        "{case} level {level} {findings:?}"
    );
    assert!(retained(n), "{case} level {level} lost an answer");
    let mut pairs = Vec::new();
    for q in n
        .questions()
        .iter()
        .filter(|q| q.ran && q.kind() == QuestionKind::Intrinsic)
    {
        assert!(
            !pairs.iter().any(|p| same_request(p, &q.projected)),
            "{case} level {level} repeated a pair"
        );
        pairs.push(q.projected);
    }
    for (child, reference) in n.children.iter().zip(&mut fresh.children) {
        audit(child, reference, case, level + 1);
    }
}

fn cold_boxes(d: &Desc, width: AvailableSpace) -> Vec<u32> {
    fn bypass(n: &mut N) {
        n.trace_variant(TraceVariant::Uncached);
        for c in &mut n.children {
            bypass(c);
        }
    }
    let mut fresh = build(d);
    fresh.recount();
    fresh.replay_chain();
    bypass(&mut fresh);
    fresh.compute_root(Size { width, ..ima_space() }, &mut Count::default(), SEQUENTIAL);
    let mut boxes = Vec::new();
    placement_bits(std::slice::from_ref(&fresh), &mut boxes);
    boxes
}

fn judge(name: &str, block: &[Layer; PERIOD]) -> Vec<String> {
    let layers: [Layer; DEPTH] = std::array::from_fn(|i| block[i % PERIOD]);
    let desc = prefix(&layers);
    let report = std::env::var_os("IMA_REPORT").is_some();
    let detail = std::env::var("IMA_EDGES").ok();
    let mut failed = Vec::new();
    for width in WIDTHS {
        let outside = pinned_outside(name, width);
        let cold = outside.then(|| cold_boxes(&desc, width));
        let mut control = None;
        for schedule in FOUR {
            let mut tree = build(&desc);
            tree.recount();
            tree.trace_questions();
            tree.compute_root(Size { width, ..ima_space() }, &mut Count::default(), schedule);
            let mut seen = Lengths::default();
            seen.tree(&tree);
            // ADR-0055 §7 holds on every chain, in the domain or not.
            assert!(
                seen.bounded(),
                "outside the extent {name} {width:?} {schedule:?} {seen:?}"
            );
            assert_eq!(
                !seen.valid(),
                outside,
                "domain changed {name} {width:?} {schedule:?} {seen:?}"
            );
            if let Some(expected) = &cold {
                let case = format!("{name} {width:?} {schedule:?}");
                let mut boxes = Vec::new();
                placement_bits(std::slice::from_ref(&tree), &mut boxes);
                assert!(
                    boxes == *expected,
                    "{case} differs from cold sequential placement at {:?}",
                    boxes.iter().zip(expected).position(|(a, b)| a != b)
                );
                let mut reference = build(&desc);
                reference.replay_chain();
                audit(&tree, &mut reference, &case, 0);
            }
            let totals = work(&tree);
            let bad = seen.valid() && PINNED.contains(&width) && grows(totals);
            if bad {
                failed.push(format!("{name} {width:?} {schedule:?} {totals:?}"));
            }
            if let Some(first) = control {
                assert_eq!(first, totals, "schedule changed work {name} {width:?} {schedule:?}");
            } else {
                if report {
                    println!("R5 blocks\t{name}\t{width:?}\t{schedule:?}\t{totals:?}");
                    println!("R5 domain\t{name}\t{width:?}\t{}\t{seen:?}", seen.valid());
                    if detail.as_deref().is_some_and(|d| {
                        d == name
                            || d == "*" && rises(totals) > 0
                            || d == "failed" && bad
                            || d == "d446"
                                && matches!(
                                    name,
                                    "seed 8"
                                        | "seed 1000045"
                                        | "Css(ColumnWrap)/Css(FrGrid)"
                                        | "Css(FrGrid)/Css(ColumnWrap)"
                                )
                    }) {
                        let mut reached = vec![];
                        Lengths::reaches(&tree, false, &mut reached);
                        println!("extent path\t{name}\t{width:?}\t{reached:?}");
                        println!("R5 boxes\t{name}\t{width:?}\t{:?}", engine_boxes(&tree));
                        report_edges(name, width, &layers, &tree, &desc);
                    }
                }
                control = Some(totals);
            }
        }
    }
    failed
}

fn check(failed: Vec<String>) {
    assert!(failed.is_empty(), "deep chain failures\n{}", failed.join("\n"));
}

fn pair(a: Level, b: Level) -> [Layer; PERIOD] {
    std::array::from_fn(|i| Layer::pair(if i % 2 == 0 { a } else { b }))
}

#[test]
fn percentage_height_needs_no_eager_baseline() {
    let block = pair(Level::Typed(Kind::Row), Level::Percent);
    check(judge("Typed(Row)/Percent", &block));
    for width in PINNED {
        let layers: [Layer; DEPTH] = std::array::from_fn(|i| block[i % PERIOD]);
        let mut tree = build(&prefix(&layers));
        tree.recount();
        tree.trace_questions();
        tree.compute_root(Size { width, ..ima_space() }, &mut Count::default(), SEQUENTIAL);
        let mut node = &tree;
        for level in 0..DEPTH {
            let mut heights = Vec::new();
            for q in node.questions().iter().filter(|q| q.kind() == QuestionKind::Measure) {
                assert_eq!(q.answer.baselines, [None; 2], "level {level}");
                if let Some(h) = q.projected.known_dimensions.height {
                    heights.push(h.to_bits());
                }
            }
            heights.sort_unstable();
            heights.dedup();
            assert!(heights.len() <= 1, "level {level} has {heights:?}");
            node = &node.children[0];
        }
    }
}

#[test]
fn seed_41_keeps_the_leaf_boundary_outside_the_gate() {
    on_ui_stack(|| check(seed_block(41)));
}

#[test]
fn alignment_requires_baseline_demand() {
    fn make() -> N {
        let mut first = sized(20., 0.);
        first.style.size.height = percent(0.5);
        let mut stretched = sized(20., 0.);
        stretched.style.size.height = Dimension::auto();
        let mut row = sized(40., 40.);
        row.style.align_items = AlignItems::STRETCH;
        row.children = vec![first, stretched];
        let mut root = sized(100., 60.);
        root.style.align_items = AlignItems::BASELINE;
        root.children = vec![row, sized(20., 30.)];
        root.recount();
        root
    }
    let chrome = chrome_boxes(include_str!("../chrome_layout/engine/baseline_percent.chrome"));
    for s in FOUR {
        let mut cold = make();
        cold.compute_root(ima_space(), &mut Count::default(), s);
        assert_eq!(engine_boxes(&cold), chrome);
        let mut broken = make();
        broken.trace_variant(TraceVariant::SkipBaselineDemand);
        broken.compute_root(ima_space(), &mut Count::default(), s);
        assert_ne!(engine_boxes(&broken), engine_boxes(&cold));
        assert_ne!(engine_boxes(&broken), chrome);
    }
}

#[test]
fn fr_wrap_css_under_seed_zero() {
    // At the first matching stack only the 28x20 side word participates
    // in flow. Replace the typed hug and its sibling with flex:none.
    for (schedule, typed) in FOUR.into_iter().flat_map(|s| [(s, false), (s, true)]) {
        let word = || sized(28., 20.);
        let pad_all = |px| Rect {
            left: length(px),
            right: length(px),
            top: length(px),
            bottom: length(px),
        };
        let mut row = flex_row(vec![word(), word()]);
        row.style.padding = pad_all(3.);
        row.style.flex_wrap = taffy::FlexWrap::Wrap;
        let column = |item, pad| {
            let mut col = flex_column(vec![item, word()]);
            col.style.align_items = AlignItems::START;
            col.style.gap = Size {
                width: length(10.),
                height: length(10.),
            };
            col.style.padding = pad_all(pad);
            col
        };
        let mut wrap = column(row, 8.);
        wrap.style.flex_wrap = taffy::FlexWrap::Wrap;
        let mut ratio = column(wrap, 3.);
        ratio.style.align_items = AlignItems::END;
        ratio.style.aspect_ratio = Some(2.);
        ratio.style.size.height = percent(0.5);
        let start = |child| {
            let mut n = flex_row(vec![child, word()]);
            n.style.align_items = AlignItems::START;
            n.style.padding = pad_all(3.);
            n
        };
        let mut inner = start(ratio);
        inner.style.min_size.width = length(30.);
        let mut outer = start(inner);
        for item in &mut outer.children {
            item.style.flex_shrink = 0.;
        }
        let block = css_box(
            Style {
                display: Display::Block,
                ..Style::default()
            },
            vec![outer, word()],
        );
        let mut grid = css_box(
            Style {
                display: Display::Grid,
                grid_template_columns: vec![fr(1.), fr(2.)],
                align_items: AlignItems::CENTER,
                size: Size {
                    width: length(268.),
                    height: auto(),
                },
                ..Style::default()
            },
            vec![block, word()],
        );
        let expected = chrome_boxes(include_str!("../chrome_layout/engine/fr_wrap_1139.chrome"));
        // The question in #1139 is the first track and its block.
        // RATIO #1144 tracks the independent inner ratio geometry.
        if typed {
            // A typed hug includes both full contributions in its minimum.
            let row = &mut grid.children[0].children[0];
            row.typed = Some(Typed {
                kind: Kind::Row,
                reverse: false,
            });
            row.children[0].item.min = Some(gui::layout::engine::Px::new(30.));
        }
        grid.recount();
        grid.compute_root(ima_space(), &mut Count::default(), schedule);
        if typed {
            assert_eq!(engine_boxes(&grid)[1][2], 152.);
        } else {
            assert_eq!(&engine_boxes(&grid)[..4], &expected[..4]);
        }
    }
}

fn chrome_boxes(data: &str) -> Vec<[f32; 4]> {
    data.lines()
        .filter(|l| !l.starts_with('#'))
        .map(|l| {
            let mut nums = l.split_whitespace().skip(1);
            std::array::from_fn(|_| nums.next().expect("box coordinate").parse().expect("pixel value"))
        })
        .collect()
}

#[test]
fn grid_baseline_only_asks_contributors() {
    let golden = chrome_boxes(include_str!("../chrome_layout/engine/baseline_grid_demand.chrome"));
    for s in FOUR {
        let mut grid = sized(30., 30.);
        grid.style.display = Display::Grid;
        grid.style.grid_template_columns = vec![length(10.); 3];
        grid.style.grid_template_rows = vec![length(10.); 3];
        grid.children = (0..9).map(|_| N::new(Style::default(), None)).collect();
        let mut root = sized(100., 50.);
        root.style.align_items = AlignItems::BASELINE;
        root.children = vec![grid, sized(20., 20.)];
        root.recount();
        root.trace_questions();
        root.compute_root(ima_space(), &mut Count::default(), s);
        assert_eq!(engine_boxes(&root), golden);
        let asked: Vec<_> = root.children[0]
            .children
            .iter()
            .enumerate()
            .filter_map(|(i, n)| {
                n.questions()
                    .iter()
                    .any(|q| q.kind() == QuestionKind::Measure && q.wants_baselines)
                    .then_some(i)
            })
            .collect();
        assert_eq!(asked, [0]);
    }
}

#[test]
fn grid_baseline_percentage_depends_on_the_row() {
    // The second cell can join the baseline group on a fixed row.
    // On an intrinsic or flexible row its percentage depends on
    // the group itself, so the grid uses the first cell's line.
    for schedule in FOUR {
        for (rows, implicit, span_count, contributor) in [
            (vec![length(30.)], vec![], 1, 1),
            (vec![auto()], vec![], 1, 0),
            (vec![fr(1.)], vec![], 1, 0),
            (vec![], vec![], 1, 0),
            (vec![], vec![length(30.)], 1, 1),
            (vec![repeat(2u16, vec![length(15.)])], vec![], 2, 1),
            (vec![length(15.), auto()], vec![], 1, 1),
            (vec![length(15.), auto()], vec![], 2, 0),
        ] {
            let mut second = sized(10., 10.);
            second.style.size.height = percent(0.5);
            second.style.align_self = Some(AlignItems::BASELINE);
            second.style.grid_row = span(span_count);
            let mut grid = sized(30., 30.);
            grid.style.display = Display::Grid;
            grid.style.grid_template_columns = vec![length(10.); 2];
            grid.style.grid_template_rows = rows;
            grid.style.grid_auto_rows = implicit;
            grid.children = vec![sized(10., 10.), second];
            let mut root = sized(100., 50.);
            root.style.align_items = AlignItems::BASELINE;
            root.children = vec![grid, sized(20., 20.)];
            root.recount();
            root.trace_questions();
            root.compute_root(ima_space(), &mut Count::default(), schedule);
            for (i, child) in root.children[0].children.iter().enumerate() {
                let asked = child
                    .questions()
                    .iter()
                    .any(|q| q.kind() == QuestionKind::Measure && q.wants_baselines);
                assert_eq!(asked, i == contributor, "child {i}, expected contributor {contributor}");
            }
        }
    }
}

#[test]
fn forwarding_height_edits() {
    for seed in generator_seeds(300) {
        super::forwarding::generated(seed);
    }
}

#[test]
fn forwarding_height_requires_a_reader() {
    let block = pair(Level::Css(Css::FlexRow), Level::Css(Css::RowWrap));
    for width in PINNED {
        for broken in [false, true] {
            let layers: [Layer; DEPTH] = std::array::from_fn(|i| block[i % PERIOD]);
            let mut tree = build(&prefix(&layers));
            tree.recount();
            tree.trace_questions();
            if broken {
                let mut node = &mut tree;
                for _ in 0..DEPTH {
                    node.trace_variant(TraceVariant::ForwardIsRead);
                    node = &mut node.children[0];
                }
            }
            tree.compute_root(Size { width, ..ima_space() }, &mut Count::default(), SEQUENTIAL);
            let totals = work(&tree);
            if !broken {
                assert_eq!(rises(totals), 0, "{width:?}: {totals:?}");
            } else if width == PINNED[1] {
                assert!(grows(totals), "forwarded probes escaped {totals:?}");
            }
        }
    }
}

#[test]
fn seed_68_one_step_is_not_accumulation() {
    check(seed_block(68));
}

#[test]
fn ordered_pairs() {
    on_ui_stack(ordered_pairs_here);
}

fn ordered_pairs_here() {
    let mut failed = Vec::new();
    for a in LEVELS {
        for b in LEVELS {
            failed.extend(judge(&format!("{a:?}/{b:?}"), &pair(a, b)));
        }
    }
    check(failed);
}

#[test]
fn seeded_blocks() {
    on_ui_stack(|| check(generator_seeds(300).flat_map(seed_block).collect()));
}

fn seed_block(seed: u64) -> Vec<String> {
    judge(&format!("seed {seed}"), &seed_pattern(seed))
}

fn seed_pattern(seed: u64) -> [Layer; PERIOD] {
    let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    std::array::from_fn(|_| Layer::draw(&mut r))
}

// Blink's LayoutUnit maximum as f32. Keep this independent of the engine.
const EXTENT: f32 = 33_554_432.;

#[derive(Default, Debug)]
struct Lengths {
    nonfinite: usize,
    /// At least E in magnitude: the D449 growth domain is strict.
    outside: usize,
    /// More than E in magnitude: the ADR-0055 §7 extent is closed.
    beyond: usize,
    /// Raw proposals not finite or at least E: a parent's proposal as
    /// sent, before the child admits it (D462 `Asked`). They classify a
    /// chain's domain (D449) and are not a channel the extent bounds.
    raw: usize,
    /// Raw proposals not finite. A tree built through the style entry
    /// never makes one: its runs read admitted questions and entry-clamped
    /// styles, so their arithmetic stays finite (D462 (4)).
    raw_nonfinite: usize,
    largest: f32,
}

impl Lengths {
    fn length(&mut self, x: f32) {
        if !x.is_finite() {
            self.nonfinite += 1;
        } else {
            self.outside += usize::from(x.abs() >= EXTENT);
            self.beyond += usize::from(x.abs() > EXTENT);
            self.largest = self.largest.max(x.abs());
        }
    }

    fn margins(&mut self, set: taffy::CollapsibleMarginSet) {
        self.length(set.resolve());
        // A sum can hide two large opposing margins. A set already
        // containing +E or more is unchanged by collapsing with +E.
        // The same test with -E inspects its private negative component.
        for limit in [EXTENT, -EXTENT] {
            self.outside += usize::from(set.collapse_with_margin(limit) == set);
        }
        for limit in [EXTENT.next_up(), -EXTENT.next_up()] {
            self.beyond += usize::from(set.collapse_with_margin(limit) == set);
        }
    }

    /// ADR-0055 §7: finite and within [-E, E].
    fn bounded(&self) -> bool {
        self.nonfinite == 0 && self.beyond == 0
    }

    fn rect(&mut self, r: Rect<f32>) {
        for x in [r.top, r.left, r.right, r.bottom] {
            self.length(x);
        }
    }

    fn question(&mut self, p: taffy::LayoutInput) {
        for size in [p.known_dimensions, p.parent_size] {
            for x in [size.width, size.height].into_iter().flatten() {
                self.length(x);
            }
        }
        for space in [p.available_space.width, p.available_space.height] {
            if let AvailableSpace::Definite(x) = space {
                self.length(x);
            }
        }
    }

    fn node<S: NodeStyle>(&mut self, n: &Node<S, Leaf>) {
        for q in n.questions() {
            // The proposal as sent and as projected, before the child
            // admits it (the trace's `raw` and `projected`).
            let mut raw = Lengths::default();
            raw.question(q.raw);
            raw.question(q.projected);
            self.raw += raw.nonfinite + raw.outside;
            self.raw_nonfinite += raw.nonfinite;
            if let Some(p) = q.caller {
                self.question(p);
            }
            self.rect(q.overflow);
            // One order, six box metrics, four rectangles and two direction flags.
            let (placements, tail) = q.boxes.as_chunks::<25>();
            assert!(tail.is_empty());
            for placed in placements {
                for &bits in &placed[1..23] {
                    self.length(f32::from_bits(bits));
                }
            }
            if let Some(pair) = q.pair {
                self.length(pair[0]);
                self.length(pair[1]);
            }
            self.question(q.source);
            for x in q
                .answer
                .size
                .into_iter()
                .chain(q.answer.baselines.into_iter().flatten())
            {
                self.length(f32::from_bits(x));
            }
            for set in q.answer.margins {
                self.margins(set);
            }
        }
        // A leaf's answer as the engine keeps it, which a parent's
        // intrinsic sizing reads without asking the leaf again.
        for m in n.kept_measures() {
            for x in [m.size.width, m.size.height]
                .into_iter()
                .chain(m.baselines.first)
                .chain(m.baselines.last)
            {
                self.length(x);
            }
        }
        let l = n.layout();
        for x in [
            l.location.x,
            l.location.y,
            l.size.width,
            l.size.height,
            l.scrollbar_size.width,
            l.scrollbar_size.height,
        ] {
            self.length(x);
        }
        for r in [l.margin, l.padding, l.border, l.scrollable_overflow_rect] {
            self.rect(r);
        }
    }

    fn reaches(n: &N, reached: bool, out: &mut Vec<bool>) {
        let mut here = Lengths::default();
        here.node(n);
        let reached = reached || !here.valid();
        out.push(reached);
        for c in &n.children {
            Self::reaches(c, reached, out);
        }
    }

    fn tree<S: NodeStyle>(&mut self, n: &Node<S, Leaf>) {
        self.node(n);
        for c in &n.children {
            self.tree(c);
        }
    }

    /// The D449 growth domain: every length, raw proposals included,
    /// finite and below E.
    fn valid(&self) -> bool {
        self.nonfinite == 0 && self.outside == 0 && self.raw == 0
    }
}

#[test]
fn domain_boundary_is_strict_even_for_cancelling_margins() {
    for (x, valid) in [
        (EXTENT.next_down(), true),
        (EXTENT, false),
        (f32::INFINITY, false),
        (f32::NAN, false),
    ] {
        for value in [x, -x] {
            let mut seen = Lengths::default();
            seen.length(value);
            assert_eq!(seen.valid(), valid);
        }
        let mut seen = Lengths::default();
        seen.margins(taffy::CollapsibleMarginSet::from_margin(x).collapse_with_margin(-x));
        assert_eq!(seen.valid(), valid, "cancelling {x} and {}", -x);
    }
}

#[test]
fn extent_boundary_is_closed_even_for_cancelling_margins() {
    for (x, bounded) in [
        (EXTENT, true),
        (EXTENT.next_up(), false),
        (f32::INFINITY, false),
        (f32::NAN, false),
    ] {
        for value in [x, -x] {
            let mut seen = Lengths::default();
            seen.length(value);
            assert_eq!(seen.bounded(), bounded, "{value}");
        }
        let mut seen = Lengths::default();
        seen.margins(taffy::CollapsibleMarginSet::from_margin(x).collapse_with_margin(-x));
        assert_eq!(seen.bounded(), bounded, "cancelling {x} and {}", -x);
    }
}

/// The chains of #1145 and #1147 at ten repetitions, past the depth at
/// which f32 overflows on master (about 156 levels).
fn extent_cases() -> [(&'static str, [Layer; PERIOD]); 6] {
    let (wrap, fr) = (Level::Css(Css::ColumnWrap), Level::Css(Css::FrGrid));
    [
        ("Css(ColumnWrap)/Css(FrGrid)", pair(wrap, fr)),
        ("Css(FrGrid)/Css(ColumnWrap)", pair(fr, wrap)),
        ("seed 8", seed_pattern(8)),
        ("seed 1000045", seed_pattern(1_000_045)),
        // A typed row's line sum, and a block's size before its children
        // run (the R3 split of r1), each past E without its own guard.
        ("seed 167", seed_pattern(167)),
        ("seed 261", seed_pattern(261)),
    ]
}

const EXTENT_REPEATS: usize = 10;

/// ADR-0055 §7 (D447 contract, D449): every question, answer, pair,
/// margin set, overflow and placed box is finite and within ±2^25 px, on
/// every schedule and in an uncached sequential rebuild, which must place
/// the same bits. The referee owns its literal E.
#[test]
fn lengths_stay_in_the_layout_extent() {
    on_ui_stack(lengths_stay_in_the_layout_extent_here);
}

/// `f` on a thread with the stack layout runs on in the app
/// ([`gui::layout::STACK`], the UI thread's and the workers'): these trees are
/// as deep as the engine allows, past a test thread's default stack.
fn on_ui_stack(f: fn()) {
    let ran = std::thread::Builder::new()
        .stack_size(gui::layout::STACK)
        .spawn(f)
        .expect("a thread with the UI stack")
        .join();
    if let Err(panic) = ran {
        std::panic::resume_unwind(panic);
    }
}

fn lengths_stay_in_the_layout_extent_here() {
    let mut failed = Vec::new();
    for (name, block) in extent_cases() {
        let layers: Vec<Layer> = block.iter().copied().cycle().take(PERIOD * EXTENT_REPEATS).collect();
        let desc = prefix(&layers);
        for width in PINNED {
            let cold = cold_boxes(&desc, width);
            for schedule in FOUR {
                let mut tree = build(&desc);
                tree.recount();
                tree.trace_questions();
                tree.compute_root(Size { width, ..ima_space() }, &mut Count::default(), schedule);
                let mut seen = Lengths::default();
                seen.tree(&tree);
                let mut boxes = Vec::new();
                placement_bits(std::slice::from_ref(&tree), &mut boxes);
                if !seen.bounded() {
                    failed.push(format!("{name} {width:?} {schedule:?} {seen:?}"));
                } else if boxes != cold {
                    failed.push(format!("{name} {width:?} {schedule:?} differs from cold"));
                }
            }
        }
    }
    assert!(failed.is_empty(), "lengths outside the extent\n{}", failed.join("\n"));
}

/// Whether the release referee finds a length outside the extent on the
/// extent cases, sequentially (a broken variant is set per thread).
fn extent_cases_escape() -> Vec<&'static str> {
    let mut escaped = Vec::new();
    for (name, block) in extent_cases() {
        let layers: Vec<Layer> = block.iter().copied().cycle().take(PERIOD * EXTENT_REPEATS).collect();
        let desc = prefix(&layers);
        for width in PINNED {
            let mut tree = build(&desc);
            tree.recount();
            tree.trace_questions();
            tree.compute_root(
                Size { width, ..ima_space() },
                &mut Count::default(),
                Schedule::default(),
            );
            let mut seen = Lengths::default();
            seen.tree(&tree);
            if !seen.bounded() && !escaped.contains(&name) {
                escaped.push(name);
            }
        }
    }
    escaped
}

/// Whether the release referee finds a length outside the extent in `tree`
/// laid out at `width`, sequentially.
fn escapes(mut tree: N, width: AvailableSpace) -> bool {
    tree.recount();
    tree.trace_questions();
    tree.compute_root(
        Size { width, ..ima_space() },
        &mut Count::default(),
        Schedule::default(),
    );
    let mut seen = Lengths::default();
    seen.tree(&tree);
    !seen.bounded()
}

/// A baseline-aligned row holding a leaf whose measure answers a NaN line.
fn nan_line() -> N {
    let row = Style {
        display: Display::Flex,
        align_items: taffy::AlignItems::BASELINE,
        ..Style::default()
    };
    let mut tree = N::new(row, None);
    tree.children = vec![N::new(Style::default(), Some(Leaf::Line(f32::NAN)))];
    tree
}

/// A block holding an item 100 px tall at a ratio of 1e30, so the width
/// its parent transfers to it is 1e32 px.
fn thin_ratio() -> N {
    let column = Style {
        display: Display::Block,
        ..Style::default()
    };
    let thin = Style {
        display: Display::Flex,
        size: Size {
            width: Dimension::auto(),
            height: Dimension::length(100.0),
        },
        aspect_ratio: Some(1e30),
        ..Style::default()
    };
    let mut tree = N::new(column, None);
    tree.children = vec![N::new(thin, None)];
    tree
}

/// A leaf answering a NaN line and an item at a ratio of 1e30 stay in the
/// extent; [`membrane::each_membrane_piece_is_needed`] makes each piece the
/// identity on them.
#[test]
fn a_nan_line_and_a_thin_ratio_stay_in_the_extent() {
    for width in PINNED {
        assert!(!escapes(nan_line(), width), "{width:?} NaN line escapes");
        assert!(!escapes(thin_ratio(), width), "{width:?} thin ratio escapes");
    }
}

/// The largest magnitude a node was asked, answered and placed at; a
/// non-finite value counts as infinite.
fn magnitudes(n: &N) -> [f32; 8] {
    let big = |x: f32| if x.is_finite() { x.abs() } else { f32::INFINITY };
    let ask = |p: taffy::LayoutInput| {
        let mut m = 0f32;
        for size in [p.known_dimensions, p.parent_size] {
            for x in [size.width, size.height].into_iter().flatten() {
                m = m.max(big(x));
            }
        }
        for space in [p.available_space.width, p.available_space.height] {
            if let AvailableSpace::Definite(x) = space {
                m = m.max(big(x));
            }
        }
        m
    };
    // Raw question, caller/projected/source, answer size, answer lines,
    // pair, margin sets, overflow, placed box.
    let mut out = [0f32; 8];
    for q in n.questions() {
        out[0] = out[0].max(ask(q.raw));
        for p in q.caller.into_iter().chain([q.projected, q.source]) {
            out[1] = out[1].max(ask(p));
        }
        for x in q.answer.size {
            out[2] = out[2].max(big(f32::from_bits(x)));
        }
        for x in q.answer.baselines.into_iter().flatten() {
            out[3] = out[3].max(big(f32::from_bits(x)));
        }
        for x in q.pair.into_iter().flatten() {
            out[4] = out[4].max(big(x));
        }
        for set in q.answer.margins {
            out[5] = out[5].max(big(set.resolve()));
        }
        for x in [q.overflow.left, q.overflow.right, q.overflow.top, q.overflow.bottom] {
            out[6] = out[6].max(big(x));
        }
    }
    let l = n.layout();
    for x in [l.location.x, l.location.y, l.size.width, l.size.height] {
        out[7] = out[7].max(big(x));
    }
    for r in [l.margin, l.padding, l.border, l.scrollable_overflow_rect] {
        for x in [r.left, r.right, r.top, r.bottom] {
            out[7] = out[7].max(big(x));
        }
    }
    out
}

/// Diagnostic for IMA-EXTENT: per chain level, the largest question,
/// answer and box, and the largest of its children's. Run with
/// IMA_EXTENT_REPORT=1 and --nocapture.
#[test]
fn extent_producers_report() {
    let Ok(scope) = std::env::var("IMA_EXTENT_REPORT") else {
        return;
    };
    // `all`: every R5 chain at depth 128 and three widths, printing only
    // those that leave the extent; otherwise the extent cases.
    let all = scope == "all";
    let mut cases: Vec<(String, [Layer; PERIOD])> =
        extent_cases().into_iter().map(|(n, b)| (n.to_owned(), b)).collect();
    if all {
        cases = LEVELS
            .into_iter()
            .flat_map(|a| LEVELS.map(|b| (format!("{a:?}/{b:?}"), pair(a, b))))
            .chain(generator_seeds(300).map(|s| (format!("seed {s}"), seed_pattern(s))))
            .collect();
    }
    if let Ok(only) = std::env::var("IMA_EXTENT_ONLY") {
        cases.retain(|(name, _)| *name == only);
    }
    let repeats = if all { BLOCKS } else { EXTENT_REPEATS };
    for (name, block) in cases {
        let layers: Vec<Layer> = block.iter().copied().cycle().take(PERIOD * repeats).collect();
        let desc = prefix(&layers);
        for width in if all { &WIDTHS[..] } else { &PINNED[..] } {
            let width = *width;
            let mut tree = build(&desc);
            tree.recount();
            tree.trace_questions();
            tree.compute_root(Size { width, ..ima_space() }, &mut Count::default(), SEQUENTIAL);
            let mut seen = Lengths::default();
            seen.tree(&tree);
            if all && seen.bounded() {
                continue;
            }
            // IMA_EXTENT_DETAIL=<chain>:<level>: every question there that
            // carries a length beyond the extent, field by field.
            if let Ok(detail) = std::env::var("IMA_EXTENT_DETAIL")
                && let Some((chain, level)) = detail.rsplit_once(':')
                && chain == name
                && let Ok(level) = level.parse::<usize>()
            {
                let mut node = &tree;
                for _ in 0..level {
                    node = &node.children[0];
                }
                let far = |p: &taffy::LayoutInput| {
                    let mut l = Lengths::default();
                    l.question(*p);
                    l.beyond > 0
                };
                for q in node.questions() {
                    let fields = [
                        ("raw", far(&q.raw)),
                        ("caller", q.caller.as_ref().is_some_and(far)),
                        ("projected", far(&q.projected)),
                        ("source", far(&q.source)),
                    ];
                    if fields.iter().any(|f| f.1) {
                        println!(
                            "extent detail\t{name}\t{width:?}\t{level}\t{:?}\t{fields:?}\n raw {:?}\n caller {:?}\n projected {:?}\n source {:?}",
                            q.kind(),
                            q.raw,
                            q.caller,
                            q.projected,
                            q.source
                        );
                    }
                }
            }
            let mut node = &tree;
            let mut rows = Vec::new();
            for (level, layer) in layers.iter().enumerate() {
                let own = magnitudes(node);
                let kids = node
                    .children
                    .iter()
                    .map(magnitudes)
                    .fold([0f32; 8], |a, b| std::array::from_fn(|i| a[i].max(b[i])));
                rows.push(format!("{level}\t{:?}\t{own:?}\t{kids:?}", layer.level));
                node = &node.children[0];
            }
            println!("extent chain\t{name}\t{width:?}");
            for r in &rows {
                println!("{r}");
            }
        }
    }
}

/// Diagnostic: IMA_EXTENT_COLD=<seed> compares the root's live layout
/// answer and boxes with an independent cold answer, at MaxContent.
#[test]
fn extent_cold_report() {
    let Some(seed) = std::env::var("IMA_EXTENT_COLD")
        .ok()
        .and_then(|s| s.parse::<u64>().ok())
    else {
        return;
    };
    let layers: [Layer; DEPTH] = std::array::from_fn(|i| seed_pattern(seed)[i % PERIOD]);
    let desc = prefix(&layers);
    let mut tree = build(&desc);
    tree.recount();
    tree.trace_questions();
    tree.compute_root(
        Size {
            width: PINNED[0],
            ..ima_space()
        },
        &mut Count::default(),
        SEQUENTIAL,
    );
    println!("extent cold layers {:?}", &layers[..4]);
    let mut reference = build(&desc);
    reference.replay_chain();
    for q in tree.questions() {
        let cold = ima_answer_on(&mut reference, q.raw, q.wants_baselines);
        let at = q.boxes.iter().zip(&cold.boxes).position(|(a, b)| a != b);
        println!(
            "extent cold\t{:?}\tlive {:?}\tcold {:?} {:?}\tfirst box bit {at:?} of {} / {}",
            q.kind(),
            q.answer.size.map(f32::from_bits),
            cold.output.size,
            cold.output.baselines,
            q.boxes.len(),
            cold.boxes.len()
        );
        if let Some(i) = at {
            let lo = i.saturating_sub(i % 25);
            let f = |b: &[u32]| {
                b[lo..(lo + 25).min(b.len())]
                    .iter()
                    .map(|&x| f32::from_bits(x))
                    .collect::<Vec<_>>()
            };
            println!("  live {:?}\n  cold {:?}", f(&q.boxes), f(&cold.boxes));
        }
    }
}

/// The four old prefixes at 400px are a geometry control only. The
/// first four arrays of depth_chrome.html, Chromium 145, in preorder.
#[test]
fn row_column_wrap_matches_chrome() {
    let block = pair(Level::Typed(Kind::Row), Level::Css(Css::ColumnWrap));
    for schedule in FOUR {
        let mut golden = include_str!("depth_pair.chrome").lines();
        for depth in [8, 16, 32, 64] {
            let layers: Vec<_> = block.iter().copied().cycle().take(depth).collect();
            let mut n = build(&prefix(&layers));
            n.recount();
            n.compute_root(ima_space(), &mut Count::default(), schedule);
            for (index, actual) in engine_boxes(&n).iter().enumerate() {
                let expected: Vec<_> = golden
                    .next()
                    .expect("box")
                    .split_whitespace()
                    .map(|v| v.parse::<f32>().expect("px"))
                    .collect();
                assert_eq!(expected.len(), 4);
                assert!(
                    actual
                        .iter()
                        .zip(&expected)
                        .all(|(a, b)| (a - b).abs() <= 1. / 64. + 0.001),
                    "{schedule:?} depth {depth} box {index} {actual:?} {expected:?}"
                );
            }
        }
        assert_eq!(golden.next(), None);
    }
}

#[test]
fn seed_1000149_replays_every_requested_field() {
    fn check(n: &N, d: &Desc) {
        for q in n.questions() {
            let f = ima::inspect(std::slice::from_ref(q), |p, lines| {
                ima_answer_on(&mut build(d), p, lines)
            });
            assert_eq!(
                f.merges,
                0,
                "{q:?} cold {:?} {d:?}",
                ima_answer_on(&mut build(d), q.raw, q.wants_baselines).output
            );
        }
        for (c, item) in n.children.iter().zip(&d.children) {
            check(c, item);
        }
    }
    let (d, space) = seeded(1_000_149);
    for schedule in FOUR {
        let mut n = build(&d);
        n.recount();
        n.trace_questions();
        n.compute_root(space, &mut Count::default(), schedule);
        check(&n, &d);
    }
}

#[test]
fn batch_and_sequential_placement_agree_on_grid_boundary() {
    assert_eq!(four_schedules(625, 16, Judge::All), None);
}
