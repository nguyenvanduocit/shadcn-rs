//! Read along: a message read aloud with the word being spoken lit behind the text. Everything is derived from
//! the playhead ([`MessageAudio`]), so pausing, seeking, a speed change or a click on a word to start there all keep
//! it in step. Words ahead of the voice are a step quieter and settle to ink once spoken; before it starts and once
//! it has finished the text is plain ink.
//!
//! Word marks come from the caller's speech service ([`read_along`]), or [`time_words`] spreads a duration over the
//! words by length with pauses at punctuation ([`read_along_text`]). The player bar under the text (play, a track
//! that is a slider, the time and the speed) can be left out for a clock shared with another player. The text stays
//! plain text for the reader; the highlight is decorative.

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Callback, Computed, DragPhase, Element, Icon, KeyEvent, NamedKey, Role, Signal, Span, Toggled, div, icon, span,
    text_bound,
};
use shadcn::ShimmerExt;

use crate::conversation::message_audio::{MessageAudio, format_clock, use_message_audio};
use crate::conversation::parts::call;
use crate::conversation::read_aloud::{READ_ALOUD_RATES, format_rate};
use crate::motion;
use crate::theme::use_chatcn;

/// A word and when it is spoken, in seconds.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct TimedWord {
    /// The word as written, with its punctuation.
    pub text: String,
    /// When it starts.
    pub start: f32,
    /// When it ends.
    pub end: f32,
}

impl TimedWord {
    /// `text` spoken from `start` to `end`.
    pub fn new(text: impl Into<String>, start: f32, end: f32) -> Self {
        Self {
            text: text.into(),
            start,
            end,
        }
    }
}

/// Where the voice is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ReadAlongStatus {
    /// Getting the audio ready.
    Preparing,
    /// Ready to read.
    #[default]
    Ready,
    /// It could not read.
    Error,
}

/// Every string the player says. `{position}`, `{duration}` stand for whole seconds and `{word}` for the word.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ReadAlongLabels {
    /// "Read aloud".
    pub play: String,
    /// "Pause".
    pub pause: String,
    /// "Preparing audio".
    pub preparing: String,
    /// "Could not read this aloud."
    pub failed: String,
    /// "Try again".
    pub retry: String,
    /// "Playback speed, {rate}".
    pub rate: String,
    /// "Reading position".
    pub track: String,
    /// "{position} seconds of {duration} seconds".
    pub seconds_of: String,
    /// ", at \"{word}\"".
    pub at_word: String,
}

impl Default for ReadAlongLabels {
    fn default() -> Self {
        Self {
            play: "Read aloud".to_owned(),
            pause: "Pause".to_owned(),
            preparing: "Preparing audio".to_owned(),
            failed: "Could not read this aloud.".to_owned(),
            retry: "Try again".to_owned(),
            rate: "Playback speed, {rate}".to_owned(),
            track: "Reading position".to_owned(),
            seconds_of: "{position} seconds of {duration} seconds".to_owned(),
            at_word: ", at \"{word}\"".to_owned(),
        }
    }
}

impl ReadAlongLabels {
    setters!(
        play: String,
        pause: String,
        preparing: String,
        failed: String,
        retry: String,
        rate: String,
        track: String,
        seconds_of: String,
        at_word: String,
    );
}

/// The weight of a word in time: its letters, plus a pause after a comma or a full stop.
fn weight(word: &str) -> f32 {
    let letters = word.chars().filter(|c| c.is_alphanumeric()).count().max(1);
    let pause = match word.chars().last() {
        Some('.' | '!' | '?') => 4,
        Some(',' | ';' | ':') => 2,
        _ => 0,
    };
    f32::from(u16::try_from(letters.saturating_add(1).saturating_add(pause)).unwrap_or(u16::MAX))
}

