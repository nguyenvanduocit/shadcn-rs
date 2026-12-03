//! Message: one turn in the thread. The user's words sit in a quiet bubble, the assistant writes like a document,
//! a system line is small and centred, and every lifecycle state has its look: streaming (with the caret), done,
//! edited, not sent (the red icon beside words and Retry), stopped (Resume reply) and queued (an outlined bubble).
//!
//! Parts: the avatar ([`MessageAvatar`]: an image, initials or the kit's square mark), the content (text, or any
//! element such as `content::markdown`), the meta line ([`MessageMeta`]: time, model, tokens, duration, cost), the
//! status line the states that need one draw, and whatever the caller adds below (`message_actions`). Grouped
//! messages from the same author tighten the gap to 8 px and keep the avatar's room without drawing it again.
//!
//! The message tells what it holds to the elements inside it ([`MessageInfo`]): the toolbar reads `latest`, the
//! state and whether the pointer is over the message. New user turns rise 8 px and fade in over 200 ms, the
//! assistant's fade over 150 ms; messages there when a thread mounts never animate.

use std::time::Duration;

use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Callback, Computed, Div, Element, Icon, ImageSource, Interaction, Role as AriaRole, Signal, div, icon, text_bound,
};
use shadcn::{ButtonSize, ButtonVariant, button};

use crate::content::{StreamingTextProps, streaming_text};
use crate::contract::Role;
use crate::conversation::parts::{call, rise};
use crate::hooks::elapsed::format_duration;
use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// How a message is laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum MessageLayout {
    /// A bubble for the user, a flat block for everyone else.
    #[default]
    Auto,
    /// A bubble.
    Bubble,
    /// A flat block of prose.
    Flat,
    /// The dense log layout: 14 px text, small avatars, tight gaps.
    Compact,
}

/// Where a message is in its life.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum MessageState {
    /// Still arriving: busy, with the caret.
    Streaming,
    /// Finished.
    #[default]
    Done,
    /// Edited by its author: "Edited" in the meta line.
    Edited,
    /// Failed: a user message says Not sent (an assistant reply puts `message_error` below).
    Error,
    /// Stopped before it finished.
    Stopped,
    /// Waiting to be sent after the current reply.
    Queued,
}

/// Who an avatar shows.
#[derive(Clone, Debug, PartialEq, Default)]
pub enum MessageAvatar {
    /// The kit's square mark (the assistant's default).
    #[default]
    Mark,
    /// Initials of a name ("Rosa Alvarez" is RA).
    Name(String),
    /// A picture, the name's initials while it loads or if it fails.
    Image(ImageSource, String),
}

/// The meta line: what is known of the turn. Empty fields are left out.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct MessageMeta {
    /// When, as the reader should see it ("4 min ago").
    pub time: Option<String>,
    /// The exact time, its name to the reader and its tooltip.
    pub time_exact: Option<String>,
    /// The model that wrote it.
    pub model: Option<String>,
    /// Tokens it used.
    pub tokens: Option<u64>,
    /// How long it took.
    pub duration: Option<Duration>,
    /// What it cost, formatted.
    pub cost: Option<String>,
}

impl MessageMeta {
    setters!(
        time: Option<String>,
        time_exact: Option<String>,
        model: Option<String>,
        tokens: Option<u64>,
        duration: Option<Duration>,
        cost: Option<String>,
    );

    /// The items of the line, in order.
    #[must_use]
    pub fn items(&self) -> Vec<String> {
        let mut out = Vec::new();
        out.extend(self.time.clone());
        out.extend(self.model.clone());
        out.extend(self.tokens.map(|t| format!("{t} tokens")));
        out.extend(self.duration.map(format_duration));
        out.extend(self.cost.clone());
        out
    }
}

/// What a message is.
#[derive(Clone)]
#[non_exhaustive]
pub struct MessageProps {
    /// Who wrote it.
    pub from: Role,
    /// How it is laid out.
    pub layout: MessageLayout,
    /// Where it is in its life (a value or a closure).
    pub state: Value<MessageState>,
    /// It follows a message from the same author (a value or a closure).
    pub grouped: Value<bool>,
    /// The latest message: its actions stay visible (a value or a closure).
    pub latest: Value<bool>,
    /// Animate in; when `None`, only a message added to a mounted conversation does.
    pub animate: Option<bool>,
    /// Read the text once when it finishes streaming.
    pub announce: bool,
    /// A user message that was not sent offers Retry.
    pub on_retry: Option<Callback<()>>,
    /// A stopped reply offers Resume reply.
    pub on_continue: Option<Callback<()>>,
}

impl Default for MessageProps {
    fn default() -> Self {
        Self::new(Role::Assistant)
    }
}

