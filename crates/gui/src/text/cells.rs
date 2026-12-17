//! Text set in a grid of cells ([`crate::grid`], ADR-0057): a line of one
//! style shaped as one run, so fallback fonts, combining marks and
//! conjuncts see their neighbours, and each glyph reported with the byte
//! its cluster starts at, so the grid places every cluster at its cell's
//! column instead of where the text's own advance would put it (paseo's
//! "xterm owns the grid").

use parley::PositionedLayoutItem;

use super::fonts::GlyphKey;
use super::{Breaking, Paragraph, TextSystem};
use crate::color::Color;
use crate::convert::f32_to_i32;
use crate::hash::Map;
use crate::scene::Item;
use crate::style::{FontFamily, ResolvedText};

/// One glyph of a line set in cells, in logical pixels, at no scale yet.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CellGlyph {
    /// The byte of the line its cluster starts at.
    pub(crate) cluster: usize,
    /// Its cluster's advance.
    pub(crate) cluster_advance: f32,
    /// Its pen from its cluster's.
    pub(crate) x: f32,
    /// How far below the line's baseline it sits (a fallback font's
    /// baseline may differ).
    pub(crate) y: f32,
    /// Its font size (logical): the device pixels an em are this times the scale.
    size: f32,
    /// Its key, `ppem` and `bin` set where it is placed ([`Self::item`]).
    key: GlyphKey,
}

impl CellGlyph {
    /// It drawn with its cluster's pen at logical `pen` and the line's
    /// baseline at device row `baseline`, at `scale`, in `color`.
    pub(crate) fn item(&self, pen: f32, baseline: f32, scale: f32, color: Color) -> Item {
        let (px, bin) = super::quarter((pen + self.x) * scale);
        let mut key = self.key;
        key.ppem = (self.size * scale).to_bits();
        key.bin = bin;
        // Hinted below 2x except on macOS, as `TextSystem::draw` hints.
        if scale < 2.0 && !cfg!(target_os = "macos") {
            key.flags |= GlyphKey::HINTED;
        }
        Item::Glyph {
            key,
            x: f32_to_i32(px),
            y: f32_to_i32(self.y.mul_add(scale, baseline).round()),
            color,
        }
    }
}

/// The size of one cell of a monospace font, and where its lines go, in
/// logical pixels from the cell's top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CellMetrics {
    /// The advance of the font's `0`.
    pub(crate) width: f32,
    /// Ascent plus descent plus leading, rounded up to a whole pixel.
    pub(crate) height: f32,
    /// The baseline below the cell's top, a whole pixel.
    pub(crate) baseline: f32,
    /// An underline's top below the baseline, and its thickness.
    pub(crate) underline: (f32, f32),
    /// A line-through's top below the baseline (negative: above).
    pub(crate) strike: f32,
}

/// The cell metrics of `family` at `size`: measured once per process for
/// each, with a text system of their own (the advance and font metrics are
/// a function of the font files and the size alone).
pub(crate) fn cell_metrics(family: FontFamily, size: f32) -> CellMetrics {
    static CELLS: std::sync::OnceLock<std::sync::Mutex<Map<(FontFamily, u32), CellMetrics>>> =
        std::sync::OnceLock::new();
    let cells = CELLS.get_or_init(std::sync::Mutex::default);
    let key = (family, size.to_bits());
    if let Some(m) = cells
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .get(&key)
    {
        return *m;
    }
    let m = TextSystem::new().measure_cell(family, size);
    cells
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .insert(key, m);
    m
}

impl TextSystem {
    /// Shape `line` (one line, no breaks) in style `t` as one run and add
    /// its glyphs, in visual order, to `out`.
    pub(crate) fn shape_cells(&mut self, line: &str, t: &ResolvedText, out: &mut Vec<CellGlyph>) {
        let hash = self.piece(Paragraph::from(line), t, 0, line.len());
        self.break_piece(hash, Breaking::ONE_LINE);
        let Some(s) = self.shaped.get(&hash) else {
            return;
        };
        let lead = s.key.lead;
        let fonts = &mut self.fonts;
        for l in s.layout.lines() {
            let base = l.metrics().baseline;
            for item in l.items() {
                let PositionedLayoutItem::GlyphRun(run) = item else {
                    continue;
                };
                let r = run.run();
                let face = fonts.face(r.font());
                let axes = fonts.axes(r.normalized_coords().iter().map(|c| c.to_bits()));
                let synthesis = r.synthesis();
                let skew = synthesis
                    .skew()
                    .map_or(0, |d| i8::try_from(f32_to_i32(d.round())).unwrap_or(0));
                let dy = run.baseline() - base;
                for c in r.visual_clusters() {
                    let cluster = c.text_range().start.saturating_sub(lead);
                    let cluster_advance = c.advance();
                    let mut x = 0.0;
                    for g in c.glyphs() {
                        let mut flags = 0;
                        if synthesis.embolden() {
                            flags |= GlyphKey::EMBOLDEN;
                        }
                        if fonts.is_color(face, g.id) {
                            flags |= GlyphKey::COLOR;
                        }
                        out.push(CellGlyph {
                            cluster,
                            cluster_advance,
                            x: x + g.x,
                            y: g.y + dy,
                            size: r.font_size(),
                            key: GlyphKey {
                                font: face,
                                glyph: g.id,
                                ppem: 0,
                                axes,
                                bin: 0,
                                flags,
                                skew,
                            },
                        });
                        x += g.advance;
                    }
                }
            }
        }
    }

    fn measure_cell(&mut self, family: FontFamily, size: f32) -> CellMetrics {
        let t = ResolvedText {
            family,
            size,
            line_height: size,
            nowrap: true,
            ..ResolvedText::root(Color::BLACK)
        };
        let hash = self.piece(Paragraph::from("0"), &t, 0, 1);
        self.break_piece(hash, Breaking::ONE_LINE);
        let shaped = self.shaped.get(&hash);
        let width = shaped
            .and_then(|s| s.layout.lines().next())
            .map_or(size * 0.6, |l| l.metrics().advance);
        let (ascent, descent, x_height) = shaped
            .and_then(|s| s.layout.root_span_metrics())
            .map_or((size * 0.8, size * 0.2, size * 0.5), |m| {
                (m.ascent, m.descent, m.x_height)
            });
        let height = (ascent + descent).ceil().max(1.0);
        let baseline = (ascent + (height - ascent - descent) / 2.0).round();
        let (below, thickness) = super::underline(size, None);
        CellMetrics {
            width: width.max(1.0),
            height,
            baseline,
            underline: (below.min((height - baseline - thickness).max(0.0)), thickness),
            strike: -(x_height / 2.0).round() - (thickness / 2.0).round(),
        }
    }
}
