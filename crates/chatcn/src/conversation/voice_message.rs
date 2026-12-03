//! Voice message: a voice note whose waveform is the seek bar. The loudness samples are resampled to a row of
//! bars; each bar is a faint track filled in ink up to the playhead, so the played part splits exactly where it
//! is, through a bar if need be. Press or drag the waveform to seek (the time follows the pointer and the audio
//! goes there on release), or use the arrow keys. The time shows the length until it plays, then the position;
//! speed cycles 1, 1.5 and 2×; an accent dot marks a note not played yet; the transcript opens underneath.
//!
//! gui has no audio output, so the sound is a [`MessageAudio`]: one the caller's backend drives (or shares with a
//! mini player), or the note's own, which plays a clock for `duration`. A note that could not load says so in an
//! alert and its controls go off.

use gui::component::{dynamic_view, once, show};
use gui::layout::engine::typed::{Align as Place2, Place};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Computed, Div, DragPhase, Element, Icon, KeyEvent, Model, NamedKey, Role, Signal, div, icon,
    text_bound,
};
use shadcn::ShimmerExt;

use crate::conversation::message_audio::{MessageAudio, format_clock, use_message_audio};
use crate::conversation::parts::{call, rise};
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// The speeds the speed button cycles.
pub const VOICE_MESSAGE_RATES: [f32; 3] = [1.0, 1.5, 2.0];

/// How many bars the waveform draws by default.
pub const VOICE_MESSAGE_BARS: usize = 52;

/// The look.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum VoiceMessageVariant {
    /// On a filled bubble.
    #[default]
    Bubble,
    /// No fill, for the other side of a chat.
    Flat,
}

/// Where the transcript is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum TranscriptStatus {
    /// None asked for: the note says it has none.
    #[default]
    Idle,
    /// Being written.
    Transcribing,
    /// Here.
    Done,
    /// It could not be made.
    Error,
}

/// Every string the note says. `{position}` and `{duration}` stand for whole seconds, `{rate}` for the speed.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct VoiceMessageLabels {
    /// "Play voice message".
    pub play: String,
    /// "Pause voice message".
    pub pause: String,
    /// "Seek".
    pub seek: String,
    /// "{position} seconds of {duration} seconds".
    pub seconds_of: String,
    /// "Playback speed, {rate}".
    pub speed: String,
    /// "Not played yet".
    pub unplayed: String,
    /// "Show transcript".
    pub show_transcript: String,
    /// "Hide transcript".
    pub hide_transcript: String,
    /// "Transcribing".
    pub transcribing: String,
    /// "No transcript for this one. The audio still plays."
    pub no_transcript: String,
    /// "Could not transcribe this one. The audio still plays."
    pub transcript_failed: String,
    /// "Could not load this voice message. Check your connection, then reload."
    pub load_failed: String,
}

impl Default for VoiceMessageLabels {
    fn default() -> Self {
        Self {
            play: "Play voice message".to_owned(),
            pause: "Pause voice message".to_owned(),
            seek: "Seek".to_owned(),
            seconds_of: "{position} seconds of {duration} seconds".to_owned(),
            speed: "Playback speed, {rate}".to_owned(),
            unplayed: "Not played yet".to_owned(),
            show_transcript: "Show transcript".to_owned(),
            hide_transcript: "Hide transcript".to_owned(),
            transcribing: "Transcribing".to_owned(),
            no_transcript: "No transcript for this one. The audio still plays.".to_owned(),
            transcript_failed: "Could not transcribe this one. The audio still plays.".to_owned(),
            load_failed: "Could not load this voice message. Check your connection, then reload.".to_owned(),
        }
    }
}

impl VoiceMessageLabels {
    setters!(
        play: String,
        pause: String,
        seek: String,
        seconds_of: String,
        speed: String,
        unplayed: String,
        show_transcript: String,
        hide_transcript: String,
        transcribing: String,
        no_transcript: String,
        transcript_failed: String,
        load_failed: String,
    );
}

