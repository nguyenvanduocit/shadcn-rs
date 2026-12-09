//! Fill and empty a square in ordered-dither steps.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::{elapsed, picture, unit, visible};
use super::pixel_font::PixelDot;
use super::pixel_image::ordered;
use super::scanline_loader::delayed;
use super::tile_flip_loader::LoaderSize;
use crate::data::parts::canvas;
use crate::theme::use_chatcn;
use gui::component::show;
use gui::{PathBuilder, div};

/// Dimensions of the ordered threshold matrix.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BayerMatrix {
    /// Four by four.
    #[default]
    Four,
    /// Eight by eight.
    Eight,
}
impl BayerMatrix {
    fn side(self) -> u16 {
        match self {
            Self::Four => 4,
            Self::Eight => 8,
        }
    }
}

/// Inputs to [bayer_loader].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct BayerLoaderProps {
    /// matrix.
    pub matrix: BayerMatrix,
    /// shape.
    pub shape: PixelDot,
    /// size.
    pub size: LoaderSize,
    /// speed.
    pub speed: f32,
    /// paused.
    pub paused: bool,
    /// still.
    pub still: bool,
    /// label.
    pub label: String,
    /// pending.
    pub pending: bool,
    /// delay ms.
    pub delay_ms: u16,
    /// offscreen.
    pub offscreen: bool,
}

impl Default for BayerLoaderProps {
    fn default() -> Self {
        Self {
            matrix: Default::default(),
            shape: Default::default(),
            size: Default::default(),
            speed: 1.0,
            paused: Default::default(),
            still: Default::default(),
            label: "Loading".into(),
            pending: true,
            delay_ms: Default::default(),
            offscreen: Default::default(),
        }
    }
}

impl BayerLoaderProps {
    /// Set matrix.
    #[must_use]
    pub fn matrix(mut self, value: BayerMatrix) -> Self {
        self.matrix = value;
        self
    }

    /// Set shape.
    #[must_use]
    pub fn shape(mut self, value: PixelDot) -> Self {
        self.shape = value;
        self
    }

    /// Set size.
    #[must_use]
    pub fn size(mut self, value: LoaderSize) -> Self {
        self.size = value;
        self
    }

    /// Set speed.
    #[must_use]
    pub fn speed(mut self, value: f32) -> Self {
        self.speed = value;
        self
    }

    /// Set paused.
    #[must_use]
    pub fn paused(mut self, value: bool) -> Self {
        self.paused = value;
        self
    }

    /// Set still.
    #[must_use]
    pub fn still(mut self, value: bool) -> Self {
        self.still = value;
        self
    }

    /// Set label.
    #[must_use]
    pub fn label(mut self, value: String) -> Self {
        self.label = value;
        self
    }

    /// Set pending.
    #[must_use]
    pub fn pending(mut self, value: bool) -> Self {
        self.pending = value;
        self
    }

    /// Set delay ms.
    #[must_use]
    pub fn delay_ms(mut self, value: u16) -> Self {
        self.delay_ms = value;
        self
    }

    /// Set offscreen.
    #[must_use]
    pub fn offscreen(mut self, value: bool) -> Self {
        self.offscreen = value;
        self
    }
}

/// Fill and empty a square in ordered-dither steps.
pub fn bayer_loader<M>(props: impl IntoValue<BayerLoaderProps, M>) -> Element {
    let props: Value<BayerLoaderProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let n = move || data.with(|p| p.size.pixels());
        let shown = delayed(move || data.with(|p| p.pending), move || data.with(|p| p.delay_ms));
        let still = move || data.with(|p| p.still) || crate::motion::reduced();
        let time = elapsed(
            move || {
                shown.get()
                    && !still()
                    && visible()
                    && data.with(|p| !p.paused && !p.offscreen && p.speed.is_finite() && p.speed > 0.0)
            },
            32,
        );
        let threshold = Computed::new(move || {
            data.with(|p| {
                if still() {
                    return 0.5;
                }
                let t = (time() * p.speed / 2.4).rem_euclid(1.0);
                let filled = if t < 0.42 {
                    t / 0.42
                } else if t < 0.58 {
                    1.0
                } else {
                    1.0 - (t - 0.58) / 0.42
                };
                let cells = f32::from(p.matrix.side().saturating_pow(2));
                (unit(filled) * cells).floor() / cells
            })
        });
        div().named("bayer-loader").width(n).height(n).child(show(
            move || shown.get(),
            move || {
                picture("bayer-loader-pattern", move || data.with(|p| p.label.clone()))
                    .width(n)
                    .height(n)
                    .child(
                        canvas(move || {
                            data.with(|p| {
                                let side = p.matrix.side();
                                let pitch = (n() / f32::from(side)).floor().max(1.0);
                                let offset = (n() - pitch * f32::from(side)) * 0.5;
                                let t = c.get();
                                let mut all = Vec::new();
                                for y in 0..side {
                                    for x in 0..side {
                                        let ink = t.fg.opacity(if ordered(x, y, side) < threshold.get() {
                                            1.0
                                        } else {
                                            0.12
                                        });
                                        let (x, y) = (offset + f32::from(x) * pitch, offset + f32::from(y) * pitch);
                                        let path = if p.shape == PixelDot::Round {
                                            PathBuilder::circle(x + pitch * 0.5, y + pitch * 0.5, pitch * 0.38)
                                        } else {
                                            PathBuilder::rect(x, y, pitch, pitch)
                                        };
                                        all.push(path.fill(ink));
                                    }
                                }
                                all
                            })
                        })
                        .width(n)
                        .height(n)
                        .aria_hidden(true),
                    )
            },
        ))
    })
    .into_element()
}
