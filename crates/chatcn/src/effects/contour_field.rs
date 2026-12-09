//! Trace elevation contours through a still image or drifting terrain.

use super::line_draw_reveal::{count_float, pixel_count};
use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::{elapsed, pause, picture, size, unit, visible};
use super::pixel_image::EffectRaster;
use crate::data::parts::{canvas, stroke};
use crate::theme::use_chatcn;
use gui::{Bind, Color, Figure, PathBuilder};

fn elevation(x: f32, y: f32, z: f32, seed: u32) -> f32 {
    let seed = count_float(seed % 65_521) * 0.015;
    unit(
        0.5 + 0.23 * (x * 2.1 + (y * 1.9 + seed).sin() + z * 0.37).sin()
            + 0.16 * (x * 3.6 - y * 2.7 + seed - z * 0.2).cos()
            + 0.08 * (x * 7.5 + y * 6.8 + z * 0.3).sin(),
    )
}
fn contours(p: &ContourFieldProps, w: f32, h: f32, phase: f32, ink: Color) -> Vec<Figure> {
    let cols = p.resolution.clamp(4, 192);
    let rows = u16::try_from(pixel_count(f32::from(cols) * h / w))
        .unwrap_or(128)
        .clamp(4, 192);
    let width = w / f32::from(cols);
    let height = h / f32::from(rows);
    let scale = size(p.scale, 2.4);
    let samples = (0..=rows)
        .flat_map(|y| {
            (0..=cols).map(move |x| {
                let (u, v) = (f32::from(x) / f32::from(cols), f32::from(y) / f32::from(rows));
                p.image.as_ref().map_or_else(
                    || elevation(u * scale, v * scale, phase, p.seed),
                    |image| {
                        let d = 1.0 / f32::from(cols);
                        (image.at(u, v)
                            + image.at(u + d, v)
                            + image.at(u - d, v)
                            + image.at(u, v + d)
                            + image.at(u, v - d))
                            * 0.2
                    },
                )
            })
        })
        .collect::<Vec<_>>();
    let get = |x: u16, y: u16| {
        samples
            .get(
                usize::from(y)
                    .saturating_mul(usize::from(cols.saturating_add(1)))
                    .saturating_add(usize::from(x)),
            )
            .copied()
            .unwrap_or(0.0)
    };
    let mut all = Vec::new();
    for i in 1..=p.levels.clamp(1, 48) {
        let level = f32::from(i) / f32::from(p.levels.clamp(1, 48).saturating_add(1));
        let index = p.index_every > 0 && i.checked_rem(p.index_every) == Some(0);
        let mut path = PathBuilder::default();
        for y in 0..rows {
            for x in 0..cols {
                let (x1, y1) = (x.saturating_add(1), y.saturating_add(1));
                let points = [
                    (x, y, get(x, y)),
                    (x1, y, get(x1, y)),
                    (x1, y1, get(x1, y1)),
                    (x, y1, get(x, y1)),
                ];
                let mut crossings = Vec::new();
                for (&a, &b) in points.iter().zip(points.iter().cycle().skip(1)) {
                    if (a.2 >= level) != (b.2 >= level) {
                        let t = unit((level - a.2) / (b.2 - a.2));
                        let (a_x, a_y, b_x, b_y) = (f32::from(a.0), f32::from(a.1), f32::from(b.0), f32::from(b.1));
                        crossings.push((
                            (b_x - a_x).mul_add(t, a_x) * width,
                            (b_y - a_y).mul_add(t, a_y) * height,
                        ));
                    }
                }
                let center = points.iter().map(|p| p.2).sum::<f32>() * 0.25;
                if crossings.len() == 4 && (center >= level) != (get(x, y) >= level) {
                    crossings.rotate_left(1);
                }
                for pair in crossings.chunks_exact(2) {
                    if let [a, b] = pair {
                        path = path.move_to(a.0, a.1).line_to(b.0, b.1);
                    }
                }
            }
        }
        all.push(stroke(
            path,
            ink.opacity(if index { 0.90 } else { 0.58 }),
            if index { 1.5 } else { 0.85 },
            None,
        ));
    }
    all
}

