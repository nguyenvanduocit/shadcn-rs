//! Set selectable text over a crisp matrix face.

use super::line_draw_reveal::count_length;
use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use crate::data::parts::canvas;
use crate::theme::use_chatcn;
use gui::{PathBuilder, div, text_bound};

/// Pixel grid used for each glyph.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PixelFace {
    /// Compact 5 × 7 matrix.
    #[default]
    Lcd,
    /// Bold 8 × 8 matrix.
    Screen,
}
/// Matrix cell shape.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PixelDot {
    /// Square pixel.
    #[default]
    Square,
    /// Circular pixel.
    Round,
}

/// A laid-out grid of pixels.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PixelTextLayout {
    /// Width in cells.
    pub width: usize,
    /// Height in cells.
    pub height: usize,
    /// Coordinates of lit cells in reading order.
    pub lit: Vec<(usize, usize)>,
}

/// Bitmap rows of an ASCII glyph, most significant used bit first.
#[must_use]
pub fn pixel_glyph(ch: char) -> [u8; 7] {
    match ch {
        'a' => [0, 0, 14, 1, 15, 17, 15],
        'b' => [16, 16, 22, 25, 17, 17, 30],
        'c' => [0, 0, 14, 17, 16, 17, 14],
        'd' => [1, 1, 13, 19, 17, 17, 15],
        'e' => [0, 0, 14, 17, 31, 16, 14],
        'f' => [6, 9, 8, 28, 8, 8, 8],
        'g' => [0, 0, 15, 17, 15, 1, 14],
        'h' => [16, 16, 22, 25, 17, 17, 17],
        'i' => [4, 0, 12, 4, 4, 4, 14],
        'j' => [2, 0, 6, 2, 2, 18, 12],
        'k' => [16, 16, 18, 20, 24, 20, 18],
        'l' => [12, 4, 4, 4, 4, 4, 14],
        'm' => [0, 0, 26, 21, 21, 21, 21],
        'n' => [0, 0, 22, 25, 17, 17, 17],
        'o' => [0, 0, 14, 17, 17, 17, 14],
        'p' => [0, 0, 30, 17, 30, 16, 16],
        'q' => [0, 0, 15, 17, 15, 1, 1],
        'r' => [0, 0, 22, 25, 16, 16, 16],
        's' => [0, 0, 15, 16, 14, 1, 30],
        't' => [8, 8, 30, 8, 8, 9, 6],
        'u' => [0, 0, 17, 17, 17, 19, 13],
        'v' => [0, 0, 17, 17, 17, 10, 4],
        'w' => [0, 0, 17, 17, 21, 21, 10],
        'x' => [0, 0, 17, 10, 4, 10, 17],
        'y' => [0, 0, 17, 17, 15, 1, 14],
        'z' => [0, 0, 31, 2, 4, 8, 31],
        'A' => [14, 17, 17, 31, 17, 17, 17],
        'B' => [30, 17, 17, 30, 17, 17, 30],
        'C' => [14, 17, 16, 16, 16, 17, 14],
        'D' => [30, 17, 17, 17, 17, 17, 30],
        'E' => [31, 16, 16, 30, 16, 16, 31],
        'F' => [31, 16, 16, 30, 16, 16, 16],
        'G' => [14, 17, 16, 23, 17, 17, 15],
        'H' => [17, 17, 17, 31, 17, 17, 17],
        'I' => [14, 4, 4, 4, 4, 4, 14],
        'J' => [7, 2, 2, 2, 18, 18, 12],
        'K' => [17, 18, 20, 24, 20, 18, 17],
        'L' => [16, 16, 16, 16, 16, 16, 31],
        'M' => [17, 27, 21, 21, 17, 17, 17],
        'N' => [17, 25, 21, 19, 17, 17, 17],
        'O' => [14, 17, 17, 17, 17, 17, 14],
        'P' => [30, 17, 17, 30, 16, 16, 16],
        'Q' => [14, 17, 17, 17, 21, 18, 13],
        'R' => [30, 17, 17, 30, 20, 18, 17],
        'S' => [15, 16, 16, 14, 1, 1, 30],
        'T' => [31, 4, 4, 4, 4, 4, 4],
        'U' => [17, 17, 17, 17, 17, 17, 14],
        'V' => [17, 17, 17, 17, 17, 10, 4],
        'W' => [17, 17, 17, 21, 21, 21, 10],
        'X' => [17, 17, 10, 4, 10, 17, 17],
        'Y' => [17, 17, 10, 4, 4, 4, 4],
        'Z' => [31, 1, 2, 4, 8, 16, 31],
        '0' => [14, 17, 19, 21, 25, 17, 14],
        '1' => [4, 12, 4, 4, 4, 4, 14],
        '2' => [14, 17, 1, 2, 4, 8, 31],
        '3' => [30, 1, 1, 14, 1, 1, 30],
        '4' => [2, 6, 10, 18, 31, 2, 2],
        '5' => [31, 16, 16, 30, 1, 1, 30],
        '6' => [14, 16, 16, 30, 17, 17, 14],
        '7' => [31, 1, 2, 4, 8, 8, 8],
        '8' => [14, 17, 17, 14, 17, 17, 14],
        '9' => [14, 17, 17, 15, 1, 1, 14],
        ' ' => [0; 7],
        '!' => [4, 4, 4, 4, 4, 0, 4],
        '?' => [14, 17, 1, 2, 4, 0, 4],
        '.' => [0, 0, 0, 0, 0, 0, 4],
        ',' => [0, 0, 0, 0, 0, 4, 8],
        ':' => [0, 4, 4, 0, 4, 4, 0],
        ';' => [0, 4, 4, 0, 4, 4, 8],
        '+' => [0, 4, 4, 31, 4, 4, 0],
        '-' => [0, 0, 0, 31, 0, 0, 0],
        '_' => [0, 0, 0, 0, 0, 0, 31],
        '=' => [0, 0, 31, 0, 31, 0, 0],
        '/' => [1, 1, 2, 4, 8, 16, 16],
        '\\' => [16, 16, 8, 4, 2, 1, 1],
        '(' => [2, 4, 8, 8, 8, 4, 2],
        ')' => [8, 4, 2, 2, 2, 4, 8],
        '[' => [14, 8, 8, 8, 8, 8, 14],
        ']' => [14, 2, 2, 2, 2, 2, 14],
        '<' => [2, 4, 8, 16, 8, 4, 2],
        '>' => [8, 4, 2, 1, 2, 4, 8],
        '#' => [10, 10, 31, 10, 31, 10, 10],
        '%' => [17, 2, 4, 8, 16, 17, 0],
        '*' => [0, 21, 14, 31, 14, 21, 0],
        '&' => [12, 18, 20, 8, 21, 18, 13],
        '@' => [14, 17, 23, 21, 23, 16, 14],
        '$' => [4, 15, 20, 14, 5, 30, 4],
        '"' => [10, 10, 0, 0, 0, 0, 0],
        '\'' => [4, 4, 0, 0, 0, 0, 0],
        '|' => [4, 4, 4, 4, 4, 4, 4],
        '^' => [4, 10, 17, 0, 0, 0, 0],
        '~' => [0, 0, 9, 22, 0, 0, 0],
        '`' => [8, 4, 0, 0, 0, 0, 0],
        '{' => [2, 4, 4, 8, 4, 4, 2],
        '}' => [8, 4, 4, 2, 4, 4, 8],
        _ => [31, 17, 17, 17, 17, 17, 31],
    }
}

