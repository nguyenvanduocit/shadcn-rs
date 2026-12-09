//! Wave volume interaction.

use super::run_check::{column, icon_mark, note, pointer_motion, row};
use super::swipe_reply::fraction;
use gui::component::dynamic_view;
use gui::component::once;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{DragPhase, Icon, Key, NamedKey, Role, Signal, div, text_bound};
use std::time::Duration;

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct WaveVolumeProps {
    /// value setting.
    pub value: Option<f64>,
    /// default value setting.
    pub default_value: f64,
    /// on value change setting.
    pub on_value_change: Option<gui::Callback<f64>>,
    /// playing setting.
    pub playing: bool,
    /// analyser setting.
    pub analyser: Vec<f64>,
    /// label setting.
    pub label: String,
}
impl Default for WaveVolumeProps {
    fn default() -> Self {
        Self {
            value: Default::default(),
            default_value: 0.65,
            on_value_change: None,
            playing: true,
            analyser: Default::default(),
            label: "Volume".into(),
        }
    }
}
impl WaveVolumeProps {
    setters!(value: Option<f64>, default_value: f64, playing: bool, analyser: Vec<f64>, label: String);
    /// Install the on value change callback.
    #[must_use]
    pub fn on_value_change(mut self, f: impl Fn(f64) + 'static) -> Self {
        self.on_value_change = Some(gui::Callback::new(f));
        self
    }
}

/// Build the wave volume.
pub fn wave_volume<M>(props: impl IntoValue<WaveVolumeProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let own = Signal::new(gui::untrack(move || p.with(|p| p.default_value)));
        let volume = move || p.with(|p| p.value).map_or_else(|| fraction(own.get()), fraction);
        let read_only = move || p.with(|p| p.value.is_some() && p.on_value_change.is_none());
        let guard = crate::evals::scores_parts::OnePress::new(volume);
        let set = move |next: f64| {
            if read_only() {
                return;
            }
            let next = f64::from(fraction(next));
            let (controlled, changed) = source.now(|p| (p.value.is_some(), p.on_value_change.clone()));
            guard.run(|| {
                if !controlled {
                    own.set(next);
                }
                if let Some(f) = changed {
                    let _ = f.call(next);
                }
            });
        };
        let size = Signal::new(240.0_f32);
        let drag = Signal::new(None::<(f32, f32)>);
        let hit = Signal::new(false);
        let timer = crate::generative_ui::parts::Timer::scoped();
        let active = move || p.with(|p| p.playing) && volume() > 0.0;
        let waves = crate::agents::parts::use_now(Duration::from_millis(60), move || {
            active() && !crate::motion::reduced() && p.with(|p| p.analyser.is_empty())
        });
        let percent = move || format!("{:.0}%", volume() * 100.0);
        column()
            .named("wave-volume")
            .gap(5.0)
            .child(
                row()
                    .child(dynamic_view(
                        move || volume() > 0.0,
                        |audible| icon_mark(if audible { Icon::AudioLines } else { Icon::VolumeOff }, 16.0),
                    ))
                    .child(
                        text_bound(move || p.with(|p| p.label.clone()))
                            .font_weight(550)
                            .flex_grow(1.0),
                    )
                    .child(note(percent).font_family(c.mono())),
            )
            .child(
                div()
                    .named("wave-volume-slider")
                    .focusable()
                    .role(Role::Slider)
                    .aria_label(move || p.with(|p| p.label.clone()))
                    .unavailable(read_only)
                    .tab_stop(move || !read_only())
                    .aria_value_range(move || {
                        gui::ValueRange::default()
                            .min(0.0)
                            .max(100.0)
                            .now(Some(f64::from(volume() * 100.0)))
                            .text(Some(percent()))
                    })
                    .height(42.0)
                    .position(Position::Relative)
                    .on_measured(move |gui::Placed { bounds: b, .. }| size.set(b.width))
                    .on_key_down(move |e| {
                        if read_only() {
                            return false;
                        }
                        let step = if e.modifiers.shift { 0.1 } else { 0.02 };
                        let current = f64::from(volume());
                        let amount = match e.key {
                            Key::Named(NamedKey::ArrowRight | NamedKey::ArrowUp) => current + step,
                            Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowDown) => current - step,
                            Key::Named(NamedKey::Home) => 0.0,
                            Key::Named(NamedKey::End) => 1.0,
                            _ => return false,
                        };
                        set(amount);
                        true
                    })
                    .on_drag(move |e| {
                        if read_only() {
                            return;
                        }
                        let value = ((e.x - e.bounds.x) / e.bounds.width.max(1.0)).clamp(0.0, 1.0);
                        match e.phase {
                            DragPhase::Start => {
                                drag.set(Some((e.x, 0.0)));
                                set(f64::from(value));
                            }
                            DragPhase::Move => {
                                let previous = drag.get_untracked().map_or(e.x, |d| d.0);
                                let speed = (e.x - previous).abs();
                                drag.set(Some((e.x, speed)));
                                if value >= 1.0 && speed > 10.0 && pointer_motion() {
                                    hit.set(true);
                                    timer.start(Duration::from_millis(900), move || hit.set(false));
                                }
                                set(f64::from(value));
                            }
                            DragPhase::End | DragPhase::Cancel => drag.set(None),
                        }
                    })
                    .child(
                        crate::data::parts::canvas(move || {
                            let t = c.get();
                            let width = size.get();
                            let audio = p.with(|p| p.analyser.clone());
                            let lively = active() && !crate::motion::reduced();
                            let time = if lively && audio.is_empty() {
                                waves.get().as_secs_f32()
                            } else {
                                0.0
                            };
                            let mut out = Vec::new();
                            for i in 0_u16..36 {
                                let x = width * f32::from(i) / 36.0;
                                let sample = audio
                                    .get(usize::from(i))
                                    .copied()
                                    .map(fraction)
                                    .unwrap_or_else(|| 0.22 + 0.18 * (f32::from(i) * 0.7 + time * 5.0).sin());
                                let on = x < volume() * width;
                                let h = if lively && on {
                                    4.0 + 28.0 * sample
                                } else {
                                    5.0 + 10.0 * (f32::from(i) * 0.4).sin().abs()
                                };
                                let ink = if hit.get() && on && sample > 0.35 {
                                    t.status.red.fg
                                } else if on {
                                    t.accent
                                } else {
                                    t.border
                                };
                                out.push(
                                    gui::Path::rect(x, 21.0 - h / 2.0, (width / 36.0 - 2.0).max(1.0), h).fill(ink),
                                );
                            }
                            out
                        })
                        .width(pct(100.0))
                        .height(42.0)
                        .aria_hidden(true),
                    )
                    .child(
                        div()
                            .position(Position::Absolute)
                            .top(6.0)
                            .left(move || pct(volume() * 100.0))
                            .width(8.0)
                            .height(30.0)
                            .aria_hidden(true)
                            .inert(true)
                            .radius(4.0)
                            .background(move || c.get().accent)
                            .scale(move || {
                                if crate::motion::reduced() {
                                    1.0
                                } else {
                                    1.0 + drag.get().map_or(0.0, |x| (x.1 / 65.0).min(0.28))
                                }
                            }),
                    ),
            )
            .into_element()
    })
    .into_element()
}
