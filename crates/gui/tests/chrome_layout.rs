//! Layout checked against Chrome (M9 I4): each fixture in `chrome_layout/`
//! is a small tree of `<div>` boxes and `<p>` paragraphs styled inline,
//! built here through gui's element API (`div()`, `text()`, the
//! [`Styled`] style) and laid out in an 800×600 window as a frame is; every
//! box must equal the border box Chrome gave the same markup, which
//! `crates/shadcn/verdict/layout.mjs` wrote next to it (`<name>.chrome`).
//! The expectations are committed, so the test needs no browser.
//!
//! Both sides lay out text in gui's own Inter (`assets/Inter.ttf`, its
//! `opsz` following the size) at gui's root style, 16 px on 24 px, so text
//! sizes match too. The page gives every element gui's defaults: border-box
//! sizing, a position (every gui box contains its absolute children), no
//! margin or padding of its own, scrollbars that take no room.
//!
//! Chrome lays out in LayoutUnits (1/64 px) and gui in `f32`, so a box may
//! differ by rounding: [`TOLERANCE`] is one LayoutUnit and a little, for
//! every box, text or not (both round text widths up to a LayoutUnit).
//!
//! A difference is either on purpose, gui being more correct than Chrome
//! ([`BETTER`]: the boxes, and why gui's are better), or a bug
//! ([`KNOWN_BUGS`]: the fixture and the bug). Either must still differ: an
//! entry that matches Chrome again fails the test until it is taken out.
//!
//! Regenerate the expectations after changing a fixture:
//! `node crates/shadcn/verdict/layout.mjs [name ...]`.

#![expect(
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "a test harness: fixture numbers are small, and a fixture that does not parse is a failed test"
)]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use gui::layout::{BoxStyle, FrameNode, Leaf, Len, UiState, engine, layout};
use gui::style::{
    Align, Display, Edges, FlexDirection, GridAutoFlow, GridSpan, Justify, Length, LineHeight, Overflow, Position,
    ResolvedText, Style, Track,
};
use gui::text::TextSystem;
use gui::{Element, ImageSource, IntoElement, Motion, Styled, TextField, div, image, text, text_input};

/// The window both lay a fixture out in (`layout.mjs` uses the same).
const WIDTH: f32 = 800.0;
const HEIGHT: f32 = 600.0;

/// How far a gui box may be from Chrome's, per edge and size: one
/// LayoutUnit (1/64 px) for Chrome's rounding, and a little for `f32`'s.
const TOLERANCE: f32 = 1.0 / 64.0 + 0.001;

/// Boxes where gui differs from Chrome on purpose: the fixture, the boxes
/// (indexes in document order, as a failure prints them), and why gui's
/// are better. The rest of the fixture must match.
const BETTER: &[(&str, &[usize], &str)] = &[
    (
        "text_single_line",
        &[8],
        "gui's advances are the font's own (hmtx and HVAR at opsz 16, wght 400, read by skrifa): `i` is \
     488/2048 em, so the ten `i`s before this box are 38.125 px; Chrome on macOS shapes with the \
     advances Skia reads through CoreText, 38.109 px for them, so this box starts 1/64 px and its \
     ten `W`s end 2/64 px from gui's (160.406 px wide, Chrome 160.375)",
    ),
    (
        "extent_style",
        &[1, 2, 3],
        "gui has one bound for every layout length, 2^25 px (ADR-0055 §7), and a style length saturates \
     to it when the style is built; Blink clamps a CSS length to kMaxValueForCssLength, 2^25 - 3 \
     (33554428 as a float), and a LayoutUnit to 2^25 - 1/64, so its boxes stop 2 to 4 px short of \
     gui's, 33 million px from any screen. One bound keeps every length's domain check a single \
     compare",
    ),
];

/// Fixtures gui lays out wrongly: the bug, until it is fixed.
const KNOWN_BUGS: &[(&str, &str)] = &[(
    "extent_fr_grid",
    "issue 1163 (GRID-RATIO): Taffy's grid expands the 1fr and 2fr tracks into the saturated 2^25 px \
     width, where Blink declines an expansion that would saturate (grid_track_sizing_algorithm.cc: \
     1298-1307); gui can only saturate Taffy's numbers where they enter",
)];

// ── Reading a fixture ────────────────────────────────────────────────────────

fn number(v: &str) -> f32 {
    v.trim().parse().unwrap_or_else(|_| panic!("{v:?} is not a number"))
}

fn pixels(v: &str) -> f32 {
    let v = v.trim();
    if v == "0" {
        return 0.0;
    }
    number(v.strip_suffix("px").unwrap_or_else(|| panic!("{v:?} is not in px")))
}

/// `calc(a% ± bpx)`, in either order.
fn calc(inner: &str) -> Length {
    let (mut fraction, mut px) = (0.0, 0.0);
    let mut sign = 1.0;
    for token in inner.split_whitespace() {
        match token {
            "+" => sign = 1.0,
            "-" => sign = -1.0,
            t => {
                if let Some(p) = t.strip_suffix('%') {
                    fraction += sign * number(p) / 100.0;
                } else {
                    px += sign * pixels(t);
                }
            }
        }
    }
    Length::Calc { fraction, px }
}

fn length(v: &str) -> Length {
    let v = v.trim();
    match v {
        "auto" => Length::Auto,
        "fit-content" => Length::FitContent,
        _ => {
            if let Some(inner) = v.strip_prefix("calc(").and_then(|r| r.strip_suffix(')')) {
                calc(inner)
            } else if let Some(p) = v.strip_suffix('%') {
                Length::Fraction(number(p) / 100.0)
            } else {
                Length::Px(pixels(v))
            }
        }
    }
}

/// A CSS box shorthand of one to four values: top, right, bottom, left.
fn edges<T: Copy>(v: &str, f: impl Fn(&str) -> T) -> Edges<T> {
    let parts: Vec<T> = v.split_whitespace().map(f).collect();
    let (top, right, bottom, left) = match parts.as_slice() {
        [a] => (*a, *a, *a, *a),
        [a, b] => (*a, *b, *a, *b),
        [a, b, c] => (*a, *b, *c, *b),
        [a, b, c, d] => (*a, *b, *c, *d),
        _ => panic!("{v:?} is not one to four values"),
    };
    Edges {
        top,
        right,
        bottom,
        left,
    }
}

fn align(v: &str) -> Align {
    match v.trim() {
        "flex-start" | "start" | "self-start" => Align::Start,
        "flex-end" | "end" | "self-end" => Align::End,
        "center" => Align::Center,
        "stretch" => Align::Stretch,
        "baseline" => Align::Baseline,
        other => panic!("no alignment {other:?}"),
    }
}

