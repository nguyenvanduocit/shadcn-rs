//! Show an edit developing inside its selection without changing the surroundings.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::denoise_placeholder::{
    ImageGeneration, ImageGenerationStatus, canvas_grid, generation_clock, job_chrome, job_detail,
};
use super::dissolve_transition::grain_at;
use super::line_draw_reveal::{elapsed, moved_path, picture, pixel_count, size, unit, visible};
use super::pixel_image::EffectRaster;
use super::threshold_reveal::{decoded_photo, photo};
use crate::data::parts::{canvas, stroke};
use crate::theme::use_chatcn;
use gui::component::{each, show};
use gui::{Color, PathBuilder, div};

/// Selection coverage in frame coordinates.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum InpaintMask {
    /// No selection.
    #[default]
    Empty,
    /// Closed contours in unit coordinates, with even-odd fill.
    Contours(Vec<Vec<(f32, f32)>>),
    /// A grayscale mask whose white pixels identify the edit.
    Raster(EffectRaster),
}
impl InpaintMask {
    fn coverage(&self, x: f32, y: f32, feather: f32) -> f32 {
        match self {
            Self::Empty => 0.0,
            Self::Raster(frame) => frame.at(x, y),
            Self::Contours(paths) => {
                let mut hit = false;
                let mut distance = 2.0_f32;
                for path in paths {
                    for (&(ax, ay), &(bx, by)) in path.iter().zip(path.iter().cycle().skip(1)) {
                        let (dx, dy) = (bx - ax, by - ay);
                        if (ay > y) != (by > y) && x < (y - ay) * dx / dy + ax {
                            hit = !hit;
                        }
                        let t = unit(((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy).max(0.000_001));
                        distance = distance.min((x - (ax + dx * t)).hypot(y - (ay + dy * t)));
                    }
                }
                if hit {
                    if feather > 0.0 { unit(distance / feather) } else { 1.0 }
                } else {
                    0.0
                }
            }
        }
    }
}
/// Appearance of the working tones.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InpaintEffect {
    /// In-place ordered dithering.
    #[default]
    Dither,
    /// Grain resolves into the edit.
    Denoise,
}

fn strips(mask: &InpaintMask, feather: f32, cols: u16, rows: u16) -> Vec<(u16, u16, u16, u8)> {
    let mut strips = Vec::new();
    for y in 0..rows {
        let mut start = 0;
        let mut previous = 0;
        for x in 0..=cols {
            let band = if x == cols {
                0
            } else {
                u8::try_from(pixel_count(
                    mask.coverage(
                        (f32::from(x) + 0.5) / f32::from(cols),
                        (f32::from(y) + 0.5) / f32::from(rows),
                        feather,
                    ) * 4.0,
                ))
                .unwrap_or(0)
            };
            if band != previous {
                if previous > 0 {
                    strips.push((y, start, x, previous));
                }
                start = x;
                previous = band;
            }
        }
    }
    strips
}

/// Inputs to [inpaint_reveal].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct InpaintRevealProps {
    /// job.
    pub job: ImageGeneration,
    /// original.
    pub original: Option<EffectRaster>,
    /// source alt.
    pub source_alt: String,
    /// mask.
    pub mask: InpaintMask,
    /// effect.
    pub effect: InpaintEffect,
    /// composite.
    pub composite: bool,
    /// cell size.
    pub cell_size: f32,
    /// ink.
    pub ink: Option<Color>,
    /// paper.
    pub paper: Option<Color>,
    /// feather.
    pub feather: f32,
}

impl Default for InpaintRevealProps {
    fn default() -> Self {
        Self {
            job: Default::default(),
            original: Default::default(),
            source_alt: Default::default(),
            mask: Default::default(),
            effect: Default::default(),
            composite: true,
            cell_size: 3.0,
            ink: Default::default(),
            paper: Default::default(),
            feather: 0.022,
        }
    }
}

impl InpaintRevealProps {
    /// Set job.
    #[must_use]
    pub fn job(mut self, value: ImageGeneration) -> Self {
        self.job = value;
        self
    }

    /// Set original.
    #[must_use]
    pub fn original(mut self, value: Option<EffectRaster>) -> Self {
        self.original = value;
        self
    }

    /// Set source alt.
    #[must_use]
    pub fn source_alt(mut self, value: String) -> Self {
        self.source_alt = value;
        self
    }

    /// Set mask.
    #[must_use]
    pub fn mask(mut self, value: InpaintMask) -> Self {
        self.mask = value;
        self
    }

    /// Set effect.
    #[must_use]
    pub fn effect(mut self, value: InpaintEffect) -> Self {
        self.effect = value;
        self
    }

    /// Set composite.
    #[must_use]
    pub fn composite(mut self, value: bool) -> Self {
        self.composite = value;
        self
    }

