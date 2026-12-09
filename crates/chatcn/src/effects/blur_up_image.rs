//! Reserve the final crop and fade from a decoded miniature.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::dither_progress_placeholder::threshold_for;
use super::dither_video::DitherAlgorithm;
use super::line_draw_reveal::{picture, size, tween};
use super::pixel_image::{EffectImageStatus, EffectRaster, grid, raster_cells};
use super::threshold_reveal::{fade_seconds, image_error, photo};
use crate::data::parts::canvas;
use crate::theme::use_chatcn;
use gui::component::show;
use gui::{Callback, Color, Signal, div};

/// Treatment of the decoded low-resolution preview.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BlurUpTone {
    /// Keep its original colors.
    #[default]
    Color,
    /// Black and white preview.
    Grayscale,
    /// Ordered 1-bit preview.
    Dithered,
}

/// Inputs to [blur_up_image].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct BlurUpImageProps {
    /// image.
    pub image: Option<EffectRaster>,
    /// placeholder.
    pub placeholder: Option<EffectRaster>,
    /// thumb preview.
    pub thumb_preview: Option<EffectRaster>,
    /// alt.
    pub alt: String,
    /// status.
    pub status: EffectImageStatus,
    /// tone.
    pub tone: BlurUpTone,
    /// algorithm.
    pub algorithm: DitherAlgorithm,
    /// pixel size.
    pub pixel_size: f32,
    /// ink.
    pub ink: Option<Color>,
    /// paper.
    pub paper: Option<Color>,
    /// width.
    pub width: f32,
    /// height.
    pub height: Option<f32>,
    /// aspect ratio.
    pub aspect_ratio: Option<f32>,
    /// error text.
    pub error_text: String,
    /// retry label.
    pub retry_label: String,
    /// on retry.
    pub on_retry: Option<Callback<()>>,
    /// on status change.
    pub on_status_change: Option<Callback<EffectImageStatus>>,
}

impl Default for BlurUpImageProps {
    fn default() -> Self {
        Self {
            image: Default::default(),
            placeholder: Default::default(),
            thumb_preview: Default::default(),
            alt: Default::default(),
            status: Default::default(),
            tone: Default::default(),
            algorithm: DitherAlgorithm::Bayer4,
            pixel_size: 2.0,
            ink: Default::default(),
            paper: Default::default(),
            width: 320.0,
            height: Default::default(),
            aspect_ratio: Default::default(),
            error_text: "Image unavailable".into(),
            retry_label: "Retry".into(),
            on_retry: Default::default(),
            on_status_change: Default::default(),
        }
    }
}

impl BlurUpImageProps {
    /// Set image.
    #[must_use]
    pub fn image(mut self, value: Option<EffectRaster>) -> Self {
        self.image = value;
        self
    }

    /// Set placeholder.
    #[must_use]
    pub fn placeholder(mut self, value: Option<EffectRaster>) -> Self {
        self.placeholder = value;
        self
    }

    /// Set thumb preview.
    #[must_use]
    pub fn thumb_preview(mut self, value: Option<EffectRaster>) -> Self {
        self.thumb_preview = value;
        self
    }

    /// Set alt.
    #[must_use]
    pub fn alt(mut self, value: String) -> Self {
        self.alt = value;
        self
    }

    /// Set status.
    #[must_use]
    pub fn status(mut self, value: EffectImageStatus) -> Self {
        self.status = value;
        self
    }

    /// Set tone.
    #[must_use]
    pub fn tone(mut self, value: BlurUpTone) -> Self {
        self.tone = value;
        self
    }

    /// Set algorithm.
    #[must_use]
    pub fn algorithm(mut self, value: DitherAlgorithm) -> Self {
        self.algorithm = value;
        self
    }