fn justify(v: &str) -> Justify {
    match v.trim() {
        "flex-start" | "start" => Justify::Start,
        "flex-end" | "end" => Justify::End,
        "center" => Justify::Center,
        "space-between" => Justify::Between,
        "space-around" => Justify::Around,
        "space-evenly" => Justify::Evenly,
        "stretch" => Justify::Stretch,
        other => panic!("no distribution {other:?}"),
    }
}

fn overflow(v: &str) -> Overflow {
    match v.trim() {
        "visible" => Overflow::Visible,
        "hidden" => Overflow::Hidden,
        "scroll" | "auto" => Overflow::Scroll,
        other => panic!("no overflow {other:?}"),
    }
}

fn track(v: &str) -> Track {
    match v {
        "auto" => Track::Auto,
        "min-content" => Track::MinContent,
        "max-content" => Track::MaxContent,
        _ => match v.strip_suffix("fr") {
            Some(fr) => Track::Fr(number(fr)),
            None => Track::Px(pixels(v)),
        },
    }
}

fn tracks(v: &str) -> gui::style::Tracks {
    v.split_whitespace().map(track).collect()
}

/// `2`, `span 2`, `1 / span 2`, `2 / 4`.
fn grid_span(v: &str) -> GridSpan {
    let span_of = |s: &str| s.trim().strip_prefix("span ").map(|n| number(n) as u16);
    match v.split_once('/') {
        None => match span_of(v) {
            Some(span) => GridSpan {
                start: None,
                span: Some(span),
            },
            None => GridSpan {
                start: Some(number(v) as i16),
                span: None,
            },
        },
        Some((start, end)) => {
            let start = number(start) as i16;
            let span = span_of(end).unwrap_or_else(|| (number(end) as i16 - start) as u16);
            GridSpan {
                start: Some(start),
                span: Some(span),
            }
        }
    }
}

/// `flex: none | auto | <grow> [<shrink>] [<basis>] | <basis>`.
fn flex(s: &mut Style, v: &str) {
    let parts: Vec<&str> = v.split_whitespace().collect();
    let is_number = |p: &str| p.parse::<f32>().is_ok();
    let (grow, shrink, basis) = match parts.as_slice() {
        ["none"] => (0.0, 0.0, Length::Auto),
        ["auto"] => (1.0, 1.0, Length::Auto),
        [g] if is_number(g) => (number(g), 1.0, Length::Fraction(0.0)),
        [b] => (1.0, 1.0, length(b)),
        [g, sh] if is_number(sh) => (number(g), number(sh), Length::Fraction(0.0)),
        [g, b] => (number(g), 1.0, length(b)),
        [g, sh, b] => (number(g), number(sh), length(b)),
        _ => panic!("no flex {v:?}"),
    };
    s.flex_grow = grow;
    s.flex_shrink = shrink;
    s.flex_basis = basis;
}

/// Set one CSS property on a gui style.
fn declare(s: &mut Style, property: &str, v: &str) {
    match property {
        "display" => {
            s.display = match v {
                "block" => Display::Block,
                "flex" => Display::Flex,
                "grid" => Display::Grid,
                "none" => Display::None,
                other => panic!("no display {other:?}"),
            }
        }
        "position" => {
            s.position = match v {
                "relative" => Position::Relative,
                "absolute" => Position::Absolute,
                other => panic!("no position {other:?}"),
            }
        }
        "top" => s.inset.top = length(v),
        "right" => s.inset.right = length(v),
        "bottom" => s.inset.bottom = length(v),
        "left" => s.inset.left = length(v),
        "width" => s.width = length(v),
        "height" => s.height = length(v),
        "min-width" => s.min_width = length(v),
        "min-height" => s.min_height = length(v),
        "max-width" => s.max_width = length(v),
        "max-height" => s.max_height = length(v),
        "aspect-ratio" => {
            s.aspect_ratio = Some(match v.split_once('/') {
                Some((w, h)) => number(w) / number(h),
                None => number(v),
            });
        }
        "margin" => s.margin = edges(v, length),
        "margin-top" => s.margin.top = length(v),
        "margin-right" => s.margin.right = length(v),
        "margin-bottom" => s.margin.bottom = length(v),
        "margin-left" => s.margin.left = length(v),
        "padding" => s.padding = edges(v, pixels),
        "padding-top" => s.padding.top = pixels(v),
        "padding-right" => s.padding.right = pixels(v),
        "padding-bottom" => s.padding.bottom = pixels(v),
        "padding-left" => s.padding.left = pixels(v),
        "border-width" => s.border_widths = edges(v, pixels),
        "flex-direction" => {
            s.flex_direction = match v {
                "row" => FlexDirection::Row,
                "column" => FlexDirection::Column,
                "row-reverse" => FlexDirection::RowReverse,
                "column-reverse" => FlexDirection::ColumnReverse,
                other => panic!("no flex-direction {other:?}"),
            }
        }
        "flex-wrap" => s.flex_wrap = v == "wrap",
        "flex-grow" => s.flex_grow = number(v),
        "flex-shrink" => s.flex_shrink = number(v),
        "flex-basis" => s.flex_basis = length(v),
        "flex" => flex(s, v),
        "align-items" => s.align_items = Some(align(v)),
        "align-self" => s.align_self = Some(align(v)),
        "justify-items" => s.justify_items = Some(align(v)),
        "justify-self" => s.justify_self = Some(align(v)),
        "justify-content" => s.justify_content = Some(justify(v)),
        "align-content" => s.align_content = Some(justify(v)),
        "gap" => {
            let parts: Vec<f32> = v.split_whitespace().map(pixels).collect();
            s.row_gap = parts[0];
            s.column_gap = *parts.get(1).unwrap_or(&parts[0]);
        }
        "row-gap" => s.row_gap = pixels(v),
        "column-gap" => s.column_gap = pixels(v),
        "grid-template-columns" => s.grid_columns = tracks(v),
        "grid-template-rows" => s.grid_rows = tracks(v),
        "grid-auto-rows" => s.grid_auto_rows = tracks(v),
        "grid-auto-flow" => {
            s.grid_auto_flow = if v == "column" {
                GridAutoFlow::Column
            } else {
                GridAutoFlow::Row
            }
        }
        "grid-column" => s.grid_column = grid_span(v),
        "grid-row" => s.grid_row = grid_span(v),
        "overflow" => {
            s.overflow_x = overflow(v);
            s.overflow_y = overflow(v);
        }
        "overflow-x" => s.overflow_x = overflow(v),
        "overflow-y" => s.overflow_y = overflow(v),
        "font-size" => s.content.text.size = Some(pixels(v)),
        "line-height" => {
            s.content.text.line_height = Some(if v.ends_with("px") {
                LineHeight::Px(pixels(v))
            } else {
                LineHeight::Relative(number(v))
            });
        }
        "font-weight" => s.content.text.weight = Some(number(v) as u16),
        "white-space" => s.content.text.nowrap = Some(v == "nowrap"),
        "direction" => {
            s.direction = Some(match v {
                "rtl" => gui::style::Direction::Rtl,
                _ => gui::style::Direction::Ltr,
            });
        }
        "letter-spacing" => {
            s.content.text.tracking = Some(number(v.strip_suffix("em").expect("letter-spacing in em")));
        }
        other => panic!("the fixtures do not use {other:?}"),
    }
}

