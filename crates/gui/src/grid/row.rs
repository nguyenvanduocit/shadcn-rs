//! One row of a grid as a [`Picture`]: its cells shaped a style span at a
//! time, each cluster placed at its cell's column, and drawn as merged
//! background rectangles, glyphs, lines and the cursor.

use std::sync::{Arc, Mutex, PoisonError};

use super::{CursorShape, GridCell, GridModel, Underline, boxes};
use crate::chunk::{Drawing, Picture};
use crate::color::Color;
use crate::geometry::Bounds;
use crate::scene::{Gradient, Item};
use crate::style::{FontFamily, ResolvedText};
use crate::text_engine::TextSystem;
use crate::text_engine::cells::{CellGlyph, CellMetrics};

/// The font a grid's cells are set in, and the cell it gives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Font {
    pub(super) family: FontFamily,
    pub(super) size: f32,
    pub(super) cell: CellMetrics,
}

/// The cursor as one row draws it.
#[derive(Clone, Copy, Debug, PartialEq)]
struct RowCursor {
    col: u16,
    shape: CursorShape,
    color: Color,
}

/// One row of a grid as drawn: equal to the row drawn before while its
/// cells, cursor and selection are, so an unchanged row records nothing.
#[derive(Debug)]
pub(super) struct RowPicture {
    cells: Arc<[GridCell]>,
    font: Font,
    cursor: Option<RowCursor>,
    selected: Option<(u16, u16)>,
    selection: Color,
    /// Its glyphs by column, as [`Picture::shape`] last shaped them.
    glyphs: Mutex<Vec<(u16, CellGlyph)>>,
}

impl PartialEq for RowPicture {
    fn eq(&self, other: &Self) -> bool {
        (Arc::ptr_eq(&self.cells, &other.cells) || self.cells == other.cells)
            && self.font == other.font
            && self.cursor == other.cursor
            && self.selected == other.selected
            && self.selection == other.selection
    }
}

impl RowPicture {
    /// Row `y` of `m`, its cursor shown if `blink_on` or it does not blink.
    pub(super) fn of(m: &GridModel, y: u16, font: Font, selection: Color, blink_on: bool) -> Drawing {
        let c = m.cursor;
        let cursor = (c.visible && c.point.row == y && (blink_on || !c.blinking)).then_some(RowCursor {
            col: c.point.col,
            shape: c.shape,
            color: c.color,
        });
        Drawing::new(Self {
            cells: m.lines.get(usize::from(y)).map_or_else(|| Arc::from([]), Arc::clone),
            font,
            cursor,
            selected: m.selected_in(y),
            selection,
            glyphs: Mutex::default(),
        })
    }

    fn style(&self, bold: bool, italic: bool) -> ResolvedText {
        ResolvedText {
            family: self.font.family,
            size: self.font.size,
            line_height: self.font.cell.height,
            weight: if bold { 700 } else { 400 },
            italic,
            nowrap: true,
            ..ResolvedText::root(Color::BLACK)
        }
    }
}

/// Whether a cell's text is drawn with glyphs: not blank, and not a box or
/// block character, which [`boxes`] draws.
fn has_glyphs(c: &GridCell) -> bool {
    !c.text.is_blank() && !box_char(c)
}

/// Whether a cell is a box or block character alone.
fn box_char(c: &GridCell) -> bool {
    c.text.rest().is_empty() && boxes::drawn(c.text.first())
}

/// Whether the cell before `col` is wide, so `col` shows no text of its own.
fn covered(cells: &[GridCell], col: usize) -> bool {
    col.checked_sub(1).and_then(|p| cells.get(p)).is_some_and(|c| c.wide)
}

