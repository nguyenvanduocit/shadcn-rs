//! Display a waveform or an XY trace with phosphor persistence.

use super::line_draw_reveal::count_length;
use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};

use super::line_draw_reveal::{elapsed, moved_path, pause, picture, size, unit, visible};
use crate::data::parts::{canvas, stroke};
use crate::theme::use_chatcn;
use gui::{Bind, Color, PathBuilder, Signal, clock};
use std::time::Duration;

/// How the two signal coordinates are used.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ScopeMode {
    /// Time horizontally and amplitude vertically.
    #[default]
    Time,
    /// One signal on each axis.
    Xy,
}
fn trace(samples: &[f32], samples_y: &[f32], mode: ScopeMode, gain: f32, w: f32, h: f32) -> Option<PathBuilder> {
    let length = samples.len();
    let last = count_length(length.saturating_sub(1).max(1));
    moved_path(samples.iter().enumerate().map(|(i, &v)| {
        let val = |n: f32| {
            if n.is_finite() {
                (n * size(gain, 1.0)).clamp(-1.0, 1.0)
            } else {
                0.0
            }
        };
        if mode == ScopeMode::Time {
            (count_length(i) / last * w, (0.5 - val(v) * 0.47) * h)
        } else {
            let y = samples_y
                .get(i)
                .or_else(|| samples.get(i.saturating_add(length / 4).checked_rem(length).unwrap_or(0)))
                .copied()
                .unwrap_or(0.0);
            ((0.5 + val(v) * 0.47) * w, (0.5 - val(y) * 0.47) * h)
        }
    }))
}

/// Inputs to [oscilloscope].
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct OscilloscopeProps {
    /// samples.
    pub samples: Vec<f32>,
    /// samples y.
    pub samples_y: Vec<f32>,
    /// mode.
    pub mode: ScopeMode,
    /// persistence.
    pub persistence: f32,
    /// graticule.
    pub graticule: bool,
    /// gain.
    pub gain: f32,
    /// ink.
    pub ink: Option<Color>,
    /// label.
    pub label: String,
    /// width.
    pub width: f32,
    /// height.
    pub height: f32,
    /// visible.
    pub visible: bool,
    /// paused.
    pub paused: Bind<bool>,
}

impl Default for OscilloscopeProps {
    fn default() -> Self {
        Self {
            samples: Default::default(),
            samples_y: Default::default(),
            mode: Default::default(),
            persistence: 0.8,
            graticule: true,
            gain: 1.0,
            ink: Default::default(),
            label: "Oscilloscope".into(),
            width: 340.0,
            height: 190.0,
            visible: true,
            paused: Default::default(),
        }
    }
}

impl OscilloscopeProps {
    /// Set samples.
    #[must_use]
    pub fn samples(mut self, value: Vec<f32>) -> Self {
        self.samples = value;
        self
    }

    /// Set samples y.
    #[must_use]
    pub fn samples_y(mut self, value: Vec<f32>) -> Self {
        self.samples_y = value;
        self
    }

    /// Set mode.
    #[must_use]
    pub fn mode(mut self, value: ScopeMode) -> Self {
        self.mode = value;
        self
    }

    /// Set persistence.
    #[must_use]
    pub fn persistence(mut self, value: f32) -> Self {
        self.persistence = value;
        self
    }

    /// Set graticule.
    #[must_use]
    pub fn graticule(mut self, value: bool) -> Self {
        self.graticule = value;
        self
    }

    /// Set gain.
    #[must_use]
    pub fn gain(mut self, value: f32) -> Self {
        self.gain = value;
        self
    }

    /// Set ink.
    #[must_use]
    pub fn ink(mut self, value: Option<Color>) -> Self {
        self.ink = value;
        self
    }

