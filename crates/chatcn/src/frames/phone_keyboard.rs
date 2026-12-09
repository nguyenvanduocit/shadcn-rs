//! On-screen phone keyboard with suggestions, rewrite, and dictation.
use super::plain_screen::*;
use crate::{read, use_chatcn};
use gui::component::{
    dynamic_view,
    once::{component, use_model},
    show,
};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Callback, Computed, Element, NamedKey, Role, Signal, div, text, text_bound};
use std::time::Duration;
/// The strip above the keyboard.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PhoneKeyboardMode {
    /// Word suggestions.
    #[default]
    Suggest,
    /// Rewrite choices.
    Rewrite,
    /// Dictation controls.
    Voice,
}
/// Configuration for PhoneKeyboard.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct PhoneKeyboardProps {
    /// The value.
    pub value: Bind<String>,
    /// The mode.
    pub mode: PhoneKeyboardMode,
    /// The suggestions.
    pub suggestions: [String; 3],
    /// The on suggestion.
    pub on_suggestion: Option<Callback<String>>,
    /// The tones.
    pub tones: Vec<String>,
    /// The tone.
    pub tone: String,
    /// The on tone.
    pub on_tone: Option<Callback<String>>,
    /// The preview.
    pub preview: Option<String>,
    /// The on replace.
    pub on_replace: Option<Callback<String>>,
    /// The on dismiss.
    pub on_dismiss: Option<Callback<()>>,
    /// The on undo.
    pub on_undo: Option<Callback<String>>,
    /// The undo for.
    pub undo_for: Duration,
    /// The level.
    pub level: f32,
    /// The pressed.
    pub pressed: Option<String>,
    /// The interactive.
    pub interactive: bool,
    /// The safe.
    pub safe: bool,
    /// The on stop.
    pub on_stop: Option<Callback<()>>,
}
impl Default for PhoneKeyboardProps {
    fn default() -> Self {
        Self {
            value: Default::default(),
            mode: Default::default(),
            suggestions: Default::default(),
            on_suggestion: Default::default(),
            tones: ["Shorter", "Friendlier", "Fix grammar", "More formal"]
                .map(str::to_owned)
                .to_vec(),
            tone: Default::default(),
            on_tone: Default::default(),
            preview: Default::default(),
            on_replace: Default::default(),
            on_dismiss: Default::default(),
            on_undo: Default::default(),
            undo_for: Duration::from_secs(4),
            level: Default::default(),
            pressed: Default::default(),
            interactive: Default::default(),
            safe: true,
            on_stop: Default::default(),
        }
    }
}
impl PhoneKeyboardProps {
    setters!(value: Bind<String>, mode: PhoneKeyboardMode, suggestions: [String;3], on_suggestion: Option<Callback<String>>, tones: Vec<String>, tone: String, on_tone: Option<Callback<String>>, preview: Option<String>, on_replace: Option<Callback<String>>, on_dismiss: Option<Callback<()>>, on_undo: Option<Callback<String>>, undo_for: Duration, level: f32, pressed: Option<String>, interactive: bool, safe: bool, on_stop: Option<Callback<()>>);
}

