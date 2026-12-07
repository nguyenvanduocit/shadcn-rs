//! A refusal that reads as part of the answer: what it cannot do, why in one line, and the closest safe
//! alternative as the biggest target, so the conversation visibly carries on. No red, no shield, no blame.
//!
//! The alternative is one button named by its label and description; picking it hands the app an
//! [`AlternativeReply`], shows progress (announced politely) and a check once done, or the error and the button again
//! once failed. Further options are quiet links. `partial` adds a two line ledger of what went ahead and what was
//! skipped, prefixed Done and Skipped for readers, so a partial refusal never hides inside a success.

use gui::component::{dynamic_view, each, once::component, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Computed, Element, Icon, NamedKey, Role, Signal, div, text_bound};

use super::glyphs;
use super::parts::{Latest, OnePress, Pending, Reply, announcer, col, glyph, row, sr_text};
use crate::theme::{ChatcnHandle, use_chatcn};
use crate::{motion, read};

/// The answer to a picked alternative: done shows the check, failed shows why and offers it again.
pub type AlternativeReply = Reply<()>;

/// Something it can do instead.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct RefusalAlternative {
    /// What (`Draft a public reply to her review`).
    pub label: String,
    /// More about it, under the label.
    pub description: Option<String>,
    /// Picked: gets the reply to answer with.
    pub on_select: Option<Callback<AlternativeReply>>,
}

impl RefusalAlternative {
    /// The alternative `label`.
    #[must_use]
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            ..Self::default()
        }
    }

    setters!(description: Option<String>);

    /// Set [`on_select`](Self::on_select).
    #[must_use]
    pub fn on_select(mut self, f: impl Fn(AlternativeReply) + 'static) -> Self {
        self.on_select = Some(Callback::new(f));
        self
    }

    fn name(&self) -> String {
        match &self.description {
            Some(d) => format!("{}, {d}", self.label),
            None => self.label.clone(),
        }
    }
}

/// What went ahead and what did not.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct RefusalPartial {
    /// What was done.
    pub done: String,
    /// What was skipped.
    pub skipped: String,
}

impl RefusalPartial {
    /// `done` went ahead; `skipped` did not.
    #[must_use]
    pub fn new(done: impl Into<String>, skipped: impl Into<String>) -> Self {
        Self {
            done: done.into(),
            skipped: skipped.into(),
        }
    }
}

/// A block in the answer, or one line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RefusalVariant {
    /// The title, the reason and the alternative as a row.
    #[default]
    Inline,
    /// One line, the alternative as a link.
    Compact,
}

/// What a refusal shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct RefusalMessageProps {
    /// What it cannot do, first person and specific.
    pub title: String,
    /// Why, in one line.
    pub reason: Option<String>,
    /// The closest safe alternative.
    pub alternative: Option<RefusalAlternative>,
    /// Further options, as links.
    pub more: Vec<RefusalAlternative>,
    /// Part of the request went ahead.
    pub partial: Option<RefusalPartial>,
    /// The policy's address; adds a link opened through `on_open_link`.
    pub policy_href: Option<String>,
    /// The policy link's words.
    pub policy_label: String,
    /// Inline or compact.
    pub variant: RefusalVariant,
    /// Over the alternative.
    pub closest_label: String,
    /// Opens a link (the policy): gets its address.
    pub on_open_link: Option<Callback<String>>,
}

impl Default for RefusalMessageProps {
    fn default() -> Self {
        Self {
            title: String::new(),
            reason: None,
            alternative: None,
            more: Vec::new(),
            partial: None,
            policy_href: None,
            policy_label: "Read the policy".to_owned(),
            variant: RefusalVariant::Inline,
            closest_label: "Closest I can do".to_owned(),
            on_open_link: None,
        }
    }
}