/// `peaks` (any length, any scale) as `bars` heights in percent of the waveform's height: the loudest sample in
/// each slice, scaled to the loudest overall, never below 12 % so a quiet bar still shows.
#[must_use]
pub fn resample_peaks(peaks: &[f32], bars: usize) -> Vec<u8> {
    let n = peaks.len();
    if bars == 0 {
        return Vec::new();
    }
    let top = peaks.iter().fold(0.0_f32, |m, p| m.max(p.abs()));
    (0..bars)
        .map(|i| {
            let from = i.saturating_mul(n).checked_div(bars).unwrap_or(0);
            let to = (i.saturating_add(1).saturating_mul(n).checked_div(bars).unwrap_or(0))
                .max(from.saturating_add(1))
                .min(n);
            let loud = peaks
                .get(from..to)
                .unwrap_or_default()
                .iter()
                .fold(0.0_f32, |m, p| m.max(p.abs()));
            let f = if top > 0.0 { loud / top } else { 0.0 };
            let v = (12.0 + f * 88.0).round().clamp(12.0, 100.0);
            // `v` is a whole number in 12..=100.
            (12_u8..=100).find(|k| f32::from(*k) >= v).unwrap_or(100)
        })
        .collect()
}

/// The speed after `rate`.
fn next_rate(rate: f32) -> f32 {
    let at = VOICE_MESSAGE_RATES.iter().position(|r| (r - rate).abs() < 0.01);
    at.and_then(|i| VOICE_MESSAGE_RATES.get(i.saturating_add(1)))
        .copied()
        .unwrap_or(1.0)
}

/// A speed as the button writes it: 1×, 1.5×.
fn rate_text(rate: f32) -> String {
    let s = format!("{rate:.2}");
    format!("{}×", s.trim_end_matches('0').trim_end_matches('.'))
}

/// Whole seconds as text.
fn whole(seconds: f32) -> String {
    format!("{}", std::time::Duration::from_secs_f32(seconds.max(0.0)).as_secs())
}

/// A voice note being built.
#[must_use = "a voice message does nothing until it is placed"]
pub struct VoiceMessage {
    duration: f32,
    peaks: Value<Vec<f32>>,
    bars: usize,
    transcript: Value<Option<String>>,
    transcript_status: Option<Value<TranscriptStatus>>,
    open: Bind<bool>,
    unplayed: Value<bool>,
    on_played: Option<Callback<()>>,
    audio: Option<MessageAudio>,
    variant: Value<VoiceMessageVariant>,
    disabled: Value<bool>,
    error: Value<Option<String>>,
    labels: VoiceMessageLabels,
}

/// A voice note `duration` seconds long.
pub fn voice_message(duration: f32) -> VoiceMessage {
    VoiceMessage {
        duration,
        peaks: Value::Fixed(Vec::new()),
        bars: VOICE_MESSAGE_BARS,
        transcript: Value::Fixed(None),
        transcript_status: None,
        open: Bind::default_value(false),
        unplayed: Value::Fixed(false),
        on_played: None,
        audio: None,
        variant: Value::Fixed(VoiceMessageVariant::Bubble),
        disabled: Value::Fixed(false),
        error: Value::Fixed(None),
        labels: VoiceMessageLabels::default(),
    }
}

impl VoiceMessage {
    /// Loudness samples, any length and scale.
    pub fn peaks<M>(mut self, peaks: impl IntoValue<Vec<f32>, M>) -> Self {
        self.peaks = peaks.into_value();
        self
    }

    /// How many bars the waveform draws.
    pub fn bars(mut self, bars: usize) -> Self {
        self.bars = bars;
        self
    }

    /// What it says, once known.
    pub fn transcript<M>(mut self, transcript: impl IntoValue<Option<String>, M>) -> Self {
        self.transcript = transcript.into_value();
        self
    }

    /// Where the transcript is, when the caller knows; otherwise Done with a transcript and Idle without.
    pub fn transcript_status<M>(mut self, status: impl IntoValue<TranscriptStatus, M>) -> Self {
        self.transcript_status = Some(status.into_value());
        self
    }

    /// Whether the transcript is open is the caller's, both ways.
    pub fn transcript_open(mut self, open: impl Into<Model<bool>>) -> Self {
        self.open = self.open.with_model(open);
        self
    }

    /// The transcript starts open, kept by the note.
    pub fn default_transcript_open(mut self, open: bool) -> Self {
        self.open = self.open.with_default(open);
        self
    }