/// The words of `text` spread over `duration` seconds by length, each followed by a pause at punctuation (the
/// pause is silence after the word, not part of it).
#[must_use]
pub fn time_words(text: &str, duration: f32) -> Vec<TimedWord> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let total: f32 = words.iter().map(|w| weight(w)).sum();
    if total <= 0.0 {
        return Vec::new();
    }
    let per = duration.max(0.0) / total;
    let mut at = 0.0;
    words
        .into_iter()
        .map(|w| {
            let letters =
                f32::from(u16::try_from(w.chars().filter(|c| c.is_alphanumeric()).count().max(1)).unwrap_or(u16::MAX));
            let spoken = (letters + 1.0) * per;
            let t = TimedWord::new(w, at, at + spoken);
            at += weight(w) * per;
            t
        })
        .collect()
}

/// The word the voice is on at `position`: the last that has started, so a pause keeps the word before it.
/// `None` before the first.
#[must_use]
pub fn word_at(words: &[TimedWord], position: f32) -> Option<usize> {
    let n = words.iter().take_while(|w| w.start <= position).count();
    n.checked_sub(1)
}

/// The speed after `rate`.
fn next_rate(rate: f32) -> f32 {
    let at = READ_ALOUD_RATES.iter().position(|r| (r - rate).abs() < 0.01);
    at.and_then(|i| READ_ALOUD_RATES.get(i.saturating_add(1)))
        .copied()
        .unwrap_or(1.0)
}

/// Whole seconds as text.
fn whole(seconds: f32) -> String {
    format!("{}", std::time::Duration::from_secs_f32(seconds.max(0.0)).as_secs())
}

/// Where the words come from.
#[derive(Clone)]
enum Words {
    Marked(Value<Vec<TimedWord>>),
    Spread(Value<String>, f32),
}

/// A read along being built.
#[must_use = "a read along does nothing until it is placed"]
pub struct ReadAlong {
    words: Words,
    audio: Option<MessageAudio>,
    status: Value<ReadAlongStatus>,
    controls: Value<bool>,
    on_retry: Option<Callback<()>>,
    labels: ReadAlongLabels,
}

/// Read along with `words`, timed by the caller's speech service.
pub fn read_along<M>(words: impl IntoValue<Vec<TimedWord>, M>) -> ReadAlong {
    ReadAlong {
        words: Words::Marked(words.into_value()),
        audio: None,
        status: Value::Fixed(ReadAlongStatus::Ready),
        controls: Value::Fixed(true),
        on_retry: None,
        labels: ReadAlongLabels::default(),
    }
}

/// Read along with `text` spoken over `duration` seconds, its words timed by [`time_words`].
pub fn read_along_text<M>(text: impl IntoValue<String, M>, duration: f32) -> ReadAlong {
    ReadAlong {
        words: Words::Spread(text.into_value(), duration),
        ..read_along(Vec::new())
    }
}

impl ReadAlong {
    /// Follow `audio`: the caller's backend, or a clock shared with another player.
    pub fn audio(mut self, audio: MessageAudio) -> Self {
        self.audio = Some(audio);
        self
    }

    /// Where the voice is.
    pub fn status<M>(mut self, status: impl IntoValue<ReadAlongStatus, M>) -> Self {
        self.status = status.into_value();
        self
    }

    /// Whether the player bar shows (the text alone for a clock shared with another player).
    pub fn controls<M>(mut self, controls: impl IntoValue<bool, M>) -> Self {
        self.controls = controls.into_value();
        self
    }

    /// "Try again" after a failure.
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// Every string, for translation.
    pub fn labels(mut self, labels: ReadAlongLabels) -> Self {
        self.labels = labels;
        self
    }
}