fn auto_shift(s: &str) -> bool {
    s.trim_end()
        .chars()
        .next_back()
        .is_none_or(|ch| matches!(ch, '.' | '!' | '?'))
}
/// Phone keyboard with one keyboard focus stop and a timed undo for accepted rewrites.
pub fn phone_keyboard<M>(props: impl IntoValue<PhoneKeyboardProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let init = gui::untrack(|| read(&props));
        let latest = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let value = use_model(init.value);
        let shifted = Signal::new(None::<bool>);
        let symbols = Signal::new(false);
        let cursor = Signal::new((0_usize, 0_usize));
        let preview_dismissed = Signal::new(None::<String>);
        let undo = Signal::new(None::<(String, String, Duration)>);
        let undo_scope = gui::Scope::new();
        let clock = std::rc::Rc::new(std::cell::Cell::new(None));
        let cancel = clock.clone();
        gui::on_unmounted(move || {
            if let Some(id) = cancel.take() {
                gui::clock::cancel(id);
            }
        });
        let rows = move || {
            if symbols.get() {
                ["1234567890", "-/:;()$@#", "⇧.,?!'⌫", "¤␣↵"]
            } else {
                ["qwertyuiop", "asdfghjkl", "⇧zxcvbnm⌫", "¤␣↵"]
            }
        };
        let caps = move || {
            shifted
                .get()
                .unwrap_or_else(|| value.with(|s| auto_shift(s)).unwrap_or(true))
        };
        let tap = move |ch: char| {
            if !latest.now(|p| p.interactive) {
                return;
            }
            let mut s = value.get_untracked().unwrap_or_default();
            match ch {
                '¤' => {
                    symbols.set(!symbols.get_untracked());
                    return;
                }
                '⇧' => {
                    shifted.set(Some(!caps()));
                    return;
                }
                '⌫' => {
                    s.pop();
                }
                '␣' if latest.now(|p| p.mode == PhoneKeyboardMode::Voice) => {
                    if let Some(cb) = latest.now(|p| p.on_stop.clone()) {
                        cb.call(());
                    }
                    return;
                }
                '␣' => s.push(' '),
                '↵' => s.push('\n'),
                ch => {
                    s.push(if caps() { ch.to_ascii_uppercase() } else { ch });
                }
            }
            shifted.set(None);
            value.set(s);
        };
        let preview = move || {
            data.with(|p| p.preview.clone())
                .filter(|p| preview_dismissed.with(|old| old.as_ref() != Some(p)))
        };
        let dismiss = move || {
            preview_dismissed.set(data.with(|p| p.preview.clone()));
            if let Some(cb) = latest.now(|p| p.on_dismiss.clone()) {
                cb.call(());
            }
        };
        let _new = gui::watch(
            move || data.with(|p| p.preview.clone()),
            move |_, _| preview_dismissed.set(None),
        );
        let replace = move || {
            let Some(next) = preview() else {
                return;
            };
            let before = value.get_untracked().unwrap_or_default();
            if let Some(timer) = clock.take() {
                gui::clock::cancel(timer);
            }
            let delay = latest.now(|p| p.undo_for);
            let deadline = gui::clock::current_time().saturating_add(delay);
            undo.set(Some((before, next.clone(), deadline)));
            clock.set(Some(undo_scope.run(|| gui::clock::after(delay, move || undo.set(None)))));
            preview_dismissed.set(Some(next.clone()));
            value.set(next.clone());
            if let Some(cb) = latest.now(|p| p.on_replace.clone()) {
                cb.call(next);
            }
        };
        let c = use_chatcn();
        col(5.0)
            .named("phone-keyboard")
            .padding(5.0)
            .padding_bottom(move || if data.with(|p| p.safe) { 34.0 } else { 5.0 })
            .background(move || c.get().inset)
            .role(Role::Group)
            .aria_label("Phone keyboard")
            .focusable()
            .tab_stop(move || data.with(|p| p.interactive))
            .on_key_down(move |e| {
                if e.is(NamedKey::Escape) && preview().is_some() {
                    dismiss();
                    return true;
                }
                if !latest.now(|p| p.interactive) {
                    return false;
                }
                let (r, k) = cursor.get_untracked();
                let mut nr = r;
                let mut nk = k;
                if e.is(NamedKey::ArrowDown) {
                    nr = r.saturating_add(1).min(3);
                } else if e.is(NamedKey::ArrowUp) {
                    nr = r.saturating_sub(1);
                } else if e.is(NamedKey::ArrowLeft) {
                    nk = k.saturating_sub(1);
                } else if e.is(NamedKey::ArrowRight) {
                    nk = k.saturating_add(1);
                } else if e.is(NamedKey::Enter) || e.is(NamedKey::Space) {
                    if let Some(ch) = rows().get(r).and_then(|row| row.chars().nth(k)) {
                        tap(ch);
                    }
                    return true;
                } else if e.is(NamedKey::Backspace) {
                    tap('⌫');
                    return true;
                } else if let Some(ch) = e
                    .text
                    .as_ref()
                    .and_then(|s| s.chars().next())
                    .filter(|c| c.is_ascii_alphabetic())
                {
                    tap(ch.to_ascii_lowercase());
                    return true;
                } else {
                    return false;
                }
                nk = nk.min(rows().get(nr).map_or(0, |r| r.chars().count().saturating_sub(1)));
                cursor.set((nr, nk));
                true
            })
            .child(show(
                move || preview().is_some(),
                move || {
                    let replace = replace.clone();
                    panel(6.0)
                        .named("phone-keyboard-preview")
                        .child(muted(move || data.with(|p| p.tone.clone())))
                        .child(gui::text_spans(move || {
                            let current = value.get().unwrap_or_default();
                            preview_spans(&current, &preview().unwrap_or_default())
                        }))
                        .child(
                            row(6.0)
                                .child(button("phone-keyboard-dismiss", || "Dismiss".into(), || false, dismiss))
                                .child(button("phone-keyboard-replace", || "Replace".into(), || false, replace)),
                        )
                },
            ))
            .child(
                row(5.0)
                    .height(44.0)
                    .overflow(Overflow::Scroll)
                    .child(show(
                        move || undo.with(Option::is_some),
                        move || {
                            button(
                                "phone-keyboard-undo",
                                || "Undo".into(),
                                || false,
                                move || {
                                    if let Some((old, replacement, deadline)) = undo.get_untracked()
                                        && gui::clock::current_time() < deadline
                                        && value.get_untracked().as_ref() == Some(&replacement)
                                    {
                                        undo.set(None);
                                        value.set(old.clone());
                                        if let Some(cb) = latest.now(|p| p.on_undo.clone()) {
                                            cb.call(old);
                                        }
                                    }
                                },
                            )
                        },
                    ))
                    .child(dynamic_view(
                        move || data.with(|p| p.mode),
                        move |mode| match mode {
                            PhoneKeyboardMode::Suggest => row(0.0)
                                .width(pct(100.0))
                                .children((0..3).map(|i| {
                                    button(
                                        "phone-keyboard-suggestion",
                                        move || data.with(|p| p.suggestions.get(i).cloned().unwrap_or_default()),
                                        move || data.with(|p| p.suggestions.get(i).is_none_or(String::is_empty)),
                                        move || {
                                            if let Some(word) =
                                                latest.now(|p| p.suggestions.get(i).filter(|s| !s.is_empty()).cloned())
                                            {
                                                let current = value.get_untracked().unwrap_or_default();
                                                let prefix = word_prefix(&current);
                                                value.set(format!("{prefix}{word} "));
                                                if let Some(cb) = latest.now(|p| p.on_suggestion.clone()) {
                                                    cb.call(word);
                                                }
                                            }
                                        },
                                    )
                                }))
                                .into_element(),
                            PhoneKeyboardMode::Rewrite => dynamic_view(
                                move || data.with(|p| p.tones.clone()),
                                move |tones| {
                                    row(5.0).children(tones.iter().cloned().map(|tone| {
                                        let label = tone.clone();
                                        let current = tone.clone();
                                        button(
                                            "phone-keyboard-tone",
                                            move || {
                                                data.with(|p| {
                                                    if p.tone == current {
                                                        format!("✓ {label}")
                                                    } else {
                                                        label.clone()
                                                    }
                                                })
                                            },
                                            || false,
                                            move || {
                                                if let Some(cb) = latest.now(|p| p.on_tone.clone()) {
                                                    cb.call(tone.clone());
                                                }
                                            },
                                        )
                                    }))
                                },
                            )
                            .into_element(),
                            PhoneKeyboardMode::Voice => row(7.0)
                                .role(Role::Status)
                                .child(text("Listening"))
                                .child(
                                    div()
                                        .height(9.0)
                                        .width(move || 8.0 + unit(data.with(|p| p.level)) * 82.0)
                                        .radius(5.0)
                                        .background(move || c.get().accent),
                                )
                                .into_element(),
                        },
                    )),
            )
            .child(dynamic_view(rows, move |layout| {
                col(5.0).children(layout.iter().enumerate().map(|(r, chars)| {
                    row(4.0)
                        .direction(Direction::Ltr)
                        .justify_content(Justify::Center)
                        .children(chars.chars().enumerate().map(move |(k, ch)| {
                            let code = match ch {
                                '␣' => "Space".into(),
                                '↵' => "Enter".into(),
                                '⇧' => "ShiftLeft".into(),
                                '⌫' => "Backspace".into(),
                                _ => format!("Key{}", ch.to_ascii_uppercase()),
                            };
                            let pressed =
                                Computed::new(move || data.with(|p| p.pressed.as_deref() == Some(code.as_str())));
                            let down = move || pressed.get();
                            row(0.0)
                                .named("phone-keyboard-key")
                                .role(Role::Button)
                                .aria_hidden(true)
                                .tab_stop(false)
                                .position(Position::Relative)
                                .min_height(40.0)
                                .flex_grow(if ch == '␣' { 6.0 } else { 1.0 })
                                .justify_content(Justify::Center)
                                .background(move || if down() { c.get().fill_active } else { c.get().card })
                                .radius(6.0)
                                .ring(move || {
                                    (data.with(|p| p.interactive) && cursor.get() == (r, k))
                                        .then(|| Ring::new(1.0, c.get().accent))
                                })
                                .on_click(move |_| tap(ch))
                                .child(text_bound(move || {
                                    if ch == '¤' {
                                        if symbols.get() { "ABC".into() } else { "123".into() }
                                    } else if ch == '↵' {
                                        "return".into()
                                    } else if ch == '␣' {
                                        if data.with(|p| p.mode == PhoneKeyboardMode::Voice) {
                                            "Tap to stop".into()
                                        } else {
                                            "space".into()
                                        }
                                    } else {
                                        if caps() { ch.to_ascii_uppercase() } else { ch }.to_string()
                                    }
                                }))
                                .child(show(
                                    move || down() && !crate::motion::reduced() && ch.is_ascii_alphabetic(),
                                    move || {
                                        panel(0.0)
                                            .position(Position::Absolute)
                                            .bottom(34.0)
                                            .padding(7.0)
                                            .pass_through()
                                            .child(text_bound(move || {
                                                if caps() { ch.to_ascii_uppercase() } else { ch }.to_string()
                                            }))
                                    },
                                ))
                        }))
                }))
            }))
    })
    .into_element()
}