/// Lay out a string, preserving line breaks and tabular digits.
#[must_use]
pub fn layout_pixel_text(
    text: &str,
    font: PixelFace,
    tracking: u8,
    proportional: bool,
    line_gap: u8,
) -> PixelTextLayout {
    let (cell_w, cell_h) = if font == PixelFace::Screen {
        (8_usize, 8_usize)
    } else {
        (5, 7)
    };
    let spacing = usize::from(tracking);
    let mut layout = PixelTextLayout::default();
    let mut y = 0_usize;
    for line in text.split('\n') {
        let mut x = 0_usize;
        for ch in line.chars() {
            let narrow = proportional && (ch == ' ' || ch.is_ascii_punctuation());
            let glyph = pixel_glyph(ch);
            let mask = glyph.iter().fold(0_u8, |all, row| all | *row);
            let (left, right) = if narrow && mask != 0 {
                let start = (0_usize..5).find(|i| mask & (16_u8 >> i) != 0).unwrap_or(0);
                let end = (0_usize..5)
                    .rev()
                    .find(|i| mask & (16_u8 >> i) != 0)
                    .unwrap_or(4)
                    .saturating_add(1);
                (start, end)
            } else if narrow {
                (0, 2)
            } else {
                (0, 5)
            };
            let width = if narrow {
                right.saturating_sub(left).max(1)
            } else {
                cell_w
            };
            for row in 0..cell_h {
                let source = row.saturating_mul(7).checked_div(cell_h).unwrap_or(0);
                let bits = glyph.get(source).copied().unwrap_or(0);
                for col in 0..width {
                    let source = left
                        .saturating_add(
                            col.saturating_mul(right.saturating_sub(left))
                                .checked_div(width)
                                .unwrap_or(0),
                        )
                        .min(4);
                    if bits & (16_u8 >> source) != 0 {
                        layout.lit.push((x.saturating_add(col), y.saturating_add(row)));
                    }
                }
            }
            x = x.saturating_add(width).saturating_add(spacing);
        }
        layout.width = layout.width.max(x.saturating_sub(spacing));
        layout.height = y.saturating_add(cell_h);
        y = layout.height.saturating_add(usize::from(line_gap));
    }
    layout
}

