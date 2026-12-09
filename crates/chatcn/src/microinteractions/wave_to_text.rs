//! Wave to text interaction.

use super::run_check::{column, note, phase};
use super::swipe_reply::fraction;
use gui::component::once;
use gui::component::show;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Color, Figure, Role, Signal, div, text_bound};
use gui::{Computed, Element};
use std::time::Duration;

/// Dictation status.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WaveToTextStatus {
    /// Sampling input.
    #[default]
    Listening,
    /// Recognition is in progress.
    Transcribing,
    /// The transcript arrived.
    Done,
}
/// A pure audio level sampler, called only while its meter is active.
#[derive(Clone)]
pub struct WaveLevel(std::rc::Rc<dyn Fn() -> f64>);
impl WaveLevel {
    /// Supply the current amplitude from a host audio adapter.
    pub fn new(read: impl Fn() -> f64 + 'static) -> Self {
        Self(std::rc::Rc::new(read))
    }
    /// Provide sample handling for wave level.
    pub(super) fn sample(&self) -> f64 {
        (self.0)()
    }
}
impl std::fmt::Debug for WaveLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("WaveLevel")
    }
}
impl PartialEq for WaveLevel {
    fn eq(&self, other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &other.0)
    }
}
/// Provide wave bars handling for wave level.
pub(super) fn wave_bars(levels: &[f32], w: f32, h: f32, ink: Color, shape: impl Fn(f32, f32) -> f32) -> Vec<Figure> {
    let size = crate::generative_ui::parts::fcount(levels.len()).max(1.0);
    levels
        .iter()
        .enumerate()
        .filter_map(|(i, level)| {
            let i = crate::generative_ui::parts::fcount(i);
            let factor = shape(i / size, *level);
            if factor <= 0.0 {
                return None;
            }
            let step = w / size;
            let dh = (h * factor).clamp(1.0, h);
            Some(gui::Path::rect(i * step + 1.0, (h - dh) / 2.0, (step - 2.0).max(1.0), dh).fill(ink))
        })
        .collect()
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct WaveToTextProps {
    /// status setting.
    pub status: WaveToTextStatus,
    /// level setting.
    pub level: f64,
    /// source level setting.
    pub source_level: Option<WaveLevel>,
    /// text setting.
    pub text: String,
    /// transcribing label setting.
    pub transcribing_label: String,
}
impl Default for WaveToTextProps {
    fn default() -> Self {
        Self {
            status: Default::default(),
            level: Default::default(),
            source_level: Default::default(),
            text: "".into(),
            transcribing_label: "Transcribing".into(),
        }
    }
}
impl WaveToTextProps {
    setters!(status: WaveToTextStatus, level: f64, source_level: Option<WaveLevel>, text: String, transcribing_label: String);
}

/// Build the wave to text.
pub fn wave_to_text<M>(props: impl IntoValue<WaveToTextProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let status = move || p.with(|p| p.status);
        let live = move || status() != WaveToTextStatus::Done;
        let samples = Signal::new([0.0_f32; 32]);
        let _reset = gui::watch(status, move |next, _| {
            if *next == WaveToTextStatus::Listening {
                samples.set([0.0; 32]);
            }
        });
        let tick =
            crate::agents::parts::use_now(Duration::from_millis(50), move || live() && !crate::motion::reduced());
        let _sample = gui::watch(
            move || tick.get(),
            move |_, _| {
                if status() == WaveToTextStatus::Listening {
                    let level = p.with(|p| fraction(p.source_level.as_ref().map_or(p.level, WaveLevel::sample)));
                    samples.update(|samples| {
                        samples.rotate_left(1);
                        if let Some(last) = samples.last_mut() {
                            *last = level;
                        }
                    });
                }
            },
        );
        let (land, playhead) = phase(status, Duration::from_millis(760), |old, new| {
            *old != WaveToTextStatus::Done && *new == WaveToTextStatus::Done
        });
        let reveal = move || {
            if crate::motion::reduced() {
                1.0
            } else {
                land.get().map_or(1.0, |at| {
                    let t = playhead.get().saturating_sub(at).as_secs_f32();
                    crate::motion::EASE_IN_OUT.at(((t - 0.2) / 0.56).clamp(0.0, 1.0))
                })
            }
        };
        column()
            .named("wave-to-text")
            .child(
                div()
                    .position(Position::Relative)
                    .width(256.0)
                    .min_height(32.0)
                    .overflow(Overflow::Hidden)
                    .child(show(
                        move || live() || reveal() < 1.0,
                        move || {
                            crate::data::parts::canvas(move || {
                                let color = c.get().accent;
                                let (time, flat) = if !live() {
                                    (0.0, 0.0)
                                } else if status() == WaveToTextStatus::Transcribing {
                                    (
                                        if crate::motion::reduced() {
                                            0.0
                                        } else {
                                            tick.get().as_secs_f32()
                                        },
                                        0.2,
                                    )
                                } else {
                                    (0.0, 1.0)
                                };
                                let bins = samples.get();
                                wave_bars(&bins, 256.0, 32.0, color, move |i, v| {
                                    if !live() {
                                        if i < reveal() { 0.0 } else { 0.035 }
                                    } else if flat < 1.0 {
                                        (0.6 + (time * 8.0 + i * 17.0).sin() * 0.4) * flat
                                    } else if crate::motion::reduced() {
                                        0.22
                                    } else {
                                        v
                                    }
                                })
                            })
                            .position(Position::Absolute)
                            .top(0.0)
                            .left(0.0)
                            .width(256.0)
                            .height(32.0)
                            .aria_hidden(true)
                        },
                    ))
                    .child(show(
                        move || !live(),
                        move || {
                            div()
                                .width(move || pct(reveal() * 100.0))
                                .overflow(Overflow::Hidden)
                                .child(
                                    text_bound(move || p.with(|p| p.text.clone()))
                                        .width(256.0)
                                        .role(Role::Status)
                                        .aria_live(gui::Live::Polite),
                                )
                        },
                    )),
            )
            .child(show(
                move || status() == WaveToTextStatus::Transcribing,
                move || {
                    note(move || p.with(|p| p.transcribing_label.clone()))
                        .role(Role::Status)
                        .aria_live(gui::Live::Polite)
                },
            ))
            .into_element()
    })
    .into_element()
}