fn styled<T: Styled>(mut node: T, style: Option<&str>) -> T {
    for declaration in style.unwrap_or("").split(';') {
        if declaration.trim().is_empty() {
            continue;
        }
        let (property, value) = declaration.split_once(':').expect("a property: value");
        declare(node.style_mut(), property.trim(), value.trim());
    }
    node
}

/// A fixture element as gui's: `<div>` a box, `<p>` a paragraph of the
/// text in it, white space collapsed as CSS collapses it, `<img>` an image,
/// `<input>` and `<textarea>` a field (the fixtures of `chrome_one_pass/`,
/// ADR-0027; none here has one yet).
fn build(e: roxmltree::Node<'_, '_>) -> Element {
    let style = e.attribute("style");
    match e.tag_name().name() {
        "div" => {
            let mut d = styled(div(), style);
            for c in e.children() {
                if c.is_element() {
                    d = d.child(build(c));
                } else {
                    assert!(
                        c.text().is_none_or(|t| t.trim().is_empty()),
                        "text in a <div> goes in a <p>"
                    );
                }
            }
            d.into_element()
        }
        "p" => {
            let content = e.text().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ");
            styled(text(content), style).into_element()
        }
        // A replaced element: `<img data-natural="WxH"/>`, an image of that
        // natural size (`one-pass.mjs` gives the page's one the same).
        "img" => {
            let natural = e.attribute("data-natural").expect("an <img> says its natural size");
            let (w, h) = natural.split_once('x').expect("data-natural is WxH");
            let (w, h) = (number(w) as u32, number(h) as u32);
            let pixels = vec![0_u8; (w * h * 4) as usize];
            let source = ImageSource::from_rgba(w, h, &pixels).expect("an image of that size");
            styled(image(source), style).into_element()
        }
        "input" => styled(text_input(&TextField::new("")), style).into_element(),
        // Sized by its text, as `one-pass.mjs` has it.
        "textarea" => {
            let field = TextField::new(e.text().unwrap_or(""));
            styled(text_input(&field).multiline(), style).into_element()
        }
        other => panic!("no element <{other}>"),
    }
}

// ── Chrome's boxes ───────────────────────────────────────────────────────────

/// A box of the fixture's tree, in document order.
#[derive(Clone, Debug)]
struct Placed {
    depth: usize,
    tag: String,
    rect: [f32; 4],
    /// A scroll container's range, the largest offset on each axis
    /// (`scrollWidth - clientWidth`, `scrollHeight - clientHeight`): Chrome
    /// writes it for a box whose `overflow` is `scroll` or `auto`, gui has it
    /// for a node it scrolls.
    scroll: Option<[f32; 2]>,
}

/// How far a scroll range may be from Chrome's: `scrollWidth` and
/// `scrollHeight` are whole pixels, so up to one.
const SCROLL_TOLERANCE: f32 = 1.0;

fn chrome(path: &Path) -> Vec<Placed> {
    let text = std::fs::read_to_string(path)
        .unwrap_or_else(|e| panic!("{}: {e}; run crates/shadcn/verdict/layout.mjs", path.display()));
    text.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
        .map(|l| {
            let depth = (l.len() - l.trim_start().len()) / 2;
            let words: Vec<&str> = l.split_whitespace().collect();
            let (tag, x, y, w, h, scroll) = match words.as_slice() {
                [tag, x, y, w, h] => (tag, x, y, w, h, None),
                [tag, x, y, w, h, "scroll", sx, sy] => (tag, x, y, w, h, Some([number(sx), number(sy)])),
                _ => panic!("{}: {l:?} is not `tag x y w h [scroll sx sy]`", path.display()),
            };
            Placed {
                depth,
                tag: (*tag).to_owned(),
                rect: [number(x), number(y), number(w), number(h)],
                scroll,
            }
        })
        .collect()
}

/// gui's boxes for the fixture: the frame's nodes below the window's root.
fn ours(nodes: &[FrameNode]) -> Vec<Placed> {
    let mut depth = vec![0_usize; nodes.len()];
    let mut out = Vec::new();
    for (i, n) in nodes.iter().enumerate() {
        let Some(parent) = n.parent else { continue };
        depth[i] = depth[parent] + 1;
        let tag = match n.content {
            gui::layout::Content::Text { .. } => "p",
            gui::layout::Content::Image { .. } => "img",
            gui::layout::Content::Input { multiline: true, .. } => "textarea",
            gui::layout::Content::Input { .. } => "input",
            _ => "div",
        };
        out.push(Placed {
            depth: depth[i] - 1,
            tag: tag.to_owned(),
            rect: {
                let b = n.bounds(gui::inspect::OUTSIDE);
                [b.x, b.y, b.width, b.height]
            },
            scroll: n.scroll(gui::inspect::OUTSIDE).map(|s| [s.max.0, s.max.1]),
        });
    }
    out
}

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/chrome_layout")
}

/// ADR-0027's fixtures (L1), laid out by `crates/shadcn/verdict/one-pass.mjs`.
fn one_pass_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/chrome_one_pass")
}

fn fixtures() -> Vec<String> {
    fixtures_in(&dir())
}

fn fixtures_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .expect("the fixtures")
        .filter_map(|e| {
            let name = e.ok()?.file_name().into_string().ok()?;
            name.strip_suffix(".html").map(str::to_owned)
        })
        .collect();
    names.sort();
    names
}

/// Fixture `name` laid out in the window, as a frame's nodes.
fn laid_out(name: &str, ts: &mut TextSystem) -> Vec<FrameNode> {
    laid_out_in(&dir(), name, ts)
}