    /// Set cell size.
    #[must_use]
    pub fn cell_size(mut self, value: f32) -> Self {
        self.cell_size = value;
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

    /// Set feather.
    #[must_use]
    pub fn feather(mut self, value: f32) -> Self {
        self.feather = value;
        self
    }
}

/// Show an edit developing inside its selection without changing the surroundings.
pub fn inpaint_reveal<M>(props: impl IntoValue<InpaintRevealProps, M>) -> Element {
    let props: Value<InpaintRevealProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let job = move || data.with(|p| p.job.clone());
        let live = move || source.now(|p| p.job.clone());
        let progress = generation_clock(job, live, crate::motion::DISCLOSE);
        let w = move || size(job().width, 360.0);
        let h = move || w() / size(job().aspect_ratio, 4.0 / 3.0);
        let time = elapsed(
            move || {
                let p = job();
                p.state() == ImageGenerationStatus::Generating
                    && !p.offscreen
                    && visible()
                    && !crate::motion::reduced()
                    && data.with(|p| p.effect == InpaintEffect::Denoise)
            },
            42,
        );
        let cols = 96_u16;
        let rows = 64_u16;
        let bands = Computed::new(move || data.with(|p| strips(&p.mask, p.feather, cols, rows)));
        let edited = Computed::new(move || job().image.and_then(|r| r.original()));
        let alt = move || {
            if progress.ready.get() {
                job().alt
            } else {
                data.with(|p| p.source_alt.clone())
            }
        };
        picture("inpaint-reveal", alt)
            .width(w)
            .height(h)
            .overflow(Overflow::Hidden)
            .aria_busy(move || job().state() == ImageGenerationStatus::Generating)
            .background(move || c.get().inset)
            .child(photo(move || data.with(|p| p.original.clone()), w, h, || 1.0))
            .child(
                canvas(move || {
                    data.with(|p| {
                        let state = p.job.state();
                        if matches!(state, ImageGenerationStatus::Done | ImageGenerationStatus::Error) {
                            return Vec::new();
                        }
                        let mut out = Vec::new();
                        let t = progress.progress.get();
                        let ink = p.ink.unwrap_or_else(|| c.get().fg);
                        let bg = p.paper.unwrap_or_else(|| c.get().bg);
                        let tick = if crate::motion::reduced() {
                            pixel_count(t * 128.0)
                        } else {
                            pixel_count(time() * 24.0)
                        };
                        if state == ImageGenerationStatus::Generating {
                            let (cols, rows, dx, dy) = canvas_grid(w(), h(), size(p.cell_size, 3.0), p.job.max_cells);
                            let bands = if t < 0.25 {
                                1.0
                            } else if t < 0.5 {
                                3.0
                            } else if t < 0.75 {
                                7.0
                            } else {
                                15.0
                            };
                            for y in 0..rows {
                                for x in 0..cols {
                                    let u = (f32::from(x) + 0.5) / f32::from(cols);
                                    let v = (f32::from(y) + 0.5) / f32::from(rows);
                                    let opacity = p.mask.coverage(u, v, p.feather) * (1.0 - unit((t - 0.86) / 0.14));
                                    if opacity < 0.01 {
                                        continue;
                                    }
                                    let light = p.original.as_ref().map_or(0.5, |frame| frame.cell(x, y, cols, rows));
                                    let value = match p.effect {
                                        InpaintEffect::Dither => {
                                            (light * bands + super::pixel_image::ordered(x, y, 8)).floor() / bands
                                        }
                                        InpaintEffect::Denoise => {
                                            unit(light + (grain_at(x, y, tick) - 0.5) * (1.0 - t))
                                        }
                                    };
                                    out.push(
                                        PathBuilder::rect(f32::from(x) * dx, f32::from(y) * dy, dx, dy)
                                            .fill(ink.mix_oklab(bg, value).opacity(opacity)),
                                    );
                                }
                            }
                        }
                        if (state == ImageGenerationStatus::Idle || t < 0.17)
                            && let InpaintMask::Contours(paths) = &p.mask
                        {
                            for path in paths {
                                if let Some(path) = moved_path(path.iter().map(|(x, y)| (x * w(), y * h()))) {
                                    out.push(stroke(path.close(), c.get().accent, 1.5, Some(&[4.0, 3.0])));
                                }
                            }
                        }
                        out
                    })
                })
                .position(Position::Absolute)
                .left(0.0)
                .top(0.0)
                .width(w)
                .height(h)
                .aria_hidden(true),
            )
            .child(show(
                move || progress.ready.get(),
                move || {
                    div()
                        .position(Position::Absolute)
                        .left(0.0)
                        .top(0.0)
                        .width(w)
                        .height(h)
                        .opacity(move || progress.alpha.get())
                        .aria_hidden(true)
                        .child(show(
                            move || !data.with(|p| p.composite && p.original.is_some()),
                            move || decoded_photo(move || edited.get(), w, h, || 1.0),
                        ))
                        .child(show(
                            move || data.with(|p| p.composite && p.original.is_some()),
                            move || {
                                div().position(Position::Relative).width(w).height(h).child(each(
                                    move || bands.get(),
                                    |band| *band,
                                    move |item| {
                                        let (y, start, end, opacity) = item.key();
                                        let x = move || f32::from(start) * w() / f32::from(cols);
                                        let top = move || f32::from(y) * h() / f32::from(rows);
                                        div()
                                            .position(Position::Absolute)
                                            .overflow(Overflow::Hidden)
                                            .left(x)
                                            .top(top)
                                            .width(move || f32::from(end.saturating_sub(start)) * w() / f32::from(cols))
                                            .height(move || h() / f32::from(rows))
                                            .opacity(f32::from(opacity) * 0.25)
                                            .child(
                                                div()
                                                    .position(Position::Absolute)
                                                    .left(move || -x())
                                                    .top(move || -top())
                                                    .child(decoded_photo(move || edited.get(), w, h, || 1.0)),
                                            )
                                    },
                                ))
                            },
                        ))
                },
            ))
            .child(job_chrome(job, live, progress, "Repainting the selection", move || {
                job_detail(&job(), progress.progress.get())
            }))
    })
    .into_element()
}
