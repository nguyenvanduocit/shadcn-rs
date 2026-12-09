//! Clear seeded grain in sampler steps and resolve into color.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::denoise_placeholder::canvas_grid;
use super::dissolve_transition::grain_at;
use super::dither_reveal::{ImageReveal, reveal_frame};
use super::line_draw_reveal::{pixel_count, size, unit};
use super::pixel_image::raster_cells;
use super::threshold_reveal::RevealRenderer;
use crate::data::parts::canvas;
use crate::theme::use_chatcn;
use gui::Color;

/// Inputs to [denoise_reveal].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct DenoiseRevealProps {
    /// reveal.
    pub reveal: ImageReveal,
    /// steps.
    pub steps: u16,
    /// grain.
    pub grain: f32,
    /// blur.
    pub blur: f32,
    /// ink.
    pub ink: Option<Color>,
    /// seed.
    pub seed: u32,
    /// renderer.
    pub renderer: RevealRenderer,
}

impl Default for DenoiseRevealProps {
    fn default() -> Self {
        Self {
            reveal: Default::default(),
            steps: 30,
            grain: 1.0,
            blur: 24.0,
            ink: Default::default(),
            seed: 1,
            renderer: Default::default(),
        }
    }
}

impl DenoiseRevealProps {
    /// Set reveal.
    #[must_use]
    pub fn reveal(mut self, value: ImageReveal) -> Self {
        self.reveal = value;
        self
    }

    /// Set steps.
    #[must_use]
    pub fn steps(mut self, value: u16) -> Self {
        self.steps = value;
        self
    }

    /// Set grain.
    #[must_use]
    pub fn grain(mut self, value: f32) -> Self {
        self.grain = value;
        self
    }

    /// Set blur.
    #[must_use]
    pub fn blur(mut self, value: f32) -> Self {
        self.blur = value;
        self
    }

    /// Set ink.
    #[must_use]
    pub fn ink(mut self, value: Option<Color>) -> Self {
        self.ink = value;
        self
    }

    /// Set seed.
    #[must_use]
    pub fn seed(mut self, value: u32) -> Self {
        self.seed = value;
        self
    }

    /// Set renderer.
    #[must_use]
    pub fn renderer(mut self, value: RevealRenderer) -> Self {
        self.renderer = value;
        self
    }
}

/// Clear seeded grain in sampler steps and resolve into color.
pub fn denoise_reveal<M>(props: impl IntoValue<DenoiseRevealProps, M>) -> Element {
    let props: Value<DenoiseRevealProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        reveal_frame(
            "denoise-reveal",
            move || data.with(|p| p.reveal.clone()),
            move || source.now(|p| p.reveal.clone()),
            2400,
            0.75,
            move |view| {
                let c = use_chatcn();
                let step = Computed::new(move || {
                    data.with(|p| {
                        let n = p.steps.clamp(1, 180);
                        let steps = pixel_count(view.progress.get() * f32::from(n));
                        (steps, super::line_draw_reveal::count_float(steps) / f32::from(n))
                    })
                });
                canvas(move || {
                    data.with(|p| {
                        if !view.running.get() || p.renderer == RevealRenderer::Plain {
                            return Vec::new();
                        }
                        let Some(frame) = &p.reveal.image else {
                            return Vec::new();
                        };
                        let (index, t) = step.get();
                        let end = (1.0 - t).max(0.0);
                        let grain = end.powf(1.6);
                        let blur = p.blur.max(0.0) * end * end;
                        let g = canvas_grid(view.width(), view.height(), size(p.grain, 1.0), view.cells());
                        let t = c.get();
                        let ink = p.ink.unwrap_or(t.fg);
                        let paper = p.reveal.paper.unwrap_or(t.bg);
                        raster_cells(frame, g, |v, x, y| {
                            let (u, vv) = (f32::from(x) / f32::from(g.0), f32::from(y) / f32::from(g.1));
                            let ry = blur / view.height();
                            let rx = blur / view.width();
                            let blurred = (v
                                + frame.at(u - rx, vv)
                                + frame.at(u + rx, vv)
                                + frame.at(u, vv - ry)
                                + frame.at(u, vv + ry))
                                * 0.2;
                            let noise = grain_at(x, y, p.seed.wrapping_add(index));
                            ink.mix_oklab(paper, unit((noise - blurred).mul_add(grain, blurred)))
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
