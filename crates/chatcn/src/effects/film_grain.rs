//! Overlay a steady or pausable photographic grain pattern.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::denoise_placeholder::canvas_grid;
use super::dissolve_transition::grain_at;
use super::line_draw_reveal::{elapsed, pause, pixel_count, size, unit, visible};
use crate::data::parts::canvas;
use crate::theme::use_chatcn;
use gui::{Bind, Color, PathBuilder, div, text_bound};

/// Compositing look of the grain.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FilmGrainBlend {
    /// Contrast-oriented light and dark grain.
    #[default]
    Overlay,
    /// Gentler tonal changes.
    SoftLight,
    /// Stronger dots over the ground.
    Normal,
}

/// Draw the grain over a caller-owned surface, keeping its own content interactive.
pub fn film_grain_with<M>(
    props: impl IntoValue<FilmGrainProps, M>,
    content: impl Fn() -> Element + Clone + 'static,
) -> Element {
    let props = props.into_value();
    once::component(move || {
        let props = props.clone();
        let data = Computed::new(move || crate::read(&props));
        grain(data, content()).into_element()
    })
    .into_element()
}
fn grain(data: Computed<FilmGrainProps>, content: Element) -> gui::Div {
    let c = use_chatcn();
    let paused = once::use_model(data.with_untracked(|p| p.paused.clone()));
    let w = move || size(data.with(|p| p.width), 350.0);
    let h = move || size(data.with(|p| p.height), 170.0);
    let animate = move || data.with(|p| p.animated && unit(p.intensity) > 0.0) && !crate::motion::reduced();
    let time = elapsed(
        move || animate() && data.with(|p| !p.offscreen) && visible() && !paused.get().unwrap_or(false),
        42,
    );
    let phase = Computed::new(move || if animate() { pixel_count(time() * 24.0) } else { 0 });
    div()
        .named("film-grain")
        .width(w)
        .height(h)
        .position(Position::Relative)
        .overflow(Overflow::Hidden)
        .background(move || c.get().card)
        .child(content)
        .child(
            canvas(move || {
                data.with(|p| {
                    let (cols, rows, dx, dy) = canvas_grid(w(), h(), f32::from(p.grain_size.clamp(1, 3)), 30_000);
                    let time = phase.get();
                    let intensity = unit(p.intensity);
                    if intensity <= 0.0 {
                        return Vec::new();
                    }
                    let mut all = Vec::with_capacity(usize::from(cols).saturating_mul(usize::from(rows)));
                    let shift = u16::try_from(time % 61).unwrap_or(0);
                    let shift_y = u16::try_from(time.wrapping_mul(17) % 67).unwrap_or(0);
                    for y in 0..rows {
                        for x in 0..cols {
                            let tone = grain_at(x.wrapping_add(shift), y.wrapping_add(shift_y), 97);
                            let delta = tone - 0.5;
                            let weight = match p.blend {
                                FilmGrainBlend::Overlay => delta.abs() * 1.6,
                                FilmGrainBlend::SoftLight => delta.abs().powi(2) * 1.5,
                                FilmGrainBlend::Normal => delta.abs() * 2.0,
                            };
                            let ink = if delta >= 0.0 { Color::WHITE } else { Color::BLACK };
                            all.push(
                                PathBuilder::rect(f32::from(x) * dx, f32::from(y) * dy, dx, dy)
                                    .fill(ink.opacity(weight * intensity)),
                            );
                        }
                    }
                    all
                })
            })
            .position(Position::Absolute)
            .left(0.0)
            .top(0.0)
            .width(w)
            .height(h)
            .aria_hidden(true)
            .pass_through(),
        )
        .child(pause("film-grain-pause", paused, move || {
            animate() && data.with(|p| p.pause_control)
        }))
}

/// Inputs to [film_grain].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct FilmGrainProps {
    /// intensity.
    pub intensity: f32,
    /// grain size.
    pub grain_size: u8,
    /// blend.
    pub blend: FilmGrainBlend,
    /// animated.
    pub animated: bool,
    /// paused.
    pub paused: Bind<bool>,
    /// pause control.
    pub pause_control: bool,
    /// width.
    pub width: f32,
    /// height.
    pub height: f32,
    /// offscreen.
    pub offscreen: bool,
    /// caption.
    pub caption: String,
}

impl Default for FilmGrainProps {
    fn default() -> Self {
        Self {
            intensity: 0.10,
            grain_size: 1,
            blend: Default::default(),
            animated: Default::default(),
            paused: Default::default(),
            pause_control: true,
            width: 350.0,
            height: 170.0,
            offscreen: Default::default(),
            caption: Default::default(),
        }
    }
}

impl FilmGrainProps {
    /// Set intensity.
    #[must_use]
    pub fn intensity(mut self, value: f32) -> Self {
        self.intensity = value;
        self
    }

    /// Set grain size.
    #[must_use]
    pub fn grain_size(mut self, value: u8) -> Self {
        self.grain_size = value;
        self
    }

    /// Set blend.
    #[must_use]
    pub fn blend(mut self, value: FilmGrainBlend) -> Self {
        self.blend = value;
        self
    }

    /// Set animated.
    #[must_use]
    pub fn animated(mut self, value: bool) -> Self {
        self.animated = value;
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

    /// Set offscreen.
    #[must_use]
    pub fn offscreen(mut self, value: bool) -> Self {
        self.offscreen = value;
        self
    }

    /// Set caption.
    #[must_use]
    pub fn caption(mut self, value: String) -> Self {
        self.caption = value;
        self
    }
}

/// Overlay a steady or pausable photographic grain pattern.
pub fn film_grain<M>(props: impl IntoValue<FilmGrainProps, M>) -> Element {
    let props: Value<FilmGrainProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        grain(
            data,
            text_bound(move || data.with(|p| p.caption.clone()))
                .padding(16.0)
                .into_element(),
        )
    })
    .into_element()
}