impl MessageProps {
    setters!(from: Role, layout: MessageLayout, animate: Option<bool>, announce: bool);

    /// A message from `from`, done.
    #[must_use]
    pub fn new(from: Role) -> Self {
        Self {
            from,
            layout: MessageLayout::Auto,
            state: Value::Fixed(MessageState::Done),
            grouped: Value::Fixed(false),
            latest: Value::Fixed(false),
            animate: None,
            announce: true,
            on_retry: None,
            on_continue: None,
        }
    }

    /// Set [`state`](Self::state): a value or a closure.
    #[must_use]
    pub fn state<M>(mut self, state: impl IntoValue<MessageState, M>) -> Self {
        self.state = state.into_value();
        self
    }

    /// Set [`grouped`](Self::grouped): a value or a closure.
    #[must_use]
    pub fn grouped<M>(mut self, grouped: impl IntoValue<bool, M>) -> Self {
        self.grouped = grouped.into_value();
        self
    }

    /// Set [`latest`](Self::latest): a value or a closure.
    #[must_use]
    pub fn latest<M>(mut self, latest: impl IntoValue<bool, M>) -> Self {
        self.latest = latest.into_value();
        self
    }

    /// Set [`on_retry`](Self::on_retry).
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(Callback::new(move |()| f()));
        self
    }

    /// Set [`on_continue`](Self::on_continue).
    #[must_use]
    pub fn on_continue(mut self, f: impl Fn() + 'static) -> Self {
        self.on_continue = Some(Callback::new(move |()| f()));
        self
    }
}

/// What a message tells the elements inside it (`gui::use_context::<MessageInfo>()`).
#[derive(Clone, Copy, Debug)]
pub struct MessageInfo {
    /// Who wrote it.
    pub from: Role,
    /// Whether it is the latest (tracked).
    pub latest: Computed<bool>,
    /// Its state (tracked).
    pub state: Computed<MessageState>,
    /// The pointer and focus over the whole message.
    pub over: Interaction,
}

/// Whether the conversation around has mounted: messages added after that animate in.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ThreadMounted(pub(crate) Signal<bool>);

/// What the content holds.
#[derive(Clone)]
enum Body {
    None,
    Text(Value<String>),
    Element(Element),
}

/// A message being built.
#[must_use]
pub struct Message {
    props: MessageProps,
    avatar: Option<MessageAvatar>,
    body: Body,
    meta: Option<Value<MessageMeta>>,
    below: Vec<Element>,
}

/// A message.
pub fn message(props: MessageProps) -> Message {
    Message {
        props,
        avatar: None,
        body: Body::None,
        meta: None,
        below: Vec::new(),
    }
}

impl Message {
    /// Show an avatar beside it.
    pub fn avatar(mut self, avatar: MessageAvatar) -> Self {
        self.avatar = Some(avatar);
        self
    }

    /// Its text (a value or a closure); line breaks are kept, and the assistant's streams with the caret.
    pub fn text<M>(mut self, text: impl IntoValue<String, M>) -> Self {
        self.body = Body::Text(text.into_value());
        self
    }

    /// Its content: any element (markdown, message parts) inside the message's box.
    pub fn content(mut self, content: impl IntoElement) -> Self {
        self.body = Body::Element(content.into_element());
        self
    }

    /// The meta line (a value or a closure).
    pub fn meta<M>(mut self, meta: impl IntoValue<MessageMeta, M>) -> Self {
        self.meta = Some(meta.into_value());
        self
    }

    /// Something below the content (the actions, an error, suggestions).
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.below.push(child.into_element());
        self
    }
}

/// The initials of `name`: the first letters of its first and last words.
#[must_use]
pub fn initials(name: &str) -> String {
    let words: Vec<&str> = name.split_whitespace().collect();
    let first = |w: Option<&&str>| {
        w.and_then(|w| w.chars().next())
            .into_iter()
            .flat_map(char::to_uppercase)
    };
    match words.len() {
        0 => String::new(),
        1 => first(words.first()).collect(),
        _ => first(words.first()).chain(first(words.last())).collect(),
    }
}

