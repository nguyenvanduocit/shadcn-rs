//! Reserve stable media geometry until decoded content arrives.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::dissolve_transition::grain_at;
use super::line_draw_reveal::{moved_path, size};
use super::scanline_loader::{delayed, rhythm};
use crate::data::parts::{canvas, rounded, stroke};
use crate::theme::use_chatcn;
use gui::component::show;
use gui::{PathBuilder, Role, div};

/// Geometry reserved for media.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MediaSkeletonKind {
    /// Staggered solid image cells.
    #[default]
    Image,
    /// Letterboxed frame with play affordance.
    Video,
    /// Waveform and track controls.
    Audio,
    /// A perspective box for a three-dimensional model.
    Model,
}
impl MediaSkeletonKind {
    fn name(self) -> &'static str {
        match self {
            Self::Image => "Loading image",
            Self::Video => "Loading video",
            Self::Audio => "Loading audio",
            Self::Model => "Loading model",
        }
    }
}

/// Inputs to [skeleton_media_set].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct SkeletonMediaSetProps {
    /// kind.
    pub kind: MediaSkeletonKind,
    /// aspect ratio.
    pub aspect_ratio: Option<f32>,
    /// width.
    pub width: f32,
    /// pulse.
    pub pulse: bool,
    /// delay ms.
    pub delay_ms: u16,
    /// seed.
    pub seed: u32,
    /// label.
    pub label: Option<String>,
    /// pending.
    pub pending: bool,
    /// offscreen.
    pub offscreen: bool,
}

impl Default for SkeletonMediaSetProps {
    fn default() -> Self {
        Self {
            kind: Default::default(),
            aspect_ratio: Default::default(),
            width: 320.0,
            pulse: true,
            delay_ms: 200,
            seed: 1,
            label: Default::default(),
            pending: true,
            offscreen: Default::default(),
        }
    }
}

impl SkeletonMediaSetProps {
    /// Set kind.
    #[must_use]
    pub fn kind(mut self, value: MediaSkeletonKind) -> Self {
        self.kind = value;
        self
    }

    /// Set aspect ratio.
    #[must_use]
    pub fn aspect_ratio(mut self, value: Option<f32>) -> Self {
        self.aspect_ratio = value;
        self
    }

    /// Set width.
    #[must_use]
    pub fn width(mut self, value: f32) -> Self {
        self.width = value;
        self
    }

    /// Set pulse.
    #[must_use]
    pub fn pulse(mut self, value: bool) -> Self {
        self.pulse = value;
        self
    }

    /// Set delay ms.
    #[must_use]
    pub fn delay_ms(mut self, value: u16) -> Self {
        self.delay_ms = value;
        self
    }

    /// Set seed.
    #[must_use]
    pub fn seed(mut self, value: u32) -> Self {
        self.seed = value;
        self
    }

    /// Set label.
    #[must_use]
    pub fn label(mut self, value: Option<String>) -> Self {
        self.label = value;
        self
    }

    /// Set pending.
    #[must_use]
    pub fn pending(mut self, value: bool) -> Self {
        self.pending = value;
        self
    }

    /// Set offscreen.
    #[must_use]
    pub fn offscreen(mut self, value: bool) -> Self {
        self.offscreen = value;
        self
    }
}

