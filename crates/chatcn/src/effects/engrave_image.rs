//! Draw an image as shaped ink strokes and cross-hatching.

use super::line_draw_reveal::pixel_count;
use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::{picture, size, unit};
use super::pixel_image::{EffectImageStatus, EffectRaster, corrected};
use crate::data::parts::{canvas, stroke};
use crate::theme::use_chatcn;
use gui::component::{dynamic_view, show};
use gui::{Callback, Color, Figure, Interaction, PathBuilder, div, image, text_bound};

fn engrave(p: &EngraveImageProps, width: f32, height: f32, ink: Color) -> Vec<Figure> {
    let Some(image) = &p.image else { return Vec::new() };
    let count = p
        .lines
        .unwrap_or_else(|| u16::try_from(pixel_count(height / 5.0)).unwrap_or(64))
        .clamp(1, 240);
    let samples = u16::try_from(p.max_pixels.checked_div(u32::from(count)).unwrap_or(1))
        .unwrap_or(240)
        .clamp(2, 240);
    let reach = width.hypot(height);
    let pitch = reach / f32::from(count);
    let theta = if p.angle.is_finite() { p.angle.to_radians() } else { 0.0 };
    let mut output = Vec::new();
    for pass in 0..if p.cross { 2_u8 } else { 1_u8 } {
        let angle = theta + f32::from(pass) * std::f32::consts::FRAC_PI_2;
        let (sin, cos) = angle.sin_cos();
        for row in 0..count {
            let y = f32::from(row) * pitch - reach * 0.5;
            let mut previous = None;
            for col in 0..=samples {
                let x = f32::from(col) / f32::from(samples) * reach - reach * 0.5;
                let px = cos.mul_add(x, -sin * y) + width * 0.5;
                let py = sin.mul_add(x, cos * y) + height * 0.5;
                if !(0.0..=width).contains(&px) || !(0.0..=height).contains(&py) {
                    previous = None;
                    continue;
                }
                let (u, v) = (px / width, py / height);
                let softened =
                    (image.at(u, v) + image.at(u, v + pitch / height) + image.at(u, v - pitch / height)) / 3.0;
                let deflect = (0.5 - softened) * pitch * unit(p.relief);
                let point = (px - sin * deflect, py + cos * deflect);
                let light = corrected(image.at(u, v), p.contrast, p.brightness, p.invert);
                let threshold = if pass == 0 {
                    unit(p.threshold) + 0.45
                } else {
                    unit(p.threshold) * 0.62
                };
                let weight = unit((threshold - light) / threshold.max(0.01));
                if let Some((a, b)) = previous
                    && weight > 0.02
                {
                    output.push(stroke(
                        PathBuilder::default().move_to(a, b).line_to(point.0, point.1),
                        ink,
                        (weight * pitch * if pass == 0 { 0.68 } else { 0.4 }).max(0.15),
                        None,
                    ));
                }
                previous = Some(point);
            }
        }
    }
    output
}
#[derive(Clone, Debug, PartialEq)]
struct Original(gui::ImageSource);
impl Eq for Original {}

/// Inputs to [engrave_image].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct EngraveImageProps {
    /// image.
    pub image: Option<EffectRaster>,
    /// alt.
    pub alt: String,
    /// lines.
    pub lines: Option<u16>,
    /// angle.
    pub angle: f32,
    /// relief.
    pub relief: f32,
    /// cross.
    pub cross: bool,
    /// ink.
    pub ink: Option<Color>,
    /// paper.
    pub paper: Option<Color>,
    /// contrast.
    pub contrast: f32,
    /// brightness.
    pub brightness: f32,
    /// threshold.
    pub threshold: f32,
    /// invert.
    pub invert: bool,
    /// reveal.
    pub reveal: bool,
    /// width.
    pub width: f32,
    /// height.
    pub height: f32,
    /// max pixels.
    pub max_pixels: u32,
    /// status.
    pub status: EffectImageStatus,
    /// on status change.
    pub on_status_change: Option<Callback<EffectImageStatus>>,
}

impl Default for EngraveImageProps {
    fn default() -> Self {
        Self {
            image: Default::default(),
            alt: Default::default(),
            lines: Default::default(),
            angle: Default::default(),
            relief: 0.5,
            cross: true,
            ink: Default::default(),
            paper: Default::default(),
            contrast: 1.1,
            brightness: Default::default(),
            threshold: 0.5,
            invert: Default::default(),
            reveal: Default::default(),
            width: 320.0,
            height: 220.0,
            max_pixels: 1_500_000,
            status: Default::default(),
            on_status_change: Default::default(),
        }
    }
}