impl IntoElement for Message {
    fn into_element(self) -> Element {
        let Self {
            props,
            avatar,
            body,
            meta,
            below,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let MessageProps {
                from,
                layout,
                state,
                grouped,
                latest,
                animate,
                announce,
                on_retry,
                on_continue,
            } = props.clone();
            let over = Interaction::new();
            let state = Computed::new(move || crate::read(&state));
            let latest = Computed::new(move || crate::read(&latest));
            let grouped = Computed::new(move || crate::read(&grouped));
            gui::provide(MessageInfo {
                from,
                latest,
                state,
                over,
            });
            let compact = layout == MessageLayout::Compact;
            let bubble = match layout {
                MessageLayout::Auto => from == Role::User,
                MessageLayout::Bubble => true,
                MessageLayout::Flat => false,
                MessageLayout::Compact => from == Role::User,
            };
            let end = from == Role::User && !compact;
            let system = from == Role::System;
            let animate = animate.unwrap_or_else(|| {
                gui::use_context::<ThreadMounted>().is_some_and(|m| m.0.is_alive() && m.0.get_untracked())
            });
            let has_avatar = avatar.is_some();
            let gap = if compact { 4.0 } else { 8.0 };
            let content = content_box(c, from, bubble, compact, system, state, body, announce);
            div()
                .named("message")
                .interaction(over)
                .position(Position::Relative)
                .display(Display::Flex)
                .flex_direction(FlexDirection::Column)
                .gap(gap)
                .min_width(0.0)
                .align_items(if system {
                    Align::Center
                } else if end {
                    Align::End
                } else {
                    Align::Start
                })
                .padding_left(if has_avatar && !end { 36.0 } else { 0.0 })
                .padding_right(if has_avatar && end { 36.0 } else { 0.0 })
                .margin_top(move || {
                    if grouped.get() {
                        if compact { -8.0 } else { -16.0 }
                    } else {
                        0.0
                    }
                })
                .when(animate, |d| {
                    d.animation(if from == Role::User {
                        rise(8.0, 0.2)
                    } else {
                        motion::fade_in(motion::FAST)
                    })
                })
                .when_some(avatar.clone(), |d, a| {
                    d.child(avatar_view(c, a, compact, end, from == Role::User, grouped))
                })
                .child(content)
                .child(status_line(c, from, state, on_retry, on_continue))
                .when_some(meta.clone(), |d, m| d.child(meta_line(c, m, state)))
                .when(meta.is_none(), |d| {
                    d.child(show(
                        move || state.get() == MessageState::Edited,
                        move || meta_line(c, Value::Fixed(MessageMeta::default()), state),
                    ))
                })
                .children(below)
        })
        .into_element()
    }
}

/// The box the text or content sits in, styled by role, layout and state.
#[expect(clippy::too_many_arguments, reason = "the parts of one message, passed down once")]
fn content_box(
    c: ChatcnHandle,
    from: Role,
    bubble: bool,
    compact: bool,
    system: bool,
    state: Computed<MessageState>,
    body: Body,
    announce: bool,
) -> Div {
    let quiet = move || matches!(state.get(), MessageState::Queued | MessageState::Error) && from == Role::User;
    let (quiet_ink, quiet_fill) = (quiet, quiet);
    let queued = move || state.get() == MessageState::Queued;
    let size = if system {
        13.0
    } else if compact {
        14.0
    } else {
        15.0
    };
    let line = if system {
        20.0
    } else if compact {
        22.0
    } else {
        24.0
    };
    let el = div()
        .named("message-content")
        .min_width(0.0)
        .text_size(size)
        .line_height(LineHeight::Px(line))
        .text_color(move || {
            if system || quiet_ink() {
                c.get().fg_muted
            } else {
                c.get().fg
            }
        })
        .when(system, |d| d.max_width(480.0).text_align(TextAlign::Center))
        .when(!system && !bubble, |d| d.width(pct(100.0)).max_width(560.0))
        .when(bubble, |d| {
            d.max_width(if compact { pct(100.0) } else { pct(80.0) })
                .padding_x(if compact { 12.0 } else { 16.0 })
                .padding_y(if compact { 6.0 } else { 10.0 })
                .radius(move || if compact { c.get().radius.md } else { c.get().radius.xl })
                .background(move || (!quiet_fill() || !queued()).then(|| c.get().fill))
                .border(move || if queued() { 1.0 } else { 0.0 })
                .border_color(move || queued().then(|| c.get().border_strong))
        });
    match body {
        Body::Text(text) if from == Role::Assistant => {
            // Read once when it finishes streaming here; a message that was done when it mounted is not read.
            let streamed = Signal::new(gui::untrack(|| state.get()) == MessageState::Streaming);
            let _streamed = gui::watch(
                move || state.get(),
                move |s, _| {
                    if *s == MessageState::Streaming {
                        streamed.set(true);
                    }
                },
            );
            el.child(streaming_text(
                StreamingTextProps::default()
                    .text(move || crate::read(&text))
                    .streaming(move || state.get() == MessageState::Streaming)
                    .announce(move || announce && streamed.get()),
            ))
        }
        Body::Text(text) => el.child(text_bound(move || crate::read(&text)).named("message-text")),
        Body::Element(e) => el.child(e),
        Body::None => el,
    }
}

