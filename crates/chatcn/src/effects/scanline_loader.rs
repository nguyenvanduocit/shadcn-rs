//! Sweep a scan band through a reserved frame.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::{elapsed, size, unit, visible};
use crate::theme::use_chatcn;
use gui::component::show;
use gui::{Role, Signal, clock, div, text_bound};
use std::time::Duration;

/// Direction of the sweep.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScanDirection {
    /// Top to bottom.
    #[default]
    Down,
    /// Bottom to top.
    Up,
}

/// Provide delayed handling for scan direction.
pub(super) fn delayed(
    pending: impl Fn() -> bool + Clone + 'static,
    delay: impl Fn() -> u16 + Clone + 'static,
) -> Signal<bool> {
    let shown = Signal::new(false);
    let since = Signal::new(None::<Duration>);
    let timer = Signal::new(None::<clock::TimerId>);
    let arm = move |on: bool, delay: u16| {
        if let Some(id) = timer.get_untracked() {
            clock::cancel(id);
            timer.set(None);
        }
        let commit = move || {
            since.set(on.then(clock::current_time));
            shown.set(on);
            timer.set(None);
        };
        if on == shown.get_untracked() {
            return;
        }
        let wait = if on {
            Duration::from_millis(u64::from(delay))
        } else {
            let elapsed = since
                .get_untracked()
                .map_or(Duration::ZERO, |since| clock::current_time().saturating_sub(since));
            Duration::from_millis(400).saturating_sub(elapsed)
        };
        if wait.is_zero() {
            commit();
        } else {
            timer.set(Some(clock::after(wait, commit)));
        }
    };
    let p = pending.clone();
    let d = delay.clone();
    gui::component::on_mounted(move || arm(gui::untrack(p), gui::untrack(d)));
    gui::watch(move || (pending(), delay()), move |(on, delay), _| arm(*on, *delay));
    shown
}

/// Provide rhythm handling for scan direction.
pub(super) fn rhythm(
    shown: Signal<bool>,
    paused: impl Fn() -> bool + Clone + 'static,
    forced: impl Fn() -> bool + Clone + 'static,
    speed: impl Fn() -> f32 + Clone + 'static,
    tick: u64,
) -> impl Fn() -> f32 + Copy {
    let seconds = elapsed(
        move || {
            shown.get()
                && visible()
                && !crate::motion::reduced()
                && !paused()
                && !forced()
                && speed().is_finite()
                && speed() > 0.0
        },
        tick,
    );
    move || seconds()
}

/// Provide loading name handling for scan direction.
pub(super) fn loading_name(f: impl Fn() -> String + Clone + 'static) -> impl Fn() -> Option<String> + Clone {
    move || {
        let s = f();
        (!s.is_empty()).then_some(s)
    }
}

/// Inputs to [scanline_loader].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct ScanlineLoaderProps {
    /// aspect ratio.
    pub aspect_ratio: f32,
    /// width.
    pub width: f32,
    /// lines.
    pub lines: bool,
    /// direction.
    pub direction: ScanDirection,
    /// speed.
    pub speed: f32,
    /// paused.
    pub paused: bool,
    /// still.
    pub still: bool,
    /// label.
    pub label: String,
    /// caption.
    pub caption: String,
    /// pending.
    pub pending: bool,
    /// delay ms.
    pub delay_ms: u16,
    /// offscreen.
    pub offscreen: bool,
}

impl Default for ScanlineLoaderProps {
    fn default() -> Self {
        Self {
            aspect_ratio: 1.3333334,
            width: 320.0,
            lines: true,
            direction: Default::default(),
            speed: 1.0,
            paused: Default::default(),
            still: Default::default(),
            label: "Loading".into(),
            caption: Default::default(),
            pending: true,
            delay_ms: 300,
            offscreen: Default::default(),
        }
    }
}

impl ScanlineLoaderProps {
    /// Set aspect ratio.
    #[must_use]
    pub fn aspect_ratio(mut self, value: f32) -> Self {
        self.aspect_ratio = value;
        self
    }

    /// Set width.
    #[must_use]
    pub fn width(mut self, value: f32) -> Self {
        self.width = value;
        self
    }

    /// Set lines.
    #[must_use]
    pub fn lines(mut self, value: bool) -> Self {
        self.lines = value;
        self
    }

