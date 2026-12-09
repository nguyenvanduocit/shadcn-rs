//! Step from a coarse error-diffused print to the finished photograph.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::denoise_placeholder::canvas_grid;
use super::dither_reveal::{ImageReveal, reveal_frame};
use super::line_draw_reveal::{count_length, pixel_count, size, unit};
use super::pixel_image::corrected;
use crate::data::parts::canvas;
use crate::theme::use_chatcn;
use gui::{Color, PathBuilder};

/// Diffusion stencil.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DiffusionKernel {
    /// Preserve texture by distributing six eighths of the error.
    #[default]
    Atkinson,
    /// Distribute the full residual over four neighbors.
    FloydSteinberg,
}
/// Run one serpentine diffusion pass over a checked, row-major grid.
pub fn diffuse_monochrome(samples: &[f32], cols: u16, rows: u16, kernel: DiffusionKernel) -> Option<Vec<bool>> {
    let (w, h) = (usize::from(cols), usize::from(rows));
    if w == 0 || h == 0 || samples.len() != w.checked_mul(h)? {
        return None;
    }
    let mut values = samples.iter().copied().map(unit).collect::<Vec<_>>();
    let mut output = vec![false; values.len()];
    let offsets: &[(isize, usize, f32)] = match kernel {
        DiffusionKernel::Atkinson => &[
            (1, 0, 0.125),
            (2, 0, 0.125),
            (-1, 1, 0.125),
            (0, 1, 0.125),
            (1, 1, 0.125),
            (0, 2, 0.125),
        ],
        DiffusionKernel::FloydSteinberg => &[
            (1, 0, 7.0 / 16.0),
            (-1, 1, 3.0 / 16.0),
            (0, 1, 5.0 / 16.0),
            (1, 1, 1.0 / 16.0),
        ],
    };
    for y in 0..h {
        let reverse = y % 2 == 1;
        for column in 0..w {
            let x = if reverse {
                w.saturating_sub(column.saturating_add(1))
            } else {
                column
            };
            let index = y.saturating_mul(w).saturating_add(x);
            let value = values.get(index).copied().unwrap_or(0.0);
            let bright = value >= 0.5;
            let residual = value - if bright { 1.0 } else { 0.0 };
            if let Some(cell) = output.get_mut(index) {
                *cell = bright;
            }
            for &(dx, dy, weight) in offsets {
                let dx = if reverse { dx.saturating_neg() } else { dx };
                if let Some(x) = x.checked_add_signed(dx).filter(|x| *x < w)
                    && let Some(y) = y.checked_add(dy).filter(|y| *y < h)
                    && let Some(cell) = values.get_mut(y.saturating_mul(w).saturating_add(x))
                {
                    *cell += residual * weight;
                }
            }
        }
    }
    Some(output)
}

/// Inputs to [error_diffusion_reveal].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct ErrorDiffusionRevealProps {
    /// reveal.
    pub reveal: ImageReveal,
    /// kernel.
    pub kernel: DiffusionKernel,
    /// steps.
    pub steps: Vec<f32>,
    /// ink.
    pub ink: Option<Color>,
    /// contrast.
    pub contrast: f32,
}

impl Default for ErrorDiffusionRevealProps {
    fn default() -> Self {
        Self {
            reveal: Default::default(),
            kernel: Default::default(),
            steps: vec![6.0, 3.0, 2.0],
            ink: Default::default(),
            contrast: 1.15,
        }
    }
}

impl ErrorDiffusionRevealProps {
    /// Set reveal.
    #[must_use]
    pub fn reveal(mut self, value: ImageReveal) -> Self {
        self.reveal = value;
        self
    }

    /// Set kernel.
    #[must_use]
    pub fn kernel(mut self, value: DiffusionKernel) -> Self {
        self.kernel = value;
        self
    }

    /// Set steps.
    #[must_use]
    pub fn steps(mut self, value: Vec<f32>) -> Self {
        self.steps = value;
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

/// Step from a coarse error-diffused print to the finished photograph.
pub fn error_diffusion_reveal<M>(props: impl IntoValue<ErrorDiffusionRevealProps, M>) -> Element {
    let props: Value<ErrorDiffusionRevealProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        reveal_frame(
            "error-diffusion-reveal",
            move || data.with(|p| p.reveal.clone()),
            move || source.now(|p| p.reveal.clone()),
            1800,
            0.7,
            move |view| {
                let c = use_chatcn();
                let pitch = Computed::new(move || {
                    data.with(|p| {
                        let index = usize::try_from(pixel_count(
                            unit(view.progress.get() / 0.70) * count_length(p.steps.len()),
                        ))
                        .unwrap_or(0)
                        .min(p.steps.len().saturating_sub(1));
                        p.steps
                            .get(index)
                            .copied()
                            .filter(|v| v.is_finite() && *v > 0.0)
                            .unwrap_or(2.0)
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
                        let (cols, rows, dx, dy) =
                            canvas_grid(view.width(), view.height(), size(pitch.get(), 2.0), view.cells());
                        let values = (0..rows)
                            .flat_map(|y| {
                                (0..cols).map(move |x| corrected(frame.cell(x, y, cols, rows), p.contrast, 0.0, false))
                            })
                            .collect::<Vec<_>>();
                        let t = c.get();
                        let ink = p.ink.unwrap_or(t.fg);
                        let paper = p.reveal.paper.unwrap_or(t.bg);
                        let dots = diffuse_monochrome(&values, cols, rows, p.kernel).unwrap_or_default();
                        dots.into_iter()
                            .enumerate()
                            .map(|(i, on)| {
                                let n = usize::from(cols);
                                let x = count_length(i.checked_rem(n).unwrap_or(0)) * dx;
                                let y = count_length(i.checked_div(n).unwrap_or(0)) * dy;
                                PathBuilder::rect(x, y, dx, dy).fill(if on { paper } else { ink })
                            })
                            .collect()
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