/// An action in a timed phone-keyboard story.
#[derive(Clone)]
pub enum PhoneKeyboardEvent {
    /// Type a string at the indicated words per minute.
    Type {
        /// Input text.
        text: String,
        /// Words per minute.
        wpm: u16,
    },
    /// Present alternative words.
    Suggest([String; 3]),
    /// Replace the last word with a suggestion.
    Pick(String),
    /// Offer a rewrite.
    Rewrite {
        /// Selected tone.
        tone: String,
        /// Proposed text.
        result: String,
    },
    /// Commit the pending preview.
    Replace,
    /// Show the dictation meter.
    Voice(f32),
    /// Hold for a duration.
    Wait(Duration),
}
/// Current values produced by a phone-keyboard story.
#[derive(Clone, Default, PartialEq)]
pub struct PhoneKeyboardStory {
    /// Text received so far.
    pub value: String,
    /// The key being pressed now.
    pub pressed: Option<String>,
    /// Strip mode.
    pub mode: PhoneKeyboardMode,
    /// Tone selected by the story.
    pub tone: String,
    /// Replacement preview.
    pub preview: Option<String>,
    /// Candidate words.
    pub suggestions: Option<[String; 3]>,
    /// Dictation level.
    pub level: f32,
}
/// Play phone typing, suggestions, a rewrite or dictation.
pub fn use_keyboard_script(
    events: Vec<PhoneKeyboardEvent>,
    options: FrameScriptOptions,
    paused: impl Fn() -> bool + 'static,
) -> FrameScript<PhoneKeyboardStory> {
    let mut steps = Vec::new();
    for event in events {
        if let PhoneKeyboardEvent::Type { text, wpm } = event {
            let gap = 12.0 / f32::from(if wpm == 0 { 70 } else { wpm });
            for ch in text.chars() {
                let phase = f32::from(u16::try_from(gui::random::below(101)).unwrap_or(50)) / 100.0;
                let jitter = gap * (0.75 + phase * 0.5);
                steps.push(FrameStep {
                    wait: Duration::from_secs_f32(jitter * 0.4),
                    set: gui::Derive::new(move |mut s: PhoneKeyboardStory| {
                        s.pressed = Some(if ch == ' ' {
                            "Space".into()
                        } else {
                            format!("Key{}", ch.to_ascii_uppercase())
                        });
                        s
                    }),
                });
                steps.push(FrameStep {
                    wait: Duration::from_secs_f32(jitter * 0.6),
                    set: gui::Derive::new(move |mut s: PhoneKeyboardStory| {
                        s.value.push(if auto_shift(&s.value) {
                            ch.to_ascii_uppercase()
                        } else {
                            ch
                        });
                        s.pressed = None;
                        s
                    }),
                });
            }
        } else {
            let wait = match &event {
                PhoneKeyboardEvent::Wait(duration) => *duration,
                _ => Duration::ZERO,
            };
            steps.push(FrameStep {
                wait,
                set: gui::Derive::new(move |mut s: PhoneKeyboardStory| {
                    match &event {
                        PhoneKeyboardEvent::Suggest(words) => {
                            s.mode = PhoneKeyboardMode::Suggest;
                            s.suggestions = Some(words.clone());
                        }
                        PhoneKeyboardEvent::Pick(word) => {
                            s.value = format!("{}{word} ", word_prefix(&s.value));
                            s.suggestions = None;
                        }
                        PhoneKeyboardEvent::Rewrite { tone, result } => {
                            s.mode = PhoneKeyboardMode::Rewrite;
                            s.tone.clone_from(tone);
                            s.preview = Some(result.clone());
                        }
                        PhoneKeyboardEvent::Replace => {
                            if let Some(preview) = s.preview.take() {
                                s.value = preview;
                            }
                        }
                        PhoneKeyboardEvent::Voice(level) => {
                            s.mode = PhoneKeyboardMode::Voice;
                            s.level = unit(*level);
                        }
                        _ => {}
                    }
                    s
                }),
            });
        }
    }
    frame_script(PhoneKeyboardStory::default(), steps, options, paused)
}