    /// Set direction.
    #[must_use]
    pub fn direction(mut self, value: ScanDirection) -> Self {
        self.direction = value;
        self
    }

    /// Set speed.
    #[must_use]
    pub fn speed(mut self, value: f32) -> Self {
        self.speed = value;
        self
    }

    /// Set paused.
    #[must_use]
    pub fn paused(mut self, value: bool) -> Self {
        self.paused = value;
        self
    }

    /// Set still.
    #[must_use]
    pub fn still(mut self, value: bool) -> Self {
        self.still = value;
        self
    }

    /// Set label.
    #[must_use]
    pub fn label(mut self, value: String) -> Self {
        self.label = value;
        self
    }

    /// Set caption.
    #[must_use]
    pub fn caption(mut self, value: String) -> Self {
        self.caption = value;
        self
    }

    /// Set pending.
    #[must_use]
    pub fn pending(mut self, value: bool) -> Self {
        self.pending = value;
        self
    }

    /// Set delay ms.
    #[must_use]
    pub fn delay_ms(mut self, value: u16) -> Self {
        self.delay_ms = value;
        self
    }

    /// Set offscreen.
    #[must_use]
    pub fn offscreen(mut self, value: bool) -> Self {
        self.offscreen = value;
        self
    }
}

/// Sweep a scan band through a reserved frame.
pub fn scanline_loader<M>(props: impl IntoValue<ScanlineLoaderProps, M>) -> Element {
    let props: Value<ScanlineLoaderProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let w = move || size(data.with(|p| p.width), 320.0);
        let h = move || w() / size(data.with(|p| p.aspect_ratio), 4.0 / 3.0);
        let appears = delayed(move || data.with(|p| p.pending), move || data.with(|p| p.delay_ms));
        let off = move || data.with(|p| p.paused || p.offscreen);
        let still = move || data.with(|p| p.still);
        let speed = move || data.with(|p| p.speed);
        let time = rhythm(appears, off, still, speed, 24);
        let band = Computed::new(move || {
            if still() || crate::motion::reduced() {
                return 0.42;
            }
            let raw = (time() * speed().max(0.0) / 2.6).rem_euclid(1.0);
            let t = unit(raw / 0.72);
            let t = t * t * (3.0 - 2.0 * t);
            if data.with(|p| p.direction == ScanDirection::Up) {
                1.18 - 1.42 * t
            } else {
                -0.24 + 1.42 * t
            }
        });
        div()
            .named("scanline-loader")
            .width(w)
            .height(h)
            .position(Position::Relative)
            .child(show(
                move || appears.get(),
                move || {
                    div()
                        .width(w)
                        .height(h)
                        .position(Position::Relative)
                        .overflow(Overflow::Hidden)
                        .role(move || {
                            data.with(|p| {
                                if p.caption.is_empty() && !p.label.is_empty() {
                                    Role::Image
                                } else {
                                    Role::GenericContainer
                                }
                            })
                        })
                        .aria_label(loading_name(move || {
                            data.with(|p| {
                                if p.caption.is_empty() {
                                    p.label.clone()
                                } else {
                                    String::new()
                                }
                            })
                        }))
                        .background(move || c.get().inset)
                        .radius(move || c.get().radius.md)
                        .child(
                            crate::data::parts::canvas(move || {
                                if !data.with(|p| p.lines) {
                                    return Vec::new();
                                }
                                let mut y = 0.0;
                                let mut lines = Vec::new();
                                while y < h() && lines.len() < 512 {
                                    lines.push(
                                        gui::PathBuilder::rect(0.0, y, w(), 1.0).fill(c.get().border.opacity(0.46)),
                                    );
                                    y += 4.0;
                                }
                                lines
                            })
                            .width(w)
                            .height(h)
                            .aria_hidden(true),
                        )
                        .child(
                            div()
                                .position(Position::Absolute)
                                .top(move || h() * band.get())
                                .height(move || h() * 0.22)
                                .width(w)
                                .background(move || c.get().fg.opacity(0.15))
                                .aria_hidden(true),
                        )
                        .child(
                            text_bound(move || data.with(|p| p.caption.clone()))
                                .position(Position::Absolute)
                                .left(12.0)
                                .bottom(12.0),
                        )
                },
            ))
    })
    .into_element()
}
