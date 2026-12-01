//! Incremental placement and in-flow geometry when an absolute child's style changes.
#![expect(
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    reason = "bounded dimensions and draws in the seeded fixture"
)]
use super::super::{Change, Measure, MeasureReads, Measured, Node, Schedule, compute_leaf};
use taffy::prelude::*;
use taffy::{Layout, LayoutInput, LayoutOutput, Overflow, Point};
#[path = "../../../../tests/common/oracle.rs"]
mod oracle;
use oracle::Oracle;

type Style = taffy::Style<String>;

#[derive(Clone, Debug, PartialEq)]
struct Text(String);

impl Text {
    fn size(&self, known: Size<Option<f32>>, available: Size<AvailableSpace>) -> Size<f32> {
        let words: Vec<usize> = self.0.split(' ').map(str::len).collect();
        let longest = words.iter().copied().max().unwrap_or(0) as f32 * 7.0;
        let all = self.0.len() as f32 * 7.0;
        let width = known.width.unwrap_or(match available.width {
            AvailableSpace::MinContent => longest,
            AvailableSpace::MaxContent => all,
            AvailableSpace::Definite(w) => w.min(all).max(longest),
        });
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
            height: known.height.unwrap_or(lines as f32 * 20.0),
        }
    }
}

impl Measure for Text {
    type Cx = ();
    fn reads(&self) -> MeasureReads {
        MeasureReads::WIDTH_ONLY
    }
    fn measure(&self, (): &mut (), known: Size<Option<f32>>, available: Size<AvailableSpace>) -> Measured {
        self.size(known, available).into()
    }
}

type Ours = Node<Style, Text>;

#[derive(Clone, Debug)]
struct Desc {
    style: Style,
    text: Option<Text>,
    children: Vec<Desc>,
}

fn build(d: &Desc) -> Ours {
    let mut n = Node::new(d.style.clone(), d.text.clone());
    n.children = d.children.iter().map(build).collect();
    n
}

fn build_references(d: &Desc, oracle: &mut Oracle<Text>, raw: &mut TaffyTree<Text>) -> (NodeId, NodeId) {
    let (children, raw_children): (Vec<_>, Vec<_>) =
        d.children.iter().map(|c| build_references(c, oracle, raw)).unzip();
    let o = oracle
        .new_with_children(d.style.clone(), &children)
        .expect("oracle node");
    let t = raw
        .new_with_children(d.style.clone(), &raw_children)
        .expect("Taffy node");
    if let Some(text) = &d.text {
        oracle.set_node_context(o, Some(text.clone())).expect("oracle text");
        raw.set_node_context(t, Some(text.clone())).expect("Taffy text");
    }
    (o, t)
}

fn measure(input: LayoutInput, _: NodeId, text: Option<&mut Text>, style: &Style) -> LayoutOutput {
    let text = text.as_deref();
    compute_leaf(
        input,
        style,
        |_, _| 0.0,
        false,
        |known, available| text.map_or(Size::ZERO, |t| t.size(known, available)).into(),
    )
}

#[expect(
    clippy::too_many_arguments,
    reason = "fixture columns match the captured style fields"
)]
fn st(
    display: Display,
    position: Position,
    w: Dimension,
    h: Dimension,
    pad: f32,
    border: f32,
    ovf: Overflow,
    grow: f32,
) -> Style {
    Style {
        display,
        position,
        size: Size { width: w, height: h },
        padding: Rect::length(pad),
        border: Rect::length(border),
        overflow: Point { x: ovf, y: ovf },
        scrollbar_width: 6.0,
        flex_grow: grow,
        ..Style::default()
    }
}

fn leaf(s: Style, t: &str) -> Desc {
    Desc {
        style: s,
        text: Some(Text(t.into())),
        children: vec![],
    }
}

