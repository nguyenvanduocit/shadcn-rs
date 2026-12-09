//! Refine a photograph through discrete block sizes.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::denoise_placeholder::canvas_grid;
use super::dither_reveal::{ImageReveal, reveal_frame};
use super::line_draw_reveal::{count_length, pixel_count, size};
use super::pixel_image::raster_cells;
use crate::data::parts::canvas;
use crate::theme::use_chatcn;

/// Inputs to [pixelate_reveal].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct PixelateRevealProps {
    /// reveal.
    pub reveal: ImageReveal,
    /// steps.
    pub steps: Vec<f32>,
}

impl Default for PixelateRevealProps {
    fn default() -> Self {
        Self {
            reveal: Default::default(),
            steps: vec![64.0, 32.0, 16.0, 8.0, 4.0, 1.0],
        }
    }
}

impl PixelateRevealProps {
    /// Set reveal.
    #[must_use]
    pub fn reveal(mut self, value: ImageReveal) -> Self {
        self.reveal = value;
        self
    }

    /// Set steps.
    #[must_use]
    pub fn steps(mut self, value: Vec<f32>) -> Self {
        self.steps = value;
        self
    }
}

/// Refine a photograph through discrete block sizes.
pub fn pixelate_reveal<M>(props: impl IntoValue<PixelateRevealProps, M>) -> Element {
    let props: Value<PixelateRevealProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        reveal_frame(
            "pixelate-reveal",
            move || data.with(|p| p.reveal.clone()),
            move || source.now(|p| p.reveal.clone()),
            720,
            1,
            move |view| {
                let c = use_chatcn();
                let pitch = Computed::new(move || {
                    data.with(|p| {
                        let n = p.steps.len();
                        let step = usize::try_from(pixel_count(view.progress.get() * count_length(n)))
                            .unwrap_or(0)
                            .min(n.saturating_sub(1));
                        p.steps.get(step).copied().unwrap_or(1.0)
                    })
                });
                canvas(move || {
                    data.with(|p| {
                        if !view.running.get() {
                            return Vec::new();
                        }
                        let Some(frame) = &p.reveal.image else {
                            return Vec::new();
                        };
                        let t = c.get();
                        raster_cells(
                            frame,
                            canvas_grid(view.width(), view.height(), size(pitch.get(), 1.0), view.cells()),
                            |v, _, _| t.gray.get(1000).mix_oklab(p.reveal.paper.unwrap_or(t.bg), v),
                        )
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
