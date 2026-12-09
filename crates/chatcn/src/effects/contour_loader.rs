//! Trace slow contour lines behind a delayed loading caption.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::contour_field::{ContourFieldProps, contour_field};
use super::line_draw_reveal::{count_float, pause, size, unit};
use super::pixel_image::EffectRaster;
use super::scanline_loader::{delayed, rhythm};
use crate::observability::parts::col;
use crate::theme::use_chatcn;
use gui::component::show;
use gui::{Bind, Color, Role, div, text_bound};

/// Inputs to [contour_loader].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct ContourLoaderProps {
    /// label.
    pub label: String,
    /// aria label.
    pub aria_label: String,
    /// extra.
    pub extra: String,
    /// levels.
    pub levels: u8,
    /// index every.
    pub index_every: u8,
    /// grid.
    pub grid: u16,
    /// scale.
    pub scale: f32,
    /// speed.
    pub speed: f32,
    /// fps.
    pub fps: u8,
    /// seed.
    pub seed: u32,
    /// still.
    pub still: f32,
    /// stroke.
    pub stroke: Option<Color>,
    /// index stroke.
    pub index_stroke: Option<Color>,
    /// clear label.
    pub clear_label: bool,
    /// delay ms.
    pub delay_ms: u16,
    /// paused.
    pub paused: Bind<bool>,
    /// pause control.
    pub pause_control: bool,
    /// pending.
    pub pending: bool,
    /// offscreen.
    pub offscreen: bool,
    /// width.
    pub width: f32,
    /// height.
    pub height: f32,
}

impl Default for ContourLoaderProps {
    fn default() -> Self {
        Self {
            label: "Preparing terrain".into(),
            aria_label: "Loading".into(),
            extra: Default::default(),
            levels: 9,
            index_every: 4,
            grid: 96,
            scale: 2.4,
            speed: 1.0,
            fps: 24,
            seed: 3,
            still: 8.0,
            stroke: Default::default(),
            index_stroke: Default::default(),
            clear_label: true,
            delay_ms: 300,
            paused: Default::default(),
            pause_control: true,
            pending: true,
            offscreen: Default::default(),
            width: 360.0,
            height: 180.0,
        }
    }
}

impl ContourLoaderProps {
    /// Set label.
    #[must_use]
    pub fn label(mut self, value: String) -> Self {
        self.label = value;
        self
    }

    /// Set aria label.
    #[must_use]
    pub fn aria_label(mut self, value: String) -> Self {
        self.aria_label = value;
        self
    }

    /// Set extra.
    #[must_use]
    pub fn extra(mut self, value: String) -> Self {
        self.extra = value;
        self
    }

    /// Set levels.
    #[must_use]
    pub fn levels(mut self, value: u8) -> Self {
        self.levels = value;
        self
    }

    /// Set index every.
    #[must_use]
    pub fn index_every(mut self, value: u8) -> Self {
        self.index_every = value;
        self
    }

    /// Set grid.
    #[must_use]
    pub fn grid(mut self, value: u16) -> Self {
        self.grid = value;
        self
    }

    /// Set scale.
    #[must_use]
    pub fn scale(mut self, value: f32) -> Self {
        self.scale = value;
        self
    }

    /// Set speed.
    #[must_use]
    pub fn speed(mut self, value: f32) -> Self {
        self.speed = value;
        self
    }

    /// Set fps.
    #[must_use]
    pub fn fps(mut self, value: u8) -> Self {
        self.fps = value;
        self
    }

    /// Set seed.
    #[must_use]
    pub fn seed(mut self, value: u32) -> Self {
        self.seed = value;
        self
    }

    /// Set still.
    #[must_use]
    pub fn still(mut self, value: f32) -> Self {
        self.still = value;
        self
    }

    /// Set stroke.
    #[must_use]
    pub fn stroke(mut self, value: Option<Color>) -> Self {
        self.stroke = value;
        self
    }

    /// Set index stroke.
    #[must_use]
    pub fn index_stroke(mut self, value: Option<Color>) -> Self {
        self.index_stroke = value;
        self
    }

    /// Set clear label.
    #[must_use]
    pub fn clear_label(mut self, value: bool) -> Self {
        self.clear_label = value;
        self
    }