fn word_prefix(value: &str) -> &str {
    value
        .char_indices()
        .rev()
        .find(|(_, ch)| ch.is_whitespace())
        .and_then(|(at, ch)| value.get(..at.saturating_add(ch.len_utf8())))
        .unwrap_or_default()
}
fn preview_spans(original: &str, rewrite: &str) -> Vec<gui::Span> {
    let words = |s: &str| -> Vec<String> { s.split_whitespace().map(str::to_owned).collect() };
    let before = words(original);
    let after = words(rewrite);
    let prefix = before.iter().zip(&after).take_while(|(a, b)| a == b).count();
    let suffix = before
        .iter()
        .skip(prefix)
        .rev()
        .zip(after.iter().skip(prefix).rev())
        .take_while(|(a, b)| a == b)
        .count();
    let stop = after.len().saturating_sub(suffix);
    let mut index = 0_usize;
    let mut spans = Vec::new();
    for part in rewrite.split_inclusive(char::is_whitespace) {
        if part.trim_end().is_empty() {
            spans.push(gui::span(part));
            continue;
        }
        let word = part.trim_end();
        if index >= prefix && index < stop {
            spans.push(gui::span(word).underline(true).underline_offset(2.0));
            if let Some(space) = part.get(word.len()..) {
                spans.push(gui::span(space));
            }
        } else {
            spans.push(gui::span(part));
        }
        index = index.saturating_add(1);
    }
    spans
}
