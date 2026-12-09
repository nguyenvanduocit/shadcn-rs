//! Replace character cells with matching image tiles.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::ascii_video::{glyph, text_grid};
use super::dissolve_transition::DissolveOrder;
use super::dither_reveal::{ImageReveal, reveal_frame};
use super::line_draw_reveal::{pixel_count, unit};
use super::pixel_image::corrected;
use super::tile_reveal::cell_order;
use crate::data::parts::canvas;
use crate::theme::use_chatcn;
use gui::{Color, PathBuilder, div, text_bound};

/// How characters are assigned to pixels.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AsciiRevealMode {
    /// Use local edges as well as luminance.
    #[default]
    Shape,
    /// Use brightness alone.
    Luminance,
}

/// Inputs to [ascii_reveal].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct AsciiRevealProps {
    /// reveal.
    pub reveal: ImageReveal,
    /// columns.
    pub columns: u16,
    /// mode.
    pub mode: AsciiRevealMode,
    /// order.
    pub order: DissolveOrder,
    /// seed.
    pub seed: u32,
    /// ink.
    pub ink: Option<Color>,
    /// contrast.
    pub contrast: f32,
}

impl Default for AsciiRevealProps {
    fn default() -> Self {
        Self {
            reveal: Default::default(),
            columns: 64,
            mode: Default::default(),
            order: Default::default(),
            seed: 1,
            ink: Default::default(),
            contrast: 1.15,
        }
    }
}

impl AsciiRevealProps {
    /// Set reveal.
    #[must_use]
    pub fn reveal(mut self, value: ImageReveal) -> Self {
        self.reveal = value;
        self
    }

    /// Set columns.
    #[must_use]
    pub fn columns(mut self, value: u16) -> Self {
        self.columns = value;
        self
    }

    /// Set mode.
    #[must_use]
    pub fn mode(mut self, value: AsciiRevealMode) -> Self {
        self.mode = value;
        self
    }

    /// Set order.
    #[must_use]
    pub fn order(mut self, value: DissolveOrder) -> Self {
        self.order = value;
        self
    }

    /// Set seed.
    #[must_use]
    pub fn seed(mut self, value: u32) -> Self {
        self.seed = value;
        self
    }

    /// Set ink.
    #[must_use]
    pub fn ink(mut self, value: Option<Color>) -> Self {
        self.ink = value;
        self
    }

    /// Set contrast.
    #[must_use]
    pub fn contrast(mut self, value: f32) -> Self {
        self.contrast = value;
        self
    }
}

/// Replace character cells with matching image tiles.
pub fn ascii_reveal<M>(props: impl IntoValue<AsciiRevealProps, M>) -> Element {
    let props: Value<AsciiRevealProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        reveal_frame(
            "ascii-reveal",
            move || data.with(|p| p.reveal.clone()),
            move || source.now(|p| p.reveal.clone()),
            2400,
            0.75,
            move |view| {
                let c = use_chatcn();
                let cols = move || data.with(|p| p.columns.clamp(4, 180));
                let font = move || view.width() / (f32::from(cols()) * 0.6);
                let rows = move || {
                    u16::try_from(pixel_count(view.height() / font()))
                        .unwrap_or(100)
                        .clamp(1, 140)
                };
                let resolving =
                    Computed::new(move || (unit((view.progress.get() - 0.18) / 0.57) * 150.0).floor() / 150.0);
                let art = Computed::new(move || {
                    data.with(|p| {
                        let Some(frame) = &p.reveal.image else {
                            return String::new();
                        };
                        let cols = cols();
                        let rows = rows();
                        let dark = c.get().dark;
                        text_grid(cols, rows, |x, y| {
                            if resolving.get() > cell_order(p.order, x, y, cols, rows, p.seed) {
                                return ' ';
                            }
                            let tone = frame.cell(x, y, cols, rows);
                            let light = corrected(tone, p.contrast, 0.0, !dark);
                            if p.mode == AsciiRevealMode::Shape {
                                let dx =
                                    frame.cell(x.saturating_add(1).min(cols.saturating_sub(1)), y, cols, rows) - tone;
                                let dy =
                                    frame.cell(x, y.saturating_add(1).min(rows.saturating_sub(1)), cols, rows) - tone;
                                if dx.abs() > 0.19 || dy.abs() > 0.19 {
                                    if dx.abs() > dy.abs() { return '|' } else { return '—' }
                                }
                            }
                            glyph(&[' ', '.', ':', '-', '=', '+', '*', '#', '%', '@'], light)
                        })
                    })
                });
                div()
                    .position(Position::Relative)
                    .width(move || view.width())
                    .height(move || view.height())
                    .child(
                        canvas(move || {
                            data.with(|p| {
                                if !view.running.get() {
                                    return Vec::new();
                                }
                                let Some(frame) = &p.reveal.image else {
                                    return Vec::new();
                                };
                                let cols = cols();
                                let rows = rows();
                                let dx = view.width() / f32::from(cols);
                                let dy = font();
                                let t = c.get();
                                let mut figures = Vec::new();
                                for y in 0..rows {
                                    for x in 0..cols {
                                        if resolving.get() <= cell_order(p.order, x, y, cols, rows, p.seed) {
                                            continue;
                                        }
                                        let light = frame.cell(x, y, cols, rows);
                                        figures.push(
                                            PathBuilder::rect(f32::from(x) * dx, f32::from(y) * dy, dx, dy)
                                                .fill(t.gray.get(1000).mix_oklab(t.bg, light)),
                                        );
                                    }
                                }
                                figures
                            })
                        })
                        .position(Position::Absolute)
                        .top(0.0)
                        .left(0.0)
                        .width(move || view.width())
                        .height(move || view.height())
                        .aria_hidden(true),
                    )
                    .child(
                        text_bound(move || if view.running.get() { art.get() } else { String::new() })
                            .font_family(move || c.mono())
                            .text_size(font)
                            .line_height(move || LineHeight::Px(font()))
                            .text_color(move || data.with(|p| p.ink.unwrap_or_else(|| c.get().fg)))
                            .aria_hidden(true),
                    )
                    .into_element()
            },
        )
    })
    .into_element()
}
