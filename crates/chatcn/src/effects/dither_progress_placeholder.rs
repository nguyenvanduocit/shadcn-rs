//! Quantize previews in discrete tone stages as a job advances.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::denoise_placeholder::{
    ImageGeneration, ImageGenerationStatus, canvas_grid, generation_clock, haze, job_chrome, job_detail,
};
use super::dissolve_transition::grain_at;
use super::dither_video::DitherAlgorithm;
use super::line_draw_reveal::{count_length, picture, pixel_count, size};
use super::pixel_image::{EffectRaster, ordered};
use super::threshold_reveal::photo;
use crate::data::parts::canvas;
use crate::theme::use_chatcn;
use gui::{Callback, Color, PathBuilder, div};

/// A stable tone and cell budget for one part of generation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DitherStage {
    /// Number of gray levels.
    pub levels: u8,
    /// Cell pitch in pixels.
    pub cell: f32,
}
impl Default for DitherStage {
    fn default() -> Self {
        Self { levels: 2, cell: 4.0 }
    }
}
/// Provide threshold for handling for dither stage.
pub(super) fn threshold_for(algorithm: DitherAlgorithm, x: u16, y: u16, seed: u32) -> f32 {
    match algorithm {
        DitherAlgorithm::Bayer2 => ordered(x, y, 2),
        DitherAlgorithm::Bayer4 => ordered(x, y, 4),
        DitherAlgorithm::Bayer8 => ordered(x, y, 8),
        DitherAlgorithm::BlueNoise => grain_at(x, y, seed),
    }
}

/// Inputs to [dither_progress_placeholder].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct DitherProgressPlaceholderProps {
    /// job.
    pub job: ImageGeneration,
    /// preview.
    pub preview: Option<EffectRaster>,
    /// stages.
    pub stages: Vec<DitherStage>,
    /// algorithm.
    pub algorithm: DitherAlgorithm,
    /// on stage change.
    pub on_stage_change: Option<Callback<(usize, u8)>>,
    /// stage label.
    pub stage_label: Option<String>,
    /// ink.
    pub ink: Option<Color>,
    /// paper.
    pub paper: Option<Color>,
    /// seed.
    pub seed: u32,
}

impl Default for DitherProgressPlaceholderProps {
    fn default() -> Self {
        Self {
            job: Default::default(),
            preview: Default::default(),
            stages: vec![
                DitherStage { levels: 2, cell: 4.0 },
                DitherStage { levels: 4, cell: 3.0 },
                DitherStage { levels: 8, cell: 2.0 },
                DitherStage { levels: 16, cell: 2.0 },
            ],
            algorithm: Default::default(),
            on_stage_change: Default::default(),
            stage_label: Default::default(),
            ink: Default::default(),
            paper: Default::default(),
            seed: 1,
        }
    }
}

impl DitherProgressPlaceholderProps {
    /// Set job.
    #[must_use]
    pub fn job(mut self, value: ImageGeneration) -> Self {
        self.job = value;
        self
    }

    /// Set preview.
    #[must_use]
    pub fn preview(mut self, value: Option<EffectRaster>) -> Self {
        self.preview = value;
        self
    }

    /// Set stages.
    #[must_use]
    pub fn stages(mut self, value: Vec<DitherStage>) -> Self {
        self.stages = value;
        self
    }

    /// Set algorithm.
    #[must_use]
    pub fn algorithm(mut self, value: DitherAlgorithm) -> Self {
        self.algorithm = value;
        self
    }

    /// Set the on stage change callback.
    #[must_use]
    pub fn on_stage_change(mut self, callback: impl Fn((usize, u8)) + 'static) -> Self {
        self.on_stage_change = Some(Callback::new(callback));
        self
    }

    /// Set the stage label callback.
    #[must_use]
    pub fn stage_label(mut self, label: impl Into<String>) -> Self {
        self.stage_label = Some(label.into());
        self
    }

