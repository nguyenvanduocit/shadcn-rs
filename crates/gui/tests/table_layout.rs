//! The table container (TABLE-LAYOUT, D352) against Chrome and against its
//! own invariants.
//!
//! - **Chrome.** Each fixture in `table_layout/` is a `<table>` of row
//!   groups, rows and cells, built here through `gui::layout::table`
//!   (`<table>` [`table`], `<thead>`/`<tbody>`/`<tfoot>` [`table_rows`],
//!   `<tr>` [`table_row`], `<td>` a `div`, `colspan` its
//!   `grid_column_span`) and laid out in an 800×600 window; every box must
//!   equal the border box Chrome gave the same markup, which
//!   `node crates/shadcn/verdict/layout.mjs --dir table_layout` wrote next to
//!   it (`<name>.chrome`), as `chrome_layout.rs` does for boxes. The page
//!   resets what a browser gives a table of its own (`border-spacing: 0` and
//!   `vertical-align: top` on each fixture; padding 0 by the page's reset).
//!   A box may differ on purpose ([`BETTER`]: the boxes, and why), as in
//!   `chrome_layout.rs`; a listed fixture must still differ in exactly
//!   those boxes.
//! - **The cove referee** (#1174), which reads the laid-out boxes and
//!   nothing of the distribution: in every row, each cell's text fits its
//!   cell (no cell paints into its neighbour), the columns of the header and
//!   the body line up, and a table wider than its scroll container makes the
//!   container scroll. A broken variant, the per-row grids the table had
//!   before (`Fr(1)` tracks per row, chatcn's old `body()`), must fail it.

#![expect(
    clippy::arithmetic_side_effects,
    clippy::expect_used,
    clippy::indexing_slicing,
    clippy::panic,
    reason = "a test harness: fixture numbers are small, and a fixture that does not parse is a failed test"
)]

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use gui::layout::table::{table, table_row, table_rows};
use gui::layout::{FrameNode, UiState, layout};
use gui::style::{Display, Edges, Length, Overflow, Style, Track};
use gui::text::TextSystem;
use gui::{Element, IntoElement, Motion, Styled, div, text};

const WIDTH: f32 = 800.0;
const HEIGHT: f32 = 600.0;
/// One LayoutUnit and a little, as `chrome_layout.rs`.
const TOLERANCE: f32 = 1.0 / 64.0 + 0.001;
const SCROLL_TOLERANCE: f32 = 1.0;

/// Text advances: gui's are the font's own, Chrome's are CoreText's
/// (`chrome_layout.rs` BETTER, `text_single_line`).
const ADVANCES: &str = "gui's advances are Inter's own (hmtx and HVAR at opsz 16, wght 400): `Name` is 2821/64 px, \
     44.078 px; Chrome on macOS shapes with the advances Skia reads through CoreText and gives it 44.094 px \
     (chrome_layout.rs BETTER, text_single_line), so a column as wide as its text is 1/64 px narrower in gui";
/// Column widths: gui shares width out in `f32`, Blink in LayoutUnits.
const DISTRIBUTION: &str = "gui shares the table's width out to the columns in f32 (table/columns.rs, \"Lengths are \
     logical px in f32\"); Blink shares it in LayoutUnits with MulDiv and gives the remainder to the last column, \
     so each of Chrome's columns is up to 1/64 px off the exact share and the offsets add up along the row; the \
     columns' text widths differ as well, for the reason given in ADVANCES";

/// Boxes where gui differs from Chrome on purpose: the fixture, the boxes
/// (indexes in document order, as a failure prints them), and why gui's
/// are right. The rest of the fixture must match, and a listed fixture that
/// matches Chrome again fails the test until it is taken off.
const BETTER: &[(&str, &[usize], &str)] = &[
    ("auto_width", &[2, 3, 4, 9], ADVANCES),
    (
        "caption",
        &[4, 5, 6, 7, 13, 14, 15, 16, 22, 23, 24, 25, 31, 32, 33, 34],
        DISTRIBUTION,
    ),
    ("colspan", &[6, 7, 8, 9, 10, 11, 13, 14, 15, 16], DISTRIBUTION),
    ("narrow_wraps", &[7, 8, 14, 15], DISTRIBUTION),
    (
        "shared_columns",
        &[
            7, 8, 9, 10, 17, 18, 19, 20, 26, 27, 28, 29, 35, 36, 37, 38, 41, 42, 43, 44,
        ],
        DISTRIBUTION,
    ),
];

// ── Building a fixture ───────────────────────────────────────────────────────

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