/// Inputs to [pixel_font].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct PixelFontProps {
    /// text.
    pub text: String,
    /// font.
    pub font: PixelFace,
    /// size.
    pub size: u8,
    /// dot.
    pub dot: PixelDot,
    /// unlit.
    pub unlit: bool,
    /// tracking.
    pub tracking: Option<u8>,
    /// proportional.
    pub proportional: bool,
    /// uppercase.
    pub uppercase: bool,
    /// line gap.
    pub line_gap: u8,
}

impl Default for PixelFontProps {
    fn default() -> Self {
        Self {
            text: Default::default(),
            font: Default::default(),
            size: 2,
            dot: Default::default(),
            unlit: Default::default(),
            tracking: Default::default(),
            proportional: Default::default(),
            uppercase: Default::default(),
            line_gap: 2,
        }
    }
}

impl PixelFontProps {
    /// Set text.
    #[must_use]
    pub fn text(mut self, value: String) -> Self {
        self.text = value;
        self
    }

    /// Set font.
    #[must_use]
    pub fn font(mut self, value: PixelFace) -> Self {
        self.font = value;
        self
    }

    /// Set size.
    #[must_use]
    pub fn size(mut self, value: u8) -> Self {
        self.size = value;
        self
    }

    /// Set dot.
    #[must_use]
    pub fn dot(mut self, value: PixelDot) -> Self {
        self.dot = value;
        self
    }

    /// Set unlit.
    #[must_use]
    pub fn unlit(mut self, value: bool) -> Self {
        self.unlit = value;
        self
    }

    /// Set tracking.
    #[must_use]
    pub fn tracking(mut self, value: Option<u8>) -> Self {
        self.tracking = value;
        self
    }

    /// Set proportional.
    #[must_use]
    pub fn proportional(mut self, value: bool) -> Self {
        self.proportional = value;
        self
    }

    /// Set uppercase.
    #[must_use]
    pub fn uppercase(mut self, value: bool) -> Self {
        self.uppercase = value;
        self
    }

    /// Set line gap.
    #[must_use]
    pub fn line_gap(mut self, value: u8) -> Self {
        self.line_gap = value;
        self
    }
}

/// Set selectable text over a crisp matrix face.
pub fn pixel_font<M>(props: impl IntoValue<PixelFontProps, M>) -> Element {
    let props: Value<PixelFontProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let text = move || {
            data.with(|p| {
                if p.uppercase {
                    p.text.to_uppercase()
                } else {
                    p.text.clone()
                }
            })
        };
        let layout = Computed::new(move || {
            data.with(|p| {
                layout_pixel_text(
                    &text(),
                    p.font,
                    p.tracking.unwrap_or(if p.font == PixelFace::Screen { 2 } else { 1 }),
                    p.proportional,
                    p.line_gap,
                )
            })
        });
        let dot = move || f32::from(data.with(|p| p.size.max(1)));
        let w = move || count_length(layout.with(|p| p.width)) * dot();
        let h = move || count_length(layout.with(|p| p.height)) * dot();
        div()
            .named("pixel-font")
            .position(Position::Relative)
            .width(w)
            .height(h)
            .child(
                canvas(move || {
                    layout.with(|p| {
                        let tokens = c.get();
                        let mut figures = Vec::new();
                        let pitch = dot();
                        let round = data.with(|p| p.dot == PixelDot::Round);
                        let figure = |x, y, ink| {
                            let (x, y) = (count_length(x) * pitch, count_length(y) * pitch);
                            if round {
                                PathBuilder::circle(x + pitch * 0.5, y + pitch * 0.5, pitch * 0.43).fill(ink)
                            } else {
                                PathBuilder::rect(x, y, pitch, pitch).fill(ink)
                            }
                        };
                        if data.with(|p| p.unlit) {
                            for y in 0..p.height {
                                for x in 0..p.width {
                                    figures.push(figure(x, y, tokens.fill_active));
                                }
                            }
                        }
                        figures.extend(p.lit.iter().map(|&(x, y)| figure(x, y, tokens.fg)));
                        figures
                    })
                })
                .width(w)
                .height(h)
                .aria_hidden(true),
            )
            .child(
                text_bound(text)
                    .position(Position::Absolute)
                    .top(0.0)
                    .left(0.0)
                    .font_family(move || c.mono())
                    .text_size(move || dot() * 7.0)
                    .text_color(gui::Color::TRANSPARENT),
            )
    })
    .into_element()
}
