//! Seek and transport controls for audio managed by the host.
use super::waveform::{WaveformProps, waveform};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Callback, Element, div, text, text_bound};
use gui::{Key, Live, NamedKey, Signal};
use shadcn::Orientation;
use shadcn::{ButtonSize, ButtonVariant, button};
/// Visual or interaction state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AudioPlayerVariant {
    /// Default.
    #[default]
    Default,
    /// Compact.
    Compact,
}
/// Visual or interaction state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AudioPlayerStatus {
    /// Ready.
    #[default]
    Ready,
    /// Loading.
    Loading,
    /// Buffering.
    Buffering,
    /// Error.
    Error,
}
/// Inputs and actions for this element.
#[non_exhaustive]
#[derive(Clone)]
pub struct AudioPlayerProps {
    /// Src.
    pub src: Value<String>,
    /// Title.
    pub title: Value<String>,
    /// Meta.
    pub meta: Value<String>,
    /// Variant.
    pub variant: Value<AudioPlayerVariant>,
    /// Playing.
    pub playing: Bind<bool>,
    /// Current time.
    pub current_time: Value<f64>,
    /// On seek.
    pub on_seek: Option<Callback<f64>>,
    /// Duration.
    pub duration: Value<f64>,
    /// Playback rate.
    pub playback_rate: Bind<f64>,
    /// Rates.
    pub rates: Value<Vec<f64>>,
    /// Status.
    pub status: Value<AudioPlayerStatus>,
    /// Error text.
    pub error_text: Value<String>,
    /// On retry.
    pub on_retry: Option<Callback<()>>,
    /// Peaks.
    pub peaks: Value<Vec<f32>>,
    /// Skip.
    pub skip: Value<Option<f64>>,
    /// On ended.
    pub on_ended: Option<Callback<()>>,
    /// Label.
    pub label: Value<String>,
}

impl Default for AudioPlayerProps {
    fn default() -> Self {
        Self {
            src: Value::Fixed("".to_owned()),
            title: Value::Fixed("".to_owned()),
            meta: Value::Fixed("".to_owned()),
            variant: Value::Fixed(AudioPlayerVariant::Default),
            playing: Bind::default(),
            current_time: Value::Fixed(0.0),
            on_seek: None,
            duration: Value::Fixed(0.0),
            playback_rate: Bind::default_value(1.0),
            rates: Value::Fixed(vec![0.75, 1.0, 1.25, 1.5, 2.0]),
            status: Value::Fixed(AudioPlayerStatus::Ready),
            error_text: Value::Fixed("Audio failed. Try loading it again.".to_owned()),
            on_retry: None,
            peaks: Value::Fixed(Vec::new()),
            skip: Value::Fixed(Some(10.0)),
            on_ended: None,
            label: Value::Fixed("Audio player".to_owned()),
        }
    }
}

impl AudioPlayerProps {
    setters!(playing: Bind<bool>, playback_rate: Bind<f64>);
    /// Bind src to a value or getter.
    pub fn src<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.src = value.into_value();
        self
    }

    /// Bind title to a value or getter.
    pub fn title<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.title = value.into_value();
        self
    }

    /// Bind meta to a value or getter.
    pub fn meta<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.meta = value.into_value();
        self
    }

    /// Bind variant to a value or getter.
    pub fn variant<M>(mut self, value: impl IntoValue<AudioPlayerVariant, M>) -> Self {
        self.variant = value.into_value();
        self
    }

    /// Bind current time to a value or getter.
    pub fn current_time<M>(mut self, value: impl IntoValue<f64, M>) -> Self {
        self.current_time = value.into_value();
        self
    }

    /// Register the seek handler.
    pub fn on_seek(mut self, f: impl Fn(f64) + 'static) -> Self {
        self.on_seek = Some(Callback::from(f));
        self
    }

    /// Bind duration to a value or getter.
    pub fn duration<M>(mut self, value: impl IntoValue<f64, M>) -> Self {
        self.duration = value.into_value();
        self
    }

    /// Bind rates to a value or getter.
    pub fn rates<M>(mut self, value: impl IntoValue<Vec<f64>, M>) -> Self {
        self.rates = value.into_value();
        self
    }

    /// Bind status to a value or getter.
    pub fn status<M>(mut self, value: impl IntoValue<AudioPlayerStatus, M>) -> Self {
        self.status = value.into_value();
        self
    }

    /// Bind error text to a value or getter.
    pub fn error_text<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.error_text = value.into_value();
        self
    }

    /// Register the retry handler.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::from(move |()| f()));
        self
    }

    /// Bind peaks to a value or getter.
    pub fn peaks<M>(mut self, value: impl IntoValue<Vec<f32>, M>) -> Self {
        self.peaks = value.into_value();
        self
    }

    /// Bind skip to a value or getter.
    pub fn skip<M>(mut self, value: impl IntoValue<Option<f64>, M>) -> Self {
        self.skip = value.into_value();
        self
    }

    /// Register the ended handler.
    pub fn on_ended(mut self, f: impl Fn() + 'static) -> Self {
        self.on_ended = Some(Callback::from(move |()| f()));
        self
    }

    /// Bind label to a value or getter.
    pub fn label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.label = value.into_value();
        self
    }
}

