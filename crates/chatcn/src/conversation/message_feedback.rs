//! Message feedback: thumbs up and down for a reply. The chosen thumb fills; pressing it again clears it. Thumbs
//! down asks what went wrong (reason chips under the toolbar, or a popover with chips and a note), and both end
//! with a quiet thank-you that stays 2.4 s.
//!
//! The thumbs are toggle buttons (`aria-pressed`) named "Good response" and "Bad response"; the thank-you is a
//! polite live region. The chosen thumb swaps in over 150 ms; the chips drop in 4 px over 180 ms.

use std::time::Duration;

use gui::clock::{self, TimerId};
use gui::component::{each, once, show};
use gui::prelude::*;
use gui::{
    Bind, Callback, Div, Element, Icon, Live, Model, NamedKey, Role, Scope, Signal, TextField, div, icon, text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, button, input};

use crate::conversation::parts::{call, icon_button, rise};
use crate::motion;
use crate::primitives::popover::{popover, popover_title};
use crate::theme::{ChatcnHandle, use_chatcn};

/// A rating.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Feedback {
    /// Good response.
    Up,
    /// Bad response.
    Down,
}

/// How thumbs down asks why.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ReasonMode {
    /// Chips under the toolbar.
    #[default]
    Chips,
    /// A popover with chips and a note.
    Popover,
}

/// How long the thank-you stays.
pub const THANKS_FOR: Duration = Duration::from_millis(2_400);

/// The reasons offered by default.
#[must_use]
pub fn default_reasons() -> Vec<String> {
    [
        "Not accurate",
        "Not helpful",
        "Too long",
        "Ignored instructions",
        "Unsafe",
    ]
    .map(str::to_owned)
    .to_vec()
}

/// A feedback pair being built: its value is the caller's (`value`) or its own (`default_value`).
#[must_use]
pub struct MessageFeedback {
    value: Bind<Option<Feedback>>,
    reasons: Vec<String>,
    mode: ReasonMode,
    on_reason: Option<Callback<(Vec<String>, Option<String>)>>,
    thanks: String,
}

/// Thumbs up and down.
pub fn message_feedback() -> MessageFeedback {
    MessageFeedback {
        value: Bind::default_value(None),
        reasons: default_reasons(),
        mode: ReasonMode::Chips,
        on_reason: None,
        thanks: "Thanks for the feedback".to_owned(),
    }
}

impl MessageFeedback {
    /// The rating is the caller's, both ways.
    pub fn value(mut self, value: impl Into<Model<Option<Feedback>>>) -> Self {
        self.value = self.value.with_model(value);
        self
    }

    /// The rating starts at `value`, kept by the pair.
    pub fn default_value(mut self, value: Option<Feedback>) -> Self {
        self.value = self.value.with_default(value);
        self
    }

    /// Hears every change of the rating (a cleared one is `None`).
    pub fn on_value_change(mut self, f: impl Into<Callback<Option<Feedback>>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }

    /// The reasons offered after thumbs down; none skips the question.
    pub fn reasons(mut self, reasons: Vec<String>) -> Self {
        self.reasons = reasons;
        self
    }

    /// Chips or a popover.
    pub fn reason_mode(mut self, mode: ReasonMode) -> Self {
        self.mode = mode;
        self
    }

    /// Hears the picked reasons and the note.
    pub fn on_reason(mut self, f: impl Fn(Vec<String>, Option<String>) + 'static) -> Self {
        self.on_reason = Some(Callback::new(move |(r, n)| f(r, n)));
        self
    }

    /// The thank-you's words.
    pub fn thanks(mut self, thanks: impl Into<String>) -> Self {
        self.thanks = thanks.into();
        self
    }
}

/// A thumb: outlined, or filled with the ink's tint once chosen.
fn thumb(
    c: ChatcnHandle,
    name: &'static str,
    label: &'static str,
    g: Icon,
    chosen: impl Fn() -> bool + Clone + 'static,
) -> Div {
    let (ink, fill, pressed) = (chosen.clone(), chosen.clone(), chosen.clone());
    icon_button(
        c,
        name,
        28.0,
        move || label.to_owned(),
        div().child(gui::component::dynamic_view(chosen, move |on| {
            let i = icon(g);
            if *on {
                i.stroke_width(2.5).animation(motion::swap_in(0.9))
            } else {
                i
            }
        })),
    )
    .aria_pressed(move || Some(pressed()))
    .text_color(move || if ink() { c.get().fg } else { c.get().fg_subtle })
    .background(move || fill().then(|| c.get().fill))
}