/// Reserve stable media geometry until decoded content arrives.
pub fn skeleton_media_set<M>(props: impl IntoValue<SkeletonMediaSetProps, M>) -> Element {
    let props: Value<SkeletonMediaSetProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let w = move || size(data.with(|p| p.width), 320.0);
        let h = move || {
            data.with(|p| match p.kind {
                MediaSkeletonKind::Audio => 62.0,
                MediaSkeletonKind::Video => w() / size(p.aspect_ratio.unwrap_or(16.0 / 9.0), 16.0 / 9.0),
                _ => w() / size(p.aspect_ratio.unwrap_or(1.0), 1.0),
            })
        };
        let shown = delayed(move || data.with(|p| p.pending), move || data.with(|p| p.delay_ms));
        let time = rhythm(
            shown,
            move || data.with(|p| !p.pulse || p.offscreen),
            || false,
            || 1.0,
            32,
        );
        div().named("skeleton-media-set").width(w).height(h).child(show(
            move || shown.get(),
            move || {
                div()
                    .width(w)
                    .height(h)
                    .overflow(Overflow::Hidden)
                    .role(Role::Status)
                    .aria_busy(true)
                    .aria_label(move || Some(data.with(|p| p.label.clone().unwrap_or_else(|| p.kind.name().into()))))
                    .radius(move || c.get().radius.md)
                    .border(1.0)
                    .border_color(move || c.get().border)
                    .background(move || c.get().inset)
                    .opacity(move || {
                        if data.with(|p| p.pulse) && !crate::motion::reduced() {
                            0.775 + 0.225 * (time() * std::f32::consts::PI).cos()
                        } else {
                            1.0
                        }
                    })
                    .child(
                        canvas(move || {
                            data.with(|p| {
                                let (w, h) = (w(), h());
                                let t = c.get();
                                let ink = t.fill_active;
                                let mut out = Vec::new();
                                match p.kind {
                                    MediaSkeletonKind::Image => {
                                        let (dx, dy) = (w / 7.0, h / 6.0);
                                        for y in 0_u16..6 {
                                            for x in 0_u16..7 {
                                                let value = grain_at(x, y, p.seed);
                                                out.push(
                                                    rounded(
                                                        f32::from(x) * dx,
                                                        f32::from(y) * dy,
                                                        dx - 1.0,
                                                        dy - 1.0,
                                                        3.0,
                                                    )
                                                    .fill(t.fill.mix_oklab(ink, value)),
                                                );
                                            }
                                        }
                                    }
                                    MediaSkeletonKind::Video => {
                                        let x = w * 0.5;
                                        let y = h * 0.46;
                                        out.push(PathBuilder::circle(x, y, 22.0).fill(ink));
                                        out.push(
                                            PathBuilder::default()
                                                .move_to(x - 5.0, y - 8.0)
                                                .line_to(x + 9.0, y)
                                                .line_to(x - 5.0, y + 8.0)
                                                .close()
                                                .fill(t.fg_subtle),
                                        );
                                        out.push(rounded(12.0, h - 17.0, (w - 24.0).max(0.0), 4.0, 2.0).fill(ink));
                                    }
                                    MediaSkeletonKind::Audio => {
                                        out.push(PathBuilder::circle(28.0, h * 0.5, 15.0).fill(ink));
                                        let span = (w - 58.0).max(0.0);
                                        for x in 0_u16..40 {
                                            let height = 6.0 + 22.0 * grain_at(x, 0, p.seed);
                                            out.push(
                                                rounded(
                                                    52.0 + f32::from(x) * span / 40.0,
                                                    (h - height) * 0.5,
                                                    span / 70.0,
                                                    height,
                                                    1.0,
                                                )
                                                .fill(ink),
                                            );
                                        }
                                    }
                                    MediaSkeletonKind::Model => {
                                        let r = w.min(h) * 0.26;
                                        let (x, y) = (w * 0.5, h * 0.49);
                                        let top = (x, y - r);
                                        let left = (x - r, y - r * 0.45);
                                        let right = (x + r, y - r * 0.45);
                                        let center = (x, y + r * 0.1);
                                        let low_l = (x - r, y + r * 0.6);
                                        let low_r = (x + r, y + r * 0.6);
                                        let bottom = (x, y + r * 1.15);
                                        for side in [
                                            [top, left, center, right, top],
                                            [left, low_l, bottom, center, left],
                                            [right, low_r, bottom, center, right],
                                        ] {
                                            if let Some(path) = moved_path(side) {
                                                out.push(path.clone().fill(t.fill));
                                                out.push(stroke(path, ink, 2.0, None));
                                            }
                                        }
                                    }
                                }
                                out
                            })
                        })
                        .width(w)
                        .height(h)
                        .aria_hidden(true),
                    )
            },
        ))
    })
    .into_element()
}