    /// Hears the transcript open and close.
    pub fn on_transcript_open_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.open = self.open.on_change(f);
        self
    }

    /// The accent dot until it is first played.
    pub fn unplayed<M>(mut self, unplayed: impl IntoValue<bool, M>) -> Self {
        self.unplayed = unplayed.into_value();
        self
    }

    /// Hears the first play.
    pub fn on_played(mut self, f: impl Fn() + 'static) -> Self {
        self.on_played = Some(Callback::new(move |()| f()));
        self
    }

    /// Play through `audio`: the caller's backend, or a clock shared with another player.
    pub fn audio(mut self, audio: MessageAudio) -> Self {
        self.audio = Some(audio);
        self
    }

    /// The look.
    pub fn variant<M>(mut self, variant: impl IntoValue<VoiceMessageVariant, M>) -> Self {
        self.variant = variant.into_value();
        self
    }

    /// Whether it is off.
    pub fn disabled<M>(mut self, disabled: impl IntoValue<bool, M>) -> Self {
        self.disabled = disabled.into_value();
        self
    }

    /// The audio could not load: what to say (empty for the default words). Play goes off.
    pub fn error<M>(mut self, error: impl IntoValue<Option<String>, M>) -> Self {
        self.error = error.into_value();
        self
    }

    /// Every string, for translation.
    pub fn labels(mut self, labels: VoiceMessageLabels) -> Self {
        self.labels = labels;
        self
    }
}

/// The waveform's bars: each a faint track filled in ink up to the playhead.
fn wave_bars(c: ChatcnHandle, heights: &[u8], progress: Computed<f32>, ease: Computed<bool>) -> Div {
    let n = heights.len();
    let count = f32::from(u16::try_from(n).unwrap_or(u16::MAX)).max(1.0);
    let mut row = div()
        .named("voice-message-bars")
        .aria_hidden(true)
        .position(Position::Absolute)
        .inset(0.0)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Between)
        .pass_through();
    for (i, h) in heights.iter().enumerate() {
        let at = f32::from(u16::try_from(i).unwrap_or(u16::MAX));
        row = row.child(
            div()
                .named("voice-message-bar")
                .width(2.0)
                .flex_shrink(0.0)
                .height(pct(f32::from(*h)))
                .radius(1.0)
                .overflow(Overflow::Hidden)
                .background(move || c.get().fg_faint)
                .child(
                    div()
                        .height(pct(100.0))
                        .width(move || pct((progress.get() * count - at).clamp(0.0, 1.0) * 100.0))
                        .background(move || c.get().fg)
                        .transition(Properties::WIDTH)
                        .duration_ms(move || if ease.get() { motion::FAST * 1000.0 } else { 0.0 }),
                ),
        );
    }
    row
}

