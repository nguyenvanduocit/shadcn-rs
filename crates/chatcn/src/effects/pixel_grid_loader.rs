//! Light a grid in a named pattern with a crisp trailing edge.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::dissolve_transition::grain_at;
use super::line_draw_reveal::{count_length, elapsed, picture, unit};
use super::scanline_loader::delayed;
use super::tile_flip_loader::LoaderSize;
use crate::data::parts::{canvas, rounded};
use crate::theme::use_chatcn;
use gui::component::show;
use gui::{Color, div};

/// How light advances through matrix cells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LoaderPattern {
    /// Alternating rows.
    #[default]
    Snake,
    /// Outer edges toward the center.
    Spiral,
    /// Columns in reading order.
    Sweep,
    /// Diagonal bands.
    Diagonal,
    /// Rings expanding from the center.
    Pulse,
    /// Columns dropping at staggered intervals.
    Rain,
    /// Stable coordinate permutation.
    Scatter,
    /// Circular sweep around the center.
    Orbit,
}

fn rank(pattern: LoaderPattern, x: u8, y: u8, n: u8) -> f32 {
    let count = f32::from(n);
    let edge = n.saturating_sub(1);
    let (u, v) = (f32::from(x) / count, f32::from(y) / count);
    match pattern {
        LoaderPattern::Snake => {
            (f32::from(y) * count + f32::from(if y % 2 == 0 { x } else { edge.saturating_sub(x) })) / (count * count)
        }
        LoaderPattern::Sweep => u,
        LoaderPattern::Diagonal => (u + v) * 0.5,
        LoaderPattern::Pulse => (u - 0.5 + 0.5 / count).abs().max((v - 0.5 + 0.5 / count).abs()) * 2.0,
        LoaderPattern::Rain => (v + grain_at(u16::from(x), 0, 41) * 0.65).rem_euclid(1.0),
        LoaderPattern::Scatter => grain_at(u16::from(x), u16::from(y), 31),
        LoaderPattern::Orbit => {
            (v - 0.5 + 0.5 / count)
                .atan2(u - 0.5 + 0.5 / count)
                .rem_euclid(std::f32::consts::TAU)
                / std::f32::consts::TAU
        }
        LoaderPattern::Spiral => {
            let ring = x.min(y).min(edge.saturating_sub(x)).min(edge.saturating_sub(y));
            let lo = ring;
            let hi = edge.saturating_sub(ring);
            let span = hi.saturating_sub(lo);
            let offset = if y == lo {
                x.saturating_sub(lo)
            } else if x == hi {
                span.saturating_add(y.saturating_sub(lo))
            } else if y == hi {
                span.saturating_mul(2).saturating_add(hi.saturating_sub(x))
            } else {
                span.saturating_mul(3).saturating_add(hi.saturating_sub(y))
            };
            let inside = count - f32::from(ring) * 2.0;
            (count * count - inside * inside + f32::from(offset)) / (count * count)
        }
    }
}
/// Provide light handling for loader pattern.
pub(super) fn light(pattern: LoaderPattern, x: u8, y: u8, n: u8, phase: f32) -> f32 {
    let rank = rank(pattern, x, y, n);
    let distance = (phase - rank).rem_euclid(1.0);
    let length = match pattern {
        LoaderPattern::Snake | LoaderPattern::Spiral => 0.26,
        LoaderPattern::Sweep | LoaderPattern::Diagonal => 0.34,
        _ => 0.40,
    };
    let tail = unit(1.0 - distance / length);
    0.12 + 0.88 * tail * tail
}
/// Provide matrix draw handling for loader pattern.
pub(super) fn matrix_draw(
    side: impl Fn() -> f32 + Copy + 'static,
    count: impl Fn() -> u8 + Copy + 'static,
    shade: impl Fn(u8, u8, u8) -> f32 + 'static,
    ink: impl Fn() -> Color + 'static,
) -> Element {
    canvas(move || {
        let n = count();
        let pitch = (side() / f32::from(n)).floor().max(1.0);
        let s = (pitch - 1.0).max(1.0);
        let offset = (side() - pitch * f32::from(n)) * 0.5;
        let mut cells = Vec::with_capacity(usize::from(n).saturating_pow(2));
        let ink = ink();
        for y in 0..n {
            for x in 0..n {
                cells.push(
                    rounded(
                        offset + f32::from(x) * pitch,
                        offset + f32::from(y) * pitch,
                        s,
                        s,
                        (s * 0.19).min(2.0),
                    )
                    .fill(ink.opacity(shade(x, y, n))),
                );
            }
        }
        cells
    })
    .width(side)
    .height(side)
    .aria_hidden(true)
    .into_element()
}