impl AudioPlayerProps {
    /// Initial play state.
    pub fn default_playing(mut self, v: bool) -> Self {
        self.playing = self.playing.with_default(v);
        self
    }
    /// Observe play requests.
    pub fn on_playing_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.playing = self.playing.on_change(f);
        self
    }
    /// Initial playback speed.
    pub fn default_playback_rate(mut self, v: f64) -> Self {
        self.playback_rate = self.playback_rate.with_default(v);
        self
    }
    /// Observe speed changes.
    pub fn on_playback_rate_change(mut self, f: impl Into<Callback<f64>>) -> Self {
        self.playback_rate = self.playback_rate.on_change(f);
        self
    }
}

fn duration(p: &AudioPlayerProps) -> f64 {
    let n = read(&p.duration);
    if n.is_finite() { n.max(0.0) } else { 0.0 }
}
fn position(p: &AudioPlayerProps) -> f64 {
    let n = read(&p.current_time);
    if n.is_finite() { n.clamp(0.0, duration(p)) } else { 0.0 }
}
fn seek(p: &AudioPlayerProps, t: f64) {
    if t.is_finite()
        && matches!(read(&p.status), AudioPlayerStatus::Ready | AudioPlayerStatus::Buffering)
        && let Some(f) = &p.on_seek
    {
        f.call(t.clamp(0.0, duration(p)));
    }
}
fn time(n: f64) -> String {
    format!("{:.0}:{:02.0}", (n / 60.0).floor(), n.floor() % 60.0)
}

