//! Read aloud: an icon button in the message actions that turns into a compact player (play and pause, progress,
//! time, speed, stop) through idle, preparing, playing, paused and failed. [`read_aloud_player`] is the player on
//! its own, for another engine or for showing states; [`read_aloud_text`] marks the sentence being read.
//!
//! gui has no audio output and no speech engine, so the voice is the caller's: a [`MessageAudio`] its backend
//! drives, a synthesizer (`on_synthesize`, called once on first play with a [`ReadAloudJob`] it resolves with the
//! audio's length and sentence timings; stopping first cancels the job), or a known `duration` played on the clock.
//! With none of these the button stays visible but inert, with a tooltip saying why.
//!
//! The player is a group named Read aloud with a `progressbar` and its time read as 0:12 of 1:04; preparing and
//! paused are said politely and failures are alerts. The speed button names the current and the next speed. Opened
//! by pointer the player grows from the button over 150 ms; from the keyboard it appears at once and focus moves to
//! play; Stop returns focus to the button. The sentence mark changes instantly.

use std::rc::Rc;

use gui::component::{dynamic_view, once};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Div, Element, FocusHandle, Icon, Live, Model, Role, Signal, Span, div, icon, span,
    text_bound, text_spans,
};

use crate::conversation::message_audio::{MessageAudio, format_clock, use_message_audio};
use crate::conversation::parts::{announcer, call, glyph, icon_button};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// Where a reader is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ReadAloudStatus {
    /// The button.
    #[default]
    Idle,
    /// Getting the audio ready.
    Preparing,
    /// Reading.
    Playing,
    /// Paused part way.
    Paused,
    /// It could not read.
    Failed,
}

/// The speeds the speed button cycles by default.
pub const READ_ALOUD_RATES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];

/// A speed as the button writes it: 1×, 1.25×.
#[must_use]
pub fn format_rate(rate: f32) -> String {
    let s = format!("{rate:.2}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    format!("{s}×")
}

/// The sentences of `text`, as the reader splits them: after `.`, `!` or `?` and the space that follows.
#[must_use]
pub fn read_aloud_sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        cur.push(ch);
        if matches!(ch, '.' | '!' | '?') && chars.peek().is_none_or(|n| n.is_whitespace()) {
            let s = cur.trim().to_owned();
            if !s.is_empty() {
                out.push(s);
            }
            cur.clear();
        }
    }
    let s = cur.trim().to_owned();
    if !s.is_empty() {
        out.push(s);
    }
    out
}

/// Even timings for `sentences` over `duration` seconds, by length.
#[must_use]
pub fn spread_timings(sentences: &[String], duration: f32) -> Vec<(f32, f32)> {
    let small = |n: usize| f32::from(u16::try_from(n).unwrap_or(u16::MAX));
    let total: usize = sentences.iter().map(|s| s.chars().count().max(1)).sum();
    let mut at = 0.0;
    sentences
        .iter()
        .map(|s| {
            let len = duration * small(s.chars().count().max(1)) / small(total.max(1));
            let t = (at, at + len);
            at += len;
            t
        })
        .collect()
}

/// The sentence being read at `position` seconds.
#[must_use]
pub fn sentence_at(timings: &[(f32, f32)], position: f32) -> Option<usize> {
    timings.iter().position(|(a, b)| position >= *a && position < *b)
}