    /// Set delay ms.
    #[must_use]
    pub fn delay_ms(mut self, value: u16) -> Self {
        self.delay_ms = value;
        self
    }

    /// Set paused.
    #[must_use]
    pub fn paused(mut self, value: Bind<bool>) -> Self {
        self.paused = value;
        self
    }

    /// Set pause control.
    #[must_use]
    pub fn pause_control(mut self, value: bool) -> Self {
        self.pause_control = value;
        self
    }

    /// Set pending.
    #[must_use]
    pub fn pending(mut self, value: bool) -> Self {
        self.pending = value;
        self
    }

    /// Set offscreen.
    #[must_use]
    pub fn offscreen(mut self, value: bool) -> Self {
        self.offscreen = value;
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
}

/// Trace slow contour lines behind a delayed loading caption.
pub fn contour_loader<M>(props: impl IntoValue<ContourLoaderProps, M>) -> Element {
    let props: Value<ContourLoaderProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let w = move || size(data.with(|p| p.width), 360.0);
        let h = move || size(data.with(|p| p.height), 180.0);
        let paused = once::use_model(data.with_untracked(|p| p.paused.clone()));
        let shown = delayed(move || data.with(|p| p.pending), move || data.with(|p| p.delay_ms));
        let speed = move || data.with(|p| p.speed);
        let time = rhythm(
            shown,
            move || paused.get().unwrap_or(false) || data.with(|p| p.offscreen),
            || false,
            speed,
            32,
        );
        let tick = Computed::new(move || {
            let hz = f32::from(data.with(|p| p.fps.clamp(1, 30)));
            (time() * hz).floor() / hz
        });
        let terrain = Computed::new(move || {
            data.with(|p| {
                let t = if crate::motion::reduced() { p.still } else { tick.get() };
                let t = t * p.speed;
                let seed = count_float(p.seed % 4093) * 0.15;
                EffectRaster::grayscale(p.grid.clamp(8, 192), p.grid.clamp(8, 192), |x, y| {
                    let x = x * size(p.scale, 2.4);
                    let y = y * size(p.scale, 2.4);
                    unit(
                        0.5 + 0.24 * (x * 2.3 + (y * 3.1 + seed + t * 0.37).sin()).sin()
                            + 0.19 * (x - y * 2.7 - t * 0.2).cos(),
                    )
                })
            })
        });
        div()
            .named("contour-loader")
            .position(Position::Relative)
            .width(w)
            .height(h)
            .child(show(
                move || shown.get(),
                move || {
                    div()
                        .position(Position::Relative)
                        .width(w)
                        .height(h)
                        .role(Role::Status)
                        .aria_label(move || {
                            Some(data.with(|p| {
                                if p.label.is_empty() {
                                    p.aria_label.clone()
                                } else {
                                    p.label.clone()
                                }
                            }))
                        })
                        .child(contour_field(move || {
                            data.with(|p| {
                                ContourFieldProps::default()
                                    .image(terrain.get())
                                    .label(String::new())
                                    .width(w())
                                    .aspect_ratio(w() / h())
                                    .levels(p.levels)
                                    .index_every(p.index_every)
                                    .resolution(p.grid)
                                    .ink(p.stroke.or(p.index_stroke))
                            })
                        }))
                        .child(
                            col(4.0)
                                .position(Position::Absolute)
                                .left(move || w() * 0.22)
                                .top(move || h() * 0.40)
                                .width(move || w() * 0.56)
                                .padding(8.0)
                                .radius(move || c.get().radius.md)
                                .background(move || {
                                    if data.with(|p| p.clear_label && !p.label.is_empty()) {
                                        c.get().bg.opacity(0.88)
                                    } else {
                                        Color::TRANSPARENT
                                    }
                                })
                                .child(text_bound(move || data.with(|p| p.label.clone())).text_align(TextAlign::Center))
                                .child(
                                    text_bound(move || data.with(|p| p.extra.clone())).text_align(TextAlign::Center),
                                ),
                        )
                        .child(pause("contour-loader-pause", paused, move || {
                            data.with(|p| p.pause_control) && !crate::motion::reduced()
                        }))
                },
            ))
    })
    .into_element()
}