impl EngraveImageProps {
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

    /// Set lines.
    #[must_use]
    pub fn lines(mut self, value: Option<u16>) -> Self {
        self.lines = value;
        self
    }

    /// Set angle.
    #[must_use]
    pub fn angle(mut self, value: f32) -> Self {
        self.angle = value;
        self
    }

    /// Set relief.
    #[must_use]
    pub fn relief(mut self, value: f32) -> Self {
        self.relief = value;
        self
    }

    /// Set cross.
    #[must_use]
    pub fn cross(mut self, value: bool) -> Self {
        self.cross = value;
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

    /// Set contrast.
    #[must_use]
    pub fn contrast(mut self, value: f32) -> Self {
        self.contrast = value;
        self
    }

    /// Set brightness.
    #[must_use]
    pub fn brightness(mut self, value: f32) -> Self {
        self.brightness = value;
        self
    }

    /// Set threshold.
    #[must_use]
    pub fn threshold(mut self, value: f32) -> Self {
        self.threshold = value;
        self
    }

    /// Set invert.
    #[must_use]
    pub fn invert(mut self, value: bool) -> Self {
        self.invert = value;
        self
    }

    /// Set reveal.
    #[must_use]
    pub fn reveal(mut self, value: bool) -> Self {
        self.reveal = value;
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

    /// Set max pixels.
    #[must_use]
    pub fn max_pixels(mut self, value: u32) -> Self {
        self.max_pixels = value;
        self
    }

    /// Set status.
    #[must_use]
    pub fn status(mut self, value: EffectImageStatus) -> Self {
        self.status = value;
        self
    }

    /// Set the on status change callback.
    #[must_use]
    pub fn on_status_change(mut self, callback: impl Fn(EffectImageStatus) + 'static) -> Self {
        self.on_status_change = Some(Callback::new(callback));
        self
    }
}

/// Draw an image as shaped ink strokes and cross-hatching.
pub fn engrave_image<M>(props: impl IntoValue<EngraveImageProps, M>) -> Element {
    let props: Value<EngraveImageProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let i = Interaction::new();
        let width = move || size(data.with(|p| p.width), 320.0);
        let height = move || size(data.with(|p| p.height), 220.0);
        let status = move || {
            data.with(|p| {
                if p.image.is_some() {
                    EffectImageStatus::Ready
                } else {
                    p.status
                }
            })
        };
        let notify = move |status| {
            source.now(|p| {
                if let Some(notify) = &p.on_status_change {
                    notify.call(status);
                }
            })
        };
        gui::component::on_mounted(move || notify(gui::untrack(status)));
        gui::watch(status, move |status, _| notify(*status));
        let original =
            Computed::new(move || data.with(|p| p.image.as_ref().and_then(EffectRaster::original).map(Original)));
        let show_original = move || data.with(|p| p.reveal) && (i.hovered() || i.focused() || i.pressed());
        picture("engrave-image", move || data.with(|p| p.alt.clone()))
            .width(width)
            .height(height)
            .background(move || data.with(|p| p.paper.unwrap_or_else(|| c.get().bg)))
            .overflow(Overflow::Hidden)
            .aria_busy(move || status() == EffectImageStatus::Loading)
            .interaction(i)
            .focusable()
            .tab_stop(move || data.with(|p| p.reveal && p.image.is_some()))
            .child(show(
                move || status() == EffectImageStatus::Ready,
                move || {
                    canvas(move || data.with(|p| engrave(p, width(), height(), p.ink.unwrap_or_else(|| c.get().fg))))
                        .width(width)
                        .height(height)
                        .aria_hidden(true)
                        .animation(crate::motion::fade_in(crate::motion::DISCLOSE))
                },
            ))
            .child(show(show_original, move || {
                div()
                    .position(Position::Absolute)
                    .top(0.0)
                    .left(0.0)
                    .aria_hidden(true)
                    .animation(crate::motion::fade_in(crate::motion::FAST))
                    .child(dynamic_view(
                        move || original.get(),
                        move |frame| {
                            frame
                                .as_ref()
                                .map(|frame| image(frame.0.clone()).width(width).height(height))
                        },
                    ))
            }))
            .child(show(
                move || status() != EffectImageStatus::Ready,
                move || {
                    div().padding(12.0).child(text_bound(move || {
                        if status() == EffectImageStatus::Error {
                            "Image unavailable".into()
                        } else {
                            "Loading image…".into()
                        }
                    }))
                },
            ))
    })
    .into_element()
}