fn length(v: &str) -> Length {
    let v = v.trim();
    if v == "auto" {
        Length::Auto
    } else if let Some(p) = v.strip_suffix('%') {
        Length::Fraction(number(p) / 100.0)
    } else {
        Length::Px(pixels(v))
    }
}

fn edges(v: &str) -> Edges<f32> {
    let parts: Vec<f32> = v.split_whitespace().map(pixels).collect();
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

fn declare(s: &mut Style, property: &str, v: &str) {
    match property {
        "width" => s.width = length(v),
        "height" => s.height = length(v),
        "min-width" => s.min_width = length(v),
        "max-width" => s.max_width = length(v),
        "padding" => s.padding = edges(v),
        "margin" => {
            let e = edges(v);
            s.margin = Edges {
                top: Length::Px(e.top),
                right: Length::Px(e.right),
                bottom: Length::Px(e.bottom),
                left: Length::Px(e.left),
            };
        }
        "overflow" => {
            let o = match v.trim() {
                "visible" => Overflow::Visible,
                "hidden" => Overflow::Hidden,
                "scroll" | "auto" => Overflow::Scroll,
                other => panic!("no overflow {other:?}"),
            };
            s.overflow_x = o;
            s.overflow_y = o;
        }
        "white-space" => s.content.text.nowrap = Some(v.trim() == "nowrap"),
        // The page's table resets: the table container has no spacing at
        // its edges and its cells place their content at the top.
        "border-spacing" => assert_eq!(pixels(v), 0.0, "a fixture's border-spacing is 0"),
        "vertical-align" => assert_eq!(v.trim(), "top", "a fixture's cells align to the top"),
        "caption-side" => assert_eq!(v.trim(), "bottom", "a caption stands where it is written, last"),
        other => panic!("no property {other:?} in a table fixture"),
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

fn children(e: roxmltree::Node<'_, '_>) -> Vec<Element> {
    e.children()
        .filter(|c| {
            assert!(
                c.is_element() || c.text().is_none_or(|t| t.trim().is_empty()),
                "text goes in a <p>"
            );
            c.is_element()
        })
        .map(build)
        .collect()
}

/// A fixture element as gui's table container builds it.
fn build(e: roxmltree::Node<'_, '_>) -> Element {
    let style = e.attribute("style");
    match e.tag_name().name() {
        "div" | "caption" => styled(div(), style).children(children(e)).into_element(),
        "table" => styled(table(), style).children(children(e)).into_element(),
        "thead" | "tbody" | "tfoot" => styled(table_rows(), style).children(children(e)).into_element(),
        "tr" => styled(table_row(), style).children(children(e)).into_element(),
        "td" => {
            let mut cell = styled(div(), style).children(children(e));
            if let Some(span) = e.attribute("colspan") {
                cell = cell.grid_column_span(span.parse::<u16>().expect("a colspan"));
            }
            cell.into_element()
        }
        "p" => {
            let content = e.text().unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ");
            styled(text(content), style).into_element()
        }
        other => panic!("no element <{other}>"),
    }
}

// ── Boxes ────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug)]
struct Placed {
    depth: usize,
    tag: String,
    rect: [f32; 4],
    scroll: Option<[f32; 2]>,
}

fn dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/table_layout")
}

fn fixtures() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir())
        .expect("the fixtures")
        .filter_map(|e| {
            let name = e.ok()?.file_name().into_string().ok()?;
            name.strip_suffix(".html").map(str::to_owned)
        })
        .collect();
    names.sort();
    names
}

/// Chrome's boxes; every table element is a box as a `div` is.
fn chrome(path: &Path) -> Vec<Placed> {
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| {
        panic!(
            "{}: {e}; run crates/shadcn/verdict/layout.mjs --dir table_layout",
            path.display()
        )
    });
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
                tag: if *tag == "p" { "p" } else { "div" }.to_owned(),
                rect: [number(x), number(y), number(w), number(h)],
                scroll,
            }
        })
        .collect()
}

fn laid_out(root: Element, ts: &mut TextSystem) -> Vec<Placed> {
    let root = div().child(root).into_element();
    let frame = layout(&root, WIDTH, HEIGHT, &UiState::default(), &mut Motion::default(), ts);
    let nodes: Vec<FrameNode> = frame.walk().cloned().collect();
    let mut index = gui::hash::Map::default();
    for (i, n) in nodes.iter().enumerate() {
        if let Some(address) = frame.index_of(n.id) {
            index.insert(address, i);
        }
    }
    let mut depth = vec![0_usize; nodes.len()];
    let mut out = Vec::new();
    for (i, n) in nodes.iter().enumerate() {
        let Some(parent) = n.parent.and_then(|p| index.get(&p).copied()) else {
            continue;
        };
        depth[i] = depth[parent] + 1;
        let b = n.bounds(gui::inspect::OUTSIDE);
        out.push(Placed {
            depth: depth[i] - 1,
            tag: match n.content {
                gui::layout::Content::Text { .. } => "p",
                _ => "div",
            }
            .to_owned(),
            rect: [b.x, b.y, b.width, b.height],
            scroll: n.scroll(gui::inspect::OUTSIDE).map(|s| [s.max.0, s.max.1]),
        });
    }
    out
}