impl IntoElement for MessageFeedback {
    fn into_element(self) -> Element {
        let Self {
            value,
            reasons,
            mode,
            on_reason,
            thanks,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let model = once::use_model(value);
            let thanked = Signal::labeled("feedback thanked", false);
            let asking = Signal::labeled("feedback asking", false);
            let picked: Signal<Vec<String>> = Signal::new(Vec::new());
            let pending: Signal<Option<TimerId>> = Signal::new(None);
            let owner = Scope::new();
            let thank = move || {
                if let Some(t) = pending.get_untracked() {
                    clock::cancel(t);
                }
                thanked.set(true);
                pending.set(Some(owner.run(|| clock::after(THANKS_FOR, move || thanked.set(false)))));
            };
            let has_reasons = !reasons.is_empty();
            // What a rating starts follows the model, whoever set it (a press here or the caller's model).
            let _rated = gui::watch(
                move || model.get().flatten(),
                move |now, _| {
                    picked.set(Vec::new());
                    match now {
                        None => asking.set(false),
                        Some(Feedback::Down) if has_reasons => asking.set(true),
                        Some(_) => {
                            asking.set(false);
                            thank();
                        }
                    }
                },
            );
            // The one toggle rule, both modes: pressing the chosen thumb clears it, the other one sets it. It
            // returns what it set.
            let rate = move |v: Feedback| {
                let now = model.get_untracked().flatten();
                let next = if now == Some(v) { None } else { Some(v) };
                model.set(next);
                next
            };
            let send = move |note: Option<String>| {
                let note_text = note.filter(|t| !t.trim().is_empty());
                call(on_reason.as_ref(), (picked.get_untracked(), note_text));
                asking.set(false);
                thank();
            };
            let is = move |v: Feedback| move || model.get().flatten() == Some(v);
            let up = thumb(
                c,
                "message-feedback-up",
                "Good response",
                Icon::ThumbsUp,
                is(Feedback::Up),
            )
            .on_click(move |_| {
                let _set = rate(Feedback::Up);
            });
            let down_thumb = thumb(
                c,
                "message-feedback-down",
                "Bad response",
                Icon::ThumbsDown,
                is(Feedback::Down),
            );
            let chip_reasons = reasons.clone();
            let down: Element = match mode {
                ReasonMode::Chips => down_thumb
                    .on_click(move |_| {
                        let _set = rate(Feedback::Down);
                    })
                    .into_element(),
                ReasonMode::Popover => {
                    let open = Signal::new(false);
                    let reasons = reasons.clone();
                    let send = send.clone();
                    popover(down_thumb, move |p| {
                        p.align(gui::SideAlign::Start).padding(12.0).width(280.0).child(
                            // The form is one session: built (its note too) each time the popover opens, and
                            // freed when it closes.
                            show(
                                move || open.get(),
                                move || {
                                    let note = TextField::new("");
                                    let send_key = send.clone();
                                    let send_click = send.clone();
                                    div()
                                        .named("message-feedback-popover")
                                        .display(Display::Flex)
                                        .flex_direction(FlexDirection::Column)
                                        .gap(10.0)
                                        .on_key_down(move |ev| {
                                            if ev.is(NamedKey::Enter) {
                                                send_key(Some(note.text()));
                                                open.set(false);
                                                true
                                            } else {
                                                false
                                            }
                                        })
                                        .child(popover_title("What went wrong?"))
                                        .child(reason_chips(c, reasons.clone(), picked))
                                        .child(
                                            input()
                                                .field(note)
                                                .placeholder("Add a note (optional)")
                                                .named("message-feedback-note"),
                                        )
                                        .child(
                                            div().display(Display::Flex).justify_content(Justify::End).child(
                                                button(ButtonVariant::Default, ButtonSize::Sm)
                                                    .named("message-feedback-send")
                                                    .child("Send")
                                                    .on_click(move |_| {
                                                        send_click(Some(note.text()));
                                                        open.set(false);
                                                    }),
                                            ),
                                        )
                                },
                            ),
                        )
                    })
                    .open(open)
                    .on_open_change(move |o: bool| {
                        // A press on the thumb that opens the popover is a thumbs down by the shared rule: on the
                        // chosen thumb it clears the rating and the popover stays shut.
                        if o && rate(Feedback::Down).is_none() {
                            open.set(false);
                        }
                    })
                    .into_element()
                }
            };
            let chips_mode = mode == ReasonMode::Chips;
            let thanks_words = thanks;
            div()
                .named("message-feedback")
                .role(Role::Group)
                .aria_label("Rate this response".to_owned())
                .display(Display::Flex)
                .flex_wrap(true)
                .align_items(Align::Center)
                .gap(2.0)
                .child(up)
                .child(down)
                .child(
                    div()
                        .named("message-feedback-thanks-region")
                        .role(Role::Status)
                        .aria_live(Live::Polite)
                        .margin_left(6.0)
                        .text_size(12.0)
                        .text_color(move || c.get().fg_subtle)
                        .child(show(
                            move || thanked.get(),
                            move || {
                                let words = thanks_words.clone();
                                text_bound(move || words.clone())
                                    .named("message-feedback-thanks")
                                    .animation(motion::fade_in(motion::FAST))
                                    .exit_animation(motion::exit(motion::exit_of(motion::FAST)))
                            },
                        )),
                )
                .child(show(
                    move || chips_mode && asking.get(),
                    move || {
                        let send = send.clone();
                        div()
                            .named("message-feedback-reasons")
                            .width(pct(100.0))
                            .display(Display::Flex)
                            .flex_wrap(true)
                            .align_items(Align::Center)
                            .gap(6.0)
                            .padding_top(6.0)
                            .padding_left(6.0)
                            .animation(rise(-4.0, motion::POPOVER))
                            .child(reason_chips(c, chip_reasons.clone(), picked))
                            .child(
                                button(ButtonVariant::Ghost, ButtonSize::Xs)
                                    .named("message-feedback-send")
                                    .child("Send")
                                    .on_click(move |_| send(None)),
                            )
                    },
                ))
        })
        .into_element()
    }
}