    /// Set ink.
    #[must_use]
    pub fn ink(mut self, value: Option<Color>) -> Self {
        self.ink = value;
        self
    }

    /// Set paper.
    #[must_use]
    pub fn paper(mut self, value: Option<Color>) -> Self {
        self.paper = value;
        self
    }

    /// Set seed.
    #[must_use]
    pub fn seed(mut self, value: u32) -> Self {
        self.seed = value;
        self
    }
}

/// Quantize previews in discrete tone stages as a job advances.
pub fn dither_progress_placeholder<M>(props: impl IntoValue<DitherProgressPlaceholderProps, M>) -> Element {
    let props: Value<DitherProgressPlaceholderProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let job = move || data.with(|p| p.job.clone());
        let live = move || source.now(|p| p.job.clone());
        let progress = generation_clock(job, live, crate::motion::DISCLOSE);
        let w = move || size(job().width, 360.0);
        let h = move || w() / size(job().aspect_ratio, 1.5);
        let stage = Computed::new(move || {
            data.with(|p| {
                let at = usize::try_from(pixel_count(progress.progress.get() * count_length(p.stages.len())))
                    .unwrap_or(0)
                    .min(p.stages.len().saturating_sub(1));
                (at, p.stages.get(at).copied().unwrap_or_default())
            })
        });
        gui::watch(
            move || stage.get(),
            move |(index, value), _| {
                source.now(|p| {
                    if let Some(on_stage_change) = &p.on_stage_change {
                        on_stage_change.call((*index, value.levels));
                    }
                })
            },
        );
        let label = Computed::new(move || {
            let levels = stage.get().1.levels;
            data.with(|p| {
                p.stage_label.as_ref().map_or_else(
                    || format!("{levels} tones"),
                    |label| label.replace("{levels}", &levels.to_string()),
                )
            })
        });
        picture("dither-progress-placeholder", move || job().alt)
            .width(w)
            .height(h)
            .overflow(Overflow::Hidden)
            .aria_busy(move || job().state() == ImageGenerationStatus::Generating)
            .background(move || data.with(|p| p.paper.unwrap_or_else(|| c.get().bg)))
            .child(
                canvas(move || {
                    data.with(|p| {
                        if progress.ready.get() && progress.alpha.get() >= 1.0 {
                            return Vec::new();
                        }
                        let stage = stage.get().1;
                        let (cols, rows, dx, dy) = canvas_grid(w(), h(), size(stage.cell, 4.0), p.job.max_cells);
                        let bands = f32::from(stage.levels.clamp(2, 32).saturating_sub(1));
                        let ink = p.ink.unwrap_or_else(|| c.get().fg);
                        let paper = p.paper.unwrap_or_else(|| c.get().bg);
                        let mut cells = Vec::with_capacity(usize::from(cols).saturating_mul(usize::from(rows)));
                        for y in 0..rows {
                            for x in 0..cols {
                                let light = p.preview.as_ref().map_or_else(
                                    || haze(f32::from(x) / f32::from(cols), f32::from(y) / f32::from(rows), p.seed),
                                    |image| image.cell(x, y, cols, rows),
                                );
                                let quantized =
                                    (light * bands + threshold_for(p.algorithm, x, y, p.seed)).floor() / bands;
                                cells.push(
                                    PathBuilder::rect(f32::from(x) * dx, f32::from(y) * dy, dx, dy)
                                        .fill(ink.mix_oklab(paper, quantized)),
                                );
                            }
                        }
                        cells
                    })
                })
                .width(w)
                .height(h)
                .aria_hidden(true),
            )
            .child(div().position(Position::Absolute).left(0.0).top(0.0).child(photo(
                move || job().image,
                w,
                h,
                move || progress.alpha.get(),
            )))
            .child(job_chrome(job, live, progress, "Printing", move || {
                format!("{}, {}", job_detail(&job(), progress.progress.get()), label.get())
            }))
    })
    .into_element()
}