/// The dumped tree of seed 212 before step 17 (insets of the absolute
/// boxes were not dumped; auto here).
fn fixture(edited: bool) -> Desc {
    use Display::{Block, Flex};
    use Overflow::{Hidden, Scroll, Visible};
    use Position::{Absolute, Relative, Static};
    let a = Dimension::auto();
    let px60 = Dimension::length(60.0);
    let one = if edited {
        st(
            Flex,
            Absolute,
            Dimension::percent(0.5),
            Dimension::length(40.0),
            5.0,
            0.0,
            Hidden,
            0.0,
        )
    } else {
        st(Flex, Absolute, px60, a, 2.0, 1.0, Visible, 0.0)
    };
    let mut col = st(Flex, Static, px60, a, 5.0, 1.0, Visible, 0.0);
    col.flex_direction = FlexDirection::Column;
    let mut blk = st(Block, Static, a, a, 2.0, 0.0, Scroll, 0.0);
    blk.flex_direction = FlexDirection::Row;
    Desc {
        style: st(Flex, Relative, a, a, 2.0, 0.0, Hidden, 1.0),
        text: None,
        children: vec![
            Desc {
                style: col,
                text: None,
                children: vec![leaf(st(Flex, Relative, a, a, 5.0, 0.0, Visible, 0.0), "x xxx xxx")],
            },
            leaf(one, "xxxx"),
            leaf(st(Flex, Relative, a, a, 5.0, 1.0, Visible, 0.0), "xxx xxx x xxxxx xx"),
            Desc {
                style: blk,
                text: None,
                children: vec![
                    leaf(st(Flex, Relative, a, a, 2.0, 0.0, Visible, 0.0), "xxxxx xxxxx xxxx"),
                    leaf(st(Flex, Static, a, a, 5.0, 1.0, Visible, 1.0), "xxxx xxx xxxxxxx xxxxx"),
                    leaf(st(Flex, Absolute, px60, a, 0.0, 1.0, Hidden, 0.0), "xxxxxxx x xxxxxx"),
                ],
            },
        ],
    }
}

fn check_taffy(n: &Ours, oracle: &Oracle<Text>, o: NodeId, raw: &TaffyTree<Text>, t: NodeId) {
    let expected = raw.layout(t).expect("raw Taffy output");
    assert!(
        same(n.layout(), expected),
        "live {:?}, raw Taffy {expected:?}",
        n.layout()
    );
    let reference = oracle.layout(o).expect("oracle output");
    assert!(
        same(reference, expected),
        "oracle {reference:?}, raw Taffy {expected:?}"
    );
    let children = oracle.children(o).expect("oracle children");
    let raw_children = raw.children(t).expect("Taffy children");
    assert_eq!(n.children.len(), children.len());
    assert_eq!(children.len(), raw_children.len());
    for ((child, o), t) in n.children.iter().zip(children).zip(raw_children) {
        check_taffy(child, oracle, o, raw, t);
    }
}

fn cold_layout(d: &Desc, space: Size<AvailableSpace>, schedule: Schedule) -> Ours {
    let mut node = build(d);
    node.recount();
    node.compute_root(space, &mut (), schedule);
    node
}

/// Geometry that participates in flow. Scrollable overflow can include
/// the positioned child's new bounds, so keep checking it against the
/// post-edit cold tree separately.
fn flow_difference(before: &Ours, after: &Ours, edited: Option<&[usize]>, path: &str) -> Option<String> {
    if edited == Some(&[]) || before.style.display == Display::None {
        return None;
    }
    let a = before.layout();
    let b = after.layout();
    if !before.style.position.is_out_of_flow() && (a.location, a.size) != (b.location, b.size) {
        return Some(format!(
            "{path}: before {:?} {:?}, after {:?} {:?}",
            a.location, a.size, b.location, b.size
        ));
    }
    assert_eq!(before.children.len(), after.children.len());
    before
        .children
        .iter()
        .zip(&after.children)
        .enumerate()
        .find_map(|(i, (a, b))| {
            let remaining = edited.and_then(|p| p.strip_prefix([i].as_slice()));
            flow_difference(a, b, remaining, &format!("{path}/{i}"))
        })
}

