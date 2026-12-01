# LAY-ORACLE r2: Claude's seed 212 case (issue 248)

This is the exact fixture for the residual case that the round 2 verify run of Claude's round 1 seeded
generator found. The live layout differs from the cold rebuild, and the cold rebuild equals Taffy. The
case was found on the round 2 tree (uncommitted, 2026-12-01).

## Result

The section [Taffy repro source](#taffy-repro-source) below holds the standalone fixture. Its run
output, plain and with `GUI_COLD_CHECK=1`, was:

```
root/0 cold before the edit: Size { width: 60.0, height: 146.0 }
root/0:   live 60 x 146          | cold 43 x 146          | taffy 43 x 146
root/0/0: live 48 x 50  @(6,6)   | cold 31 x 70           | taffy 31 x 70
root/2:   live x 62, w 47        | cold x 45, w 62.315437 | taffy x 45, w 62.315437
root/3:   live x 109, w 71       | cold x 107.31544, w 72.68456 | taffy (same as cold)
root/3/0, root/3/1: live w 61    | cold w 62.684563       | taffy (same as cold)
root/3/2: live x 111             | cold x 109.31544       | taffy (same as cold)
```

- The hand-built fixture reproduces the generator failure. It uses auto insets on the absolute boxes:
  the generator's insets were not dumped, and they are not needed to reproduce.
- A single edit on a freshly built and laid-out tree is enough. Resetting the retained tree just
  before step 17 (`PROBE_FROM=17`) still failed.
- Seed 470, step 23 is a second residual case, found only in the 1,000-seed run. It is a box-style edit,
  and the first mismatch is at `root/3/0`. It was not shrunk.

## Tree just before step 17

- **Root available space:** `width: MinContent`, `height: MaxContent`.
- **Schedule:** `Schedule::default()`.
- **Memo threshold:** `set_memo_min(0)`.

**Leaf measure (`Text`).**
- Each character is 7 px and each line is 20 px.
- Text wraps at spaces. The width is the known width if one is given. Otherwise it is:
  - for `MinContent`: the longest word;
  - for `MaxContent`: all characters;
  - for `Definite(w)`: `w.min(all).max(longest)`.
- `reads()` returns `MeasureReads::WIDTH_ONLY`.
- Taffy uses the same text sizes through `gui::layout::engine::compute_leaf`.

**Style defaults on every node.**
- Every node starts from `taffy::Style::default()`.
- `scrollbar_width` is 6.0, and overflow x equals overflow y.
- These are never set, so they keep their defaults: margin, min and max sizes, inset (except where
  absolute; see the note above), gap, align and justify, `flex_shrink` (1), `flex_basis` (auto),
  aspect ratio, box sizing (border-box) and direction.
- Leaves have the default `display: Flex`, `flex_direction: Row` and `flex_wrap: NoWrap`.

| Path | display | flex_direction / wrap | position | width | height | padding (all sides) | border (all sides) | overflow | flex_grow | text |
|---|---|---|---|---|---|---|---|---|---|---|
| root | Flex | Row / NoWrap | Relative | auto | auto | 2 | 0 | Hidden | 1 | — |
| root/0 | Flex | Column / NoWrap | Static | 60 px | auto | 5 | 1 | Visible | 0 | — |
| root/0/0 | Flex (leaf) | Row / NoWrap | Relative | auto | auto | 5 | 0 | Visible | 0 | `x xxx xxx` |
| root/1 | Flex (leaf) | Row / NoWrap | **Absolute** | 60 px | auto | 2 | 1 | Visible | 0 | `xxxx` |
| root/2 | Flex (leaf) | Row / NoWrap | Relative | auto | auto | 5 | 1 | Visible | 0 | `xxx xxx x xxxxx xx` |
| root/3 | Block | (Row / NoWrap, unused) | Static | auto | auto | 2 | 0 | Scroll | 0 | — |
| root/3/0 | Flex (leaf) | Row / NoWrap | Relative | auto | auto | 2 | 0 | Visible | 0 | `xxxxx xxxxx xxxx` |
| root/3/1 | Flex (leaf) | Row / NoWrap | Static | auto | auto | 5 | 1 | Visible | 1 | `xxxx xxx xxxxxxx xxxxx` |
| root/3/2 | Flex (leaf) | Row / NoWrap | **Absolute** | 60 px | auto | 0 | 1 | Hidden | 0 | `xxxxxxx x xxxxxx` |

These values are decoded from the generator's dump of Taffy `CompactLength` tagged pointers:
- `0x42700000…01` is 60 px;
- `0x40a0…01` is 5;
- `0x4000…01` is 2;
- `0x3f80…01` is 1;
- `0x1` is length 0;
- `0x3` is auto;
- `0x3f000000…05` is 50 %;
- `0x42200000…01` is 40 px.

## The step-17 edit

The edit is a leaf-style edit on `root/1`, through `settle(true, false, Change::None)` on the leaf and then
`settle_child(1, reach)` on the root. Bulk `settle(false, false, reach)` fails the same way.

| Field | Before | After |
|---|---|---|
| position | Absolute | Absolute (unchanged: no membership switch) |
| width | 60 px | **50 %** |
| height | auto | **40 px** |
| padding | 2 | **5** |
| border | 1 | **0** |
| overflow | Visible | **Hidden** |
| flex_grow | 0 | 0 |

**Likely code path (not confirmed: it needs a source edit).** In `crates/gui/src/layout/engine/mod.rs`,
`finish_settle` takes the early return at lines 1367–1379 on round 2's tree:
- the conditions are `style && !goes_up && hoisted_frame.is_some()`, and the placement's
  `static_style()` and position are unchanged;
- the box invalidates itself and returns `Change::Inner`, so only its placement is redone;
- but Taffy's in-flow result for the parent changes with this edit (`root/0` goes from 60 to 43 wide),
  so the parent's in-flow layout has to run again.

## Taffy repro source

This is `crates/gui/tests/repro_layoracle_claude_taffy.rs`, deleted after the run. It needs
`crates/gui/tests/common/oracle.rs`.

```rust
//! LAY-ORACLE r2 verify: the generator's residual seed 212 step 17, judged
//! by Taffy as well as by the cold rebuild. Deleted after review.
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]

use gui::layout::engine::{Change, Measure, MeasureReads, Measured, Node, Schedule};
use taffy::prelude::*;
use taffy::{Layout, LayoutInput, LayoutOutput, Overflow, Point};

#[path = "common/oracle.rs"]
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
        Size { width, height: known.height.unwrap_or(lines as f32 * 20.0) }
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

fn build_taffy(d: &Desc, tree: &mut Oracle<Text>) -> NodeId {
    if d.children.is_empty() {
        let id = tree.new_leaf(d.style.clone()).expect("leaf");
        if let Some(t) = &d.text {
            tree.set_node_context(id, Some(t.clone())).expect("context");
        }
        return id;
    }
    let ids: Vec<NodeId> = d.children.iter().map(|c| build_taffy(c, tree)).collect();
    tree.new_with_children(d.style.clone(), &ids).expect("node")
}

fn measure(input: LayoutInput, _: NodeId, text: Option<&mut Text>, style: &Style) -> LayoutOutput {
    let text = text.map(|t| t.clone());
    gui::layout::engine::compute_leaf(
        input,
        style,
        |_, _| 0.0,
        false,
        |known, available| text.as_ref().map_or(Size::ZERO, |t| t.size(known, available)).into(),
    )
}

fn show(l: &Layout) -> String {
    format!("{:?} {:?}", l.location, l.size)
}

fn walk(ours: &Ours, cold: &Ours, tree: &Oracle<Text>, id: NodeId, at: &str, out: &mut Vec<String>) {
    let t = tree.layout(id).expect("layout");
    let (o, c) = (ours.layout(), cold.layout());
    let same = |a: &Layout, b: &Layout| a.location == b.location && a.size == b.size;
    if !same(o, t) || !same(c, t) {
        out.push(format!("{at}: live {} | cold {} | taffy {}", show(o), show(c), show(t)));
    }
    for (i, ((a, b), k)) in ours.children.iter().zip(&cold.children).zip(tree.children(id).expect("kids")).enumerate() {
        walk(a, b, tree, k, &format!("{at}/{i}"), out);
    }
}

fn st(display: Display, position: Position, w: Dimension, h: Dimension, pad: f32, border: f32, ovf: Overflow, grow: f32) -> Style {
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
    Desc { style: s, text: Some(Text(t.into())), children: vec![] }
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
        st(Flex, Absolute, Dimension::percent(0.5), Dimension::length(40.0), 5.0, 0.0, Hidden, 0.0)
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
            Desc { style: col, text: None, children: vec![leaf(st(Flex, Relative, a, a, 5.0, 0.0, Visible, 0.0), "x xxx xxx")] },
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

#[test]
fn seed_212_step_17() {
    gui::layout::engine::set_memo_min(0);
    let space = Size { width: AvailableSpace::MinContent, height: AvailableSpace::MaxContent };
    let s = Schedule::default();
    let before = fixture(false);
    let after = fixture(true);
    let mut live = build(&before);
    live.recount();
    live.compute_root(space, &mut (), s);
    live.children[1].style = after.children[1].style.clone();
    let c = live.children[1].settle(true, false, Change::None);
    live.settle_child(1, c);
    live.compute_root(space, &mut (), s);
    let mut cold = build(&after);
    cold.recount();
    cold.compute_root(space, &mut (), s);
    let mut tree = Oracle::<Text>::new();
    let id = build_taffy(&after, &mut tree);
    tree.compute_layout_with_measure(id, space, measure).expect("taffy");
    let mut out = Vec::new();
    walk(&live, &cold, &tree, id, "root", &mut out);
    let mut cold_before = build(&before);
    cold_before.recount();
    cold_before.compute_root(space, &mut (), s);
    eprintln!("root/0 cold before the edit: {}", show(cold_before.children[0].layout()));
    assert!(out.is_empty(), "\n{}", out.join("\n"));
}
```

## Generator

This is `crates/gui/tests/repro_layoracle_claude_gen.rs`, deleted after the run. The referee is a cold
rebuild of our own engine. A Taffy referee can be added with the `build_taffy` and `measure` functions
above.

**RNG and seeding.**
- The RNG is xorshift64: `x ^= x << 13; x ^= x >> 7; x ^= x << 17`.
- A run is seeded with `seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1`.
- `below(n)` is `next() % n`, and `pick` is `of[below(len)]`.

**Tree.**
- `container(depth)` builds a box with:
  - an `item()` style, plus `display` picked from {Flex, Flex, Block};
  - `flex_direction` from {Row, Column} and `flex_wrap` from {NoWrap, Wrap};
  - 1 to 4 children, each a container (while `depth < 4`, with probability 1/2) or a text leaf.
- The root's position is set to Relative, with auto insets.

**`item()` style.**
- padding: {0, 2, 5}.
- border: {0, 1}.
- width: {auto, auto, 60 px, 50 %}.
- height: {auto, auto, auto, 40 px}.
- `flex_grow`: {0, 0, 1}.
- overflow: {Visible, Visible, Hidden, Scroll}.
- `scrollbar_width`: 6.
- position, from `below(5)`:
  - 0 or 1: Absolute, with each inset picked from {auto, auto, 4 px, 20 %};
  - 2: Relative;
  - otherwise: Static.

**Steps.** There are 30 steps per seed. Each step picks `below(6)`:
- 0: a new available space, with width from {300, 120, 520, MaxContent, MinContent} and height from
  {600, MaxContent};
- 1 or 2: new text on a random leaf (`settle(false, true, None)` on the leaf);
- 3: a new `item()` style on a random leaf (`settle(true, false, None)`). **This is the step kind that
  exposes issue 248.**
- 4 or 5: a new `item()` style on a random non-root box, keeping its display, direction and wrap
  (`settle(true, false, None)`).

**Each step.**
- Ancestors settle through `settle_child(i, reach)` (indexed) or `settle(false, false, reach)` (bulk).
- Then `compute_root(space)`.
- Then the whole tree is compared, node by node (location, size, `scrollable_overflow_rect`), with a
  fresh build of the same description.

```rust
#![allow(clippy::all, clippy::pedantic, clippy::nursery, clippy::restriction)]

use gui::layout::engine::{Change, Measure, MeasureReads, Measured, Node, Schedule};
use taffy::prelude::*;
use taffy::{Layout, Overflow, Point};

type Style = taffy::Style<String>;

// Text, Measure for Text, Ours and Desc: as in the Taffy repro above.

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

#[derive(Clone, Copy)]
struct Knobs {
    absolute: bool,
    overflow: bool,
}

fn item(r: &mut Rng, k: Knobs) -> Style {
    let mut s = Style::default();
    s.padding = Rect::length(r.pick(&[0.0, 2.0, 5.0]));
    s.border = Rect::length(r.pick(&[0.0, 1.0]));
    s.size.width = r.pick(&[Dimension::auto(), Dimension::auto(), Dimension::length(60.0), Dimension::percent(0.5)]);
    s.size.height = r.pick(&[Dimension::auto(), Dimension::auto(), Dimension::auto(), Dimension::length(40.0)]);
    s.flex_grow = r.pick(&[0.0, 0.0, 1.0]);
    let o = r.pick(&[Overflow::Visible, Overflow::Visible, Overflow::Hidden, Overflow::Scroll]);
    if k.overflow {
        s.overflow = Point { x: o, y: o };
    }
    s.scrollbar_width = 6.0;
    match r.below(5) {
        0 | 1 if k.absolute => {
            s.position = Position::Absolute;
            s.inset = Rect { left: lpa(r), right: lpa(r), top: lpa(r), bottom: lpa(r) };
        }
        2 => s.position = Position::Relative,
        _ => {}
    }
    s
}

fn container(r: &mut Rng, depth: u32, k: Knobs) -> Desc {
    let mut style = item(r, k);
    style.display = r.pick(&[Display::Flex, Display::Flex, Display::Block]);
    style.flex_direction = r.pick(&[FlexDirection::Row, FlexDirection::Column]);
    style.flex_wrap = r.pick(&[taffy::FlexWrap::NoWrap, taffy::FlexWrap::Wrap]);
    let n = 1 + r.below(4);
    let children = (0..n)
        .map(|_| {
            if depth < 4 && r.below(2) == 0 {
                container(r, depth + 1, k)
            } else {
                Desc { style: item(r, k), text: Some(words(r)), children: Vec::new() }
            }
        })
        .collect();
    Desc { style, text: None, children }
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
            if indexed { n.settle_child(i, reach) } else { n.settle(false, false, reach) }
        }
    }
}

fn same(a: &Layout, b: &Layout) -> bool {
    a.location == b.location && a.size == b.size && a.scrollable_overflow_rect == b.scrollable_overflow_rect
}

fn compare(a: &Ours, b: &Ours, at: &str) -> Option<String> {
    if !same(a.layout(), b.layout()) {
        return Some(format!("{at}: live {:?} {:?} / cold {:?} {:?}", a.layout().location, a.layout().size, b.layout().location, b.layout().size));
    }
    a.children.iter().zip(&b.children).enumerate().find_map(|(i, (x, y))| compare(x, y, &format!("{at}/{i}")))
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

/// `edits`: bit 0 space, 1 text, 2 leaf style, 3 box style (15 = all).
/// The random draws happen whether or not the edit kind is enabled.
fn run(seed: u64, schedule: Schedule, indexed: bool, k: Knobs, edits: u8) -> Option<String> {
    let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let mut desc = container(&mut r, 0, k);
    desc.style.position = Position::Relative;
    desc.style.inset = Rect::auto();
    let mut space = space(&mut r);
    let mut ours = build(&desc);
    ours.recount();
    ours.compute_root(space, &mut (), schedule);
    let (mut leaves, mut boxes) = (Vec::new(), Vec::new());
    paths(&desc, &mut Vec::new(), &mut leaves, &mut boxes);
    for step in 0..30 {
        let kind = r.below(6);
        let bit = match kind { 0 => 1, 1 | 2 => 2, 3 => 4, _ => 8 };
        match kind {
            0 => {
                let s = self::space(&mut r);
                if bit & edits != 0 { space = s; }
            }
            1 | 2 => {
                let p = leaves[r.below(leaves.len())].clone();
                let t = words(&mut r);
                if bit & edits != 0 {
                    desc_at(&mut desc, &p).text = Some(t);
                    change(&mut ours, &p, &desc, false, indexed);
                }
            }
            3 => {
                let p = leaves[r.below(leaves.len())].clone();
                let s = item(&mut r, k);
                if bit & edits != 0 {
                    desc_at(&mut desc, &p).style = s;
                    change(&mut ours, &p, &desc, true, indexed);
                }
            }
            _ => {
                let p = boxes[r.below(boxes.len())].clone();
                let mut s = item(&mut r, k);
                if p.is_empty() || bit & edits == 0 { continue; }
                let d = desc_at(&mut desc, &p);
                s.display = d.style.display;
                s.flex_direction = d.style.flex_direction;
                s.flex_wrap = d.style.flex_wrap;
                d.style = s;
                change(&mut ours, &p, &desc, true, indexed);
            }
        }
        ours.compute_root(space, &mut (), schedule);
        let mut cold = build(&desc);
        cold.recount();
        cold.compute_root(space, &mut (), schedule);
        if let Some(d) = compare(&ours, &cold, "root") {
            return Some(format!("seed {seed} step {step}: {d}"));
        }
    }
    None
}

// Sweeps run: indexed with Schedule { parallel: false, reverse: false }, { false, true } and
// { true, false }; bulk settle forward. Knobs { absolute: true, overflow: true }, edits 15.
// Round 2 results: 1 of 400 seeds (212) and 2 of 1,000 (212, 470), plain and with
// GUI_COLD_CHECK=1. Box-style only (edits 8), leaf-style only (edits 4) and
// absolute: false: 0 of 400.
```
