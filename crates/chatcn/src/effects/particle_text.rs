//! Gather dots into words and let the pointer displace them.

use super::line_draw_reveal::count_length;
use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::{picture, size, tween};
use super::particle_image::{scatter, settle_curve};
use super::pixel_font::{PixelFace, layout_pixel_text};
use crate::data::parts::canvas;
use crate::theme::use_chatcn;
use gui::{Color, PathBuilder, Signal};

/// Inputs to [particle_text].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct ParticleTextProps {
    /// text.
    pub text: String,
    /// density.
    pub density: f32,
    /// dot.
    pub dot: f32,
    /// radius.
    pub radius: f32,
    /// settle.
    pub settle: f32,
    /// intro.
    pub intro: bool,
    /// ink.
    pub ink: Option<Color>,
}

impl Default for ParticleTextProps {
    fn default() -> Self {
        Self {
            text: Default::default(),
            density: 3.0,
            dot: 1.6,
            radius: 72.0,
            settle: 0.6,
            intro: true,
            ink: Default::default(),
        }
    }
}

impl ParticleTextProps {
    /// Set text.
    #[must_use]
    pub fn text(mut self, value: String) -> Self {
        self.text = value;
        self
    }

    /// Set density.
    #[must_use]
    pub fn density(mut self, value: f32) -> Self {
        self.density = value;
        self
    }

    /// Set dot.
    #[must_use]
    pub fn dot(mut self, value: f32) -> Self {
        self.dot = value;
        self
    }

    /// Set radius.
    #[must_use]
    pub fn radius(mut self, value: f32) -> Self {
        self.radius = value;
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

    /// Set ink.
    #[must_use]
    pub fn ink(mut self, value: Option<Color>) -> Self {
        self.ink = value;
        self
    }
}

/// Gather dots into words and let the pointer displace them.
pub fn particle_text<M>(props: impl IntoValue<ParticleTextProps, M>) -> Element {
    let props: Value<ParticleTextProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let layout = Computed::new(move || data.with(|p| layout_pixel_text(&p.text, PixelFace::Lcd, 1, true, 2)));
        let cell = move || size(data.with(|p| p.density), 3.0);
        let w = move || count_length(layout.with(|l| l.width)) * cell();
        let h = move || count_length(layout.with(|l| l.height)) * cell();
        let noise = Signal::new(Vec::new());
        let count = move || layout.with(|l| l.lit.len());
        gui::component::on_mounted(move || noise.set(scatter(gui::untrack(count))));
        gui::watch(count, move |n, _| noise.set(scatter(*n)));
        let pointer = Signal::new(None::<(f32, f32)>);
        let last = Signal::new(None::<(f32, f32)>);
        let phase = tween(
            move || data.with(|p| p.text.clone()),
            move || data.with(|p| if p.intro { size(p.settle, 0.6) } else { 0.0 }),
            true,
        );
        let release = tween(
            move || pointer.with(Option::is_none),
            move || size(data.with(|p| p.settle), 0.6),
            false,
        );
        picture("particle-text", move || data.with(|p| p.text.clone()))
            .width(w)
            .height(h)
            .on_pointer_move(move |ev| {
                if !gui::untrack(crate::motion::reduced) {
                    let at = (ev.x - ev.bounds.x, ev.y - ev.bounds.y);
                    last.set(Some(at));
                    pointer.set(Some(at));
                }
            })
            .on_hover(move |inside| {
                if !inside {
                    pointer.set(None);
                }
            })
            .child(
                canvas(move || {
                    let t = settle_curve(phase());
                    let still = crate::motion::reduced();
                    let pos = if still {
                        None
                    } else {
                        pointer.get().or_else(|| last.get())
                    };
                    let force = if pointer.with(Option::is_some) {
                        1.0
                    } else {
                        1.0 - settle_curve(release())
                    };
                    let pitch = cell();
                    let ink = data.with(|p| p.ink.unwrap_or_else(|| c.get().fg));
                    let r = data.with(|p| size(p.dot, 1.6)) * 0.5;
                    let radius = data.with(|p| size(p.radius, 72.0));
                    layout.with(|layout| {
                        noise.with(|noise| {
                            layout
                                .lit
                                .iter()
                                .enumerate()
                                .map(|(i, &(x, y))| {
                                    let mut x = (count_length(x) + 0.5) * pitch;
                                    let mut y = (count_length(y) + 0.5) * pitch;
                                    let (a, b) = noise.get(i).copied().unwrap_or_default();
                                    x += a * w() * (1.0 - t);
                                    y += b * h() * (1.0 - t);
                                    if let Some((a, b)) = pos {
                                        let (dx, dy) = (x - a, y - b);
                                        let distance = dx.hypot(dy);
                                        if distance > 0.001 && distance < radius {
                                            let push = (radius - distance) * force * 0.46 / distance;
                                            x += dx * push;
                                            y += dy * push;
                                        }
                                    }
                                    PathBuilder::circle(x, y, r).fill(ink)
                                })
                                .collect()
                        })
                    })
                })
                .width(w)
                .height(h)
                .aria_hidden(true),
            )
    })
    .into_element()
}
