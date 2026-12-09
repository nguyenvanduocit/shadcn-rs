//! Gather a raster image into individually shaded dots.

use crate::observability::parts::narrow;
use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::{picture, size, tween, unit};
use super::pixel_font::PixelDot;
use super::pixel_image::{EffectImageStatus, EffectRaster, grid};
use crate::data::parts::canvas;
use crate::theme::use_chatcn;
use gui::component::show;
use gui::{Callback, PathBuilder, div, text_bound};

/// Provide settle curve handling for this component.
pub(super) fn settle_curve(t: f32) -> f32 {
    if t >= 1.0 {
        1.0
    } else {
        let x = 8.0 * unit(t);
        1.0 - (1.0 + x) * (-x).exp()
    }
}

/// Provide scatter handling for this component.
pub(super) fn scatter(count: usize) -> Vec<(f32, f32)> {
    (0..count)
        .map(|_| {
            let x = narrow(gui::random::unit()) - 0.5;
            let y = narrow(gui::random::unit()) - 0.5;
            (x, y)
        })
        .collect()
}

/// Inputs to [particle_image].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct ParticleImageProps {
    /// image.
    pub image: Option<EffectRaster>,
    /// alt.
    pub alt: String,
    /// columns.
    pub columns: u16,
    /// shape.
    pub shape: PixelDot,
    /// max dot.
    pub max_dot: f32,
    /// settle.
    pub settle: f32,
    /// intro.
    pub intro: bool,
    /// play key.
    pub play_key: u64,
    /// status.
    pub status: EffectImageStatus,
    /// width.
    pub width: f32,
    /// height.
    pub height: f32,
    /// on status change.
    pub on_status_change: Option<Callback<EffectImageStatus>>,
}

impl Default for ParticleImageProps {
    fn default() -> Self {
        Self {
            image: Default::default(),
            alt: Default::default(),
            columns: 72,
            shape: PixelDot::Round,
            max_dot: 0.92,
            settle: 1.2,
            intro: true,
            play_key: Default::default(),
            status: Default::default(),
            width: 360.0,
            height: 220.0,
            on_status_change: Default::default(),
        }
    }
}

impl ParticleImageProps {
    /// Set image.
    #[must_use]
    pub fn image(mut self, value: Option<EffectRaster>) -> Self {
        self.image = value;
        self
    }

    /// Set alt.
    #[must_use]
    pub fn alt(mut self, value: String) -> Self {
        self.alt = value;
        self
    }

    /// Set columns.
    #[must_use]
    pub fn columns(mut self, value: u16) -> Self {
        self.columns = value;
        self
    }

    /// Set shape.
    #[must_use]
    pub fn shape(mut self, value: PixelDot) -> Self {
        self.shape = value;
        self
    }

    /// Set max dot.
    #[must_use]
    pub fn max_dot(mut self, value: f32) -> Self {
        self.max_dot = value;
        self
    }

    /// Set settle.
    #[must_use]
    pub fn settle(mut self, value: f32) -> Self {
        self.settle = value;
        self
    }

    /// Set intro.
    #[must_use]
    pub fn intro(mut self, value: bool) -> Self {
        self.intro = value;
        self
    }

    /// Set play key.
    #[must_use]
    pub fn play_key(mut self, value: u64) -> Self {
        self.play_key = value;
        self
    }

