//! D449 pins the domain in which D446 compares work along a repeated chain.
use super::*;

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
    check(seed_block(41));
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
            row.children[0].item.min = Some(30.);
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
    check(generator_seeds(300).flat_map(seed_block).collect());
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
    outside: usize,
    largest: f32,
}

impl Lengths {
    fn length(&mut self, x: f32) {
        if !x.is_finite() {
            self.nonfinite += 1;
        } else {
            self.outside += usize::from(x.abs() >= EXTENT);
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

    fn node(&mut self, n: &N) {
        for q in n.questions() {
            self.question(q.raw);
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
            self.question(q.projected);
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

    fn tree(&mut self, n: &N) {
        self.node(n);
        for c in &n.children {
            self.tree(c);
        }
    }

    fn valid(&self) -> bool {
        self.nonfinite == 0 && self.outside == 0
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