/// The avatar: a 24 px circle (20 px compact) at the start, or the end for a user bubble; drawn invisibly when
/// grouped so its room stays.
fn avatar_view(
    c: ChatcnHandle,
    a: MessageAvatar,
    compact: bool,
    end: bool,
    person: bool,
    grouped: Computed<bool>,
) -> Div {
    let side = if compact { 20.0 } else { 24.0 };
    let frame = div()
        .named("message-avatar")
        .aria_hidden(true)
        .position(Position::Absolute)
        .top(if compact && person { 6.0 } else { 0.0 })
        .size(side)
        .display(Display::Flex)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .radius(side / 2.0)
        .overflow(Overflow::Hidden)
        .text_size(if compact { 10.0 } else { 11.0 })
        .font_weight(500)
        .opacity(move || if grouped.get() { 0.0 } else { 1.0 });
    let frame = if end { frame.right(0.0) } else { frame.left(0.0) };
    match a {
        MessageAvatar::Mark => frame.child(
            div()
                .named("message-avatar-mark")
                .size(10.0)
                .radius(3.0)
                .background(move || c.get().fg),
        ),
        MessageAvatar::Name(name) => frame
            .background(move || c.get().fill)
            .border(1.0)
            .border_color(move || c.get().border)
            .text_color(move || c.get().fg_muted)
            .child(gui::text(initials(&name))),
        MessageAvatar::Image(src, name) => {
            let short = initials(&name);
            frame.child(
                shadcn::avatar(move |p| {
                    p.image(Some(&src));
                    p.fallback(short);
                })
                .size(side),
            )
        }
    }
}

/// The line under a user message that was not sent, a stopped reply or a queued message.
fn status_line(
    c: ChatcnHandle,
    from: Role,
    state: Computed<MessageState>,
    on_retry: Option<Callback<()>>,
    on_continue: Option<Callback<()>>,
) -> gui::component::Dynamic {
    gui::component::dynamic_view(
        move || match state.get() {
            MessageState::Error if from == Role::User => Some(MessageState::Error),
            MessageState::Stopped => Some(MessageState::Stopped),
            MessageState::Queued => Some(MessageState::Queued),
            _ => None,
        },
        move |s| {
            let line = div()
                .named("message-status")
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(6.0)
                .min_height(24.0)
                .text_size(12.0)
                .icon_size(14.0)
                .text_color(move || c.get().fg_subtle);
            let action = |name: &'static str, glyph: Option<Icon>, label: &'static str, f: Option<Callback<()>>| {
                let b = button(ButtonVariant::Ghost, ButtonSize::Xs).named(name).child(label);
                let b = match glyph {
                    Some(g) => b.icon_start(icon(g)),
                    None => b,
                };
                b.on_click(move |_| call(f.as_ref(), ()))
            };
            match s {
                Some(MessageState::Error) => line
                    .role(AriaRole::Alert)
                    .child(icon(Icon::CircleAlert).text_color(move || c.get().status.red.fg))
                    .child(gui::text("Not sent"))
                    .when(on_retry.is_some(), |d| {
                        d.child(action(
                            "message-retry",
                            Some(Icon::RotateCcw),
                            "Retry",
                            on_retry.clone(),
                        ))
                    }),
                Some(MessageState::Stopped) => line
                    .role(AriaRole::Status)
                    .child(icon(Icon::CircleDot))
                    .child(gui::text("Stopped"))
                    .when(on_continue.is_some(), |d| {
                        d.child(action("message-continue", None, "Resume reply", on_continue.clone()))
                    }),
                Some(_) => line
                    .role(AriaRole::Status)
                    .child(icon(Icon::Clock))
                    .child(gui::text("Queued, sends after the current reply")),
                None => div(),
            }
        },
    )
}

/// The meta line: its items joined by a dot, "Edited" first when it was.
fn meta_line(c: ChatcnHandle, meta: Value<MessageMeta>, state: Computed<MessageState>) -> Div {
    let label_meta = meta.clone();
    div()
        .named("message-meta")
        .display(Display::Flex)
        .flex_wrap(true)
        .align_items(Align::Center)
        .min_height(20.0)
        .text_size(12.0)
        .tabular_nums(true)
        .text_color(move || c.get().fg_subtle)
        .aria_label(move || {
            crate::read(&label_meta).time_exact.map(|exact| {
                let mut items = crate::read(&label_meta).items();
                if let Some(first) = items.first_mut() {
                    *first = exact;
                }
                items.join(", ")
            })
        })
        .child(text_bound(move || {
            let mut items = crate::read(&meta).items();
            if state.get() == MessageState::Edited {
                items.insert(0, "Edited".to_owned());
            }
            items.join("  ·  ")
        }))
}