#[test]
fn a_still_absolute_percentage_edit_preserves_in_flow_siblings() {
    let before = fixture(false);
    let after = fixture(true);
    let space = Size {
        width: AvailableSpace::MinContent,
        height: AvailableSpace::MaxContent,
    };
    let baseline = cold_layout(&before, space, Schedule::default());
    let original = &before.children[1].style;
    let edited = &after.children[1].style;
    for indexed in [false, true] {
        let mut live = cold_layout(&before, space, Schedule::default());
        assert_eq!(live.children[0].layout().size.width, 60.0);
        let mut desc = before.clone();
        // Change only the absolute leaf. Isolate width first, then replay
        // the full edit and exercise independent inset and flex-basis reads.
        for style in [
            Style {
                size: Size {
                    width: edited.size.width,
                    ..original.size
                },
                ..original.clone()
            },
            edited.clone(),
            original.clone(),
            Style {
                inset: Rect {
                    left: LengthPercentageAuto::percent(0.2),
                    ..original.inset
                },
                ..original.clone()
            },
            original.clone(),
            Style {
                flex_basis: Dimension::percent(0.5),
                ..original.clone()
            },
        ] {
            desc.children[1].style = style;
            change(&mut live, &[1], &desc, true, indexed);
            live.compute_root(space, &mut (), Schedule::default());
            assert_eq!(live.children[0].layout().size.width, 60.0, "seed 212 in-flow sibling");
            assert_eq!(flow_difference(&baseline, &live, Some(&[1]), "root"), None);
            let mut oracle = Oracle::new();
            let mut raw = TaffyTree::new();
            raw.disable_rounding();
            let (o, t) = build_references(&desc, &mut oracle, &mut raw);
            oracle
                .compute_layout_with_measure(o, space, measure)
                .expect("oracle layout");
            raw.compute_layout_with_measure(t, space, measure)
                .expect("raw Taffy layout");
            check_taffy(&live, &oracle, o, &raw, t);
            let abs = live.children[1].layout();
            let cb_width = live.layout().size.width;
            if desc.children[1].style.size.width == Dimension::percent(0.5) {
                assert_eq!(abs.size.width, cb_width * 0.5);
            }
            if desc.children[1].style.inset.left == LengthPercentageAuto::percent(0.2) {
                assert_eq!(abs.location.x, cb_width * 0.2);
            }
        }
    }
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
    fn pick<T: Clone>(&mut self, of: &[T]) -> T {
        of[self.below(of.len())].clone()
    }
}

fn words(r: &mut Rng) -> Text {
    let n = 1 + r.below(6);
    let w: Vec<String> = (0..n).map(|_| "x".repeat(1 + r.below(7))).collect();
    Text(w.join(" "))
}

fn lpa(r: &mut Rng) -> LengthPercentageAuto {
    r.pick(&[
        LengthPercentageAuto::auto(),
        LengthPercentageAuto::auto(),
        LengthPercentageAuto::length(4.0),
        LengthPercentageAuto::percent(0.2),
    ])
}

#[expect(
    clippy::field_reassign_with_default,
    reason = "draw style inputs in the order that reproduces the reported seeds"
)]
fn item(r: &mut Rng) -> Style {
    let mut s = Style::default();
    s.padding = Rect::length(r.pick(&[0.0, 2.0, 5.0]));
    s.border = Rect::length(r.pick(&[0.0, 1.0]));
    s.size.width = r.pick(&[
        Dimension::auto(),
        Dimension::auto(),
        Dimension::length(60.0),
        Dimension::percent(0.5),
    ]);
    s.size.height = r.pick(&[
        Dimension::auto(),
        Dimension::auto(),
        Dimension::auto(),
        Dimension::length(40.0),
    ]);
    s.flex_grow = r.pick(&[0.0, 0.0, 1.0]);
    let o = r.pick(&[Overflow::Visible, Overflow::Visible, Overflow::Hidden, Overflow::Scroll]);
    s.overflow = Point { x: o, y: o };
    s.scrollbar_width = 6.0;
    match r.below(5) {
        0 | 1 => {
            s.position = Position::Absolute;
            s.inset = Rect {
                left: lpa(r),
                right: lpa(r),
                top: lpa(r),
                bottom: lpa(r),
            };
        }
        2 => s.position = Position::Relative,
        _ => {}
    }
    s
}