fn fixture(name: &str, ts: &mut TextSystem) -> Vec<Placed> {
    let source = std::fs::read_to_string(dir().join(format!("{name}.html"))).expect("a fixture");
    let doc = roxmltree::Document::parse(&source).unwrap_or_else(|e| panic!("{name}.html: {e}"));
    laid_out(build(doc.root_element()), ts)
}

/// The boxes of fixture `name` that differ from Chrome (indexes in document
/// order) and the differences printed, or `Ok` when every box matches.
fn compare(name: &str, ts: &mut TextSystem) -> Result<(), (Vec<usize>, String)> {
    let ours = fixture(name, ts);
    let theirs = chrome(&dir().join(format!("{name}.chrome")));
    if ours.len() != theirs.len() {
        return Err((
            Vec::new(),
            format!("{name}: {} boxes, Chrome has {}\n", ours.len(), theirs.len()),
        ));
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
                "{name}: box {i} ({}{}): gui {:?}, Chrome {:?}",
                "  ".repeat(a.depth),
                a.tag,
                a.rect,
                b.rect
            )
            .expect("a String takes text");
        }
        if let Some(c) = b.scroll
            && a.scroll
                .is_none_or(|g| g.iter().zip(&c).any(|(x, y)| (x - y).abs() > SCROLL_TOLERANCE))
        {
            if differ.last() != Some(&i) {
                differ.push(i);
            }
            writeln!(out, "{name}: box {i}: gui scrolls {:?}, Chrome {c:?}", a.scroll).expect("a String takes text");
        }
    }
    if out.is_empty() { Ok(()) } else { Err((differ, out)) }
}

#[test]
fn table_layout_matches_chrome() {
    let mut ts = TextSystem::new();
    let names = fixtures();
    assert!(names.len() >= 6, "the fixtures are there: {names:?}");
    for listed in BETTER.iter().map(|b| b.0) {
        assert!(names.iter().any(|n| n == listed), "no fixture {listed}");
    }
    let mut failures = String::new();
    for name in &names {
        let on_purpose = BETTER.iter().find(|b| b.0 == name);
        match (compare(name, &mut ts), on_purpose) {
            (Ok(()), None) => {}
            (Ok(()), Some(_)) => {
                writeln!(failures, "{name} now matches Chrome: take it off BETTER").expect("a String takes text");
            }
            (Err((differ, _)), Some((_, boxes, why))) if differ == *boxes => {
                eprintln!("{name}: boxes {boxes:?} differ on purpose: {why}");
            }
            (Err((_, diff)), listed) => {
                let listed = listed.map_or(String::new(), |b| format!(" (listed in BETTER: boxes {:?})", b.1));
                writeln!(failures, "{name} differs from Chrome{listed}:\n{diff}").expect("a String takes text");
            }
        }
    }
    assert!(failures.is_empty(), "{failures}");
}

// ── The cove referee (#1174) ─────────────────────────────────────────────────

/// The identifier of the cove report.
const LONG: &str = "send_to_a_slow_starting_session_is_not_reported_unreachable";

/// The cove table's cells, row by row.
const COVE: [[&str; 3]; 3] = [
    ["Test", "Before", "After"],
    [LONG, "failed", "passed"],
    ["short_name", "passed", "passed"],
];
/// Each cove cell's padding, left plus right.
const COVE_PADDING_X: f32 = 24.0;

/// `s`'s min-content width, laid out alone: the paragraph of a flex item in
/// a container of no width shrinks to its longest unbreakable run. Nothing
/// of the table is involved.
fn min_content(s: &str, ts: &mut TextSystem) -> f32 {
    let alone = div()
        .width(0.0)
        .display(Display::Flex)
        .child(text(s.to_owned()))
        .into_element();
    let boxes = laid_out(alone, ts);
    boxes.iter().find(|b| b.tag == "p").expect("the paragraph").rect[2]
}