/// The reasons as toggle chips adding to and taking from `picked`.
fn reason_chips(c: ChatcnHandle, reasons: Vec<String>, picked: Signal<Vec<String>>) -> Div {
    div()
        .named("message-feedback-chips")
        .role(Role::Group)
        .aria_label("Reasons".to_owned())
        .display(Display::Flex)
        .flex_wrap(true)
        .gap(6.0)
        .child(each(
            move || reasons.clone(),
            String::clone,
            move |row| {
                let reason = row.key();
                let (on_ink, on_fill, on_press, toggle) =
                    (reason.clone(), reason.clone(), reason.clone(), reason.clone());
                let i = Interaction::new();
                let chosen = move |r: &String| picked.with(|p| p.contains(r));
                let el = div()
                    .named("message-feedback-reason")
                    .interaction(i)
                    .role(Role::Button)
                    .focusable()
                    .aria_pressed(move || Some(chosen(&on_press)))
                    .height(28.0)
                    .padding_x(10.0)
                    .hit_slop(8.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .text_size(12.0)
                    .radius(14.0)
                    .border(1.0)
                    .cursor(Cursor::Pointer)
                    .border_color(move || {
                        if chosen(&on_ink) {
                            c.get().border_strong
                        } else {
                            c.get().border
                        }
                    })
                    .background(move || {
                        if chosen(&on_fill) {
                            Some(c.get().fill_active)
                        } else if i.hovered() {
                            Some(c.get().fill)
                        } else {
                            None
                        }
                    })
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| {
                        picked.update(|p| {
                            if let Some(at) = p.iter().position(|r| *r == toggle) {
                                p.remove(at);
                            } else {
                                p.push(toggle.clone());
                            }
                        });
                    })
                    .child(gui::text(reason));
                motion::pressable(el, i, motion::PRESS_SCALE)
            },
        ))
}