fn laid_out_in(dir: &Path, name: &str, ts: &mut TextSystem) -> Vec<FrameNode> {
    let source = std::fs::read_to_string(dir.join(format!("{name}.html"))).expect("a fixture");
    let doc = roxmltree::Document::parse(&source).unwrap_or_else(|e| panic!("{name}.html: {e}"));
    let root = div().child(build(doc.root_element())).into_element();
    let frame = layout(&root, WIDTH, HEIGHT, &UiState::default(), &mut Motion::default(), ts);
    let mut positions = gui::hash::Map::default();
    frame
        .walk()
        .cloned()
        .enumerate()
        .map(|(i, mut node)| {
            // The fixture's slice readers use positions in this projection.
            node.parent = node.parent.and_then(|parent| positions.get(&parent).copied());
            node.clipper = node.clipper.and_then(|clipper| positions.get(&clipper).copied());
            if let Some(address) = frame.index_of(node.id) {
                positions.insert(address, i);
            }
            node
        })
        .collect()
}

/// Lay fixture `name` out; where it differs from Chrome, node by node:
/// the boxes that differ, and the report of them.
fn compare(name: &str, ts: &mut TextSystem) -> Result<(), (Vec<usize>, String)> {
    compare_in(&dir(), name, ts)
}

fn compare_in(dir: &Path, name: &str, ts: &mut TextSystem) -> Result<(), (Vec<usize>, String)> {
    let ours = ours(&laid_out_in(dir, name, ts));
    let theirs = chrome(&dir.join(format!("{name}.chrome")));
    if ours.len() != theirs.len() {
        return Err((Vec::new(), format!("{} boxes, Chrome has {}", ours.len(), theirs.len())));
    }
    let mut out = String::new();
    let mut differ = Vec::new();
    for (i, (a, b)) in ours.iter().zip(&theirs).enumerate() {
        assert!(
            a.depth == b.depth && a.tag == b.tag,
            "{name}: box {i} is a {} at depth {}, Chrome's a {} at depth {}",
            a.tag,
            a.depth,
            b.tag,
            b.depth
        );
        if a.rect.iter().zip(&b.rect).any(|(x, y)| (x - y).abs() > TOLERANCE) {
            differ.push(i);
            writeln!(
                out,
                "  box {i} ({}{}): gui {:?}, Chrome {:?}",
                "  ".repeat(a.depth),
                a.tag,
                a.rect,
                b.rect
            )
            .expect("a String takes text");
        }
        // Chrome's range, where it wrote one: gui's must reach as far.
        if let Some(chrome) = b.scroll
            && a.scroll
                .is_none_or(|g| g.iter().zip(&chrome).any(|(x, y)| (x - y).abs() > SCROLL_TOLERANCE))
        {
            if differ.last() != Some(&i) {
                differ.push(i);
            }
            writeln!(
                out,
                "  box {i} ({}{}): gui scrolls {:?}, Chrome {chrome:?}",
                "  ".repeat(a.depth),
                a.tag,
                a.scroll
            )
            .expect("a String takes text");
        }
    }
    if out.is_empty() { Ok(()) } else { Err((differ, out)) }
}

#[test]
fn layout_matches_chrome() {
    let mut ts = TextSystem::new();
    let names = fixtures();
    assert!(names.len() >= 30, "the fixtures are there: {}", names.len());
    for listed in BETTER.iter().map(|b| b.0).chain(KNOWN_BUGS.iter().map(|b| b.0)) {
        assert!(names.iter().any(|n| n == listed), "no fixture {listed}");
    }
    let mut failures = String::new();
    let (mut matched, mut better, mut bugs) = (0, 0, 0);
    for name in &names {
        let result = compare(name, &mut ts);
        let bug = KNOWN_BUGS.iter().find(|b| b.0 == name);
        let on_purpose = BETTER.iter().find(|b| b.0 == name);
        match (result, bug, on_purpose) {
            (Ok(()), None, None) => matched += 1,
            (Ok(()), _, _) => {
                writeln!(failures, "{name} now matches Chrome: take it off its list").expect("a String takes text");
            }
            (Err(_), Some((_, why)), _) => {
                bugs += 1;
                eprintln!("{name}: a known bug: {why}");
            }
            (Err((differ, _)), None, Some((_, boxes, why))) if differ == *boxes => {
                better += 1;
                eprintln!("{name}: boxes {boxes:?} differ on purpose: {why}");
            }
            (Err((_, diff)), None, listed) => {
                let listed = listed.map_or(String::new(), |b| format!(" (listed as better: boxes {:?})", b.1));
                writeln!(failures, "{name} differs from Chrome{listed}:\n{diff}").expect("a String takes text");
            }
        }
    }
    eprintln!(
        "{} fixtures: {matched} match Chrome, {better} better on purpose, {bugs} known bugs",
        names.len()
    );
    assert!(failures.is_empty(), "{failures}");
}

// ── ADR-0027's fixtures ──────────────────────────────────────────────────────

/// A fixture's numbered lines (`#` starts a comment), without their comments.
fn listed_lines(path: &Path) -> Vec<String> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    text.lines()
        .map(|l| l.split_once('#').map_or(l, |(before, _)| before).trim().to_owned())
        .filter(|l| !l.is_empty())
        .collect()
}

/// `<fixture>.bugs`: boxes today's engine lays out wrongly, `<box>[-<box>]  # why`
/// (ADR-0027, "Bugs L2 fixes"). Empty when the fixture has none.
fn known_bugs(dir: &Path, name: &str) -> Vec<usize> {
    let mut boxes = Vec::new();
    for line in listed_lines(&dir.join(format!("{name}.bugs"))) {
        let (from, to) = line.split_once('-').unwrap_or((&line, &line));
        let parse = |v: &str| {
            v.trim()
                .parse::<usize>()
                .unwrap_or_else(|_| panic!("{name}.bugs: {line:?} is not `<box>[-<box>]`"))
        };
        boxes.extend(parse(from)..=parse(to));
    }
    boxes.sort_unstable();
    boxes.dedup();
    boxes
}

/// `<fixture>.typed`: `<box> = x y width height  # why`, the boxes a typed
/// container lays out differently from Chrome on purpose (ADR-0027, "L3").
fn typed_exceptions(path: &Path) -> Vec<(usize, [f32; 4])> {
    listed_lines(path)
        .iter()
        .map(|line| {
            let (index, rect) = line
                .split_once('=')
                .unwrap_or_else(|| panic!("{}: {line:?} is not `<box> = x y w h`", path.display()));
            let index = index
                .trim()
                .parse::<usize>()
                .unwrap_or_else(|_| panic!("{}: {line:?}: no box index", path.display()));
            let rect: Vec<f32> = rect.split_whitespace().map(number).collect();
            let [x, y, w, h] = rect.as_slice() else {
                panic!("{}: {line:?} is not four numbers", path.display());
            };
            (index, [*x, *y, *w, *h])
        })
        .collect()
}

