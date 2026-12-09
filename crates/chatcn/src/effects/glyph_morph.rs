//! Interpolate corresponding strokes between icon poses.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::{moved_path, picture, size, tween, unit};
use crate::data::parts::{canvas, stroke};
use crate::theme::use_chatcn;
use gui::component::show;
use gui::{Callback, Icon, Signal, icon};

/// A native glyph and normalized polylines supplied for interpolation.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MorphGlyph {
    /// Native at-rest icon, if available.
    pub native: Option<Icon>,
    /// Ordered paths in a unit view box.
    pub strokes: Vec<Vec<(f32, f32)>>,
}
impl MorphGlyph {
    /// A triangular playback symbol.
    #[must_use]
    pub fn play() -> Self {
        Self {
            native: Some(crate::icons::play()),
            strokes: vec![vec![(0.29, 0.19), (0.78, 0.5), (0.29, 0.81), (0.29, 0.19)]],
        }
    }
    /// Two pause strokes.
    #[must_use]
    pub fn pause() -> Self {
        Self {
            native: None,
            strokes: vec![vec![(0.37, 0.2), (0.37, 0.8)], vec![(0.63, 0.2), (0.63, 0.8)]],
        }
    }
}
fn sample(path: &[(f32, f32)], t: f32) -> (f32, f32) {
    let length = |a: (f32, f32), b: (f32, f32)| (b.0 - a.0).hypot(b.1 - a.1);
    let total = path
        .windows(2)
        .filter_map(|s| if let [a, b] = s { Some(length(*a, *b)) } else { None })
        .sum::<f32>();
    let mut left = total * t;
    for edge in path.windows(2) {
        if let [a, b] = edge {
            let n = length(*a, *b);
            if n > 0.0 && left <= n {
                let k = left / n;
                return ((b.0 - a.0).mul_add(k, a.0), (b.1 - a.1).mul_add(k, a.1));
            }
            left = (left - n).max(0.0);
        }
    }
    path.last().copied().unwrap_or((0.5, 0.5))
}
fn aligned(from: &MorphGlyph, to: &MorphGlyph, t: f32) -> MorphGlyph {
    let mut strokes = Vec::new();
    let mut prior = from.strokes.iter().collect::<Vec<_>>();
    for target in &to.strokes {
        let middle = sample(target, 0.5);
        let i = prior
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                let distance = |p: &[(f32, f32)]| {
                    let (x, y) = sample(p, 0.5);
                    (x - middle.0).hypot(y - middle.1)
                };
                distance(a).total_cmp(&distance(b))
            })
            .map(|(i, _)| i);
        let source = i.map(|i| prior.remove(i));
        strokes.push(
            (0_u8..=24)
                .map(|step| {
                    let k = f32::from(step) / 24.0;
                    let a = source.map_or(middle, |p| sample(p, k));
                    let b = sample(target, k);
                    ((b.0 - a.0).mul_add(t, a.0), (b.1 - a.1).mul_add(t, a.1))
                })
                .collect(),
        );
    }
    for source in prior {
        let mid = sample(source, 0.5);
        strokes.push(
            source
                .iter()
                .map(|&(x, y)| ((mid.0 - x).mul_add(t, x), (mid.1 - y).mul_add(t, y)))
                .collect(),
        );
    }
    MorphGlyph { native: None, strokes }
}

/// Inputs to [glyph_morph].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct GlyphMorphProps {
    /// icon.
    pub icon: MorphGlyph,
    /// size.
    pub size: f32,
    /// stroke width.
    pub stroke_width: f32,
    /// duration ms.
    pub duration_ms: u16,
    /// rotate.
    pub rotate: f32,
    /// label.
    pub label: String,
    /// instant.
    pub instant: bool,
    /// on morph end.
    pub on_morph_end: Option<Callback<()>>,
}

impl Default for GlyphMorphProps {
    fn default() -> Self {
        Self {
            icon: Default::default(),
            size: 24.0,
            stroke_width: 1.5,
            duration_ms: 220,
            rotate: Default::default(),
            label: Default::default(),
            instant: Default::default(),
            on_morph_end: Default::default(),
        }
    }
}

impl GlyphMorphProps {
    /// Set icon.
    #[must_use]
    pub fn icon(mut self, value: MorphGlyph) -> Self {
        self.icon = value;
        self
    }

    /// Set size.
    #[must_use]
    pub fn size(mut self, value: f32) -> Self {
        self.size = value;
        self
    }

