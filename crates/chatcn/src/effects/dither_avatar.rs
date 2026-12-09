//! Print a persona's portrait and indicate presence by color and shape.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::dither_image::{DitherImageProps, EffectImageInput, EffectImageView, ImageDither, dither_paint};
use super::halftone_image::{HalftoneImageProps, halftone_paint};
use super::line_draw_reveal::{picture, size};
use super::pixel_image::EffectRaster;
use crate::data::parts::{canvas, stroke};
use crate::theme::use_chatcn;
use gui::component::{dynamic_view, show};
use gui::{Color, PathBuilder, div, text_bound};

/// Portrait print technique.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DitherAvatarLook {
    /// Dithered print.
    #[default]
    Dither,
    /// Screened dots.
    Halftone,
}
/// Edge shape of the portrait.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AvatarPrintShape {
    /// Circular portrait.
    #[default]
    Circle,
    /// Squared portrait.
    Square,
}
/// Presence of a persona.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AvatarPresence {
    /// Available.
    Online,
    /// Do not disturb.
    Busy,
    /// Away from the session.
    Away,
    /// Offline.
    #[default]
    Offline,
}
impl AvatarPresence {
    fn word(self) -> &'static str {
        match self {
            Self::Online => "online",
            Self::Busy => "busy",
            Self::Away => "away",
            Self::Offline => "offline",
        }
    }
}

fn initials(name: &str) -> String {
    let mut words = name.split_whitespace();
    let first = words.next().and_then(|word| word.chars().find(|c| c.is_alphanumeric()));
    let second = words
        .next_back()
        .and_then(|word| word.chars().find(|c| c.is_alphanumeric()));
    first.into_iter().chain(second).flat_map(char::to_uppercase).collect()
}

/// Inputs to [dither_avatar].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct DitherAvatarProps {
    /// image.
    pub image: Option<EffectRaster>,
    /// name.
    pub name: String,
    /// alt.
    pub alt: Option<String>,
    /// size.
    pub size: f32,
    /// look.
    pub look: DitherAvatarLook,
    /// algorithm.
    pub algorithm: ImageDither,
    /// shape.
    pub shape: AvatarPrintShape,
    /// status.
    pub status: Option<AvatarPresence>,
    /// ring.
    pub ring: bool,
    /// ink.
    pub ink: Option<Color>,
    /// paper.
    pub paper: Option<Color>,
}

impl Default for DitherAvatarProps {
    fn default() -> Self {
        Self {
            image: Default::default(),
            name: Default::default(),
            alt: Default::default(),
            size: 40.0,
            look: Default::default(),
            algorithm: Default::default(),
            shape: Default::default(),
            status: Default::default(),
            ring: Default::default(),
            ink: Default::default(),
            paper: Default::default(),
        }
    }
}

impl DitherAvatarProps {
    /// Set image.
    #[must_use]
    pub fn image(mut self, value: Option<EffectRaster>) -> Self {
        self.image = value;
        self
    }

    /// Set name.
    #[must_use]
    pub fn name(mut self, value: String) -> Self {
        self.name = value;
        self
    }

    /// Set alt.
    #[must_use]
    pub fn alt(mut self, value: Option<String>) -> Self {
        self.alt = value;
        self
    }

    /// Set size.
    #[must_use]
    pub fn size(mut self, value: f32) -> Self {
        self.size = value;
        self
    }

    /// Set look.
    #[must_use]
    pub fn look(mut self, value: DitherAvatarLook) -> Self {
        self.look = value;
        self
    }

    /// Set algorithm.
    #[must_use]
    pub fn algorithm(mut self, value: ImageDither) -> Self {
        self.algorithm = value;
        self
    }

    /// Set shape.
    #[must_use]
    pub fn shape(mut self, value: AvatarPrintShape) -> Self {
        self.shape = value;
        self
    }

    /// Set status.
    #[must_use]
    pub fn status(mut self, value: Option<AvatarPresence>) -> Self {
        self.status = value;
        self
    }