    /// Set pixel size.
    #[must_use]
    pub fn pixel_size(mut self, value: f32) -> Self {
        self.pixel_size = value;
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

    /// Set width.
    #[must_use]
    pub fn width(mut self, value: f32) -> Self {
        self.width = value;
        self
    }

    /// Set height.
    #[must_use]
    pub fn height(mut self, value: Option<f32>) -> Self {
        self.height = value;
        self
    }

    /// Set aspect ratio.
    #[must_use]
    pub fn aspect_ratio(mut self, value: Option<f32>) -> Self {
        self.aspect_ratio = value;
        self
    }

    /// Set error text.
    #[must_use]
    pub fn error_text(mut self, value: String) -> Self {
        self.error_text = value;
        self
    }

    /// Set retry label.
    #[must_use]
    pub fn retry_label(mut self, value: String) -> Self {
        self.retry_label = value;
        self
    }

    /// Set the on retry callback.
    #[must_use]
    pub fn on_retry(mut self, callback: impl Fn(()) + 'static) -> Self {
        self.on_retry = Some(Callback::new(callback));
        self
    }

    /// Set the on status change callback.
    #[must_use]
    pub fn on_status_change(mut self, callback: impl Fn(EffectImageStatus) + 'static) -> Self {
        self.on_status_change = Some(Callback::new(callback));
        self
    }
}

/// Reserve the final crop and fade from a decoded miniature.
pub fn blur_up_image<M>(props: impl IntoValue<BlurUpImageProps, M>) -> Element {
    let props: Value<BlurUpImageProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let w = move || size(data.with(|p| p.width), 320.0);
        let h = move || {
            data.with(|p| {
                p.height.filter(|h| h.is_finite() && *h > 0.0).unwrap_or_else(|| {
                    let image_ratio = p
                        .image
                        .as_ref()
                        .or(p.thumb_preview.as_ref())
                        .or(p.placeholder.as_ref())
                        .map(EffectRaster::aspect)
                        .unwrap_or(1.5);
                    w() / size(p.aspect_ratio.unwrap_or(image_ratio), 1.5)
                })
            })
        };
        let preview = move || data.with(|p| p.thumb_preview.clone().or_else(|| p.placeholder.clone()));
        let status = move || {
            data.with(|p| {
                if p.status == EffectImageStatus::Error {
                    p.status
                } else if p.image.is_some() {
                    EffectImageStatus::Ready
                } else {
                    EffectImageStatus::Loading
                }
            })
        };
        let ready = move || status() == EffectImageStatus::Ready;
        let phase = tween(ready, || fade_seconds(0.3), false);
        let initialized = Signal::new(false);
        let notify = move |status| {
            source.now(|p| {
                if let Some(notify) = &p.on_status_change {
                    notify.call(status);
                }
            })
        };
        gui::component::on_mounted(move || {
            initialized.set(true);
            notify(gui::untrack(status));
        });
        gui::watch(status, move |status, _| notify(*status));
        let opacity = move || if ready() && initialized.get() { phase() } else { 0.0 };
        picture("blur-up-image", move || data.with(|p| p.alt.clone()))
            .width(w)
            .height(h)
            .overflow(Overflow::Hidden)
            .background(move || data.with(|p| p.paper.unwrap_or_else(|| c.get().inset)))
            .aria_busy(move || status() == EffectImageStatus::Loading)
            .child(show(
                move || opacity() < 1.0 && preview().is_some(),
                move || {
                    div()
                        .position(Position::Absolute)
                        .left(0.0)
                        .top(0.0)
                        .child(show(
                            move || data.with(|p| p.tone == BlurUpTone::Color),
                            move || photo(preview, w, h, || 1.0),
                        ))
                        .child(show(
                            move || data.with(|p| p.tone != BlurUpTone::Color),
                            move || {
                                canvas(move || {
                                    data.with(|p| {
                                        let Some(frame) = preview() else { return Vec::new() };
                                        let grid = grid(w(), h(), None, p.pixel_size);
                                        let ink = p.ink.unwrap_or_else(|| c.get().fg_subtle);
                                        let paper = p.paper.unwrap_or_else(|| c.get().inset);
                                        raster_cells(&frame, grid, |v, x, y| {
                                            let light = if p.tone == BlurUpTone::Dithered {
                                                if v >= threshold_for(p.algorithm, x, y, 0) {
                                                    1.0
                                                } else {
                                                    0.0
                                                }
                                            } else {
                                                v
                                            };
                                            ink.mix_oklab(paper, light)
                                        })
                                    })
                                })
                                .width(w)
                                .height(h)
                                .aria_hidden(true)
                            },
                        ))
                },
            ))
            .child(div().position(Position::Absolute).left(0.0).top(0.0).child(photo(
                move || data.with(|p| p.image.clone()),
                w,
                h,
                opacity,
            )))
            .child(show(
                move || status() == EffectImageStatus::Error,
                move || {
                    image_error(
                        "blur-up-image-error",
                        move || data.with(|p| p.error_text.clone()),
                        move || data.with(|p| p.retry_label.clone()),
                        move || data.with(|p| p.on_retry.is_some()),
                        move || {
                            source.now(|p| {
                                if let Some(retry) = &p.on_retry {
                                    retry.call(());
                                }
                            })
                        },
                    )
                },
            ))
    })
    .into_element()
}