fn container(r: &mut Rng, depth: u32) -> Desc {
    let mut style = item(r);
    style.display = r.pick(&[Display::Flex, Display::Flex, Display::Block]);
    style.flex_direction = r.pick(&[FlexDirection::Row, FlexDirection::Column]);
    style.flex_wrap = r.pick(&[taffy::FlexWrap::NoWrap, taffy::FlexWrap::Wrap]);
    let n = 1 + r.below(4);
    let children = (0..n)
        .map(|_| {
            if depth < 4 && r.below(2) == 0 {
                container(r, depth + 1)
            } else {
                Desc {
                    style: item(r),
                    text: Some(words(r)),
                    children: Vec::new(),
                }
            }
        })
        .collect();
    Desc {
        style,
        text: None,
        children,
    }
}

fn paths(d: &Desc, at: &mut Vec<usize>, leaves: &mut Vec<Vec<usize>>, boxes: &mut Vec<Vec<usize>>) {
    if d.children.is_empty() {
        leaves.push(at.clone());
    } else {
        boxes.push(at.clone());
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

fn change(n: &mut Ours, path: &[usize], d: &Desc, style: bool, indexed: bool) -> Change {
    match path.split_first() {
        None => {
            n.style = d.style.clone();
            n.leaf = d.text.clone();
            n.settle(style, !style && d.text.is_some(), Change::None)
        }
        Some((&i, rest)) => {
            let reach = change(&mut n.children[i], rest, &d.children[i], style, indexed);
            if indexed {
                n.settle_child(i, reach)
            } else {
                n.settle(false, false, reach)
            }
        }
    }
}

fn same(a: &Layout, b: &Layout) -> bool {
    a.location == b.location && a.size == b.size && a.scrollable_overflow_rect == b.scrollable_overflow_rect
}

fn compare(a: &Ours, b: &Ours, at: &str) -> Option<String> {
    if !same(a.layout(), b.layout()) {
        return Some(format!(
            "{at}: live {:?} {:?} / cold {:?} {:?}",
            a.layout().location,
            a.layout().size,
            b.layout().location,
            b.layout().size
        ));
    }
    assert_eq!(a.children.len(), b.children.len());
    a.children
        .iter()
        .zip(&b.children)
        .enumerate()
        .find_map(|(i, (x, y))| compare(x, y, &format!("{at}/{i}")))
}

fn space(r: &mut Rng) -> Size<AvailableSpace> {
    Size {
        width: r.pick(&[
            AvailableSpace::Definite(300.0),
            AvailableSpace::Definite(120.0),
            AvailableSpace::Definite(520.0),
            AvailableSpace::MaxContent,
            AvailableSpace::MinContent,
        ]),
        height: r.pick(&[AvailableSpace::Definite(600.0), AvailableSpace::MaxContent]),
    }
}

fn run(seed: u64, schedule: Schedule, indexed: bool) -> Option<String> {
    let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut desc = container(&mut r, 0);
    desc.style.position = Position::Relative;
    desc.style.inset = Rect::auto();
    let mut space = space(&mut r);
    let mut ours = cold_layout(&desc, space, schedule);
    let mut before = cold_layout(&desc, space, schedule);
    let (mut leaves, mut boxes) = (Vec::new(), Vec::new());
    paths(&desc, &mut Vec::new(), &mut leaves, &mut boxes);
    // Keep the reviewer's first 30 draws replayable. Then choose a leaf and
    // vary one field at a time under an intrinsic root with the leaf kept absolute.
    let mut absolute_leaf = None;
    for step in 0..42 {
        let mut isolated_edit = None;
        let kind = if step < 30 { r.below(6) } else { 6 };
        match kind {
            0 => {
                space = self::space(&mut r);
            }
            1 | 2 => {
                let p = &leaves[r.below(leaves.len())];
                let t = words(&mut r);
                let d = desc_at(&mut desc, p);
                isolated_edit = (d.style.position == Position::Absolute).then_some(p.as_slice());
                d.text = Some(t);
                change(&mut ours, p, &desc, false, indexed);
            }
            3 => {
                let p = &leaves[r.below(leaves.len())];
                let s = item(&mut r);
                let d = desc_at(&mut desc, p);
                isolated_edit = (d.style.position == Position::Absolute && s.position == Position::Absolute)
                    .then_some(p.as_slice());
                d.style = s;
                change(&mut ours, p, &desc, true, indexed);
            }
            4 | 5 => {
                let p = &boxes[r.below(boxes.len())];
                let mut s = item(&mut r);
                if p.is_empty() {
                    continue;
                }
                let d = desc_at(&mut desc, p);
                isolated_edit = (d.style.position == Position::Absolute && s.position == Position::Absolute)
                    .then_some(p.as_slice());
                s.display = d.style.display;
                s.flex_direction = d.style.flex_direction;
                s.flex_wrap = d.style.flex_wrap;
                d.style = s;
                change(&mut ours, p, &desc, true, indexed);
            }
            _ => {
                let p = &leaves[*absolute_leaf.get_or_insert_with(|| r.below(leaves.len()))];
                if step == 30 {
                    space.width = r.pick(&[AvailableSpace::MinContent, AvailableSpace::MaxContent]);
                }
                let style = &mut desc_at(&mut desc, p).style;
                isolated_edit = (step > 30).then_some(p.as_slice());
                match step {
                    30 => {
                        style.position = Position::Absolute;
                        style.size.width = Dimension::length(60.0);
                    }
                    31 => style.size.width = Dimension::percent(0.5),
                    32 => style.size.width = Dimension::auto(),
                    33 => style.inset.left = lpa(&mut r),
                    34 => style.margin.right = lpa(&mut r),
                    35 => style.padding.left = LengthPercentage::percent(0.1),
                    36 => style.border.top = LengthPercentage::percent(0.05),
                    37 => {
                        let overflow = r.pick(&[Overflow::Visible, Overflow::Hidden, Overflow::Scroll]);
                        style.overflow = Point {
                            x: overflow,
                            y: overflow,
                        };
                    }
                    38 => style.size.height = Dimension::length(53.0),
                    39 => style.flex_basis = Dimension::percent(0.5),
                    40 => style.flex_grow = 2.0,
                    _ => style.flex_shrink = 0.0,
                }
                change(&mut ours, p, &desc, true, indexed);
            }
        }
        ours.compute_root(space, &mut (), schedule);
        let cold = cold_layout(&desc, space, schedule);
        if let Some(path) = isolated_edit {
            for (mode, output) in [("live", &ours), ("cold", &cold)] {
                if let Some(d) = flow_difference(&before, output, Some(path), "root") {
                    return Some(format!("seed {seed} step {step}, in-flow {mode}: {d}"));
                }
            }
        }
        if let Some(d) = compare(&ours, &cold, "root") {
            return Some(format!("seed {seed} step {step}: {d}"));
        }
        before = cold;
    }
    None
}

#[test]
fn nested_position_and_intrinsic_style_edits_match_cold() {
    let differences: Vec<_> = (1..=1000)
        .filter_map(|seed| run(seed, Schedule::default(), seed % 2 == 0))
        .collect();
    assert!(differences.is_empty(), "{differences:#?}");
}