/// What a player shows.
#[derive(Clone)]
#[non_exhaustive]
pub struct ReadAloudPlayerProps {
    /// Its state (a value or a closure).
    pub status: Value<ReadAloudStatus>,
    /// How far, 0 to 1 (a value or a closure).
    pub progress: Value<f32>,
    /// Seconds read (a value or a closure).
    pub elapsed: Value<f32>,
    /// The length once known (a value or a closure).
    pub duration: Value<Option<f32>>,
    /// The speed (a value or a closure).
    pub rate: Value<f32>,
    /// The speeds the button cycles.
    pub rates: Vec<f32>,
    /// What went wrong and how to fix it (a value or a closure).
    pub error: Value<String>,
    /// The button's name and tooltip.
    pub label: String,
    /// Why the button is inert, when it is: no voice to read with.
    pub unavailable: Option<String>,
    /// Play or pause; on the idle button, start.
    pub on_toggle: Option<Callback<()>>,
    /// The next speed was chosen.
    pub on_rate: Option<Callback<f32>>,
    /// Stop.
    pub on_stop: Option<Callback<()>>,
    /// Retry after a failure.
    pub on_retry: Option<Callback<()>>,
}

impl Default for ReadAloudPlayerProps {
    fn default() -> Self {
        Self {
            status: Value::Fixed(ReadAloudStatus::Idle),
            progress: Value::Fixed(0.0),
            elapsed: Value::Fixed(0.0),
            duration: Value::Fixed(None),
            rate: Value::Fixed(1.0),
            rates: READ_ALOUD_RATES.to_vec(),
            error: Value::Fixed(String::new()),
            label: "Read aloud".to_owned(),
            unavailable: None,
            on_toggle: None,
            on_rate: None,
            on_stop: None,
            on_retry: None,
        }
    }
}

impl ReadAloudPlayerProps {
    setters!(rates: Vec<f32>, label: String, unavailable: Option<String>);

    /// Set [`status`](Self::status): a value or a closure.
    #[must_use]
    pub fn status<M>(mut self, v: impl IntoValue<ReadAloudStatus, M>) -> Self {
        self.status = v.into_value();
        self
    }

    /// Set [`progress`](Self::progress): a value or a closure.
    #[must_use]
    pub fn progress<M>(mut self, v: impl IntoValue<f32, M>) -> Self {
        self.progress = v.into_value();
        self
    }

    /// Set [`elapsed`](Self::elapsed): a value or a closure.
    #[must_use]
    pub fn elapsed<M>(mut self, v: impl IntoValue<f32, M>) -> Self {
        self.elapsed = v.into_value();
        self
    }

    /// Set [`duration`](Self::duration): a value or a closure.
    #[must_use]
    pub fn duration<M>(mut self, v: impl IntoValue<Option<f32>, M>) -> Self {
        self.duration = v.into_value();
        self
    }

    /// Set [`rate`](Self::rate): a value or a closure.
    #[must_use]
    pub fn rate<M>(mut self, v: impl IntoValue<f32, M>) -> Self {
        self.rate = v.into_value();
        self
    }

    /// Set [`error`](Self::error): a value or a closure.
    #[must_use]
    pub fn error<M>(mut self, v: impl IntoValue<String, M>) -> Self {
        self.error = v.into_value();
        self
    }

    /// Set [`on_toggle`](Self::on_toggle).
    #[must_use]
    pub fn on_toggle(mut self, f: impl Fn() + 'static) -> Self {
        self.on_toggle = Some(Callback::new(move |()| f()));
        self
    }

    /// Set [`on_rate`](Self::on_rate).
    #[must_use]
    pub fn on_rate(mut self, f: impl Fn(f32) + 'static) -> Self {
        self.on_rate = Some(Callback::new(f));
        self
    }

    /// Set [`on_stop`](Self::on_stop).
    #[must_use]
    pub fn on_stop(mut self, f: impl Fn() + 'static) -> Self {
        self.on_stop = Some(Callback::new(move |()| f()));
        self
    }

    /// Set [`on_retry`](Self::on_retry).
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }
}

/// The speed after `rate` in `rates`.
fn next_rate(rates: &[f32], rate: f32) -> f32 {
    let at = rates.iter().position(|r| (r - rate).abs() < 0.01);
    match at {
        Some(i) => rates.get(i.saturating_add(1)).or(rates.first()).copied().unwrap_or(1.0),
        None => rates.first().copied().unwrap_or(1.0),
    }
}