/// What the referee finds wrong in the boxes of a scroll container (depth 0)
/// holding the cove table: rows are the boxes at `row_depth`, their cells
/// the boxes one deeper. It reads boxes, and each text's min-content width
/// measured alone.
fn violations(boxes: &[Placed], row_depth: usize, ts: &mut TextSystem) -> Vec<String> {
    let mut out = Vec::new();
    let mut rows: Vec<Vec<[f32; 4]>> = Vec::new();
    let mut i = 0;
    while i < boxes.len() {
        if boxes[i].depth == row_depth {
            let mut cells = Vec::new();
            let mut j = i + 1;
            while j < boxes.len() && boxes[j].depth > row_depth {
                if boxes[j].depth == row_depth + 1 {
                    cells.push(boxes[j].rect);
                }
                j += 1;
            }
            rows.push(cells);
            i = j;
        } else {
            i += 1;
        }
    }
    if rows.len() != COVE.len() {
        out.push(format!("{} rows found, the cove table has {}", rows.len(), COVE.len()));
    }
    for (r, (cells, texts)) in rows.iter().zip(COVE).enumerate() {
        for (c, (cell, s)) in cells.iter().zip(texts).enumerate() {
            // Its text fits its cell: no paint into the next column.
            let need = min_content(s, ts);
            if need > cell[2] - COVE_PADDING_X + TOLERANCE {
                out.push(format!(
                    "row {r} cell {c}: text needs {need}, its cell has {}",
                    cell[2] - COVE_PADDING_X
                ));
            }
            if let Some(next) = cells.get(c + 1)
                && cell[0] + cell[2] > next[0] + TOLERANCE
            {
                out.push(format!("row {r} cell {c} overlaps cell {}", c + 1));
            }
        }
        // Columns line up with the first row's (the header's).
        if let Some(first) = rows.first()
            && cells.len() == first.len()
        {
            for (c, (cell, head)) in cells.iter().zip(first).enumerate() {
                if (cell[0] - head[0]).abs() > TOLERANCE || (cell[2] - head[2]).abs() > TOLERANCE {
                    out.push(format!("row {r} column {c} at {:?}, the header's at {:?}", cell, head));
                }
            }
        }
    }
    match boxes.first().and_then(|b| b.scroll) {
        Some([x, _]) if x > 0.0 => {}
        other => out.push(format!("the scroll container does not scroll sideways: {other:?}")),
    }
    out
}

/// The cove table on the table container, as chatcn's `body()` builds it.
fn cove_on_table() -> Element {
    let cell = |s: &str| {
        div()
            .padding(Edges {
                top: 10.0,
                right: 12.0,
                bottom: 10.0,
                left: 12.0,
            })
            .min_width(96.0)
            .child(text(s.to_owned()))
    };
    let head = |s: &str| {
        div()
            .padding_x(12.0)
            .height(36.0)
            .nowrap(true)
            .child(text(s.to_owned()))
    };
    div()
        .width(400.0)
        .overflow_x(Overflow::Scroll)
        .overflow_y(Overflow::Scroll)
        .child(
            table()
                .width(gui::style::pct(100.0))
                .child(table_rows().child(table_row().children(COVE[0].map(head))))
                .child(
                    table_rows()
                        .child(table_row().children(COVE[1].map(cell)))
                        .child(table_row().children(COVE[2].map(cell))),
                ),
        )
        .into_element()
}

/// The broken variant: chatcn's old `body()`, a grid per row on three
/// `Fr(1)` tracks, at least 120 px each.
fn cove_on_row_grids() -> Element {
    let row = |cells: [&str; 3]| {
        let mut r = div().display(Display::Grid).grid_columns(vec![Track::Fr(1.0); 3]);
        for s in cells {
            r = r.child(div().padding_x(12.0).padding_y(10.0).child(text(s.to_owned())));
        }
        r
    };
    div()
        .width(400.0)
        .overflow_x(Overflow::Scroll)
        .overflow_y(Overflow::Scroll)
        .child(
            div()
                .min_width(360.0)
                .child(div().child(row(COVE[0])))
                .child(div().child(row(COVE[1])).child(row(COVE[2]))),
        )
        .into_element()
}

#[test]
fn cove_1174_long_cell_widens_its_column() {
    let mut ts = TextSystem::new();
    let boxes = laid_out(cove_on_table(), &mut ts);
    let found = violations(&boxes, 3, &mut ts);
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn cove_1174_referee_catches_per_row_grids() {
    let mut ts = TextSystem::new();
    let boxes = laid_out(cove_on_row_grids(), &mut ts);
    let found = violations(&boxes, 3, &mut ts);
    assert!(
        found.iter().any(|v| v.contains("text needs")),
        "the referee must catch the old per-row grids painting into the next column: {found:?}"
    );
}