impl RefusalMessageProps {
    /// A refusal titled `title`.
    #[must_use]
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            ..Self::default()
        }
    }

    setters!(
        title: String,
        reason: Option<String>,
        alternative: Option<RefusalAlternative>,
        more: Vec<RefusalAlternative>,
        partial: Option<RefusalPartial>,
        policy_href: Option<String>,
        policy_label: String,
        variant: RefusalVariant,
        closest_label: String
    );

    /// Set [`on_open_link`](Self::on_open_link).
    #[must_use]
    pub fn on_open_link(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_open_link = Some(Callback::new(f));
        self
    }
}

/// The instance's state.
#[derive(Clone, Copy)]
struct Cx {
    c: ChatcnHandle,
    data: Computed<RefusalMessageProps>,
    latest: Latest<RefusalMessageProps>,
    state: Signal<Pending<()>>,
    attempts: Signal<u64>,
    /// The further options' replies: they show no progress, so their answers land here and go no further.
    further: Signal<Pending<()>>,
    press: OnePress,
}

impl Cx {
    /// Run the alternative: once per alternative, again only after a failure.
    fn pick(self) {
        if self
            .state
            .with_untracked(|s| matches!(s, Pending::Busy(_) | Pending::Done(())))
        {
            return;
        }
        let (state, attempts, latest) = (self.state, self.attempts, self.latest);
        self.press.run(move || {
            let reply = Reply::start(state, attempts);
            match latest.now(|p| p.alternative.as_ref().and_then(|a| a.on_select.clone())) {
                Some(f) => {
                    f.call(reply);
                }
                None => reply.done(()),
            }
        });
    }

    fn open(self, href: Option<String>) {
        if let (Some(h), Some(f)) = (href, self.latest.now(|p| p.on_open_link.clone())) {
            f.call(h);
        }
    }

    /// A further option, picked: its own handler, read now.
    fn more(self, label: &str) {
        let f = self.latest.now(|p| {
            p.more
                .iter()
                .find(|m| m.label == label)
                .and_then(|m| m.on_select.clone())
        });
        if let Some(f) = f {
            f.call(Reply::start(self.further, self.attempts));
        }
    }
}

/// The refusal.
pub fn refusal_message<M>(props: impl IntoValue<RefusalMessageProps, M>) -> Element {
    let props: Value<RefusalMessageProps> = props.into_value();
    component(move || {
        let c = use_chatcn();
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let state = Signal::new(Pending::Idle);
        // A different alternative starts over: its progress is its own.
        let _alt = gui::watch(
            move || data.with(|p| p.alternative.as_ref().map(|a| a.label.clone())),
            move |_, _| state.set(Pending::Idle),
        );
        let cx = Cx {
            c,
            data,
            latest,
            state,
            attempts: Signal::new(0),
            further: Signal::new(Pending::Idle),
            press: OnePress::new(move || ()),
        };
        dynamic_view(
            move || data.with(|p| p.variant),
            move |&v| match v {
                RefusalVariant::Inline => inline(cx).into_element(),
                RefusalVariant::Compact => compact(cx).into_element(),
            },
        )
    })
    .into_element()
}

fn inline(cx: Cx) -> gui::Div {
    let Cx { c, data, state, .. } = cx;
    col(10.0)
        .named("refusal-message")
        .text_color(move || c.get().fg)
        .child(show(move || data.with(|p| p.partial.is_some()), move || ledger(cx)))
        .child(
            col(4.0)
                .child(
                    text_bound(move || data.with(|p| p.title.clone()))
                        .named("refusal-message-title")
                        .text_size(15.0)
                        .font_weight(600),
                )
                .child(show(
                    move || data.with(|p| p.reason.is_some() || p.policy_href.is_some()),
                    move || {
                        let policy = move || data.with(|p| p.policy_href.is_some());
                        row(6.0)
                            .flex_wrap(true)
                            .text_size(13.0)
                            .text_color(move || c.get().fg_muted)
                            .child(text_bound(move || data.with(|p| p.reason.clone()).unwrap_or_default()))
                            .child(show(policy, move || {
                                link(c, move || data.with(|p| p.policy_label.clone()))
                                    .named("refusal-message-policy")
                                    .on_click(move |_| cx.open(data.with_untracked(|p| p.policy_href.clone())))
                            }))
                    },
                )),
        )
        .child(show(
            move || data.with(|p| p.alternative.is_some()),
            move || alternative(cx),
        ))
        .child(show(
            move || state.with(|s| s.error().is_some()),
            move || {
                text_bound(move || state.with(Pending::error).unwrap_or_default())
                    .named("refusal-message-error")
                    .role(Role::Alert)
                    .text_size(12.0)
                    .text_color(move || c.get().fg_muted)
            },
        ))
        .child(show(move || data.with(|p| !p.more.is_empty()), move || more_links(cx)))
        .child(announcer("refusal-message-status", move || match state.get() {
            Pending::Busy(_) => "Working on it".to_owned(),
            Pending::Done(()) => "Done".to_owned(),
            _ => String::new(),
        }))
}