impl IntoElement for VoiceMessage {
    fn into_element(self) -> Element {
        let Self {
            duration,
            peaks,
            bars,
            transcript,
            transcript_status,
            open,
            unplayed,
            on_played,
            audio,
            variant,
            disabled,
            error,
            labels,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let a = audio.unwrap_or_else(|| use_message_audio(duration));
            let open = once::use_model(open.clone());
            let (e1, d1) = (error.clone(), disabled.clone());
            let failed = Computed::new(move || crate::read(&e1).is_some());
            let off = Computed::new(move || crate::read(&d1) || failed.get());
            // Where the pointer has the playhead while it scrubs, before the audio goes there.
            let scrub: Signal<Option<f32>> = Signal::new(None);
            let heard = Signal::new(false);
            let by_key = Signal::new(false);
            let started = Signal::new(false);
            let position = Computed::new(move || scrub.get().unwrap_or_else(|| a.position()));
            let progress = Computed::new(move || {
                let d = a.duration();
                if d > 0.0 {
                    (position.get() / d).clamp(0.0, 1.0)
                } else {
                    0.0
                }
            });
            // Eased on presses and keys, every frame while it plays.
            let ease = Computed::new(move || !a.playing() && scrub.get().is_none());
            let played = on_played.clone();
            let _played = gui::watch(
                move || a.playing(),
                move |now, _| {
                    if *now {
                        started.set(true);
                        if !gui::untrack(|| heard.get()) {
                            heard.set(true);
                            call(played.as_ref(), ());
                        }
                    }
                },
            );
            if a.playing_untracked() {
                started.set(true);
                heard.set(true);
            }
            let seek_to = move |s: f32| {
                started.set(true);
                a.seek(s);
            };
            // Play.
            let pi = Interaction::new();
            let (l_play, l_pause) = (labels.play.clone(), labels.pause.clone());
            let play = div()
                .named("voice-message-play")
                .interaction(pi)
                .role(Role::Button)
                .focusable()
                .aria_label(move || Some(if a.playing() { l_pause.clone() } else { l_play.clone() }))
                .disabled(move || off.get())
                .size(36.0)
                .flex_shrink(0.0)
                .hit_slop(4.0)
                .radius(18.0)
                .display(Display::Flex)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .icon_size(16.0)
                .cursor(Cursor::Pointer)
                .opacity(move || if off.get() { 0.5 } else { 1.0 })
                .background(move || {
                    if pi.hovered() {
                        c.get().primary_hover
                    } else {
                        c.get().primary
                    }
                })
                .text_color(move || c.get().primary_fg)
                .transition(Properties::COLORS)
                .duration_ms(motion::FAST * 1000.0)
                .ring(move || pi.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_click(move |_| {
                    if !off.get_untracked() {
                        a.toggle();
                    }
                })
                .child(dynamic_view(
                    move || a.playing(),
                    |p| {
                        let g = if *p {
                            super::glyphs::pause()
                        } else {
                            super::glyphs::play()
                        };
                        icon(g).animation(motion::swap_in(0.9))
                    },
                ));
            let play = motion::pressable(play, pi, motion::PRESS_SCALE);
            // The waveform: a slider.
            let wi = Interaction::new();
            let peaks_now = peaks.clone();
            let heights = Computed::new(move || resample_peaks(&crate::read(&peaks_now), bars));
            let (seek_label, of) = (labels.seek.clone(), labels.seconds_of.clone());
            let key = move |ev: &KeyEvent| {
                if off.get_untracked() {
                    return false;
                }
                let d = a.duration_untracked();
                let at = a.position_untracked();
                let to = if ev.is(NamedKey::ArrowLeft) || ev.is(NamedKey::ArrowDown) {
                    at - 5.0
                } else if ev.is(NamedKey::ArrowRight) || ev.is(NamedKey::ArrowUp) {
                    at + 5.0
                } else if ev.is(NamedKey::PageDown) {
                    at - 15.0
                } else if ev.is(NamedKey::PageUp) {
                    at + 15.0
                } else if ev.is(NamedKey::Home) {
                    0.0
                } else if ev.is(NamedKey::End) {
                    d
                } else {
                    return false;
                };
                seek_to(to);
                true
            };
            let wave = div()
                .named("voice-message-wave")
                .interaction(wi)
                .role(Role::Slider)
                .focusable()
                .tab_stop(move || !off.get_untracked())
                .unavailable(move || off.get())
                .aria_label(move || Some(seek_label.clone()))
                .aria_value_range(move || {
                    let (p, d) = (position.get(), a.duration());
                    gui::ValueRange::default()
                        .min(0.0)
                        .max(f64::from(d.round()))
                        .now(Some(f64::from(p.floor())))
                        .text(Some(
                            of.replace("{position}", &whole(p)).replace("{duration}", &whole(d)),
                        ))
                })
                .position(Position::Relative)
                .flex_grow(1.0)
                .min_width(0.0)
                .height(28.0)
                .radius(move || c.get().radius.xs)
                .cursor(Cursor::Pointer)
                .ring(move || wi.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_key_down(key)
                .on_drag(move |ev| {
                    if off.get_untracked() {
                        return;
                    }
                    let b = ev.bounds;
                    let f = if b.width > 0.0 {
                        ((ev.x - b.x) / b.width).clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    let at = f * a.duration_untracked();
                    match ev.phase {
                        DragPhase::Start | DragPhase::Move => scrub.set(Some(at)),
                        DragPhase::End => {
                            scrub.set(None);
                            seek_to(at);
                        }
                        DragPhase::Cancel => scrub.set(None),
                    }
                })
                .child(dynamic_view(
                    move || heights.get(),
                    move |h| wave_bars(c, h, progress, ease),
                ));
            // The time, the unplayed dot and the speed.
            let un = unplayed.clone();
            let dot_on = Computed::new(move || crate::read(&un) && !heard.get());
            let unplayed_label = labels.unplayed.clone();
            let time = div()
                .named("voice-message-time")
                .display(Display::Flex)
                .align_items(Align::Center)
                .column_gap(6.0)
                .text_size(12.0)
                .line_height(LineHeight::Px(16.0))
                .tabular_nums(true)
                .text_color(move || c.get().fg_muted)
                .child(show(
                    move || dot_on.get(),
                    move || {
                        div()
                            .named("voice-message-unplayed")
                            .role(Role::Image)
                            .aria_label(unplayed_label.clone())
                            .size(6.0)
                            .radius(3.0)
                            .background(move || c.get().accent)
                    },
                ))
                .child(text_bound(move || {
                    if started.get() || a.playing() || a.position() > 0.0 || scrub.get().is_some() {
                        format_clock(position.get())
                    } else {
                        format_clock(a.duration())
                    }
                }));
            let si = Interaction::new();
            let speed_words = labels.speed.clone();
            let speed = div()
                .named("voice-message-rate")
                .interaction(si)
                .role(Role::Button)
                .focusable()
                .hit_slop(12.0)
                .aria_label(move || Some(speed_words.replace("{rate}", &rate_text(a.rate()))))
                .disabled(move || off.get())
                .height(16.0)
                .padding_x(2.0)
                .radius(move || c.get().radius.xs)
                .text_size(12.0)
                .line_height(LineHeight::Px(16.0))
                .font_weight(500)
                .tabular_nums(true)
                .cursor(Cursor::Pointer)
                .opacity(move || if off.get() { 0.5 } else { 1.0 })
                .text_color(move || if si.hovered() { c.get().fg } else { c.get().fg_subtle })
                .ring(move || si.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_click(move |_| {
                    if !off.get_untracked() {
                        a.set_rate(next_rate(a.rate_untracked()));
                    }
                })
                .child(text_bound(move || rate_text(a.rate())));
            let side = div()
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .align_items(Align::End)
                .row_gap(2.0)
                .flex_shrink(0.0)
                .child(time)
                .child(show(move || !failed.get(), move || speed.clone()));
            let top = div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .column_gap(12.0)
                .min_width(0.0)
                .child(play)
                .child(wave)
                .child(side);
            // The line under the waveform: the transcript toggle, its state, or the load failure.
            let (t1, t2) = (transcript.clone(), transcript.clone());
            let has_text = Computed::new(move || crate::read(&t1).is_some());
            let t_state = Computed::new(move || match &transcript_status {
                Some(s) => crate::read(s),
                None if has_text.get() => TranscriptStatus::Done,
                None => TranscriptStatus::Idle,
            });
            #[derive(Clone, Copy, Debug, PartialEq, Eq)]
            enum Line {
                Failed,
                Toggle,
                Transcribing,
                None,
                TranscriptFailed,
            }
            let line = Computed::new(move || {
                if failed.get() {
                    Line::Failed
                } else {
                    match t_state.get() {
                        TranscriptStatus::Transcribing => Line::Transcribing,
                        TranscriptStatus::Error => Line::TranscriptFailed,
                        _ if has_text.get() => Line::Toggle,
                        _ => Line::None,
                    }
                }
            });
            let shown_open = Computed::new(move || line.get() == Line::Toggle && open.get().unwrap_or(false));
            let toggle = {
                let ti = Interaction::new();
                let (show_l, hide_l) = (labels.show_transcript.clone(), labels.hide_transcript.clone());
                let (show_2, hide_2) = (show_l.clone(), hide_l.clone());
                let press = move || {
                    if !off.get_untracked() {
                        open.set(!shown_open.get_untracked());
                    }
                };
                let p2 = press;
                div()
                    .named("voice-message-transcript-toggle")
                    .interaction(ti)
                    .role(Role::Button)
                    .focusable()
                    .hit_slop(12.0)
                    .aria_expanded(move || Some(shown_open.get()))
                    .aria_label(move || {
                        Some(if shown_open.get() {
                            hide_l.clone()
                        } else {
                            show_l.clone()
                        })
                    })
                    .disabled(move || off.get())
                    .radius(move || c.get().radius.xs)
                    .text_size(12.0)
                    .line_height(LineHeight::Px(16.0))
                    .font_weight(500)
                    .cursor(Cursor::Pointer)
                    .opacity(move || if off.get() { 0.5 } else { 1.0 })
                    .text_color(move || if ti.hovered() { c.get().fg } else { c.get().fg_muted })
                    .ring(move || ti.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| press())
                    .on_key_down(move |ev| {
                        let hit = ev.is(NamedKey::Enter) || ev.is(NamedKey::Space);
                        if hit {
                            by_key.set(true);
                            p2();
                        }
                        hit
                    })
                    .on_mouse_down(move |_| by_key.set(false))
                    // Both labels in one box, so its width never changes.
                    .child(gui::stack(move |lay| {
                        let at = Place {
                            x: Place2::Start,
                            y: Place2::Start,
                        };
                        let (s, h) = (show_2.clone(), hide_2.clone());
                        lay.child(
                            at,
                            div()
                                .aria_hidden(true)
                                .opacity(move || if shown_open.get() { 0.0 } else { 1.0 })
                                .child(gui::text(s)),
                        );
                        lay.child(
                            at,
                            div()
                                .aria_hidden(true)
                                .opacity(move || if shown_open.get() { 1.0 } else { 0.0 })
                                .child(gui::text(h)),
                        );
                    }))
            };
            let words = labels.clone();
            let footer = div()
                .named("voice-message-line")
                .display(Display::Flex)
                .align_items(Align::Center)
                .min_height(24.0)
                .padding_left(48.0)
                .text_size(12.0)
                .line_height(LineHeight::Px(16.0))
                .child(dynamic_view(
                    move || line.get(),
                    move |l| match l {
                        Line::Toggle => toggle.clone().into_element(),
                        Line::Transcribing => div()
                            .named("voice-message-transcribing")
                            .font_weight(500)
                            .text_color(move || c.get().fg_muted)
                            .child(gui::text(words.transcribing.clone()).shimmer(motion::shimmer()))
                            .into_element(),
                        Line::None => div()
                            .named("voice-message-no-transcript")
                            .text_color(move || c.get().fg_subtle)
                            .child(gui::text(words.no_transcript.clone()))
                            .into_element(),
                        Line::TranscriptFailed => div()
                            .named("voice-message-transcript-failed")
                            .text_color(move || c.get().fg_subtle)
                            .child(gui::text(words.transcript_failed.clone()))
                            .into_element(),
                        Line::Failed => {
                            let (e, fallback) = (error.clone(), words.load_failed.clone());
                            div()
                                .named("voice-message-failed")
                                .role(Role::Alert)
                                .display(Display::Flex)
                                .align_items(Align::Start)
                                .column_gap(6.0)
                                .icon_size(14.0)
                                .text_color(move || c.get().fg_muted)
                                .child(
                                    icon(Icon::CircleAlert)
                                        .aria_hidden(true)
                                        .flex_shrink(0.0)
                                        .text_color(move || c.get().status.red.fg),
                                )
                                .child(text_bound(move || {
                                    crate::read(&e)
                                        .filter(|m| !m.is_empty())
                                        .unwrap_or_else(|| fallback.clone())
                                }))
                                .into_element()
                        }
                    },
                ));
            let body = show(
                move || shown_open.get(),
                move || {
                    let t = t2.clone();
                    let el = div()
                        .named("voice-message-transcript")
                        .padding_left(48.0)
                        .padding_y(4.0)
                        .text_size(14.0)
                        .line_height(LineHeight::Px(20.0))
                        .text_color(move || c.get().fg)
                        .child(text_bound(move || crate::read(&t).unwrap_or_default()));
                    if gui::untrack(|| by_key.get()) {
                        el
                    } else {
                        el.animation(rise(4.0, motion::DISCLOSE))
                    }
                },
            );
            let (v1, v2, v3, v4) = (variant.clone(), variant.clone(), variant.clone(), variant.clone());
            let bubble = move |v: &Value<VoiceMessageVariant>| crate::read(v) == VoiceMessageVariant::Bubble;
            div()
                .named("voice-message")
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .width(320.0)
                .max_width(pct(100.0))
                .min_width(0.0)
                .background(move || bubble(&v1).then(|| c.get().fill))
                .radius(move || if bubble(&v2) { c.get().radius.xl } else { 0.0 })
                .padding_left(move || if bubble(&v3) { 8.0 } else { 0.0 })
                .padding_right(move || if bubble(&v4) { 12.0 } else { 0.0 })
                .padding_y(move || if bubble(&variant) { 8.0 } else { 4.0 })
                .child(top)
                .child(footer)
                .child(body)
        })
        .into_element()
    }
}
