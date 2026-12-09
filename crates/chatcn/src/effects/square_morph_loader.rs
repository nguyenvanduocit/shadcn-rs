//! Morph the model indicator through three silhouettes.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::unit;
use super::scanline_loader::{delayed, loading_name, rhythm};
use super::tile_flip_loader::LoaderSize;
use crate::data::parts::{canvas, rounded};
use crate::theme::use_chatcn;
use gui::component::show;
use gui::{Role, div};

fn silhouette(t: f32) -> (f32, f32, f32) {
    const FRAMES: [(f32, (f32, f32, f32)); 7] = [
        (0.0, (0.46, 0.46, 0.10)),
        (0.12, (0.46, 0.46, 0.10)),
        (0.32, (0.83, 0.25, 0.12)),
        (0.44, (0.83, 0.25, 0.12)),
        (0.66, (0.26, 0.84, 0.13)),
        (0.78, (0.26, 0.84, 0.13)),
        (1.0, (0.46, 0.46, 0.10)),
    ];
    for frames in FRAMES.windows(2) {
        if let [(a, from), (b, to)] = frames
            && t <= *b
        {
            let t = unit((t - a) / (b - a));
            let t = t * t * (3.0 - 2.0 * t);
            return (
                (to.0 - from.0).mul_add(t, from.0),
                (to.1 - from.1).mul_add(t, from.1),
                (to.2 - from.2).mul_add(t, from.2),
            );
        }
    }
    (0.46, 0.46, 0.10)
}

/// Inputs to [square_morph_loader].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct SquareMorphLoaderProps {
    /// size.
    pub size: LoaderSize,
    /// speed.
    pub speed: f32,
    /// paused.
    pub paused: bool,
    /// still.
    pub still: bool,
    /// label.
    pub label: String,
    /// pending.
    pub pending: bool,
    /// delay ms.
    pub delay_ms: u16,
    /// offscreen.
    pub offscreen: bool,
}

impl Default for SquareMorphLoaderProps {
    fn default() -> Self {
        Self {
            size: Default::default(),
            speed: 1.0,
            paused: Default::default(),
            still: Default::default(),
            label: "Loading".into(),
            pending: true,
            delay_ms: 300,
            offscreen: Default::default(),
        }
    }
}

impl SquareMorphLoaderProps {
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

/// Morph the model indicator through three silhouettes.
pub fn square_morph_loader<M>(props: impl IntoValue<SquareMorphLoaderProps, M>) -> Element {
    let props: Value<SquareMorphLoaderProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let n = move || data.with(|p| p.size.pixels());
        let appears = delayed(move || data.with(|p| p.pending), move || data.with(|p| p.delay_ms));
        let speed = move || data.with(|p| p.speed);
        let still = move || data.with(|p| p.still) || crate::motion::reduced();
        let time = rhythm(
            appears,
            move || data.with(|p| p.paused || p.offscreen),
            still,
            speed,
            24,
        );
        div().named("square-morph-loader").width(n).height(n).child(show(
            move || appears.get(),
            move || {
                div()
                    .width(n)
                    .height(n)
                    .role(move || {
                        if data.with(|p| p.label.is_empty()) {
                            Role::GenericContainer
                        } else {
                            Role::Image
                        }
                    })
                    .aria_label(loading_name(move || data.with(|p| p.label.clone())))
                    .child(
                        canvas(move || {
                            let t = if still() {
                                0.0
                            } else {
                                (time() * speed().max(0.0) / 2.4).rem_euclid(1.0)
                            };
                            let (w, h, r) = silhouette(t);
                            let n = n();
                            vec![
                                rounded((1.0 - w) * n * 0.5, (1.0 - h) * n * 0.5, w * n, h * n, r * n).fill(c.get().fg),
                            ]
                        })
                        .width(n)
                        .height(n)
                        .aria_hidden(true),
                    )
            },
        ))
    })
    .into_element()
}
