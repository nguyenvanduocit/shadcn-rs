//! Fill a decorative ramp using an ordered threshold field.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::denoise_placeholder::canvas_grid;
use super::dither_progress_placeholder::threshold_for;
use super::dither_video::DitherAlgorithm;
use super::line_draw_reveal::{size, unit};
use crate::data::parts::canvas;
use crate::theme::use_chatcn;
use gui::{Color, PathBuilder, div, text_bound};

/// Coordinates used to evaluate the ramp.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DitherGradientKind {
    /// Along a direction in the plane.
    #[default]
    Linear,
    /// Outward from an origin.
    Radial,
    /// Around an origin, starting at the specified angle.
    Conic,
}

/// Coverage at one normalized point.
#[must_use]
pub fn gradient_coverage(kind: DitherGradientKind, angle: f32, center: (f32, f32), point: (f32, f32)) -> f32 {
    let radians = if angle.is_finite() { angle.to_radians() } else { 0.0 };
    let (x, y) = point;
    match kind {
        DitherGradientKind::Linear => {
            let (s, c) = radians.sin_cos();
            unit(((x - 0.5) * s - (y - 0.5) * c) / (s.abs() + c.abs()).max(0.0001) + 0.5)
        }
        DitherGradientKind::Radial => {
            let (cx, cy) = (unit(center.0), unit(center.1));
            unit((x - cx).hypot(y - cy) / (cx.max(1.0 - cx).hypot(cy.max(1.0 - cy))).max(0.0001))
        }
        DitherGradientKind::Conic => {
            ((x - unit(center.0)).atan2(unit(center.1) - y) - radians).rem_euclid(std::f32::consts::TAU)
                / std::f32::consts::TAU
        }
    }
}

/// Draw the decorative gradient underneath a caller-owned element.
pub fn dither_gradient_with<M>(
    props: impl IntoValue<DitherGradientProps, M>,
    content: impl Fn() -> Element + Clone + 'static,
) -> Element {
    let props = props.into_value();
    once::component(move || {
        let props = props.clone();
        let data = Computed::new(move || crate::read(&props));
        gradient(data, content()).into_element()
    })
    .into_element()
}

fn gradient(data: Computed<DitherGradientProps>, content: Element) -> gui::Div {
    let c = use_chatcn();
    let w = move || size(data.with(|p| p.width), 360.0);
    let h = move || size(data.with(|p| p.height), 150.0);
    div()
        .named("dither-gradient")
        .position(Position::Relative)
        .width(w)
        .height(h)
        .overflow(Overflow::Hidden)
        .child(
            canvas(move || {
                data.with(|p| {
                    let (cols, rows, dx, dy) = canvas_grid(w(), h(), size(p.pixel_size, 2.0), 24_000);
                    let ink = p.ink.unwrap_or_else(|| c.get().fg);
                    let paper = p.paper.unwrap_or(Color::TRANSPARENT);
                    let mut out = Vec::with_capacity(usize::from(cols).saturating_mul(usize::from(rows)));
                    for y in 0..rows {
                        for x in 0..cols {
                            let at = (f32::from(x) / f32::from(cols), f32::from(y) / f32::from(rows));
                            let t = gradient_coverage(p.kind, p.angle, p.center, at);
                            let t = if p.smooth { t * t * (3.0 - 2.0 * t) } else { t };
                            let inked = threshold_for(p.algorithm, x, y, 0) <= unit((p.to - p.from).mul_add(t, p.from));
                            out.push(
                                PathBuilder::rect(f32::from(x) * dx, f32::from(y) * dy, dx, dy).fill(if inked {
                                    ink
                                } else {
                                    paper
                                }),
                            );
                        }
                    }
                    out
                })
            })
            .width(w)
            .height(h)
            .aria_hidden(true)
            .animation(crate::motion::fade_in(crate::motion::DISCLOSE)),
        )
        .child(div().position(Position::Absolute).top(0.0).left(0.0).child(content))
}

/// Inputs to [dither_gradient].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct DitherGradientProps {
    /// kind.
    pub kind: DitherGradientKind,
    /// angle.
    pub angle: f32,
    /// center.
    pub center: (f32, f32),
    /// from.
    pub from: f32,
    /// to.
    pub to: f32,
    /// smooth.
    pub smooth: bool,
    /// algorithm.
    pub algorithm: DitherAlgorithm,
    /// pixel size.
    pub pixel_size: f32,
    /// ink.
    pub ink: Option<Color>,
    /// paper.
    pub paper: Option<Color>,
    /// width.
    pub width: f32,
    /// height.
    pub height: f32,
    /// caption.
    pub caption: String,
}

impl Default for DitherGradientProps {
    fn default() -> Self {
        Self {
            kind: Default::default(),
            angle: 180.0,
            center: (0.5, 0.5),
            from: 1.0,
            to: Default::default(),
            smooth: Default::default(),
            algorithm: DitherAlgorithm::Bayer8,
            pixel_size: 2.0,
            ink: Default::default(),
            paper: Default::default(),
            width: 360.0,
            height: 150.0,
            caption: Default::default(),
        }
    }
}

impl DitherGradientProps {
    /// Set kind.
    #[must_use]
    pub fn kind(mut self, value: DitherGradientKind) -> Self {
        self.kind = value;
        self
    }

    /// Set angle.
    #[must_use]
    pub fn angle(mut self, value: f32) -> Self {
        self.angle = value;
        self
    }

    /// Set center.
    #[must_use]
    pub fn center(mut self, value: (f32, f32)) -> Self {
        self.center = value;
        self
    }

    /// Set from.
    #[must_use]
    pub fn from(mut self, value: f32) -> Self {
        self.from = value;
        self
    }

    /// Set to.
    #[must_use]
    pub fn to(mut self, value: f32) -> Self {
        self.to = value;
        self
    }

    /// Set smooth.
    #[must_use]
    pub fn smooth(mut self, value: bool) -> Self {
        self.smooth = value;
        self
    }

    /// Set algorithm.
    #[must_use]
    pub fn algorithm(mut self, value: DitherAlgorithm) -> Self {
        self.algorithm = value;
        self
    }

    /// Set pixel size.
    #[must_use]
    pub fn pixel_size(mut self, value: f32) -> Self {
        self.pixel_size = value;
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

    /// Set caption.
    #[must_use]
    pub fn caption(mut self, value: String) -> Self {
        self.caption = value;
        self
    }
}

/// Fill a decorative ramp using an ordered threshold field.
pub fn dither_gradient<M>(props: impl IntoValue<DitherGradientProps, M>) -> Element {
    let props: Value<DitherGradientProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        gradient(
            data,
            text_bound(move || data.with(|p| p.caption.clone()))
                .padding(12.0)
                .into_element(),
        )
    })
    .into_element()
}