/// The player: the idle button, the pill, or the failure.
#[must_use]
pub fn read_aloud_player(props: ReadAloudPlayerProps) -> Element {
    player(props, FocusHandle::new(), FocusHandle::new(), Signal::new(false))
}

/// The player with the button's and play's focus handles, and whether it opened from the keyboard.
fn player(
    props: ReadAloudPlayerProps,
    button_focus: FocusHandle,
    play_focus: FocusHandle,
    by_key: Signal<bool>,
) -> Element {
    once::component(move || {
        let c = use_chatcn();
        let p = Rc::new(props.clone());
        let status_v = p.status.clone();
        let status = Computed::new(move || crate::read(&status_v));
        let kind = move || match status.get() {
            ReadAloudStatus::Idle => 0_u8,
            ReadAloudStatus::Failed => 2,
            _ => 1,
        };
        let spoken = move || match status.get() {
            ReadAloudStatus::Preparing => "Preparing audio".to_owned(),
            ReadAloudStatus::Paused => "Paused".to_owned(),
            _ => String::new(),
        };
        div()
            .named("read-aloud")
            .display(Display::Flex)
            .align_items(Align::Center)
            .child(dynamic_view(kind, move |k| match k {
                0 => idle_button(c, &p, button_focus).into_element(),
                2 => failure(c, &p).into_element(),
                _ => pill(c, &p, status, play_focus, by_key).into_element(),
            }))
            .child(announcer("read-aloud-said", spoken))
    })
    .into_element()
}

fn idle_button(c: ChatcnHandle, p: &ReadAloudPlayerProps, focus: FocusHandle) -> Element {
    let label = p.label.clone();
    let tip = p.unavailable.clone().unwrap_or_else(|| label.clone());
    let off = p.unavailable.is_some();
    let toggle = p.on_toggle.clone();
    let b = icon_button(
        c,
        "read-aloud-button",
        28.0,
        move || label.clone(),
        glyph(super::glyphs::volume()),
    )
    .track_focus(focus)
    .unavailable(off)
    .on_click(move |_| {
        if !off {
            call(toggle.as_ref(), ());
        }
    });
    shadcn::tooltip(b, gui::text(tip)).into_element()
}

fn failure(c: ChatcnHandle, p: &ReadAloudPlayerProps) -> Div {
    let err = p.error.clone();
    let retry = p.on_retry.clone();
    let stop = p.on_stop.clone();
    div()
        .named("read-aloud-failed")
        .role(Role::Alert)
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .height(32.0)
        .padding_left(10.0)
        .padding_right(4.0)
        .radius(16.0)
        .background(move || c.get().fill)
        .text_size(12.0)
        .icon_size(14.0)
        .text_color(move || c.get().fg_muted)
        .child(icon(Icon::CircleAlert).text_color(move || c.get().status.red.fg))
        .child(text_bound(move || {
            let e = crate::read(&err);
            if e.is_empty() {
                "Could not read aloud. Try again.".to_owned()
            } else {
                e
            }
        }))
        .when(retry.is_some(), |d| {
            d.child(
                shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Xs)
                    .named("read-aloud-retry")
                    .icon_start(icon(Icon::RotateCcw))
                    .child("Retry")
                    .on_click(move |_| call(retry.as_ref(), ())),
            )
        })
        .child(
            icon_button(c, "read-aloud-dismiss", 24.0, || "Dismiss".to_owned(), glyph(Icon::X))
                .on_click(move |_| call(stop.as_ref(), ())),
        )
}