impl IntoElement for ReadAlong {
    fn into_element(self) -> Element {
        let Self {
            words,
            audio,
            status,
            controls,
            on_retry,
            labels,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let own_duration = match &words {
                Words::Spread(_, d) => *d,
                Words::Marked(_) => 0.0,
            };
            let own = audio.is_none();
            let a = audio.unwrap_or_else(|| use_message_audio(own_duration));
            let timed = match &words {
                Words::Marked(w) => {
                    let w = w.clone();
                    Computed::new(move || crate::read(&w))
                }
                Words::Spread(t, d) => {
                    let (t, d) = (t.clone(), *d);
                    Computed::new(move || time_words(&crate::read(&t), d))
                }
            };
            // Marked words on the reader's own clock: it is as long as the last word.
            let _length = gui::watch(
                move || timed.with(|w| w.last().map(|w| w.end)),
                move |end, _| {
                    if own
                        && let Some(e) = end
                        && a.duration_untracked() < *e
                    {
                        a.set_duration(*e);
                    }
                },
            );
            if own
                && let Some(e) = timed.with_untracked(|w| w.last().map(|w| w.end))
                && a.duration_untracked() < e
            {
                a.set_duration(e);
            }
            let st = status.clone();
            let state = Computed::new(move || crate::read(&st));
            // The reader put the playhead somewhere by hand (a word, a key, the track): it is part way even at 0.
            let placed = Signal::new(false);
            // Whether the voice is part way: started and not at the end.
            let reading = Computed::new(move || {
                let (p, d) = (a.position(), a.duration());
                a.playing() || ((p > 0.0 || placed.get()) && p < d)
            });
            let current = Computed::new(move || {
                if reading.get() {
                    timed.with(|w| word_at(w, a.position()))
                } else {
                    None
                }
            });
            let seek_word = move |i: usize| {
                if let Some(w) = timed.with_untracked(|w| w.get(i).cloned()) {
                    placed.set(true);
                    a.seek(w.start);
                }
            };
            let seek_to = move |s: f32| {
                placed.set(true);
                a.seek(s);
            };
            // The text: one span per word, coloured from the playhead.
            let texts = Computed::new(move || timed.with(|w| w.iter().map(|w| w.text.clone()).collect::<Vec<_>>()));
            let paragraph = div()
                .named("read-along-text")
                .width(pct(100.0))
                .text_size(15.0)
                .line_height(LineHeight::Px(24.0))
                .text_color(move || c.get().fg)
                .child(dynamic_view(
                    move || texts.get(),
                    move |ws| {
                        let n = ws.len();
                        let spans: Vec<Span> = ws
                            .iter()
                            .enumerate()
                            .flat_map(|(i, w)| {
                                // The space after a word is its own plain span, so the highlight hugs the word.
                                let space = (i.saturating_add(1) < n).then(|| span(" "));
                                let word = span(w.clone())
                                    .text_color(move || {
                                        let t = c.get();
                                        match current.get() {
                                            Some(at) if i > at => Some(t.fg_muted),
                                            _ => Some(t.fg),
                                        }
                                    })
                                    .background(move || {
                                        (current.get() == Some(i)).then(|| c.get().accent.opacity(0.14))
                                    })
                                    .radius(5.0)
                                    .cursor(Cursor::Pointer)
                                    .on_click(move |_| {
                                        if state.get_untracked() == ReadAlongStatus::Ready {
                                            seek_word(i);
                                            a.play();
                                        }
                                    });
                                std::iter::once(word).chain(space)
                            })
                            .collect();
                        gui::text("").spans(spans)
                    },
                ));
            // The player bar.
            let bar = {
                let labels = labels.clone();
                let on_retry = on_retry.clone();
                move || {
                    let labels = labels.clone();
                    let on_retry = on_retry.clone();
                    let pi = Interaction::new();
                    let (l_play, l_pause) = (labels.play.clone(), labels.pause.clone());
                    let ready = move || state.get() == ReadAlongStatus::Ready;
                    let play = div()
                        .named("read-along-play")
                        .interaction(pi)
                        .role(Role::Button)
                        .focusable()
                        .hit_slop(6.0)
                        .aria_label(move || Some(if a.playing() { l_pause.clone() } else { l_play.clone() }))
                        .aria_pressed(move || Some(if a.playing() { Toggled::True } else { Toggled::False }))
                        .disabled(move || !ready())
                        .size(32.0)
                        .flex_shrink(0.0)
                        .radius(16.0)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .justify_content(Justify::Center)
                        .icon_size(14.0)
                        .cursor(Cursor::Pointer)
                        .opacity(move || if ready() { 1.0 } else { 0.5 })
                        .background(move || if pi.hovered() { c.get().fill_hover } else { c.get().fill })
                        .text_color(move || c.get().fg)
                        .transition(Properties::COLORS)
                        .duration_ms(motion::FAST * 1000.0)
                        .ring(move || pi.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                        .on_click(move |_| {
                            if state.get_untracked() == ReadAlongStatus::Ready {
                                a.toggle();
                            }
                        })
                        .child(dynamic_view(
                            move || (state.get() == ReadAlongStatus::Preparing, a.playing()),
                            |(prep, playing)| {
                                let g = if *prep {
                                    icon(Icon::LoaderCircle).animation(spin())
                                } else if *playing {
                                    icon(super::glyphs::pause())
                                } else {
                                    icon(super::glyphs::play())
                                };
                                g.animation(motion::swap_in(0.9))
                            },
                        ));
                    let play = motion::pressable(play, pi, motion::PRESS_SCALE);
                    let ti = Interaction::new();
                    let (track_l, of, at_word) =
                        (labels.track.clone(), labels.seconds_of.clone(), labels.at_word.clone());
                    let key = move |ev: &KeyEvent| {
                        let n = timed.with_untracked(Vec::len);
                        let at = current.get_untracked();
                        if ev.is(NamedKey::ArrowRight) || ev.is(NamedKey::ArrowUp) {
                            let next = at.map_or(0, |i| i.saturating_add(1));
                            if next < n {
                                seek_word(next);
                            } else {
                                seek_to(a.duration_untracked());
                            }
                        } else if ev.is(NamedKey::ArrowLeft) || ev.is(NamedKey::ArrowDown) {
                            match at {
                                Some(i) if i > 0 => seek_word(i.saturating_sub(1)),
                                _ => seek_to(0.0),
                            }
                        } else if ev.is(NamedKey::Home) {
                            seek_to(0.0);
                        } else if ev.is(NamedKey::End) {
                            seek_to(a.duration_untracked());
                        } else {
                            return false;
                        }
                        true
                    };
                    let progress = move || {
                        let d = a.duration();
                        if d > 0.0 {
                            (a.position() / d).clamp(0.0, 1.0)
                        } else {
                            0.0
                        }
                    };
                    let track = div()
                        .named("read-along-track")
                        .interaction(ti)
                        .role(Role::Slider)
                        .focusable()
                        .aria_label(move || Some(track_l.clone()))
                        .aria_value_range(move || {
                            let (p, d) = (a.position(), a.duration());
                            let mut words = of.replace("{position}", &whole(p)).replace("{duration}", &whole(d));
                            if let Some(i) = current.get()
                                && let Some(w) = timed.with(|w| w.get(i).map(|w| w.text.clone()))
                            {
                                let bare: String = w.chars().filter(|c| c.is_alphanumeric() || *c == '\'').collect();
                                words.push_str(&at_word.replace("{word}", &bare));
                            }
                            gui::ValueRange::default()
                                .min(0.0)
                                .max(f64::from(d.round()))
                                .now(Some(f64::from(p.floor())))
                                .text(Some(words))
                        })
                        .position(Position::Relative)
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .height(24.0)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .radius(12.0)
                        .cursor(Cursor::Pointer)
                        .ring(move || ti.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                        .on_key_down(key)
                        .on_drag(move |ev| {
                            if ev.phase == DragPhase::Cancel {
                                return;
                            }
                            let b = ev.bounds;
                            let f = if b.width > 0.0 {
                                ((ev.x - b.x) / b.width).clamp(0.0, 1.0)
                            } else {
                                0.0
                            };
                            seek_to(f * a.duration_untracked());
                        })
                        .child(
                            div()
                                .width(pct(100.0))
                                .height(4.0)
                                .radius(2.0)
                                .overflow(Overflow::Hidden)
                                .background(move || c.get().fill_active)
                                .child(
                                    div()
                                        .named("read-along-track-fill")
                                        .height(pct(100.0))
                                        .width(move || pct(progress() * 100.0))
                                        .background(move || c.get().accent),
                                ),
                        )
                        .child(
                            div()
                                .aria_hidden(true)
                                .position(Position::Absolute)
                                .top(6.0)
                                .left(move || pct(progress() * 100.0))
                                .margin_left(-6.0)
                                .size(12.0)
                                .radius(6.0)
                                .background(move || c.get().fg)
                                .opacity(move || if ti.hovered() || ti.focus_visible() { 1.0 } else { 0.0 })
                                .transition(Properties::OPACITY)
                                .duration_ms(motion::FAST * 1000.0)
                                .pass_through(),
                        );
                    let time = div()
                        .named("read-along-time")
                        .flex_shrink(0.0)
                        .text_size(12.0)
                        .tabular_nums(true)
                        .text_color(move || c.get().fg_subtle)
                        .child(text_bound(move || {
                            format!("{} / {}", format_clock(a.position()), format_clock(a.duration()))
                        }));
                    let ri = Interaction::new();
                    let rate_words = labels.rate.clone();
                    let speed = div()
                        .named("read-along-rate")
                        .interaction(ri)
                        .role(Role::Button)
                        .focusable()
                        .hit_slop(8.0)
                        .aria_label(move || Some(rate_words.replace("{rate}", &format_rate(a.rate()))))
                        .min_width(36.0)
                        .height(28.0)
                        .padding_x(6.0)
                        .flex_shrink(0.0)
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .justify_content(Justify::Center)
                        .radius(move || c.get().radius.sm)
                        .text_size(12.0)
                        .font_weight(500)
                        .tabular_nums(true)
                        .cursor(Cursor::Pointer)
                        .background(move || ri.hovered().then(|| c.get().fill_hover))
                        .text_color(move || if ri.hovered() { c.get().fg } else { c.get().fg_subtle })
                        .ring(move || ri.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                        .on_click(move |_| a.set_rate(next_rate(a.rate_untracked())))
                        .child(text_bound(move || format_rate(a.rate())));
                    let ready_parts = div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .column_gap(12.0)
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .child(track)
                        .child(time)
                        .child(speed);
                    let preparing = labels.preparing.clone();
                    let (failed, retry_l) = (labels.failed.clone(), labels.retry);
                    let rest = dynamic_view(
                        move || state.get(),
                        move |s| match s {
                            ReadAlongStatus::Ready => ready_parts.clone().into_element(),
                            ReadAlongStatus::Preparing => div()
                                .named("read-along-preparing")
                                .text_size(13.0)
                                .font_weight(500)
                                .text_color(move || c.get().fg_muted)
                                .child(gui::text(preparing.clone()).shimmer(motion::shimmer()))
                                .into_element(),
                            ReadAlongStatus::Error => {
                                let retry = on_retry.clone();
                                div()
                                    .named("read-along-failed")
                                    .role(Role::Alert)
                                    .display(Display::Flex)
                                    .flex_wrap(true)
                                    .align_items(Align::Center)
                                    .column_gap(8.0)
                                    .text_size(13.0)
                                    .icon_size(14.0)
                                    .text_color(move || c.get().fg_muted)
                                    .child(
                                        div()
                                            .display(Display::Flex)
                                            .align_items(Align::Center)
                                            .column_gap(6.0)
                                            .child(
                                                icon(Icon::CircleAlert)
                                                    .aria_hidden(true)
                                                    .text_color(move || c.get().status.red.fg),
                                            )
                                            .child(gui::text(failed.clone())),
                                    )
                                    .when(retry.is_some(), |d| {
                                        d.child(
                                            shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Xs)
                                                .named("read-along-retry")
                                                .child(retry_l.clone())
                                                .on_click(move |_| call(retry.as_ref(), ())),
                                        )
                                    })
                                    .into_element()
                            }
                        },
                    );
                    div()
                        .named("read-along-controls")
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .column_gap(12.0)
                        .height(36.0)
                        .min_width(0.0)
                        .child(play)
                        .child(rest)
                }
            };
            let ctl = controls;
            div()
                .named("read-along")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .row_gap(12.0)
                .width(pct(100.0))
                .max_width(640.0)
                .min_width(0.0)
                .child(paragraph)
                .child(show(move || crate::read(&ctl), bar))
        })
        .into_element()
    }
}

/// A slow spin for the preparing glyph.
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