/// What is wrong with a `.typed` file against Chrome's boxes: a box out of
/// range, listed twice, or equal to Chrome's (a box listed must differ).
fn typed_faults(name: &str, typed: &[(usize, [f32; 4])], theirs: &[Placed]) -> String {
    let mut out = String::new();
    let mut seen = Vec::new();
    for (index, rect) in typed {
        if seen.contains(index) {
            writeln!(out, "{name}.typed: box {index} is listed twice").expect("a String takes text");
        }
        seen.push(*index);
        match theirs.get(*index) {
            None => writeln!(out, "{name}.typed: box {index}, Chrome has {} boxes", theirs.len()),
            Some(b) if rect.iter().zip(&b.rect).all(|(x, y)| (x - y).abs() <= TOLERANCE) => {
                writeln!(
                    out,
                    "{name}.typed: box {index} equals Chrome's {:?}: take it off",
                    b.rect
                )
            }
            Some(_) => Ok(()),
        }
        .expect("a String takes text");
    }
    out
}

/// Every fixture of `chrome_one_pass/` (ADR-0027, L1 and L3): the CSS tree
/// equals Chrome's boxes within [`TOLERANCE`] except the boxes of
/// `<fixture>.bugs`, which must still differ; every `<fixture>.typed` is
/// read, and each box it lists exists and differs from Chrome's.
#[test]
fn one_pass_fixtures_match_chrome() {
    let dir = one_pass_dir();
    let mut ts = TextSystem::new();
    let names = fixtures_in(&dir);
    assert!(names.len() >= 23, "the fixtures are there: {}", names.len());
    let mut failures = String::new();
    let (mut matched, mut bugs, mut typed_files, mut typed_boxes) = (0, 0, 0, 0);
    for name in &names {
        let listed = known_bugs(&dir, name);
        match compare_in(&dir, name, &mut ts) {
            Ok(()) if listed.is_empty() => {
                matched += 1;
                Ok(())
            }
            Ok(()) => writeln!(failures, "{name} now matches Chrome: delete {name}.bugs"),
            Err((differ, _)) if !listed.is_empty() && differ == listed => {
                bugs += 1;
                eprintln!("{name}: known bugs in boxes {listed:?}");
                Ok(())
            }
            Err((differ, diff)) => writeln!(
                failures,
                "{name} differs from Chrome in boxes {differ:?} ({name}.bugs lists {listed:?}):\n{diff}"
            ),
        }
        .expect("a String takes text");
        let typed_path = dir.join(format!("{name}.typed"));
        if typed_path.exists() {
            let typed = typed_exceptions(&typed_path);
            assert!(!typed.is_empty(), "{name}.typed lists no box");
            typed_files += 1;
            typed_boxes += typed.len();
            failures.push_str(&typed_faults(
                name,
                &typed,
                &chrome(&dir.join(format!("{name}.chrome"))),
            ));
        }
    }
    for entry in std::fs::read_dir(&dir).expect("the fixtures") {
        let path = entry.expect("an entry").path();
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
        assert!(
            names.iter().any(|n| n == stem),
            "{} belongs to no fixture",
            path.display()
        );
    }
    eprintln!(
        "{} fixtures: {matched} match Chrome, {bugs} known bugs; {typed_files} .typed files, {typed_boxes} boxes",
        names.len()
    );
    assert!(failures.is_empty(), "{failures}");
}

/// The `.typed` check catches a wrong file: a box equal to Chrome's, a box
/// out of range, a box listed twice.
#[test]
fn typed_check_catches_wrong_files() {
    let theirs = chrome(&one_pass_dir().join("tab_list_at_most.chrome"));
    let real = typed_exceptions(&one_pass_dir().join("tab_list_at_most.typed"));
    assert_eq!(typed_faults("tab_list_at_most", &real, &theirs), "");
    let equal = vec![(7, theirs[7].rect)];
    assert!(typed_faults("t", &equal, &theirs).contains("equals Chrome's"));
    let out_of_range = vec![(theirs.len(), [0.0; 4])];
    assert!(typed_faults("t", &out_of_range, &theirs).contains("Chrome has"));
    let twice = vec![real[0], real[0]];
    assert!(typed_faults("t", &twice, &theirs).contains("listed twice"));
}

// ── The typed tree (ADR-0027, "L3") ──────────────────────────────────────────

type EngineNode = engine::Node<BoxStyle, Leaf>;

/// A fixture element read once: its gui style, and what it holds.
struct Read {
    style: Style,
    text: Option<String>,
    children: Vec<Read>,
}

fn read(e: roxmltree::Node<'_, '_>) -> Read {
    let style = e.attribute("style");
    match e.tag_name().name() {
        "div" => Read {
            style: styled(div(), style).style_mut().clone(),
            text: None,
            children: e.children().filter(roxmltree::Node::is_element).map(read).collect(),
        },
        "p" => {
            let content = e.text().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ");
            Read {
                style: styled(text(content.clone()), style).style_mut().clone(),
                text: Some(content),
                children: Vec::new(),
            }
        }
        other => panic!("the typed reader has no <{other}>"),
    }
}

/// The engine's tree of `r`, every container CSS, styled as the frame
/// pipeline styles it (`layout/patch.rs`: the content each node provides
/// in its direction, its box style, an inline box in block flow at the
/// start).
fn engine_tree(r: &Read, enclosing: &ResolvedText, parent_block: bool) -> EngineNode {
    let resolved = r
        .style
        .content_in(enclosing)
        .direction(r.style.direction.unwrap_or(enclosing.direction));
    let mut b = r.style.box_style(resolved.direction);
    if r.style.inline && parent_block && r.style.justify_self.is_none() {
        b.justify_self = Some(taffy::AlignItems::START);
    }
    let leaf = r.text.as_ref().map(|t| {
        Leaf::Text {
            width_rounds_up: false,
            content: std::sync::Arc::from(t.as_str()),
            text: resolved.clone(),
            runs: std::sync::Arc::from(Vec::<gui::text::Run>::new()),
            objects: Vec::new(),
        }
        .measuring()
    });
    let mut n = EngineNode::new(b, leaf);
    let block = r.style.display == Display::Block;
    n.children = r.children.iter().map(|c| engine_tree(c, &resolved, block)).collect();
    n
}

fn px_of(l: Length) -> Option<f32> {
    if let Length::Px(v) = l { Some(v) } else { None }
}

