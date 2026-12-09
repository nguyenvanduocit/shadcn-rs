//! Animate an ordered screen of halftone dots.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::{count_float, count_length, pause, pixel_count, size, unit};
use super::scanline_loader::{delayed, rhythm};
use crate::data::parts::canvas;
use crate::observability::parts::col;
use crate::theme::use_chatcn;
use gui::component::show;
use gui::{Bind, Color, PathBuilder, Role, div, text_bound};

/// Motion of the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HalftoneMode {
    /// A pair of crossing waves.
    #[default]
    Swell,
    /// Concentric pulses.
    Pulse,
    /// Parallel bands.
    Drift,
}

/// Inputs to [halftone_loader].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct HalftoneLoaderProps {
    /// label.
    pub label: String,
    /// aria label.
    pub aria_label: String,
    /// extra.
    pub extra: String,
    /// mode.
    pub mode: HalftoneMode,
    /// cell size.
    pub cell_size: f32,
    /// angle.
    pub angle: f32,
    /// wave.
    pub wave: f32,
    /// range.
    pub range: (f32, f32),
    /// ink.
    pub ink: Option<Color>,
    /// paper.
    pub paper: Option<Color>,
    /// speed.
    pub speed: f32,
    /// fps.
    pub fps: u8,
    /// seed.
    pub seed: u32,
    /// still.
    pub still: f32,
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
    /// max points.
    pub max_points: usize,
}

impl Default for HalftoneLoaderProps {
    fn default() -> Self {
        Self {
            label: "Rendering preview".into(),
            aria_label: "Loading".into(),
            extra: Default::default(),
            mode: Default::default(),
            cell_size: 10.0,
            angle: 45.0,
            wave: 6.0,
            range: (0.04, 0.42),
            ink: Default::default(),
            paper: Default::default(),
            speed: 1.0,
            fps: 30,
            seed: 2,
            still: 2.0,
            delay_ms: 300,
            paused: Default::default(),
            pause_control: true,
            pending: true,
            offscreen: Default::default(),
            width: 360.0,
            height: 180.0,
            max_points: 12_000,
        }
    }
}

impl HalftoneLoaderProps {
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

    /// Set mode.
    #[must_use]
    pub fn mode(mut self, value: HalftoneMode) -> Self {
        self.mode = value;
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

    /// Set wave.
    #[must_use]
    pub fn wave(mut self, value: f32) -> Self {
        self.wave = value;
        self
    }

    /// Set range.
    #[must_use]
    pub fn range(mut self, value: (f32, f32)) -> Self {
        self.range = value;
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

    /// Set max points.
    #[must_use]
    pub fn max_points(mut self, value: usize) -> Self {
        self.max_points = value;
        self
    }
}

/// Animate an ordered screen of halftone dots.
pub fn halftone_loader<M>(props: impl IntoValue<HalftoneLoaderProps, M>) -> Element {
    let props: Value<HalftoneLoaderProps> = props.into_value();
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
            24,
        );
        let tick = Computed::new(move || {
            let fps = f32::from(data.with(|p| p.fps.clamp(1, 30)));
            (time() * fps).floor() / fps
        });
        div()
            .named("halftone-loader")
            .width(w)
            .height(h)
            .position(Position::Relative)
            .child(show(
                move || shown.get(),
                move || {
                    div()
                        .width(w)
                        .height(h)
                        .position(Position::Relative)
                        .overflow(Overflow::Hidden)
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
                        .background(move || data.with(|p| p.paper.unwrap_or(Color::TRANSPARENT)))
                        .child(
                            canvas(move || {
                                data.with(|p| {
                                    let extent = w().hypot(h());
                                    let cell = size(p.cell_size, 10.0)
                                        .max(extent / count_length(p.max_points.clamp(4, 36_864)).sqrt());
                                    let steps = u16::try_from(pixel_count((extent / cell).ceil()))
                                        .unwrap_or(192)
                                        .clamp(1, 192);
                                    let (sin, cos) = if p.angle.is_finite() {
                                        p.angle.to_radians().sin_cos()
                                    } else {
                                        (0.0, 1.0)
                                    };
                                    let t = if crate::motion::reduced() {
                                        p.still
                                    } else {
                                        tick.get() * p.speed
                                    };
                                    let wave = size(p.wave, 6.0) * std::f32::consts::TAU;
                                    let phase = count_float(p.seed % 1021) * 0.21;
                                    let a = unit(p.range.0.min(p.range.1));
                                    let b = unit(p.range.0.max(p.range.1));
                                    let ink = p.ink.unwrap_or_else(|| c.get().gray.get(600));
                                    let mut figures = Vec::new();
                                    for r in 0..steps {
                                        for col in 0..steps {
                                            let (x, y) = (
                                                f32::from(col) * cell - extent * 0.5,
                                                f32::from(r) * cell - extent * 0.5,
                                            );
                                            let (u, v) = (
                                                cos.mul_add(x, -sin * y) + w() * 0.5,
                                                sin.mul_add(x, cos * y) + h() * 0.5,
                                            );
                                            if u < 0.0 || v < 0.0 || u > w() || v > h() {
                                                continue;
                                            }
                                            let value = match p.mode {
                                                HalftoneMode::Pulse => {
                                                    (x.hypot(y) / h() * wave - t * 2.1 + phase).cos()
                                                }
                                                HalftoneMode::Drift => (y / h() * wave - t * 1.85 + phase).sin(),
                                                HalftoneMode::Swell => {
                                                    ((y + x * 0.47) / h() * wave + phase - t * 1.6).sin() * 0.65
                                                        + (x / h() * wave * 0.64 + t * 1.3).cos() * 0.35
                                                }
                                            };
                                            let coverage = (b - a).mul_add(value * 0.5 + 0.5, a);
                                            let r = cell * (coverage / std::f32::consts::PI).sqrt();
                                            if r > 0.0 {
                                                figures.push(PathBuilder::circle(u, v, r).fill(ink));
                                            }
                                        }
                                    }
                                    figures
                                })
                            })
                            .width(w)
                            .height(h)
                            .aria_hidden(true),
                        )
                        .child(
                            col(3.0)
                                .position(Position::Absolute)
                                .top(move || h() * 0.4)
                                .left(move || w() * 0.22)
                                .width(move || w() * 0.56)
                                .padding(8.0)
                                .background(move || c.get().bg.opacity(0.88))
                                .child(text_bound(move || data.with(|p| p.label.clone())).text_align(TextAlign::Center))
                                .child(
                                    text_bound(move || data.with(|p| p.extra.clone())).text_align(TextAlign::Center),
                                ),
                        )
                        .child(pause("halftone-loader-pause", paused, move || {
                            data.with(|p| p.pause_control) && !crate::motion::reduced()
                        }))
                },
            ))
    })
    .into_element()
}