/// Inputs to [pixel_grid_loader].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct PixelGridLoaderProps {
    /// pattern.
    pub pattern: LoaderPattern,
    /// grid.
    pub grid: u8,
    /// size.
    pub size: LoaderSize,
    /// speed.
    pub speed: f32,
    /// paused.
    pub paused: bool,
    /// still.
    pub still: bool,
    /// rtl.
    pub rtl: bool,
    /// label.
    pub label: String,
    /// pending.
    pub pending: bool,
    /// delay ms.
    pub delay_ms: u16,
    /// offscreen.
    pub offscreen: bool,
}

impl Default for PixelGridLoaderProps {
    fn default() -> Self {
        Self {
            pattern: Default::default(),
            grid: 4,
            size: Default::default(),
            speed: 1.0,
            paused: Default::default(),
            still: Default::default(),
            rtl: Default::default(),
            label: "Loading".into(),
            pending: true,
            delay_ms: Default::default(),
            offscreen: Default::default(),
        }
    }
}

impl PixelGridLoaderProps {
    /// Set pattern.
    #[must_use]
    pub fn pattern(mut self, value: LoaderPattern) -> Self {
        self.pattern = value;
        self
    }

    /// Set grid.
    #[must_use]
    pub fn grid(mut self, value: u8) -> Self {
        self.grid = value;
        self
    }

    /// Set size.
    #[must_use]
    pub fn size(mut self, value: LoaderSize) -> Self {
        self.size = value;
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

    /// Set rtl.
    #[must_use]
    pub fn rtl(mut self, value: bool) -> Self {
        self.rtl = value;
        self
    }

    /// Set label.
    #[must_use]
    pub fn label(mut self, value: String) -> Self {
        self.label = value;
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

/// Light a grid in a named pattern with a crisp trailing edge.
pub fn pixel_grid_loader<M>(props: impl IntoValue<PixelGridLoaderProps, M>) -> Element {
    let props: Value<PixelGridLoaderProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let side = move || {
            data.with(|p| match p.size {
                LoaderSize::Xs => 14.0,
                LoaderSize::Sm => 18.0,
                _ => p.size.pixels(),
            })
        };
        let count = move || data.with(|p| p.grid.clamp(3, 8));
        let shown = delayed(move || data.with(|p| p.pending), move || data.with(|p| p.delay_ms));
        let still = move || data.with(|p| p.still) || crate::motion::reduced();
        let time = elapsed(
            move || {
                shown.get()
                    && !still()
                    && super::line_draw_reveal::visible()
                    && data.with(|p| !p.paused && !p.offscreen && p.speed.is_finite() && p.speed > 0.0)
            },
            32,
        );
        let phase = Computed::new(move || {
            if still() {
                0.44
            } else {
                let n = count_length(usize::from(count()).saturating_pow(2)).max(1.0);
                ((time() * data.with(|p| p.speed) / 2.0).rem_euclid(1.0) * n).floor() / n
            }
        });
        div().named("pixel-grid-loader").width(side).height(side).child(show(
            move || shown.get(),
            move || {
                picture("pixel-grid-loader-pattern", move || data.with(|p| p.label.clone()))
                    .width(side)
                    .height(side)
                    .child(matrix_draw(
                        side,
                        count,
                        move |x, y, n| {
                            data.with(|p| {
                                let x = if p.rtl {
                                    n.saturating_sub(1).saturating_sub(x)
                                } else {
                                    x
                                };
                                light(p.pattern, x, y, n, phase.get())
                            })
                        },
                        move || c.get().fg,
                    ))
            },
        ))
    })
    .into_element()
}