fn percent(l: Length) -> bool {
    matches!(l, Length::Fraction(_) | Length::Calc { .. })
}

/// Whether item `s` of a flex line needs CSS on its own account (ADR-0027,
/// "What keeps CSS" and the mapping of "L3"): a grower with an automatic
/// minimum, a basis that is neither zero nor `auto`, a percentage on either
/// axis, a ratio, an `auto` margin, a baseline, or an out-of-flow box. One
/// such item keeps its whole container `flex()`, and everything under it
/// CSS: the unit that falls back is the container, and no line holds slots
/// and CSS items together.
fn needs_css(s: &Style, row: bool) -> bool {
    let sizes = [s.width, s.height, s.min_width, s.min_height, s.max_width, s.max_height];
    let margins = [s.margin.top, s.margin.right, s.margin.bottom, s.margin.left];
    let zero_basis = matches!(s.flex_basis, Length::Px(v) | Length::Fraction(v) if v == 0.0);
    let (min_main, overflow_main) = if row {
        (s.min_width, s.overflow_x)
    } else {
        (s.min_height, s.overflow_y)
    };
    let automatic_minimum = min_main == Length::Auto && overflow_main == Overflow::Visible;
    sizes.into_iter().any(percent)
        || margins.into_iter().any(|m| m == Length::Auto || percent(m))
        || s.aspect_ratio.is_some()
        || s.position == Position::Absolute
        || s.align_self == Some(Align::Baseline)
        || !(zero_basis || s.flex_basis == Length::Auto)
        || (s.flex_grow > 0.0 && (!zero_basis || automatic_minimum))
}

/// The slot item `s` takes in a typed line (ADR-0027, the mapping of "L3").
fn slot_of(s: &Style, row: bool, build: Build) -> engine::Item {
    let (main, min, max, overflow) = if row {
        (s.width, s.min_width, s.max_width, s.overflow_x)
    } else {
        (s.height, s.min_height, s.max_height, s.overflow_y)
    };
    let slot = if s.flex_grow > 0.0 && build == Build::FillsAsFits {
        engine::Slot::Fit(1.0)
    } else if s.flex_grow > 0.0 {
        engine::Slot::Fill(s.flex_grow)
    } else if s.flex_shrink == 0.0 {
        px_of(main).map_or(engine::Slot::Hug, |v| engine::Slot::Fixed(engine::Px::new(v)))
    } else if row || min == Length::Px(0.0) || overflow != Overflow::Visible {
        engine::Slot::Fit(s.flex_shrink)
    } else {
        engine::Slot::Hug
    };
    engine::Item {
        slot,
        min: px_of(min).filter(|&v| v > 0.0).map(engine::Px::new),
        max: px_of(max).map(engine::Px::new),
        align: s.align_self.map(|a| match a {
            Align::Start => engine::Align::Start,
            Align::Center => engine::Align::Center,
            Align::End => engine::Align::End,
            _ => engine::Align::Stretch,
        }),
    }
}

/// Make `n` (read as `r`) typed where the mapping of ADR-0027's "L3" says;
/// `may` is false under a container that stays CSS as a whole. Returns
/// how many containers it made typed.
fn make_typed(r: &Read, n: &mut EngineNode, may: bool, build: Build) -> usize {
    let s = &r.style;
    let row = matches!(s.flex_direction, FlexDirection::Row | FlexDirection::RowReverse);
    let line = s.display == Display::Flex
        && !s.flex_wrap
        && s.aspect_ratio.is_none()
        && s.align_items != Some(Align::Baseline);
    let typed = may && line && !r.children.iter().any(|c| needs_css(&c.style, row));
    if typed {
        let t = if row {
            engine::Typed::row()
        } else {
            engine::Typed::column()
        };
        n.typed = Some(
            if matches!(
                s.flex_direction,
                FlexDirection::RowReverse | FlexDirection::ColumnReverse
            ) {
                t.reverse()
            } else {
                t
            },
        );
        for (c, cn) in r.children.iter().zip(&mut n.children) {
            cn.item = slot_of(&c.style, row, build);
        }
    }
    // Under a flex() or a grid, everything is CSS; under a block or a
    // typed line, each child is read again.
    let below = may && (typed || s.display == Display::Block);
    let mut made = usize::from(typed);
    for (c, cn) in r.children.iter().zip(&mut n.children) {
        made += make_typed(c, cn, below, build);
    }
    made
}

/// How the reader builds a fixture's engine tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Build {
    /// Every container CSS.
    Css,
    /// Typed by ADR-0027's mapping.
    Typed,
    /// A deliberately wrong mapping, for the check's referee proof: a fill
    /// read as a fit.
    FillsAsFits,
}

/// The fixture `name` as the engine's tree, under a block root the size of
/// the window (as the frame pipeline's root), built by `build`, laid out;
/// with the number of typed containers in it.
fn engine_laid_out(dir: &Path, name: &str, build: Build, ts: &mut TextSystem) -> (EngineNode, usize) {
    let source = std::fs::read_to_string(dir.join(format!("{name}.html"))).expect("a fixture");
    let doc = roxmltree::Document::parse(&source).unwrap_or_else(|e| panic!("{name}.html: {e}"));
    let fixture = read(doc.root_element());
    let window = ResolvedText::root(gui::Color::BLACK);
    let mut root_style = div().style_mut().clone().box_style(window.direction);
    root_style.size = taffy::Size {
        width: Len::Px(WIDTH),
        height: Len::Px(HEIGHT),
    };
    let mut root = EngineNode::new(root_style, None);
    let mut child = engine_tree(&fixture, &window, true);
    let made = if build == Build::Css {
        0
    } else {
        make_typed(&fixture, &mut child, true, build)
    };
    root.children.push(child);
    root.recount();
    root.compute_root(
        taffy::Size {
            width: taffy::AvailableSpace::Definite(WIDTH),
            height: taffy::AvailableSpace::Definite(HEIGHT),
        },
        ts,
        engine::Schedule {
            parallel: false,
            reverse: false,
        },
    );
    (root, made)
}

type CaseNode = engine::Node<taffy::Style<String>, Leaf>;

