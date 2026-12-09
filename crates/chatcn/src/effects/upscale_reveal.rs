//! Sweep a magnifying inspection band over an upscaled image.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::denoise_placeholder::{ImageGeneration, ImageGenerationStatus, generation_clock, job_chrome, job_detail};
use super::line_draw_reveal::{elapsed, picture, size, unit, visible};
use super::pixel_image::{EffectRaster, grid, raster_cells};
use super::threshold_reveal::photo;
use crate::data::parts::canvas;
use crate::theme::use_chatcn;
use gui::component::show;
use gui::{Signal, div, text_bound};

/// Supported upscaling multipliers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UpscaleFactor {
    /// Double the source dimensions.
    Two,
    /// Quadruple the source dimensions.
    #[default]
    Four,
}
impl UpscaleFactor {
    fn number(self) -> u32 {
        match self {
            Self::Two => 2,
            Self::Four => 4,
        }
    }
}
/// Appearance of the lower-resolution sample.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum UpscaleLowStyle {
    /// Visible pixels.
    #[default]
    Pixelated,
    /// Soft downsample.
    Soft,
}

/// Inputs to [upscale_reveal].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct UpscaleRevealProps {
    /// job.
    pub job: ImageGeneration,
    /// low image.
    pub low_image: Option<EffectRaster>,
    /// factor.
    pub factor: UpscaleFactor,
    /// source width.
    pub source_width: Option<u32>,
    /// zoom.
    pub zoom: f32,
    /// band width.
    pub band_width: f32,
    /// low style.
    pub low_style: UpscaleLowStyle,
    /// duration ms.
    pub duration_ms: u16,
    /// play.
    pub play: bool,
    /// rtl.
    pub rtl: bool,
}

impl Default for UpscaleRevealProps {
    fn default() -> Self {
        Self {
            job: Default::default(),
            low_image: Default::default(),
            factor: Default::default(),
            source_width: Default::default(),
            zoom: 2.0,
            band_width: 0.20,
            low_style: Default::default(),
            duration_ms: 2_400,
            play: true,
            rtl: Default::default(),
        }
    }
}

impl UpscaleRevealProps {
    /// Set job.
    #[must_use]
    pub fn job(mut self, value: ImageGeneration) -> Self {
        self.job = value;
        self
    }

    /// Set low image.
    #[must_use]
    pub fn low_image(mut self, value: Option<EffectRaster>) -> Self {
        self.low_image = value;
        self
    }

    /// Set factor.
    #[must_use]
    pub fn factor(mut self, value: UpscaleFactor) -> Self {
        self.factor = value;
        self
    }

    /// Set source width.
    #[must_use]
    pub fn source_width(mut self, value: Option<u32>) -> Self {
        self.source_width = value;
        self
    }

    /// Set zoom.
    #[must_use]
    pub fn zoom(mut self, value: f32) -> Self {
        self.zoom = value;
        self
    }

    /// Set band width.
    #[must_use]
    pub fn band_width(mut self, value: f32) -> Self {
        self.band_width = value;
        self
    }

    /// Set low style.
    #[must_use]
    pub fn low_style(mut self, value: UpscaleLowStyle) -> Self {
        self.low_style = value;
        self
    }

    /// Set duration ms.
    #[must_use]
    pub fn duration_ms(mut self, value: u16) -> Self {
        self.duration_ms = value;
        self
    }

    /// Set play.
    #[must_use]
    pub fn play(mut self, value: bool) -> Self {
        self.play = value;
        self
    }

    /// Set rtl.
    #[must_use]
    pub fn rtl(mut self, value: bool) -> Self {
        self.rtl = value;
        self
    }
}

