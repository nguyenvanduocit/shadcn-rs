//! Bring in successive Adam7 or line-interlace passes.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::denoise_placeholder::canvas_grid;
use super::dither_reveal::{ImageReveal, reveal_frame};
use super::line_draw_reveal::{pixel_count, size, unit};
use super::pixel_image::raster_cells;
use crate::data::parts::canvas;
use crate::theme::use_chatcn;
use gui::Color;

/// Sampling order.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InterlacePattern {
    /// The seven PNG interlace passes.
    #[default]
    Adam7,
    /// Every eighth, fourth, second, then all lines.
    Lines,
}
/// The zero-based pass containing a pixel.
#[must_use]
pub fn interlace_pass(pattern: InterlacePattern, x: u16, y: u16) -> u8 {
    if pattern == InterlacePattern::Lines {
        if y % 8 == 0 {
            0
        } else if y % 4 == 0 {
            1
        } else if y % 2 == 0 {
            2
        } else {
            3
        }
    } else if y % 8 == 0 && x % 8 == 0 {
        0
    } else if y % 8 == 0 && x % 8 == 4 {
        1
    } else if y % 8 == 4 && x % 4 == 0 {
        2
    } else if y % 4 == 0 && x % 4 == 2 {
        3
    } else if y % 4 == 2 && x % 2 == 0 {
        4
    } else if y % 2 == 0 {
        5
    } else {
        6
    }
}

/// Inputs to [interlace_reveal].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct InterlaceRevealProps {
    /// reveal.
    pub reveal: ImageReveal,
    /// pattern.
    pub pattern: InterlacePattern,
    /// pixel size.
    pub pixel_size: f32,
}

impl Default for InterlaceRevealProps {
    fn default() -> Self {
        Self {
            reveal: Default::default(),
            pattern: Default::default(),
            pixel_size: 2.0,
        }
    }
}

impl InterlaceRevealProps {
    /// Set reveal.
    #[must_use]
    pub fn reveal(mut self, value: ImageReveal) -> Self {
        self.reveal = value;
        self
    }

    /// Set pattern.
    #[must_use]
    pub fn pattern(mut self, value: InterlacePattern) -> Self {
        self.pattern = value;
        self
    }

    /// Set pixel size.
    #[must_use]
    pub fn pixel_size(mut self, value: f32) -> Self {
        self.pixel_size = value;
        self
    }
}

/// Bring in successive Adam7 or line-interlace passes.
pub fn interlace_reveal<M>(props: impl IntoValue<InterlaceRevealProps, M>) -> Element {
    let props: Value<InterlaceRevealProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        reveal_frame(
            "interlace-reveal",
            move || data.with(|p| p.reveal.clone()),
            move || source.now(|p| p.reveal.clone()),
            2000,
            0.88,
            move |view| {
                let c = use_chatcn();
                let clock = Computed::new(move || {
                    data.with(|p| {
                        let n = if p.pattern == InterlacePattern::Adam7 { 7.0 } else { 4.0 };
                        let t = unit(view.progress.get() / 0.88) * n;
                        (
                            u8::try_from(pixel_count(t)).unwrap_or(7),
                            (t.fract() * 120.0).floor() / 120.0,
                        )
                    })
                });
                canvas(move || {
                    data.with(|p| {
                        if !view.running.get() {
                            return Vec::new();
                        }
                        let Some(image) = &p.reveal.image else {
                            return Vec::new();
                        };
                        let g = canvas_grid(view.width(), view.height(), size(p.pixel_size, 2.0), view.cells());
                        let (pass, into) = clock.get();
                        let t = c.get();
                        raster_cells(image, g, |v, x, y| {
                            let at = interlace_pass(p.pattern, x, y);
                            if at < pass || at == pass && f32::from(y) / f32::from(g.1) <= into {
                                t.gray.get(1000).mix_oklab(p.reveal.paper.unwrap_or(t.bg), v)
                            } else {
                                Color::TRANSPARENT
                            }
                        })
                    })
                })
                .width(move || view.width())
                .height(move || view.height())
                .aria_hidden(true)
                .into_element()
            },
        )
    })
    .into_element()
}
