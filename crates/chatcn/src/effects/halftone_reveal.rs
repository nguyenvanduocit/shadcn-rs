//! Grow a rotated field of ink dots from the center outward.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::dither_reveal::{ImageReveal, reveal_frame};
use super::line_draw_reveal::{count_length, pixel_count, size, unit};
use super::pixel_image::corrected;
use super::threshold_reveal::RevealRenderer;
use crate::data::parts::canvas;
use crate::theme::use_chatcn;
use gui::{Color, PathBuilder};

/// Inputs to [halftone_reveal].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct HalftoneRevealProps {
    /// reveal.
    pub reveal: ImageReveal,
    /// cell size.
    pub cell_size: f32,
    /// angle.
    pub angle: f32,
    /// ink.
    pub ink: Option<Color>,
    /// contrast.
    pub contrast: f32,
    /// renderer.
    pub renderer: RevealRenderer,
}

impl Default for HalftoneRevealProps {
    fn default() -> Self {
        Self {
            reveal: Default::default(),
            cell_size: 6.0,
            angle: 45.0,
            ink: Default::default(),
            contrast: 1.1,
            renderer: Default::default(),
        }
    }
}

impl HalftoneRevealProps {
    /// Set reveal.
    #[must_use]
    pub fn reveal(mut self, value: ImageReveal) -> Self {
        self.reveal = value;
        self
    }

    /// Set cell size.
    #[must_use]
    pub fn cell_size(mut self, value: f32) -> Self {
        self.cell_size = value;
        self
    }

    /// Set angle.
    #[must_use]
    pub fn angle(mut self, value: f32) -> Self {
        self.angle = value;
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

    /// Set renderer.
    #[must_use]
    pub fn renderer(mut self, value: RevealRenderer) -> Self {
        self.renderer = value;
        self
    }
}

/// Grow a rotated field of ink dots from the center outward.
pub fn halftone_reveal<M>(props: impl IntoValue<HalftoneRevealProps, M>) -> Element {
    let props: Value<HalftoneRevealProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        reveal_frame(
            "halftone-reveal",
            move || data.with(|p| p.reveal.clone()),
            move || source.now(|p| p.reveal.clone()),
            2000,
            0.72,
            move |view| {
                let c = use_chatcn();
                let phase = Computed::new(move || (unit(view.progress.get() / 0.72) * 100.0).floor() / 100.0);
                canvas(move || {
                    data.with(|p| {
                        if !view.running.get() || p.renderer == RevealRenderer::Plain {
                            return Vec::new();
                        }
                        let Some(frame) = &p.reveal.image else {
                            return Vec::new();
                        };
                        let (w, h) = (view.width(), view.height());
                        let reach = w.hypot(h);
                        let cell =
                            size(p.cell_size, 6.0).max(reach / count_length(view.cells().clamp(1, 65_536)).sqrt());
                        let n = u16::try_from(pixel_count((reach / cell).ceil()))
                            .unwrap_or(256)
                            .clamp(1, 256);
                        let (sin, cos) = if p.angle.is_finite() {
                            p.angle.to_radians().sin_cos()
                        } else {
                            (0.0, 1.0)
                        };
                        let t = c.get();
                        let ink = p.ink.unwrap_or(t.fg);
                        let mut out = Vec::new();
                        for y in 0..n {
                            for x in 0..n {
                                let (u, v) = (f32::from(x) * cell - reach * 0.5, f32::from(y) * cell - reach * 0.5);
                                let (x, y) = (cos.mul_add(u, -sin * v) + w * 0.5, sin.mul_add(u, cos * v) + h * 0.5);
                                if !(0.0..w).contains(&x) || !(0.0..h).contains(&y) {
                                    continue;
                                }
                                let (a, b) = (x / w, y / h);
                                let delay = (a - 0.5).hypot(b - 0.5) * 0.63;
                                let grow = 1.0 - (1.0 - unit((phase.get() - delay) / (1.0 - delay))).powi(3);
                                let light = corrected(frame.at(a, b), p.contrast, 0.0, t.dark);
                                let radius = cell * 0.57 * (1.0 - light).sqrt() * grow;
                                if radius > 0.08 {
                                    out.push(PathBuilder::circle(x, y, radius).fill(ink));
                                }
                            }
                        }
                        out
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