/// What went ahead and what was skipped.
fn ledger(cx: Cx) -> gui::Div {
    let Cx { c, data, .. } = cx;
    let line = move |name: &'static str, g: gui::Icon, prefix: &'static str, done: bool| {
        row(8.0)
            .named(name)
            .text_size(13.0)
            .text_color(move || if done { c.get().fg_muted } else { c.get().fg })
            .child(glyph(g, 13.0))
            .child(sr_text(move || prefix.to_owned()))
            .child(text_bound(move || {
                data.with(|p| {
                    p.partial
                        .as_ref()
                        .map(|l| if done { l.done.clone() } else { l.skipped.clone() })
                        .unwrap_or_default()
                })
            }))
    };
    col(6.0)
        .named("refusal-message-ledger")
        .child(line("refusal-message-done", Icon::Check, "Done:", true))
        .child(line(
            "refusal-message-skipped",
            glyphs::circle_minus(),
            "Skipped:",
            false,
        ))
}

/// The alternative: a full width row with the arrow, a spinner while it runs, a check once done.
fn alternative(cx: Cx) -> gui::Div {
    let Cx { c, data, state, .. } = cx;
    let i = Interaction::new();
    let alt = move || data.with(|p| p.alternative.clone()).unwrap_or_default();
    let done = move || state.with(|s| *s == Pending::Done(()));
    let row_el = row(12.0)
        .named("refusal-message-alternative")
        .role(Role::Button)
        .focusable()
        .interaction(i)
        .aria_label(move || Some(alt().name()))
        .unavailable(move || state.with(|s| matches!(s, Pending::Busy(_) | Pending::Done(()))))
        .padding_x(14.0)
        .padding_y(10.0)
        .radius(move || c.get().radius.lg)
        .border(1.0)
        .border_color(move || {
            if i.hovered() {
                c.get().border_hover
            } else {
                c.get().border
            }
        })
        .background(move || Some(if i.hovered() { c.get().fill } else { c.get().card }))
        .cursor(move || Some(if done() { Cursor::Default } else { Cursor::Pointer }))
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .transition(Properties::COLORS)
        .duration_ms(motion::FAST * 1000.0)
        .on_click(move |_| cx.pick())
        .on_key_down(move |e| {
            if e.is(NamedKey::Enter) || e.is(NamedKey::Space) {
                cx.pick();
                return true;
            }
            false
        })
        .child(
            col(2.0)
                .flex_grow(1.0)
                .flex_basis(0.0)
                .child(
                    text_bound(move || data.with(|p| p.closest_label.clone()))
                        .text_size(11.0)
                        .text_color(move || c.get().fg_subtle),
                )
                .child(
                    text_bound(move || alt().label)
                        .named("refusal-message-alternative-label")
                        .text_size(14.0)
                        .font_weight(600),
                )
                .child(show(
                    move || data.with(|p| p.alternative.as_ref().is_some_and(|a| a.description.is_some())),
                    move || {
                        text_bound(move || alt().description.unwrap_or_default())
                            .text_size(12.0)
                            .text_color(move || c.get().fg_muted)
                    },
                )),
        )
        .child(
            div()
                .text_color(move || if done() { c.get().fg } else { c.get().fg_muted })
                .translate_x(move || {
                    gui::Calc::px(
                        if i.hovered() && !motion::reduced() && state.with(|s| *s == Pending::Idle) {
                            2.0
                        } else {
                            0.0
                        },
                    )
                })
                .transition(Properties::TRANSFORM)
                .duration_ms(motion::FAST * 1000.0)
                .child(dynamic_view(
                    move || match state.get() {
                        Pending::Busy(_) => 1_u8,
                        Pending::Done(()) => 2,
                        _ => 0,
                    },
                    |s| match s {
                        1 => glyph(Icon::LoaderCircle, 15.0)
                            .named("refusal-message-progress")
                            .into_element(),
                        2 => glyph(Icon::Check, 15.0)
                            .named("refusal-message-check")
                            .animation(motion::swap_in(0.6))
                            .into_element(),
                        _ => glyph(Icon::ArrowRight, 15.0).into_element(),
                    },
                )),
        );
    motion::pressable(row_el, i, 0.99)
}