impl Picture for RowPicture {
    fn shape(&self, text: &mut TextSystem) {
        let mut placed = self.glyphs.lock().unwrap_or_else(PoisonError::into_inner);
        placed.clear();
        let cells: &[GridCell] = &self.cells;
        let mut line = String::new();
        // Where each cell's text starts in `line`, and its column.
        let mut starts: Vec<(usize, u16)> = Vec::new();
        let mut shaped: Vec<CellGlyph> = Vec::new();
        let mut col = 0;
        while let Some(first) = cells.get(col) {
            let (bold, italic) = (first.bold, first.italic);
            let end = cells
                .get(col..)
                .and_then(|rest| rest.iter().position(|c| (c.bold, c.italic) != (bold, italic)))
                .map_or(cells.len(), |n| col.saturating_add(n));
            line.clear();
            starts.clear();
            let mut inked = false;
            for i in col..end {
                let Some(c) = cells.get(i) else { break };
                if covered(cells, i) {
                    continue;
                }
                starts.push((line.len(), u16::try_from(i).unwrap_or(u16::MAX)));
                inked |= has_glyphs(c);
                let first = c.text.first();
                line.push(if first.is_control() { ' ' } else { first });
                line.extend(c.text.rest().chars().filter(|ch| !ch.is_control()));
            }
            if inked {
                shaped.clear();
                text.shape_cells(&line, &self.style(bold, italic), &mut shaped);
                for g in &shaped {
                    let at = starts.partition_point(|(byte, _)| *byte <= g.cluster).saturating_sub(1);
                    let Some(&(_, c)) = starts.get(at) else { continue };
                    if cells.get(usize::from(c)).is_some_and(has_glyphs) {
                        placed.push((c, *g));
                    }
                }
            }
            col = end;
        }
    }

    fn draw(&self, area: Bounds, scale: f32, _key: u64, out: &mut Vec<Item>) {
        let cells: &[GridCell] = &self.cells;
        let m = self.font.cell;
        let snap = |v: f32| (v * scale).round() / scale;
        let left = |col: usize| snap(crate::convert::usize_to_f32(col).mul_add(m.width, area.x));
        let (top, bottom) = (snap(area.y), snap(area.y + m.height));
        let rect = |from: usize, to: usize, y: f32, h: f32| Bounds {
            x: left(from),
            y,
            width: left(to) - left(from),
            height: h,
        };
        // Backgrounds, a rectangle for each run of one colour.
        runs(
            cells.len(),
            |i| cells.get(i).map(|c| c.colors().1),
            |from, to, bg| {
                if !bg.is_transparent() {
                    out.push(Item::Rect {
                        bounds: rect(from, to, top, bottom - top),
                        color: bg,
                    });
                }
            },
        );
        if let Some((from, to)) = self.selected {
            out.push(Item::Rect {
                bounds: rect(usize::from(from), usize::from(to), top, bottom - top),
                color: self.selection,
            });
        }
        let cursor_at = self.cursor.map(|c| usize::from(c.col));
        let cursor_wide = cursor_at.and_then(|c| cells.get(c)).is_some_and(|c| c.wide);
        let cursor_end = cursor_at.map(|c| c.saturating_add(if cursor_wide { 2 } else { 1 }));
        let block = self.cursor.filter(|c| c.shape == CursorShape::Block);
        if let (Some(c), Some(at), Some(end)) = (block, cursor_at, cursor_end) {
            out.push(Item::Rect {
                bounds: rect(at, end, top, bottom - top),
                color: c.color,
            });
        }
        // The text's colour, the cell's background under a block cursor.
        let ink = |i: usize, cell: &GridCell| {
            let (fg, bg) = cell.colors();
            match block {
                Some(_) if cursor_at == Some(i) => {
                    if bg.is_transparent() {
                        Color::BLACK
                    } else {
                        bg
                    }
                }
                _ => fg,
            }
        };
        // Box and block characters, filling their cells.
        for (i, cell) in cells.iter().enumerate() {
            if box_char(cell) && !covered(cells, i) {
                let b = rect(i, i.saturating_add(1), top, bottom - top);
                boxes::draw(cell.text.first(), b, m.width, scale, ink(i, cell), out);
            }
        }
        // Glyphs, each cluster at its column, centred in the columns it owns.
        let baseline = ((area.y + m.baseline) * scale + 0.5).floor();
        let glyphs = self.glyphs.lock().unwrap_or_else(PoisonError::into_inner);
        for (col, g) in glyphs.iter() {
            let i = usize::from(*col);
            let Some(cell) = cells.get(i) else { continue };
            let owned = if cell.wide { 2.0 } else { 1.0 } * m.width;
            let pen = crate::convert::usize_to_f32(i).mul_add(m.width, area.x) + (owned - g.cluster_advance) / 2.0;
            out.push(g.item(pen, baseline, scale, ink(i, cell)));
        }
        // Lines, a run for each colour and kind.
        let base = (baseline / scale).max(top);
        let thick = snap(m.underline.1).max(1.0 / scale);
        let under = snap(base + m.underline.0);
        runs(
            cells.len(),
            |i| cells.get(i).map(|c| (c.underline, c.colors().0)),
            |from, to, (kind, color)| underline(out, kind, rect(from, to, under, thick), thick, color),
        );
        let strike = snap(base + m.strike);
        runs(
            cells.len(),
            |i| cells.get(i).map(|c| (c.strike, c.colors().0)),
            |from, to, (on, color)| {
                if on {
                    out.push(Item::Rect {
                        bounds: rect(from, to, strike, thick),
                        color,
                    });
                }
            },
        );
        // The cursor's other shapes, over the text.
        let one = 1.0_f32.max(snap(m.width / 8.0));
        if let (Some(c), Some(at), Some(end)) = (self.cursor, cursor_at, cursor_end) {
            let b = rect(at, end, top, bottom - top);
            let mut bar = |b: Bounds| {
                out.push(Item::Rect {
                    bounds: b,
                    color: c.color,
                })
            };
            match c.shape {
                CursorShape::Block => {}
                CursorShape::Bar => bar(Bounds { width: one, ..b }),
                CursorShape::Underline => bar(Bounds {
                    y: b.bottom() - one,
                    height: one,
                    ..b
                }),
                CursorShape::HollowBlock => {
                    let t = 1.0_f32.max(1.0 / scale);
                    bar(Bounds { height: t, ..b });
                    bar(Bounds {
                        y: b.bottom() - t,
                        height: t,
                        ..b
                    });
                    bar(Bounds { width: t, ..b });
                    bar(Bounds {
                        x: b.right() - t,
                        width: t,
                        ..b
                    });
                }
            }
        }
    }
}