    /// Set status.
    #[must_use]
    pub fn status(mut self, value: EffectImageStatus) -> Self {
        self.status = value;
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
    pub fn height(mut self, value: f32) -> Self {
        self.height = value;
        self
    }

    /// Set the on status change callback.
    #[must_use]
    pub fn on_status_change(mut self, callback: impl Fn(EffectImageStatus) + 'static) -> Self {
        self.on_status_change = Some(Callback::new(callback));
        self
    }
}

/// Gather a raster image into individually shaded dots.
pub fn particle_image<M>(props: impl IntoValue<ParticleImageProps, M>) -> Element {
    let props: Value<ParticleImageProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let dimensions = move || data.with(|p| (size(p.width, 360.0), size(p.height, 220.0)));
        let status = move || {
            data.with(|p| {
                if p.image.is_some() {
                    EffectImageStatus::Ready
                } else {
                    p.status
                }
            })
        };
        let notify = move |s| {
            source.now(|p| {
                if let Some(call) = &p.on_status_change {
                    call.call(s);
                }
            })
        };
        gui::component::on_mounted(move || notify(gui::untrack(status)));
        gui::watch(status, move |s, _| notify(*s));
        let input = Computed::new(move || data.with(|p| (p.image.clone(), p.play_key)));
        let phase = tween(
            move || input.get(),
            move || data.with(|p| if p.intro { size(p.settle, 1.2) } else { 0.0 }),
            true,
        );
        let spread = gui::Signal::new(Vec::new());
        let count = move || {
            let (w, h) = dimensions();
            let (x, y, _, _) = grid(w, h, Some(data.with(|p| p.columns)), 8.0);
            usize::from(x).saturating_mul(usize::from(y))
        };
        gui::component::on_mounted(move || spread.set(scatter(gui::untrack(count))));
        gui::watch(count, move |count, _| spread.set(scatter(*count)));
        let dots = Computed::new(move || {
            let (w, h) = dimensions();
            let (cols, rows, dx, dy) = grid(w, h, Some(data.with(|p| p.columns)), 8.0);
            input.with(|(frame, _)| {
                frame
                    .as_ref()
                    .map(|frame| {
                        (0..rows)
                            .flat_map(|y| {
                                (0..cols).map(move |x| {
                                    (
                                        f32::from(x) * dx + dx * 0.5,
                                        f32::from(y) * dy + dy * 0.5,
                                        frame.cell(x, y, cols, rows),
                                        dx.min(dy),
                                    )
                                })
                            })
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default()
            })
        });
        picture("particle-image", move || data.with(|p| p.alt.clone()))
            .width(move || dimensions().0)
            .height(move || dimensions().1)
            .overflow(Overflow::Hidden)
            .aria_busy(move || status() == EffectImageStatus::Loading)
            .background(move || c.get().bg)
            .child(
                canvas(move || {
                    let (w, h) = dimensions();
                    let tokens = c.get();
                    let t = settle_curve(phase());
                    dots.with(|dots| {
                        spread.with(|spread| {
                            data.with(|p| {
                                dots.iter()
                                    .enumerate()
                                    .filter_map(|(i, &(x, y, v, cell))| {
                                        let v = if tokens.dark { v } else { 1.0 - v };
                                        let r = v.sqrt() * unit(p.max_dot) * cell * 0.5;
                                        if r < 0.12 {
                                            return None;
                                        }
                                        let noise = spread.get(i).copied().unwrap_or_default();
                                        let x0 = (noise.0 * 0.75 + 0.5) * w;
                                        let y0 = (noise.1 * 0.75 + 0.5) * h;
                                        let x = (x - x0).mul_add(t, x0);
                                        let y = (y - y0).mul_add(t, y0);
                                        let path = if p.shape == PixelDot::Round {
                                            PathBuilder::circle(x, y, r)
                                        } else {
                                            PathBuilder::rect(x - r, y - r, 2.0 * r, 2.0 * r)
                                        };
                                        Some(path.fill(tokens.fg))
                                    })
                                    .collect()
                            })
                        })
                    })
                })
                .width(move || dimensions().0)
                .height(move || dimensions().1)
                .aria_hidden(true),
            )
            .child(show(
                move || status() != EffectImageStatus::Ready,
                move || {
                    div()
                        .position(Position::Absolute)
                        .top(10.0)
                        .left(10.0)
                        .child(text_bound(move || {
                            if status() == EffectImageStatus::Error {
                                "Image unavailable · check the source".into()
                            } else {
                                "Loading image…".into()
                            }
                        }))
                },
            ))
    })
    .into_element()
}