/// The further options as quiet links.
fn more_links(cx: Cx) -> gui::Div {
    let Cx { c, data, .. } = cx;
    row(14.0).named("refusal-message-more").flex_wrap(true).child(each(
        move || data.with(|p| p.more.iter().map(|m| m.label.clone()).collect::<Vec<_>>()),
        |l: &String| l.clone(),
        move |item| {
            link(c, move || item.with_item(Clone::clone))
                .named("refusal-message-more-link")
                .on_click(move |_| cx.more(&gui::untrack(|| item.with_item(Clone::clone))))
        },
    ))
}

/// A quiet link: muted, underlined, a tab stop.
fn link(c: ChatcnHandle, words: impl Fn() -> String + 'static) -> gui::Div {
    let i = Interaction::new();
    div()
        .role(Role::Link)
        .focusable()
        .interaction(i)
        .inline(true)
        .text_size(13.0)
        .cursor(Cursor::Pointer)
        .text_color(move || if i.hovered() { c.get().fg } else { c.get().fg_muted })
        .underline(true)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .child(text_bound(words))
}

/// One line: the glyph, the title, the alternative as a link.
fn compact(cx: Cx) -> gui::Div {
    let Cx { c, data, state, .. } = cx;
    row(8.0)
        .named("refusal-message")
        .flex_wrap(true)
        .text_size(13.0)
        .text_color(move || c.get().fg)
        .child(
            div()
                .text_color(move || c.get().fg_muted)
                .child(glyph(crate::research::glyphs::circle_slash(), 14.0)),
        )
        .child(text_bound(move || data.with(|p| p.title.clone())).named("refusal-message-title"))
        .child(show(
            move || data.with(|p| p.alternative.is_some()),
            move || {
                let i = Interaction::new();
                row(4.0)
                    .named("refusal-message-alternative")
                    .role(Role::Button)
                    .focusable()
                    .interaction(i)
                    .aria_label(move || {
                        Some(
                            data.with(|p| p.alternative.as_ref().map(RefusalAlternative::name))
                                .unwrap_or_default(),
                        )
                    })
                    .cursor(Cursor::Pointer)
                    .font_weight(600)
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| cx.pick())
                    .on_key_down(move |e| {
                        if e.is(NamedKey::Enter) || e.is(NamedKey::Space) {
                            cx.pick();
                            return true;
                        }
                        false
                    })
                    .child(
                        text_bound(move || {
                            data.with(|p| p.alternative.as_ref().map(|a| a.label.clone()))
                                .unwrap_or_default()
                        })
                        .underline(true),
                    )
                    .child(dynamic_view(
                        move || state.with(|s| *s == Pending::Done(())),
                        |&d| glyph(if d { Icon::Check } else { Icon::ArrowRight }, 13.0),
                    ))
            },
        ))
}