/// Mount a transport that issues requests to a host playback implementation.
pub fn audio_player(p: AudioPlayerProps) -> Element {
    component(move || {
        let playing = use_model(p.playing.clone());
        let rate = use_model(p.playback_rate.clone());
        let (keys, play, status, seek_max, seek_val, seek_change, clock, waves, error, head, label, skip, rates) = (
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
        );
        let toggle = move |p: &AudioPlayerProps| {
            if !matches!(read(&p.status), AudioPlayerStatus::Ready | AudioPlayerStatus::Buffering) {
                return;
            }
            let on = playing.get_untracked().unwrap_or_default();
            if !on && duration(p) > 0.0 && position(p) >= duration(p) {
                seek(p, 0.0);
            }
            playing.set(!on);
        };
        let at_end = {
            let p = p.clone();
            move || duration(&p) > 0.0 && position(&p) >= duration(&p)
        };
        let ended = p.on_ended.clone();
        gui::watch(at_end, move |end, _| {
            if *end {
                if playing.get_untracked().unwrap_or_default() {
                    playing.set(false);
                }
                if let Some(f) = &ended {
                    f.call(());
                }
            }
        });
        let control_label = p.clone();
        let slider_disabled = p.clone();
        let loading = p.status.clone();
        let title = p.title;
        let meta = p.meta;
        let peaks = waves.peaks.clone();
        let rate_list = rates.rates;
        let rate_now = Bind::value(move || Some(format!("{}", rate.get().unwrap_or(1.0)))).on_change(
            move |choice: Option<String>| {
                if let Some(n) = choice
                    .and_then(|s| s.parse::<f64>().ok())
                    .filter(|n| n.is_finite() && *n > 0.0)
                {
                    rate.set(n);
                }
            },
        );
        let slider_position = Signal::new(vec![0.0]);
        let initial_seek = seek_val.clone();
        gui::on_mounted(move || slider_position.set(vec![position(&initial_seek)]));
        let direction = primitives::use_direction(None);
        gui::watch(move || position(&seek_val), move |v, _| slider_position.set(vec![*v]));
        div()
            .named("audio-player")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(6.0)
            .aria_label(move || Some(read(&label.label)))
            .child(show(
                move || read(&head.variant) == AudioPlayerVariant::Default,
                move || {
                    let (a, b) = (title.clone(), meta.clone());
                    div()
                        .child(text_bound(move || read(&a)))
                        .child(text_bound(move || read(&b)).text_size(12.0))
                },
            ))
            .child(
                div()
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .gap(6.0)
                    .child(
                        button(ButtonVariant::Outline, ButtonSize::Sm)
                            .named("audio-player-play")
                            .disabled(move || {
                                matches!(
                                    read(&status.status),
                                    AudioPlayerStatus::Error | AudioPlayerStatus::Loading
                                )
                            })
                            .child(text_bound(move || {
                                match read(&control_label.status) {
                                    AudioPlayerStatus::Loading => "Preparing audio",
                                    AudioPlayerStatus::Buffering => "Buffering · Pause",
                                    _ if playing.get().unwrap_or_default() => "Pause",
                                    _ if duration(&control_label) > 0.0
                                        && position(&control_label) >= duration(&control_label) =>
                                    {
                                        "Play again"
                                    }
                                    _ => "Play",
                                }
                                .to_owned()
                            }))
                            .on_click(move |_| toggle(&play)),
                    )
                    .child(show(
                        {
                            let v = skip.skip.clone();
                            move || read(&v).is_some()
                        },
                        move || {
                            let p = skip.clone();
                            button(ButtonVariant::Ghost, ButtonSize::Sm)
                                .named("audio-player-skip")
                                .child(text("Skip back"))
                                .on_click(move |_| {
                                    if let Some(n) = read(&p.skip) {
                                        seek(&p, position(&p) - n);
                                    }
                                })
                        },
                    ))
                    .child(shadcn::select(rate_now, move |cx| {
                        let data = rate_list.clone();
                        vec![
                            cx.value("Speed"),
                            cx.content_layout(move |_, slots| {
                                slots.each(
                                    move || {
                                        read(&data)
                                            .into_iter()
                                            .filter(|v| v.is_finite() && *v > 0.0)
                                            .map(|v| v.to_string())
                                            .collect()
                                    },
                                    String::clone,
                                    |cx, slots, r| {
                                        let k = r.key();
                                        slots.push(cx.item(k.clone(), format!("{k}×")).finish());
                                    },
                                );
                            })
                            .finish(),
                        ]
                    })),
            )
            .child(
                div()
                    .named("audio-player-seek")
                    .on_key_down(move |event| {
                        let current = position(&keys);
                        let arrow = if direction.get() == Direction::Rtl { -5.0 } else { 5.0 };
                        let n = match &event.key {
                            Key::Named(NamedKey::Space) => {
                                toggle(&keys);
                                return true;
                            }
                            Key::Character(k) if k.eq_ignore_ascii_case("k") => {
                                toggle(&keys);
                                return true;
                            }
                            Key::Character(k) if k.eq_ignore_ascii_case("j") => current - 10.0,
                            Key::Character(k) if k.eq_ignore_ascii_case("l") => current + 10.0,
                            Key::Named(NamedKey::ArrowLeft) => current - arrow,
                            Key::Named(NamedKey::ArrowRight) => current + arrow,
                            Key::Named(NamedKey::PageDown) => current - 30.0,
                            Key::Named(NamedKey::PageUp) => current + 30.0,
                            Key::Named(NamedKey::Home) => 0.0,
                            Key::Named(NamedKey::End) => duration(&keys),
                            _ => return false,
                        };
                        seek(&keys, n);
                        true
                    })
                    .child(
                        shadcn::slider(Orientation::Horizontal)
                            .model(slider_position)
                            .on_change(move |v: Vec<f64>| {
                                if let Some(t) = v.first() {
                                    seek(&seek_change, *t);
                                }
                            })
                            .max(move || duration(&seek_max).max(0.001))
                            .step(0.001)
                            .disabled(move || {
                                !matches!(
                                    read(&slider_disabled.status),
                                    AudioPlayerStatus::Ready | AudioPlayerStatus::Buffering
                                )
                            }),
                    ),
            )
            .child(show(
                move || !read(&peaks).is_empty(),
                move || {
                    let p = waves.clone();
                    let peaks = p.peaks.clone();
                    waveform(
                        WaveformProps {
                            peaks,
                            ..WaveformProps::default()
                        }
                        .progress(move || {
                            let d = duration(&p);
                            if d > 0.0 {
                                (position(&p) / d).to_string().parse::<f32>().unwrap_or_default()
                            } else {
                                0.0
                            }
                        }),
                    )
                },
            ))
            .child(
                text_bound(move || format!("{} / {}", time(position(&clock)), time(duration(&clock)))).text_size(12.0),
            )
            .child(show(
                move || read(&loading) == AudioPlayerStatus::Error,
                move || {
                    let (copy, retry) = (error.error_text.clone(), error.on_retry.clone());
                    div()
                        .aria_live(Live::Polite)
                        .child(text_bound(move || read(&copy)))
                        .when_some(retry, |d, f| {
                            d.child(
                                button(ButtonVariant::Outline, ButtonSize::Sm)
                                    .child(text("Retry"))
                                    .on_click(move |_| {
                                        f.call(());
                                    }),
                            )
                        })
                },
            ))
    })
    .into_element()
}