/// Use the engine's Taffy input here so both sizing boxes, including
/// content-box padding and borders, are represented without conversion.
fn ratio_tree(e: roxmltree::Node<'_, '_>) -> CaseNode {
    use taffy::CoreStyle;
    let css = e.attribute("style").unwrap_or("");
    let mut properties = Style::default();
    properties.display = Display::Block;
    let mut sizing = taffy::BoxSizing::BorderBox;
    for declaration in css.split(';').filter(|s| !s.is_empty()) {
        let (key, value) = declaration.split_once(':').expect("property");
        match (key, value) {
            ("box-sizing", "content-box") => sizing = taffy::BoxSizing::ContentBox,
            ("box-sizing", "border-box") => {}
            _ => declare(&mut properties, key, value),
        }
    }
    let b = properties.box_style(gui::style::Direction::Ltr);
    let leaf = match e.tag_name().name() {
        "img" => {
            let (w, h) = e
                .attribute("data-natural")
                .expect("natural size")
                .split_once('x')
                .expect("dimensions");
            Some(Leaf::Image(gui::layout::ImageMeasure {
                natural: (number(w), number(h)),
                sized: (!b.size().width.is_auto(), !b.size().height.is_auto()),
            }))
        }
        "p" => {
            engine_tree(
                &Read {
                    style: properties.clone(),
                    text: Some(e.text().expect("text").to_owned()),
                    children: vec![],
                },
                &ResolvedText::root(gui::Color::BLACK),
                false,
            )
            .leaf
        }
        _ => None,
    };
    let mut s = taffy::Style::<String> {
        display: b.display,
        position: b.position,
        inset: b.inset(),
        size: b.size(),
        min_size: b.min_size(),
        max_size: b.max_size(),
        aspect_ratio: properties.aspect_ratio,
        box_sizing: sizing,
        padding: b.padding(),
        border: b.border(),
        flex_direction: b.flex_direction,
        flex_wrap: b.flex_wrap,
        align_items: b.align_items,
        align_self: b.align_self,
        justify_items: b.justify_items,
        justify_self: b.justify_self,
        overflow: b.overflow,
        // As in BoxStyle, the leaf itself supplies Measure::replaced().
        ..Default::default()
    };
    if css.contains("grid-template-columns:400px") {
        s.grid_template_columns.push(taffy::prelude::length(400.0));
    }
    if css.contains("grid-template-rows:100px") {
        s.grid_template_rows.push(taffy::prelude::length(100.0));
    }
    let mut n = CaseNode::new(s, leaf);
    n.children = e
        .children()
        .filter(roxmltree::Node::is_element)
        .map(ratio_tree)
        .collect();
    n
}

#[test]
fn class58_covering_array() {
    for (args, expected) in [
        (&[][..], &include_bytes!("chrome_layout/engine/ratio_cases.html")[..]),
        (
            &["--general-grid"][..],
            &include_bytes!("chrome_layout/engine/grid_ratio.html")[..],
        ),
    ] {
        let generated = std::process::Command::new("python3")
            .arg(dir().join("engine/ratio_cases.py"))
            .args(args)
            .output()
            .expect("run the covering array generator");
        assert!(
            generated.status.success(),
            "{}",
            String::from_utf8_lossy(&generated.stderr)
        );
        assert!(generated.stdout == expected, "regenerate the ratio matrix {args:?}");
    }
}

#[test]
fn class58_ratio_cases() {
    check_ratio_cases(
        include_str!("chrome_layout/engine/ratio_cases.html"),
        "engine/ratio_cases.chrome",
    );
}

#[test]
#[ignore = "GRID-RATIO #1121: Taffy fixes both dimensions before the item answers (D434)"]
fn grid_ratio_1121_general_grid_item_sizing() {
    check_ratio_cases(
        include_str!("chrome_layout/engine/grid_ratio.html"),
        "engine/grid_ratio.chrome",
    );
}

