//! Render a fixed-size ASCII wave with a pausable clock.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::ascii_video::{glyph, text_grid};
use super::dissolve_transition::grain_at;
use super::line_draw_reveal::{count_float, pause, size, unit};
use super::scanline_loader::{delayed, rhythm};
use crate::observability::parts::col;
use crate::theme::use_chatcn;
use gui::component::show;
use gui::{Bind, Role, div, text_bound};

/// Pattern used by an ASCII waiting field.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AsciiWavePattern {
    /// A wave travelling diagonally.
    #[default]
    Swell,
    /// Circles expanding from the center.
    Ripple,
    /// Long bands moving horizontally.
    Tide,
    /// Grain with a slowly moving envelope.
    Noise,
}

/// Inputs to [ascii_wave_loader].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct AsciiWaveLoaderProps {
    /// label.
    pub label: String,
    /// aria label.
    pub aria_label: String,
    /// extra.
    pub extra: String,
    /// cols.
    pub cols: u16,
    /// rows.
    pub rows: u16,
    /// pattern.
    pub pattern: AsciiWavePattern,
    /// ramp.
    pub ramp: String,
    /// tick ms.
    pub tick_ms: u16,
    /// speed.
    pub speed: f32,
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
    /// font size.
    pub font_size: f32,
    /// rtl.
    pub rtl: bool,
}

impl Default for AsciiWaveLoaderProps {
    fn default() -> Self {
        Self {
            label: "Starting sandbox".into(),
            aria_label: "Loading".into(),
            extra: Default::default(),
            cols: 48,
            rows: 12,
            pattern: Default::default(),
            ramp: " .,:-=+*#%@".into(),
            tick_ms: 60,
            speed: 1.0,
            seed: 5,
            still: 1.5,
            delay_ms: 300,
            paused: Default::default(),
            pause_control: true,
            pending: true,
            offscreen: Default::default(),
            font_size: 10.0,
            rtl: Default::default(),
        }
    }
}

impl AsciiWaveLoaderProps {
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

    /// Set cols.
    #[must_use]
    pub fn cols(mut self, value: u16) -> Self {
        self.cols = value;
        self
    }

    /// Set rows.
    #[must_use]
    pub fn rows(mut self, value: u16) -> Self {
        self.rows = value;
        self
    }

    /// Set pattern.
    #[must_use]
    pub fn pattern(mut self, value: AsciiWavePattern) -> Self {
        self.pattern = value;
        self
    }

    /// Set ramp.
    #[must_use]
    pub fn ramp(mut self, value: String) -> Self {
        self.ramp = value;
        self
    }

    /// Set tick ms.
    #[must_use]
    pub fn tick_ms(mut self, value: u16) -> Self {
        self.tick_ms = value;
        self
    }

    /// Set speed.
    #[must_use]
    pub fn speed(mut self, value: f32) -> Self {
        self.speed = value;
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

    /// Set font size.
    #[must_use]
    pub fn font_size(mut self, value: f32) -> Self {
        self.font_size = value;
        self
    }

    /// Set rtl.
    #[must_use]
    pub fn rtl(mut self, value: bool) -> Self {
        self.rtl = value;
        self
    }
}

/// Render a fixed-size ASCII wave with a pausable clock.
pub fn ascii_wave_loader<M>(props: impl IntoValue<AsciiWaveLoaderProps, M>) -> Element {
    let props: Value<AsciiWaveLoaderProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let paused = once::use_model(data.with_untracked(|p| p.paused.clone()));
        let shown = delayed(move || data.with(|p| p.pending), move || data.with(|p| p.delay_ms));
        let tick = move || data.with(|p| p.tick_ms.clamp(25, 1_000));
        let speed = move || data.with(|p| p.speed);
        let elapsed = rhythm(
            shown,
            move || paused.get().unwrap_or(false) || data.with(|p| p.offscreen),
            || false,
            speed,
            25,
        );
        let beat = Computed::new(move || {
            let tick = f32::from(tick()) / 1_000.0;
            (elapsed() / tick).floor() * tick
        });
        let cols = move || data.with(|p| p.cols.clamp(1, 200));
        let rows = move || data.with(|p| p.rows.clamp(1, 100));
        let font = move || size(data.with(|p| p.font_size), 10.0);
        let art = Computed::new(move || {
            data.with(|p| {
                let t = if crate::motion::reduced() {
                    p.still
                } else {
                    beat.get() * speed()
                };
                let ramp = p.ramp.chars().collect::<Vec<_>>();
                text_grid(cols(), rows(), |x, y| {
                    let u = f32::from(x) / f32::from(cols());
                    let u = if p.rtl { 1.0 - u } else { u };
                    let v = f32::from(y) / f32::from(rows());
                    let angle = match p.pattern {
                        AsciiWavePattern::Swell => u * 17.0 + v * 9.0,
                        AsciiWavePattern::Ripple => (u - 0.5).hypot(v - 0.5) * 36.0,
                        AsciiWavePattern::Tide => v * 14.0 + (u * 5.0).sin() * 1.7,
                        AsciiWavePattern::Noise => grain_at(x, y, p.seed) * 17.0,
                    };
                    let value = (angle - t * 2.6 + count_float(p.seed % 73) * 0.19).sin() * 0.5 + 0.5;
                    glyph(&ramp, unit(value))
                })
            })
        });
        col(6.0)
            .named("ascii-wave-loader")
            .position(Position::Relative)
            .min_width(move || font() * 0.6 * f32::from(cols()))
            .min_height(move || font() * f32::from(rows()) + 22.0)
            .child(show(
                move || shown.get(),
                move || {
                    div()
                        .position(Position::Relative)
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
                        .child(
                            text_bound(move || art.get())
                                .named("ascii-wave-loader-field")
                                .font_family(move || c.mono())
                                .text_size(font)
                                .line_height(move || LineHeight::Px(font()))
                                .aria_hidden(true),
                        )
                        .child(text_bound(move || data.with(|p| p.label.clone())))
                        .child(text_bound(move || data.with(|p| p.extra.clone())))
                        .child(pause("ascii-wave-loader-pause", paused, move || {
                            data.with(|p| p.pause_control) && !crate::motion::reduced()
                        }))
                },
            ))
    })
    .into_element()
}