    /// Set ring.
    #[must_use]
    pub fn ring(mut self, value: bool) -> Self {
        self.ring = value;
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
}

/// Print a persona's portrait and indicate presence by color and shape.
pub fn dither_avatar<M>(props: impl IntoValue<DitherAvatarProps, M>) -> Element {
    let props: Value<DitherAvatarProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let n = move || data.with(|p| size(p.size, 40.0).clamp(24.0, 96.0));
        let base = Computed::new(move || {
            data.with(|p| EffectImageInput {
                image: p.image.clone(),
                alt: p.alt.clone().unwrap_or_else(|| p.name.clone()),
                width: n(),
                height: Some(n()),
                ink: p.ink,
                paper: p.paper,
                ..EffectImageInput::default()
            })
        });
        let view = EffectImageView { data: base };
        let name = move || {
            data.with(|p| {
                let spoken = p.alt.as_deref().unwrap_or(&p.name);
                p.status
                    .map_or_else(|| spoken.to_owned(), |status| format!("{spoken}, {}", status.word()))
            })
        };
        picture("dither-avatar", name)
            .width(n)
            .height(n)
            .child(
                div()
                    .width(n)
                    .height(n)
                    .overflow(Overflow::Hidden)
                    .position(Position::Relative)
                    .radius(move || {
                        if data.with(|p| p.shape == AvatarPrintShape::Circle) {
                            n() * 0.5
                        } else {
                            c.get().radius.md
                        }
                    })
                    .border(move || if data.with(|p| p.ring) { 2.0 } else { 0.0 })
                    .border_color(move || c.get().accent)
                    .background(move || data.with(|p| p.paper.unwrap_or_else(|| c.get().fill_active)))
                    .child(
                        text_bound(move || data.with(|p| initials(&p.name)))
                            .aria_hidden(true)
                            .font_weight(600)
                            .text_size(move || n() * 0.35)
                            .width(n)
                            .height(n)
                            .line_height(move || LineHeight::Px(n()))
                            .text_align(TextAlign::Center),
                    )
                    .child(show(
                        move || base.with(|p| p.image.is_some()),
                        move || {
                            div()
                                .position(Position::Absolute)
                                .left(0.0)
                                .top(0.0)
                                .width(n)
                                .height(n)
                                .aria_hidden(true)
                                .animation(crate::motion::fade_in(crate::motion::DISCLOSE))
                                .child(dynamic_view(
                                    move || data.with(|p| p.look),
                                    move |look| match look {
                                        DitherAvatarLook::Dither => dither_paint(view, move || {
                                            DitherImageProps::default()
                                                .frame(base.get())
                                                .algorithm(data.with(|p| p.algorithm))
                                                .pixel_size(2.0)
                                        }),
                                        DitherAvatarLook::Halftone => halftone_paint(view, move || {
                                            HalftoneImageProps::default().frame(base.get()).cell_size(3.0)
                                        }),
                                    },
                                ))
                        },
                    )),
            )
            .child(show(
                move || data.with(|p| p.status.is_some()),
                move || {
                    canvas(move || {
                        let t = c.get();
                        let n = n();
                        let x = n * 0.80;
                        let r = (n * 0.115).max(3.5);
                        let status = data.with(|p| p.status.unwrap_or_default());
                        let mut dots = vec![PathBuilder::circle(x, x, r + 2.0).fill(t.bg)];
                        let ink = match status {
                            AvatarPresence::Online => t.status.green.fg,
                            AvatarPresence::Busy => t.status.red.fg,
                            AvatarPresence::Away => t.status.amber.fg,
                            AvatarPresence::Offline => t.fg_muted,
                        };
                        let shape = PathBuilder::circle(x, x, r);
                        if status == AvatarPresence::Offline {
                            dots.push(stroke(shape, ink, 1.4, None));
                        } else {
                            dots.push(shape.fill(ink));
                        }
                        if status == AvatarPresence::Busy {
                            dots.push(PathBuilder::rect(x - r * 0.60, x - 0.75, r * 1.2, 1.5).fill(t.bg));
                        }
                        if status == AvatarPresence::Away {
                            dots.push(PathBuilder::circle(x, x, r * 0.29).fill(t.bg));
                        }
                        dots
                    })
                    .position(Position::Absolute)
                    .left(0.0)
                    .top(0.0)
                    .width(n)
                    .height(n)
                    .aria_hidden(true)
                    .pass_through()
                },
            ))
    })
    .into_element()
}