/// Sweep a magnifying inspection band over an upscaled image.
pub fn upscale_reveal<M>(props: impl IntoValue<UpscaleRevealProps, M>) -> Element {
    let props: Value<UpscaleRevealProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let job = move || data.with(|p| p.job.clone());
        let live = move || source.now(|p| p.job.clone());
        let clock = generation_clock(job, live, crate::motion::DISCLOSE);
        let w = move || size(job().width, 360.0);
        let h = move || w() / size(job().aspect_ratio, 4.0 / 3.0);
        let stopped = Signal::new(false);
        let timed = move || {
            let p = job();
            p.status.is_none() && p.reported_progress().is_none() && p.image.is_some()
        };
        let time = elapsed(
            move || {
                timed()
                    && !stopped.get()
                    && data.with(|p| p.play)
                    && visible()
                    && !job().offscreen
                    && !crate::motion::reduced()
            },
            25,
        );
        let at = move || {
            if timed() {
                if crate::motion::reduced() || job().offscreen {
                    1.0
                } else {
                    let seconds = f32::from(data.with(|p| p.duration_ms.max(1))) / 1_000.0;
                    let t = unit(time() / seconds);
                    t * t * (3.0 - 2.0 * t)
                }
            } else {
                clock.progress.get()
            }
        };
        gui::watch(
            move || timed() && at() >= 1.0,
            move |done, _| {
                if *done && !stopped.get_untracked() {
                    stopped.set(true);
                    source.now(|p| {
                        if let Some(done) = &p.job.on_revealed {
                            done.call(());
                        }
                    });
                }
            },
        );
        let sharp_width = move || at() * w();
        let band = move || unit(data.with(|p| p.band_width)).clamp(0.03, 0.95) * w();
        let rtl = move || data.with(|p| p.rtl);
        let band_x = move || {
            if rtl() {
                w() - sharp_width() - band() * 0.5
            } else {
                sharp_width() - band() * 0.5
            }
        };
        let low = move || data.with(|p| p.low_image.clone().or_else(|| p.job.image.clone()));
        picture("upscale-reveal", move || job().alt)
            .width(w)
            .height(h)
            .overflow(Overflow::Hidden)
            .aria_busy(move || !timed() && job().state() == ImageGenerationStatus::Generating)
            .background(move || c.get().inset)
            .child(
                canvas(move || {
                    data.with(|p| {
                        if at() >= 1.0 && p.job.image.is_some() {
                            return Vec::new();
                        }
                        let Some(low) = low() else { return Vec::new() };
                        let factor = super::line_draw_reveal::count_float(p.factor.number());
                        let cell = if p.low_style == UpscaleLowStyle::Pixelated {
                            2.5 * factor
                        } else {
                            2.0 * factor
                        };
                        let grid = grid(w(), h(), None, cell);
                        raster_cells(&low, grid, |light, _, _| {
                            let l = if p.low_style == UpscaleLowStyle::Soft {
                                0.15 + 0.7 * light
                            } else {
                                light
                            };
                            c.get().fg.mix_oklab(c.get().bg, l)
                        })
                    })
                })
                .width(w)
                .height(h)
                .aria_hidden(true),
            )
            .child(
                div()
                    .position(Position::Absolute)
                    .top(0.0)
                    .overflow(Overflow::Hidden)
                    .left(move || if rtl() { w() - sharp_width() } else { 0.0 })
                    .width(sharp_width)
                    .height(h)
                    .child(
                        div()
                            .position(Position::Absolute)
                            .top(0.0)
                            .width(w)
                            .height(h)
                            .left(move || if rtl() { sharp_width() - w() } else { 0.0 })
                            .child(photo(move || job().image, w, h, || 1.0)),
                    ),
            )
            .child(show(
                move || {
                    (0.0..1.0).contains(&at())
                        && !crate::motion::reduced()
                        && job().state() != ImageGenerationStatus::Error
                },
                move || {
                    div()
                        .position(Position::Absolute)
                        .left(band_x)
                        .top(0.0)
                        .width(band)
                        .height(h)
                        .overflow(Overflow::Hidden)
                        .border(1.0)
                        .border_color(move || c.get().accent)
                        .aria_hidden(true)
                        .child(
                            div()
                                .position(Position::Absolute)
                                .left(move || {
                                    -(band_x() + band() * 0.5) * size(data.with(|p| p.zoom), 2.0) + band() * 0.5
                                })
                                .top(move || (1.0 - size(data.with(|p| p.zoom), 2.0)) * h() * 0.5)
                                .child(photo(
                                    low,
                                    move || w() * size(data.with(|p| p.zoom), 2.0),
                                    move || h() * size(data.with(|p| p.zoom), 2.0),
                                    || 1.0,
                                )),
                        )
                        .child(
                            text_bound(move || data.with(|p| format!("{}×", p.factor.number())))
                                .position(Position::Absolute)
                                .bottom(8.0)
                                .left(5.0)
                                .padding(3.0)
                                .background(move || c.get().card),
                        )
                },
            ))
            .child(job_chrome(job, live, clock, "Upscaling", move || {
                data.with(|p| {
                    let detail = job_detail(&p.job, at());
                    if let Some(width) = p.source_width {
                        format!("{detail}, {width} to {} px", width.saturating_mul(p.factor.number()))
                    } else {
                        detail
                    }
                })
            }))
    })
    .into_element()
}