fn pill(
    c: ChatcnHandle,
    p: &ReadAloudPlayerProps,
    status: Computed<ReadAloudStatus>,
    play_focus: FocusHandle,
    by_key: Signal<bool>,
) -> Div {
    let (progress, elapsed, duration, rate) = (
        p.progress.clone(),
        p.elapsed.clone(),
        p.duration.clone(),
        p.rate.clone(),
    );
    let (time_e, time_d) = (elapsed.clone(), duration.clone());
    let (label_e, label_d) = (elapsed, duration);
    let (fill, rate_label, rate_next) = (progress.clone(), rate.clone(), rate.clone());
    let (rates, rates_label) = (p.rates.clone(), p.rates.clone());
    let (toggle, on_rate, stop) = (p.on_toggle.clone(), p.on_rate.clone(), p.on_stop.clone());
    let playing = move || status.get() == ReadAloudStatus::Playing;
    let preparing = move || status.get() == ReadAloudStatus::Preparing;
    let pi = Interaction::new();
    let play = div()
        .named("read-aloud-play")
        .interaction(pi)
        .role(Role::Button)
        .track_focus(play_focus)
        .focusable()
        .hit_slop(10.0)
        .aria_label(move || {
            Some(match status.get() {
                ReadAloudStatus::Playing => "Pause".to_owned(),
                ReadAloudStatus::Preparing => "Preparing audio".to_owned(),
                _ => "Play".to_owned(),
            })
        })
        .unavailable(preparing)
        .size(24.0)
        .radius(12.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .icon_size(12.0)
        .cursor(Cursor::Pointer)
        .background(move || c.get().primary)
        .text_color(move || c.get().primary_fg)
        .ring(move || pi.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_click(move |_| {
            if !preparing() {
                call(toggle.as_ref(), ());
            }
        })
        .child(dynamic_view(
            move || status.get(),
            |s| {
                let g = match s {
                    ReadAloudStatus::Playing => icon(super::glyphs::pause()),
                    ReadAloudStatus::Preparing => icon(Icon::LoaderCircle).animation(spin()),
                    _ => icon(super::glyphs::play()),
                };
                g.animation(motion::swap_in(0.9))
            },
        ));
    let track = div()
        .named("read-aloud-progress")
        .role(Role::ProgressIndicator)
        .aria_label("Progress".to_owned())
        .aria_value_range(move || {
            let v = (crate::read(&progress).clamp(0.0, 1.0) * 100.0).round();
            let e = format_clock(crate::read(&label_e));
            let words = match crate::read(&label_d) {
                Some(d) => format!("{v}%, {e} of {}", format_clock(d)),
                None => format!("{v}%, {e}"),
            };
            gui::ValueRange::default()
                .min(0.0)
                .max(100.0)
                .now(Some(f64::from(v)))
                .text(Some(words))
        })
        .width(80.0)
        .height(3.0)
        .radius(1.5)
        .overflow(Overflow::Hidden)
        .background(move || c.get().border)
        .child(
            div()
                .named("read-aloud-progress-fill")
                .height(pct(100.0))
                .width(move || pct(crate::read(&fill).clamp(0.0, 1.0) * 100.0))
                .background(move || c.get().fg),
        );
    let ri = Interaction::new();
    let speed = div()
        .named("read-aloud-rate")
        .interaction(ri)
        .role(Role::Button)
        .focusable()
        .hit_slop(10.0)
        .aria_label(move || {
            let now = crate::read(&rate_label);
            Some(format!(
                "Speed {}, change to {}",
                format_rate(now),
                format_rate(next_rate(&rates_label, now))
            ))
        })
        .min_width(32.0)
        .height(24.0)
        .padding_x(4.0)
        .radius(move || c.get().radius.sm)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .text_size(12.0)
        .font_weight(500)
        .tabular_nums(true)
        .cursor(Cursor::Pointer)
        .text_color(move || if ri.hovered() { c.get().fg } else { c.get().fg_muted })
        .ring(move || ri.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_click(move |_| call(on_rate.as_ref(), next_rate(&rates, crate::read(&rate_next))))
        .child(text_bound(move || format_rate(crate::read(&rate))));
    let stop_b = icon_button(
        c,
        "read-aloud-stop",
        24.0,
        || "Stop".to_owned(),
        div().size(10.0).radius(2.0).background(move || c.get().fg_muted),
    )
    .on_click(move |_| call(stop.as_ref(), ()));
    let el = div()
        .named("read-aloud-player")
        .role(Role::Group)
        .aria_label("Read aloud".to_owned())
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(8.0)
        .height(32.0)
        .padding_left(4.0)
        .padding_right(4.0)
        .radius(16.0)
        .background(move || c.get().fill)
        .aria_live(Live::Off)
        .child(play)
        .child(track)
        .child(
            text_bound(move || {
                let e = format_clock(crate::read(&time_e));
                match crate::read(&time_d) {
                    Some(d) if !playing() => format!("{e} / {}", format_clock(d)),
                    _ => e,
                }
            })
            .named("read-aloud-time")
            .text_size(12.0)
            .tabular_nums(true)
            .text_color(move || c.get().fg_muted),
        )
        .child(speed)
        .child(stop_b);
    if by_key.get_untracked() {
        // Opened from the keyboard: at once, and play takes focus.
        play_focus.focus();
        el
    } else {
        el.animation(motion::enter(motion::FAST))
    }
}

/// A slow spin for the preparing glyph (held still under reduced motion).
fn spin() -> gui::Animation {
    gui::Animation::new(
        vec![gui::motion::Keyframe::new(
            1.0,
            gui::motion::Pose::default().rotate(Some(360.0)),
        )],
        0.8,
        gui::Easing::Linear,
    )
    .infinite()
}

/// A job for a synthesizer: resolve it with the audio's length and sentence timings, or fail it. It is cancelled
/// when the reader stops first; a late answer is then ignored.
#[derive(Clone, Copy, Debug)]
pub struct ReadAloudJob {
    id: u64,
    current: Signal<u64>,
    ready: Signal<Option<Prepared>>,
    failed: Signal<Option<String>>,
}

/// Prepared audio: its length and its sentence timings.
type Prepared = (f32, Vec<(f32, f32)>);

impl ReadAloudJob {
    /// Whether the reader stopped before this job finished.
    #[must_use]
    pub fn is_cancelled(self) -> bool {
        !self.current.is_alive() || self.current.get_untracked() != self.id
    }

    /// The audio is ready: `duration` seconds, with `timings` per sentence (empty to spread them by length).
    pub fn resolve(self, duration: f32, timings: Vec<(f32, f32)>) {
        if !self.is_cancelled() {
            self.ready.set(Some((duration, timings)));
        }
    }

    /// It could not be made: `message` says how to fix it.
    pub fn fail(self, message: impl Into<String>) {
        if !self.is_cancelled() {
            self.failed.set(Some(message.into()));
        }
    }
}

/// A reader being built: the speed is the caller's (`rate`) or its own (`default_rate`).
#[must_use]
pub struct ReadAloud {
    text: Value<String>,
    audio: Option<MessageAudio>,
    duration: Option<f32>,
    timings: Vec<(f32, f32)>,
    on_synthesize: Option<Callback<ReadAloudJob>>,
    rate: Bind<f32>,
    rates: Vec<f32>,
    on_sentence_change: Option<Callback<Option<usize>>>,
    on_end: Option<Callback<()>>,
    on_error: Option<Callback<String>>,
    label: String,
}

/// Read `text` aloud.
pub fn read_aloud<M>(text: impl IntoValue<String, M>) -> ReadAloud {
    ReadAloud {
        text: text.into_value(),
        audio: None,
        duration: None,
        timings: Vec::new(),
        on_synthesize: None,
        rate: Bind::default_value(1.0),
        rates: READ_ALOUD_RATES.to_vec(),
        on_sentence_change: None,
        on_end: None,
        on_error: None,
        label: "Read aloud".to_owned(),
    }
}

impl ReadAloud {
    /// Read through `audio`, the caller's player.
    pub fn audio(mut self, audio: MessageAudio) -> Self {
        self.audio = Some(audio);
        self
    }

    /// The audio is ready and `seconds` long (played on the clock without a backend).
    pub fn duration(mut self, seconds: f32) -> Self {
        self.duration = Some(seconds);
        self
    }

    /// Sentence timings in seconds.
    pub fn timings(mut self, timings: Vec<(f32, f32)>) -> Self {
        self.timings = timings;
        self
    }

    /// Make the audio on first play: `f` gets a job to resolve.
    pub fn on_synthesize(mut self, f: impl Fn(ReadAloudJob) + 'static) -> Self {
        self.on_synthesize = Some(Callback::new(f));
        self
    }

    /// The speed is the caller's, both ways.
    pub fn rate(mut self, rate: impl Into<Model<f32>>) -> Self {
        self.rate = self.rate.with_model(rate);
        self
    }

    /// The speed starts at `rate`, kept by the reader.
    pub fn default_rate(mut self, rate: f32) -> Self {
        self.rate = self.rate.with_default(rate);
        self
    }

    /// Hears every change of the speed.
    pub fn on_rate_change(mut self, f: impl Into<Callback<f32>>) -> Self {
        self.rate = self.rate.on_change(f);
        self
    }

    /// The speeds the button cycles.
    pub fn rates(mut self, rates: Vec<f32>) -> Self {
        self.rates = rates;
        self
    }

    /// Hears the sentence being read (`None` when none is).
    pub fn on_sentence_change(mut self, f: impl Fn(Option<usize>) + 'static) -> Self {
        self.on_sentence_change = Some(Callback::new(f));
        self
    }

    /// Hears the end.
    pub fn on_end(mut self, f: impl Fn() + 'static) -> Self {
        self.on_end = Some(Callback::new(move |()| f()));
        self
    }

    /// Hears a failure.
    pub fn on_error(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_error = Some(Callback::new(f));
        self
    }

    /// The button's name and tooltip.
    pub fn label(mut self, label: impl Into<String>) -> Self {
        self.label = label.into();
        self
    }
}

impl IntoElement for ReadAloud {
    fn into_element(self) -> Element {
        let Self {
            text,
            audio,
            duration,
            timings,
            on_synthesize,
            rate,
            rates,
            on_sentence_change,
            on_end,
            on_error,
            label,
        } = self;
        once::component(move || {
            let own = audio.is_none();
            let a = audio.unwrap_or_else(|| use_message_audio(duration.unwrap_or(0.0)));
            let rate = once::use_model(rate.clone());
            let _rate = gui::watch(move || rate.get().unwrap_or(1.0), move |r, _| a.set_rate(*r));
            a.set_rate(gui::untrack(|| rate.get().unwrap_or(1.0)));
            let opened = Signal::new(false);
            let preparing = Signal::new(false);
            let failed: Signal<Option<String>> = Signal::new(None);
            let ticket = Signal::new(0_u64);
            let ready: Signal<Option<Prepared>> = Signal::new(None);
            let made: Signal<Vec<(f32, f32)>> = Signal::new(timings.clone());
            let has_voice = !own || duration.is_some() || on_synthesize.is_some();
            let needs_synth = on_synthesize.is_some() && duration.is_none() && own;
            let by_key = Signal::new(false);
            let button_focus = FocusHandle::new();
            let play_focus = FocusHandle::new();
            // A resolved job: take its length and timings and start.
            let _ready = gui::watch(
                move || ready.get().is_some(),
                move |r, _| {
                    if *r && let Some((d, t)) = ready.get_untracked() {
                        a.set_duration(d);
                        made.set(t);
                        preparing.set(false);
                        a.play();
                    }
                },
            );
            let errored = on_error.clone();
            let _failed = gui::watch(
                move || failed.get(),
                move |f, _| {
                    if let Some(m) = f {
                        preparing.set(false);
                        call(errored.as_ref(), m.clone());
                    }
                },
            );
            let synth = on_synthesize.clone();
            let start = move || {
                opened.set(true);
                failed.set(None);
                if needs_synth && ready.get_untracked().is_none() {
                    preparing.set(true);
                    let job = ReadAloudJob {
                        id: ticket.get_untracked(),
                        current: ticket,
                        ready,
                        failed,
                    };
                    call(synth.as_ref(), job);
                } else {
                    a.play();
                }
            };
            let stop = move || {
                // Stopping first cancels a job still running.
                if preparing.get_untracked() {
                    ticket.update(|t| *t = t.wrapping_add(1));
                }
                preparing.set(false);
                failed.set(None);
                a.stop();
                opened.set(false);
                button_focus.focus();
            };
            let ended = on_end.clone();
            let _end = gui::watch(
                move || a.ends(),
                move |_, _| {
                    opened.set(false);
                    call(ended.as_ref(), ());
                },
            );
            let text_now = text.clone();
            let sentence = Computed::new(move || {
                if !opened.get() || preparing.get() {
                    return None;
                }
                let t = made.get();
                let t = if t.is_empty() {
                    spread_timings(&read_aloud_sentences(&crate::read(&text_now)), a.duration())
                } else {
                    t
                };
                sentence_at(&t, a.position())
            });
            let heard = on_sentence_change.clone();
            let _sentence = gui::watch(move || sentence.get(), move |s, _| call(heard.as_ref(), *s));
            let status = move || {
                if failed.with(Option::is_some) {
                    ReadAloudStatus::Failed
                } else if preparing.get() {
                    ReadAloudStatus::Preparing
                } else if !opened.get() {
                    ReadAloudStatus::Idle
                } else if a.playing() {
                    ReadAloudStatus::Playing
                } else {
                    ReadAloudStatus::Paused
                }
            };
            let start_toggle = start.clone();
            let props = ReadAloudPlayerProps::default()
                .status(status)
                .progress(move || a.progress())
                .elapsed(move || a.position())
                .duration(move || (a.duration() > 0.0).then(|| a.duration()))
                .rate(move || a.rate())
                .rates(rates.clone())
                .error(move || failed.get().unwrap_or_default())
                .label(label)
                .unavailable((!has_voice).then(|| "No speech engine here. Pass audio or a synthesizer.".to_owned()))
                .on_toggle(move || {
                    if opened.get_untracked() {
                        a.toggle();
                    } else {
                        start_toggle();
                    }
                })
                .on_rate(move |r| rate.set(r))
                .on_stop(stop)
                .on_retry(move || {
                    ticket.update(|t| *t = t.wrapping_add(1));
                    start();
                });
            div()
                .on_key_down(move |ev| {
                    // From the keyboard the player appears at once and play takes focus.
                    if (ev.is(gui::NamedKey::Enter) || ev.is(gui::NamedKey::Space)) && !opened.get_untracked() {
                        by_key.set(true);
                    }
                    false
                })
                .on_mouse_down(move |_| by_key.set(false))
                .child(player(props, button_focus, play_focus, by_key))
        })
        .into_element()
    }
}

/// `text` with sentence `active` marked (none when `None`), split as the reader splits it.
#[must_use]
pub fn read_aloud_text<M, N>(text: impl IntoValue<String, M>, active: impl IntoValue<Option<usize>, N>) -> gui::Text {
    let c = use_chatcn();
    let (text, active) = (text.into_value(), active.into_value());
    text_spans(move || {
        let t = c.get();
        let on = crate::read(&active);
        let sentences = read_aloud_sentences(&crate::read(&text));
        let n = sentences.len();
        sentences
            .into_iter()
            .enumerate()
            .map(|(i, s)| {
                let words = if i.saturating_add(1) < n { format!("{s} ") } else { s };
                let sp: Span = span(words);
                if on == Some(i) {
                    sp.background(Some(t.fill_active)).text_color(Some(t.fg))
                } else {
                    sp
                }
            })
            .collect()
    })
    .named("read-aloud-text")
}
