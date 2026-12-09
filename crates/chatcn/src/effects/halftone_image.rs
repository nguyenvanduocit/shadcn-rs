//! Sample a rotated print screen in round, square, or line marks.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::dither_image::{EffectImageInput, EffectImageView, frame_image};
use super::line_draw_reveal::{count_length, pixel_count, size};
use super::pixel_image::corrected;
use super::threshold_reveal::{RevealRenderer, photo};
use crate::data::parts::{canvas, stroke};
use crate::theme::use_chatcn;
use gui::component::show;
use gui::{Color, PathBuilder, div};

/// Shape of marks on the screen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HalftoneImageShape {
    /// Rounded dots.
    #[default]
    Round,
    /// Square dots.
    Square,
    /// Variable-width parallel lines.
    Line,
}

/// Provide halftone paint handling for halftone image shape.
pub(super) fn halftone_paint(view: EffectImageView, opts: impl Fn() -> HalftoneImageProps + 'static) -> Element {
    let c = use_chatcn();
    canvas(move || {
        let p = opts();
        view.data.with(|input| {
            let Some(frame) = &input.image else { return Vec::new() };
            let (w, h) = (view.width(), view.height());
            let extent = w.hypot(h);
            let pitch = size(p.cell_size, 6.0).max(extent / count_length(input.max_cells.clamp(1, 65_536)).sqrt());
            let n = u16::try_from(pixel_count((extent / pitch).ceil()))
                .unwrap_or(256)
                .clamp(1, 256);
            let (s, cost) = if p.angle.is_finite() {
                p.angle.to_radians().sin_cos()
            } else {
                (0.0, 1.0)
            };
            let t = c.get();
            let ink = input.ink.unwrap_or(t.fg);
            let paper = input.paper.unwrap_or(Color::TRANSPARENT);
            let mut all = vec![PathBuilder::rect(0.0, 0.0, w, h).fill(paper)];
            for i in 0..n {
                for j in 0..n {
                    let (u, v) = (f32::from(i) * pitch - extent * 0.5, f32::from(j) * pitch - extent * 0.5);
                    let (x, y) = (cost.mul_add(u, -s * v) + w * 0.5, s.mul_add(u, cost * v) + h * 0.5);
                    if !(0.0..w).contains(&x) || !(0.0..h).contains(&y) {
                        continue;
                    }
                    let (a, b) = (x / w, y / h);
                    let light = (frame.at(a, b)
                        + frame.at(a - pitch / (4.0 * w), b)
                        + frame.at(a + pitch / (4.0 * w), b)
                        + frame.at(a, b - pitch / (4.0 * h))
                        + frame.at(a, b + pitch / (4.0 * h)))
                        * 0.2;
                    let amount = 1.0 - corrected(light, p.contrast, p.brightness, p.invert != t.dark);
                    let r = pitch * 0.56 * amount.sqrt();
                    if r <= 0.04 {
                        continue;
                    }
                    let mark = match p.shape {
                        HalftoneImageShape::Round => PathBuilder::circle(x, y, r).fill(ink),
                        HalftoneImageShape::Square => {
                            PathBuilder::rect(x - r * 0.86, y - r * 0.86, r * 1.72, r * 1.72).fill(ink)
                        }
                        HalftoneImageShape::Line => {
                            let l = pitch * 0.5;
                            stroke(
                                PathBuilder::default()
                                    .move_to(x - cost * l, y - s * l)
                                    .line_to(x + cost * l, y + s * l),
                                ink,
                                pitch * amount,
                                None,
                            )
                        }
                    };
                    all.push(mark);
                }
            }
            all
        })
    })
    .width(move || view.width())
    .height(move || view.height())
    .aria_hidden(true)
    .into_element()
}

/// Inputs to [halftone_image].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct HalftoneImageProps {
    /// frame.
    pub frame: EffectImageInput,
    /// cell size.
    pub cell_size: f32,
    /// angle.
    pub angle: f32,
    /// shape.
    pub shape: HalftoneImageShape,
    /// contrast.
    pub contrast: f32,
    /// brightness.
    pub brightness: f32,
    /// invert.
    pub invert: bool,
    /// renderer.
    pub renderer: RevealRenderer,
}

impl Default for HalftoneImageProps {
    fn default() -> Self {
        Self {
            frame: Default::default(),
            cell_size: 6.0,
            angle: 45.0,
            shape: Default::default(),
            contrast: 1.1,
            brightness: Default::default(),
            invert: Default::default(),
            renderer: Default::default(),
        }
    }
}

impl HalftoneImageProps {
    /// Set frame.
    #[must_use]
    pub fn frame(mut self, value: EffectImageInput) -> Self {
        self.frame = value;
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

    /// Set shape.
    #[must_use]
    pub fn shape(mut self, value: HalftoneImageShape) -> Self {
        self.shape = value;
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

    /// Set invert.
    #[must_use]
    pub fn invert(mut self, value: bool) -> Self {
        self.invert = value;
        self
    }

    /// Set renderer.
    #[must_use]
    pub fn renderer(mut self, value: RevealRenderer) -> Self {
        self.renderer = value;
        self
    }
}

/// Sample a rotated print screen in round, square, or line marks.
pub fn halftone_image<M>(props: impl IntoValue<HalftoneImageProps, M>) -> Element {
    let props: Value<HalftoneImageProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let live = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let frame = Computed::new(move || data.with(|p| p.frame.clone()));
        frame_image(
            "halftone-image",
            frame,
            move || live.now(|p| p.frame.clone()),
            false,
            move |view| {
                div()
                    .width(move || view.width())
                    .height(move || view.height())
                    .child(show(
                        move || data.with(|p| p.renderer != RevealRenderer::Plain),
                        move || halftone_paint(view, move || data.get()),
                    ))
                    .child(show(
                        move || data.with(|p| p.renderer == RevealRenderer::Plain),
                        move || {
                            photo(
                                move || view.data.with(|p| p.image.clone()),
                                move || view.width(),
                                move || view.height(),
                                || 1.0,
                            )
                        },
                    ))
                    .into_element()
            },
        )
    })
    .into_element()
}