    /// Set label.
    #[must_use]
    pub fn label(mut self, value: String) -> Self {
        self.label = value;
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

    /// Set visible.
    #[must_use]
    pub fn visible(mut self, value: bool) -> Self {
        self.visible = value;
        self
    }

    /// Set paused.
    #[must_use]
    pub fn paused(mut self, value: Bind<bool>) -> Self {
        self.paused = value;
        self
    }
}

/// Display a waveform or an XY trace with phosphor persistence.
pub fn oscilloscope<M>(props: impl IntoValue<OscilloscopeProps, M>) -> Element {
    let props: Value<OscilloscopeProps> = props.into_value();
    once::component(move || {
        let props = props.clone();

        let data = Computed::new(move || crate::read(&props));
        let c = use_chatcn();
        let paused = once::use_model(data.with_untracked(|p| p.paused.clone()));
        let show_loop = move || !crate::motion::reduced();
        let active = move || show_loop() && visible() && data.with(|p| p.visible) && !paused.get().unwrap_or(false);
        let time = elapsed(move || active() && data.with(|p| p.samples.is_empty()), 33);
        let w = move || size(data.with(|p| p.width), 340.0);
        let h = move || size(data.with(|p| p.height), 190.0);
        let incoming = Computed::new(move || {
            data.with(|p| {
                if p.samples.is_empty() {
                    let phase = if show_loop() { time() } else { 0.0 };
                    let demo = (0_u16..240)
                        .map(|i| {
                            let t = f32::from(i) / 240.0;
                            (38.0 * t + phase * 9.0).sin() * (0.35 + 0.28 * (t * 9.0 + phase * 3.2).sin())
                                + 0.12 * (t * 92.0 - phase * 1.8).sin()
                        })
                        .collect();
                    (demo, Vec::new())
                } else {
                    (p.samples.clone(), p.samples_y.clone())
                }
            })
        });
        let held = Signal::new((Vec::<f32>::new(), Vec::<f32>::new()));
        let ghosts = Signal::new(Vec::<((Vec<f32>, Vec<f32>), Duration)>::new());
        let clearing = Signal::new(None::<clock::TimerId>);
        gui::component::on_mounted(move || held.set(incoming.get_untracked()));
        gui::watch(
            move || (incoming.get(), active()),
            move |(samples, on), _old| {
                if !*on && held.with_untracked(|s| !s.0.is_empty()) {
                    return;
                }
                let now = clock::current_time();
                let old = held.get_untracked();
                if old == *samples {
                    return;
                }
                held.set(samples.clone());
                ghosts.update(|traces| {
                    traces.retain(|(_, stamp)| now.saturating_sub(*stamp) < Duration::from_millis(240));
                    if !old.0.is_empty() {
                        traces.push((old, now));
                    }
                    if traces.len() > 7 {
                        traces.remove(0);
                    }
                });
                if let Some(timer) = clearing.get_untracked() {
                    clock::cancel(timer);
                }
                clearing.set(Some(clock::after(Duration::from_millis(240), move || {
                    ghosts.set(Vec::new());
                    clearing.set(None);
                })));
            },
        );
        picture("oscilloscope", move || data.with(|p| p.label.clone()))
            .width(w)
            .height(h)
            .background(move || c.get().inset)
            .overflow(Overflow::Hidden)
            .child(
                canvas(move || {
                    data.with(|p| {
                        let (w, h) = (w(), h());
                        let tokens = c.get();
                        let mut all = Vec::new();
                        if p.graticule {
                            let grid = Color::TRANSPARENT.mix_oklab(tokens.border, 0.85);
                            for i in 0_u8..=10 {
                                let x = w * f32::from(i) / 10.0;
                                all.push(stroke(
                                    PathBuilder::default().move_to(x, 0.0).line_to(x, h),
                                    grid,
                                    0.65,
                                    None,
                                ));
                            }
                            for i in 0_u8..=8 {
                                let y = h * f32::from(i) / 8.0;
                                all.push(stroke(
                                    PathBuilder::default().move_to(0.0, y).line_to(w, y),
                                    grid,
                                    0.65,
                                    None,
                                ));
                            }
                        }
                        let ink = p.ink.unwrap_or(tokens.fg);
                        if !crate::motion::reduced() {
                            ghosts.with(|ghosts| {
                                for (i, ((a, b), _)) in ghosts.iter().rev().enumerate() {
                                    if let Some(path) = trace(a, b, p.mode, p.gain, w, h) {
                                        let age = count_length(i);
                                        all.push(stroke(
                                            path,
                                            ink.opacity(unit(p.persistence).min(0.95).powf(age + 1.0) * 0.33),
                                            1.0,
                                            None,
                                        ));
                                    }
                                }
                            });
                        }
                        held.with(|(a, b)| {
                            if let Some(path) = trace(a, b, p.mode, p.gain, w, h) {
                                all.push(stroke(path, ink, 1.6, None));
                            }
                        });
                        all
                    })
                })
                .width(w)
                .height(h)
                .aria_hidden(true),
            )
            .child(pause("oscilloscope-pause", paused, show_loop))
    })
    .into_element()
}