    /// Set stroke width.
    #[must_use]
    pub fn stroke_width(mut self, value: f32) -> Self {
        self.stroke_width = value;
        self
    }

    /// Set duration ms.
    #[must_use]
    pub fn duration_ms(mut self, value: u16) -> Self {
        self.duration_ms = value;
        self
    }

    /// Set rotate.
    #[must_use]
    pub fn rotate(mut self, value: f32) -> Self {
        self.rotate = value;
        self
    }

    /// Set label.
    #[must_use]
    pub fn label(mut self, value: String) -> Self {
        self.label = value;
        self
    }

    /// Set instant.
    #[must_use]
    pub fn instant(mut self, value: bool) -> Self {
        self.instant = value;
        self
    }

    /// Set the on morph end callback.
    #[must_use]
    pub fn on_morph_end(mut self, callback: impl Fn(()) + 'static) -> Self {
        self.on_morph_end = Some(Callback::new(callback));
        self
    }
}

/// Interpolate corresponding strokes between icon poses.
pub fn glyph_morph<M>(props: impl IntoValue<GlyphMorphProps, M>) -> Element {
    let props: Value<GlyphMorphProps> = props.into_value();
    once::component(move || {
        let props = props.clone();
        let source = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let from = Signal::new(MorphGlyph::default());
        let to = Signal::new(MorphGlyph::default());
        let duration = move || {
            data.with(|p| {
                if p.instant {
                    0.0
                } else {
                    f32::from(p.duration_ms) / 1_000.0
                }
            })
        };
        let generation = Signal::new(0_u64);
        let pending = Signal::new(false);
        let phase = tween(move || generation.get(), duration, false);
        let notify = move || {
            source.now(|p| {
                if let Some(call) = &p.on_morph_end {
                    call.call(());
                }
            })
        };
        let shown = Computed::new(move || {
            let t = 1.0 - (1.0 - unit(phase())).powi(3);
            if t >= 1.0 {
                to.get()
            } else {
                aligned(&from.get(), &to.get(), t)
            }
        });
        let dest = move || data.with(|p| p.icon.clone());
        gui::component::on_mounted(move || {
            let initial = gui::untrack(dest);
            from.set(initial.clone());
            to.set(initial);
        });
        gui::watch(dest, move |next, _| {
            let current = shown.get_untracked();
            from.set(current);
            to.set(next.clone());
            if gui::untrack(crate::motion::reduced) || gui::untrack(duration) <= 0.0 {
                pending.set(false);
                notify();
            } else {
                pending.set(true);
                generation.update(|g| *g = g.saturating_add(1));
            }
        });
        gui::watch(
            move || phase() >= 1.0,
            move |done, _| {
                if *done && pending.get_untracked() {
                    pending.set(false);
                    notify();
                }
            },
        );
        let extent = move || size(data.with(|p| p.size), 24.0);
        let native = move || phase() >= 1.0 && data.with(|p| p.icon.native.is_some());
        picture("glyph-morph", move || data.with(|p| p.label.clone()))
            .width(extent)
            .height(extent)
            .child(show(native, move || {
                gui::component::dynamic_view(
                    move || data.with(|p| p.icon.native),
                    move |kind| {
                        kind.map(|kind| {
                            icon(kind)
                                .size(extent)
                                .stroke_width(move || data.with(|p| p.stroke_width))
                                .aria_hidden(true)
                        })
                    },
                )
            }))
            .child(show(
                move || !native(),
                move || {
                    canvas(move || {
                        let spin = data.with(|p| p.rotate).to_radians() * (1.0 - phase());
                        let (sin, cos) = spin.sin_cos();
                        let w = extent();
                        shown.with(|glyph| {
                            glyph
                                .strokes
                                .iter()
                                .filter_map(|path| {
                                    moved_path(path.iter().map(|&(x, y)| {
                                        let (x, y) = (x - 0.5, y - 0.5);
                                        (
                                            (cos.mul_add(x, -sin * y) + 0.5) * w,
                                            (sin.mul_add(x, cos * y) + 0.5) * w,
                                        )
                                    }))
                                    .map(|path| {
                                        stroke(path, c.get().fg, data.with(|p| size(p.stroke_width, 1.5)), None)
                                    })
                                })
                                .collect()
                        })
                    })
                    .width(extent)
                    .height(extent)
                    .aria_hidden(true)
                },
            ))
    })
    .into_element()
}