fn check_ratio_cases(html: &str, golden: &str) {
    let doc = roxmltree::Document::parse(html).expect("ratio cases");
    let chrome = chrome(&dir().join(golden));
    let mut expected = chrome[1..].iter();
    let mut ts = TextSystem::new();
    let mut failures = Vec::new();
    for row in doc.root_element().children().filter(roxmltree::Node::is_element) {
        let name = row.attribute("id").expect("case name");
        let mut root = ratio_tree(row);
        root.recount();
        root.compute_root(
            taffy::Size {
                width: taffy::AvailableSpace::Definite(WIDTH),
                height: taffy::AvailableSpace::Definite(HEIGHT),
            },
            &mut ts,
            engine::Schedule::default(),
        );
        let faults = engine::check_passes(&root);
        assert!(faults.is_empty(), "{name}: {faults:?}");
        let mut parent = CaseNode::new(taffy::Style::default(), None);
        parent.children.push(root);
        let mut origin = None;
        for (i, actual) in engine_boxes(&parent).iter().enumerate() {
            let target = expected.next().expect("golden box");
            assert_eq!(actual.depth + 1, target.depth, "{name}");
            let mut rect = target.rect;
            rect[1] -= *origin.get_or_insert(rect[1]);
            if !close(actual.rect, rect) {
                failures.push(format!("{name} box {i} {:?} vs Chrome {rect:?}", actual.rect));
            }
        }
    }
    assert!(expected.next().is_none());
    assert!(
        failures.is_empty(),
        "{} mismatches\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn class58_ownership_rejects_method_references() {
    let script = include_str!("../../../tools/release-check.sh")
        .split("# D426.")
        .nth(1)
        .expect("ownership scan");
    let scan = script
        .split_once("import re\n")
        .expect("start")
        .1
        .split_once("\nPY\n")
        .expect("end")
        .0;
    for source in [
        "style.aspect_ratio()",
        "let read = <S as taffy::CoreStyle>::aspect_ratio; let ar = read(&s).unwrap(); 60. * ar.recip()",
        "style.and_then(CoreStyle::aspect_ratio)",
    ] {
        let py = format!(
            "import re, pathlib\npathlib.Path.rglob=lambda p,g:[p/'stack.rs']\npathlib.Path.read_text=lambda self: {source:?}\n{scan}"
        );
        let out = std::process::Command::new("python3")
            .args(["-c", &py])
            .output()
            .expect("scan");
        assert!(
            out.status.code() == Some(1) && String::from_utf8_lossy(&out.stdout).contains("stack.rs:1"),
            "{source}"
        );
    }
}

/// D426, class 58. Chrome stacks the independent cases on one page. Give
/// each one its own root question here so we also test the root adapter.
#[test]
fn class58_ratio_matrix() {
    let html = include_str!("chrome_layout/engine/ratio_matrix.html");
    let doc = roxmltree::Document::parse(html).expect("ratio cases");
    let golden = chrome(&dir().join("engine/ratio_matrix.chrome"));
    let mut expected = golden[1..].iter();
    let mut ts = TextSystem::new();
    let mut failures = Vec::new();
    let window = ResolvedText::root(gui::Color::BLACK);
    let mut cases = 0;
    for case in doc.root_element().children().filter(roxmltree::Node::is_element) {
        let name = case.attribute("id").expect("matrix row");
        let mut root = engine_tree(&read(case), &window, true);
        root.recount();
        root.compute_root(
            taffy::Size {
                width: taffy::AvailableSpace::Definite(WIDTH),
                height: taffy::AvailableSpace::Definite(HEIGHT),
            },
            &mut ts,
            engine::Schedule {
                parallel: false,
                reverse: false,
            },
        );
        let faults = engine::check_passes(&root);
        assert!(faults.is_empty(), "{name}: {faults:?}");
        let mut parent = EngineNode::new(div().style_mut().clone().box_style(window.direction), None);
        parent.children.push(root);
        let mut origin = None;
        for (i, actual) in engine_boxes(&parent).iter().enumerate() {
            let target = expected.next().expect("Chrome box");
            assert_eq!(actual.depth + 1, target.depth, "{name}");
            let mut rect = target.rect;
            rect[1] -= *origin.get_or_insert(rect[1]);
            if !close(actual.rect, rect) {
                failures.push(format!("{name} box {i} {:?} vs Chrome {rect:?}", actual.rect));
            }
        }
        cases += 1;
    }
    assert!(expected.next().is_none());
    assert_eq!(cases, 13 * 3 * 16 + 2 + 5 * 5 + 6 + 4);
    assert!(
        failures.is_empty(),
        "{} mismatches\n{}",
        failures.len(),
        failures.join("\n")
    );
}

/// The boxes below the root, absolute, in document order.
fn engine_boxes<S: engine::NodeStyle>(root: &engine::Node<S, Leaf>) -> Vec<Placed> {
    fn go<S: engine::NodeStyle>(n: &engine::Node<S, Leaf>, at: (f32, f32), depth: usize, out: &mut Vec<Placed>) {
        for c in &n.children {
            let l = c.layout();
            let (x, y) = (at.0 + l.location.x, at.1 + l.location.y);
            out.push(Placed {
                depth,
                tag: if c.leaf.is_some() { "p" } else { "div" }.to_owned(),
                rect: [x, y, l.size.width, l.size.height],
                scroll: None,
            });
            go(c, (x, y), depth + 1, out);
        }
    }
    let mut out = Vec::new();
    go(root, (0.0, 0.0), 0, &mut out);
    out
}

fn close(a: [f32; 4], b: [f32; 4]) -> bool {
    a.iter().zip(&b).all(|(x, y)| (x - y).abs() <= TOLERANCE)
}

/// Every fixture with a `.typed` file, built as the engine's tree straight
/// from the markup (ADR-0027, "L3"): all CSS, it equals Chrome except the
/// boxes of `.bugs` (the build is faithful); typed by the mapping, each box
/// listed in `.typed` equals its listed value and differs from Chrome, and
/// every other box, those of its CSS subtrees too, equals Chrome. Each typed
/// tree keeps the pass bound (`check_passes`).
#[test]
fn typed_fixtures_match_their_typed_files() {
    let (failures, typed) = typed_failures(Build::Typed);
    eprintln!("9 .typed fixtures, {typed} typed containers");
    assert!(failures.is_empty(), "{failures}");
}

/// The check's referee proof: a reader that reads fills as fits is caught.
#[test]
fn typed_fixture_check_catches_a_wrong_mapping() {
    let (failures, _) = typed_failures(Build::FillsAsFits);
    assert!(failures.contains("(typed) box"), "a wrong mapping passed");
}

/// What differs, fixture by fixture and box by box, with the typed tree
/// built by `build`; and how many containers were typed.
fn typed_failures(build: Build) -> (String, usize) {
    let dir = one_pass_dir();
    let mut ts = TextSystem::new();
    let mut failures = String::new();
    let (mut checked, mut containers) = (0, 0);
    for name in fixtures_in(&dir) {
        let typed_path = dir.join(format!("{name}.typed"));
        if !typed_path.exists() {
            continue;
        }
        checked += 1;
        let theirs = chrome(&dir.join(format!("{name}.chrome")));
        let bugs = known_bugs(&dir, &name);
        let css = engine_boxes(&engine_laid_out(&dir, &name, Build::Css, &mut ts).0);
        assert_eq!(
            css.len(),
            theirs.len(),
            "{name}: the engine's tree has another number of boxes"
        );
        for (i, (a, b)) in css.iter().zip(&theirs).enumerate() {
            assert!(a.depth == b.depth && a.tag == b.tag, "{name}: box {i} is not Chrome's");
            if !close(a.rect, b.rect) && !bugs.contains(&i) {
                writeln!(failures, "{name} (CSS) box {i}: {:?}, Chrome {:?}", a.rect, b.rect).expect("a String");
            }
        }
        let listed = typed_exceptions(&typed_path);
        let (tree, made) = engine_laid_out(&dir, &name, build, &mut ts);
        assert!(made > 0, "{name}: no container was typed");
        containers += made;
        let typed = engine_boxes(&tree);
        for (i, (a, b)) in typed.iter().zip(&theirs).enumerate() {
            match listed.iter().find(|(at, _)| *at == i) {
                Some((_, want)) if !close(a.rect, *want) => {
                    writeln!(failures, "{name} (typed) box {i}: {:?}, {name}.typed {want:?}", a.rect)
                }
                Some(_) if close(a.rect, b.rect) => {
                    writeln!(
                        failures,
                        "{name} (typed) box {i} equals Chrome's: take it off {name}.typed"
                    )
                }
                None if !close(a.rect, b.rect) => {
                    writeln!(failures, "{name} (typed) box {i}: {:?}, Chrome {:?}", a.rect, b.rect)
                }
                _ => Ok(()),
            }
            .expect("a String");
        }
        for fault in engine::check_passes(&tree) {
            writeln!(failures, "{name} (typed): {fault}").expect("a String");
        }
    }
    assert_eq!(checked, 9, "the nine .typed files");
    (failures, containers)
}

/// The layout dump (`gui::inspect::dump`) of fixtures with text, grids and
/// absolute boxes, as snapshots (`tests/snapshots/`): what gui lays out, in
/// whole pixels, whatever Chrome does.
#[test]
fn layout_dumps() {
    let mut ts = TextSystem::new();
    for name in [
        "absolute",
        "flex_baseline",
        "flex_text",
        "grid_span",
        "grid_text",
        "text_wrap",
    ] {
        insta::assert_snapshot!(name, gui::inspect::dump(&laid_out(name, &mut ts)));
    }
}