/// Inputs to [contour_field].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct ContourFieldProps {
    /// image.
    pub image: Option<EffectRaster>,
    /// levels.
    pub levels: u8,
    /// index every.
    pub index_every: u8,
    /// resolution.
    pub resolution: u16,
    /// scale.
    pub scale: f32,
    /// seed.
    pub seed: u32,
    /// animate.
    pub animate: bool,
    /// visible.
    pub visible: bool,
    /// aspect ratio.
    pub aspect_ratio: f32,
    /// width.
    pub width: f32,
    /// label.
    pub label: String,
    /// ink.
    pub ink: Option<Color>,
    /// paused.
    pub paused: Bind<bool>,
}

impl Default for ContourFieldProps {
    fn default() -> Self {
        Self {
            image: Default::default(),
            levels: 14,
            index_every: 5,
            resolution: 96,
            scale: 2.4,
            seed: Default::default(),
            animate: Default::default(),
            visible: true,
            aspect_ratio: 1.7777778,
            width: 360.0,
            label: "Contour map".into(),
            ink: Default::default(),
            paused: Default::default(),
        }
    }
}

impl ContourFieldProps {
    /// Set image.
    #[must_use]
    pub fn image(mut self, value: Option<EffectRaster>) -> Self {
        self.image = value;
        self
    }

    /// Set levels.
    #[must_use]
    pub fn levels(mut self, value: u8) -> Self {
        self.levels = value;
        self
    }

    /// Set index every.
    #[must_use]
    pub fn index_every(mut self, value: u8) -> Self {
        self.index_every = value;
        self
    }

    /// Set resolution.
    #[must_use]
    pub fn resolution(mut self, value: u16) -> Self {
        self.resolution = value;
        self
    }

    /// Set scale.
    #[must_use]
    pub fn scale(mut self, value: f32) -> Self {
        self.scale = value;
        self
    }

    /// Set seed.
    #[must_use]
    pub fn seed(mut self, value: u32) -> Self {
        self.seed = value;
        self
    }

    /// Set animate.
    #[must_use]
    pub fn animate(mut self, value: bool) -> Self {
        self.animate = value;
        self
    }

    /// Set visible.
    #[must_use]
    pub fn visible(mut self, value: bool) -> Self {
        self.visible = value;
        self
    }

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

    /// Set label.
    #[must_use]
    pub fn label(mut self, value: String) -> Self {
        self.label = value;
        self
    }

    /// Set ink.
    #[must_use]
    pub fn ink(mut self, value: Option<Color>) -> Self {
        self.ink = value;
        self
    }

    /// Set paused.
    #[must_use]
    pub fn paused(mut self, value: Bind<bool>) -> Self {
        self.paused = value;
        self
    }
}

/// Trace elevation contours through a still image or drifting terrain.
pub fn contour_field<M>(props: impl IntoValue<ContourFieldProps, M>) -> Element {
    let props: Value<ContourFieldProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let paused = once::use_model(data.with_untracked(|p| p.paused.clone()));
        let running = move || data.with(|p| p.animate && p.image.is_none()) && !crate::motion::reduced();
        let phase = elapsed(
            move || running() && data.with(|p| p.visible) && visible() && !paused.get().unwrap_or(false),
            83,
        );
        let w = move || size(data.with(|p| p.width), 360.0);
        let h = move || w() / size(data.with(|p| p.aspect_ratio), 16.0 / 9.0);
        picture("contour-field", move || data.with(|p| p.label.clone()))
            .width(w)
            .height(h)
            .overflow(Overflow::Hidden)
            .child(
                canvas(move || {
                    data.with(|p| {
                        contours(
                            p,
                            w(),
                            h(),
                            if running() { phase() } else { 0.0 },
                            p.ink.unwrap_or_else(|| c.get().fg_muted),
                        )
                    })
                })
                .width(w)
                .height(h)
                .aria_hidden(true),
            )
            .child(pause("contour-field-pause", paused, running))
    })
    .into_element()
}