/// Call `f(from, to, value)` for each run of equal values `value_of` gives
/// the cells `0..n`.
fn runs<T: PartialEq + Copy>(n: usize, value_of: impl Fn(usize) -> Option<T>, mut f: impl FnMut(usize, usize, T)) {
    let mut start = 0;
    let mut current = value_of(0);
    for i in 1..=n {
        let next = if i < n { value_of(i) } else { None };
        if next != current || i == n {
            if let Some(v) = current {
                f(start, i, v);
            }
            start = i;
            current = next;
        }
    }
}

/// An underline of `kind` along `b` (its top and thickness `thick`).
fn underline(out: &mut Vec<Item>, kind: Underline, b: Bounds, thick: f32, color: Color) {
    let mut seg = |x: f32, w: f32, y: f32| {
        let w = w.min(b.right() - x);
        if w > 0.0 {
            out.push(Item::Rect {
                bounds: Bounds {
                    x,
                    y,
                    width: w,
                    height: thick,
                },
                color,
            });
        }
    };
    match kind {
        Underline::None => {}
        Underline::Single => seg(b.x, b.width, b.y),
        Underline::Double => {
            seg(b.x, b.width, b.y);
            seg(b.x, b.width, thick.mul_add(2.0, b.y));
        }
        Underline::Dotted | Underline::Dashed => {
            let (on, off) = if kind == Underline::Dotted {
                (thick, thick)
            } else {
                (thick * 3.0, thick * 2.0)
            };
            let mut x = b.x;
            while x < b.right() {
                seg(x, on, b.y);
                x += on + off;
            }
        }
        Underline::Curly => {
            let amp = thick.max(1.0);
            let half = (amp * 2.0).max(2.0);
            let mut path = crate::figure::PathBuilder::default().move_to(0.0, 0.0);
            let mut x = 0.0;
            let mut up = true;
            while x < b.width {
                let to = (x + half).min(b.width);
                path = path.quad_to((x + to) / 2.0, if up { -amp } else { amp }, to, 0.0);
                x = to;
                up = !up;
            }
            out.push(Item::Path {
                origin: (b.x, b.y + amp),
                path: path.build(),
                style: crate::figure::PathStyle::stroke(Gradient::Solid(color), crate::figure::Stroke::new(thick)),
            });
        }
    }
}
