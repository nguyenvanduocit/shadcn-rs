//! Quote reply: reply to part of a message. A selection inside the trigger brings up a small Reply and Copy
//! toolbar; Reply hands the excerpt to the caller ([`ChatcnQuote`]), which shows it above the composer as a chip
//! ([`quote_reply_chip`]) and on the sent message as a quiet block ([`quote_reply_block`]). [`with_quote`] puts the
//! excerpt in front of the text as a Markdown blockquote, which is what models expect.
//!
//! gui has no text selection on static text, so the trigger takes the selection as a typed input: the caller says
//! what is selected inside its content (a read-only text field's selection, a word picker). It listens to its own
//! selection only, so a selection elsewhere never brings up the toolbar.
//!
//! The toolbar is a `toolbar` with one tab stop (Left and Right move between Reply and Copy, Escape closes it and
//! keeps the selection); it comes in over 150 ms from 4 px toward the text. The chip is a group named Replying to
//! that clamps to two lines and offers a toggle only when the quote runs longer; Remove quote removes it. The block
//! reads as Replying to and the quote; with `on_select` it is a button named Jump to quoted message.

use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Div, Element, FocusHandle, Icon, KeyEvent, Model, NamedKey, Role, Signal, div, icon, text_bound,
};

use crate::conversation::parts::{announcer, call, glyph, icon_button, rise};
use crate::hooks::copy::use_copy;
use crate::motion;
use crate::primitives::popup_surface;
use crate::theme::{ChatcnHandle, use_chatcn};

/// An excerpt of a message.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub struct ChatcnQuote {
    /// The excerpt, trimmed, whitespace collapsed and capped.
    pub text: String,
    /// The message it came from, for jump links.
    pub message_id: Option<String>,
}

impl ChatcnQuote {
    /// A quote of `text` (made with [`create_quote`] at the default cap).
    #[must_use]
    pub fn new(text: &str) -> Self {
        create_quote(text, None, DEFAULT_MAX)
    }

    /// From message `id`.
    #[must_use]
    pub fn from_message(mut self, id: impl Into<String>) -> Self {
        self.message_id = Some(id.into());
        self
    }
}

/// The longest quote kept by default, in characters.
pub const DEFAULT_MAX: usize = 1200;

/// A quote of `text`: trimmed, runs of whitespace collapsed to one space, and cut to `max` characters with an
/// ellipsis.
#[must_use]
pub fn create_quote(text: &str, message_id: Option<String>, max: usize) -> ChatcnQuote {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let text = if collapsed.chars().count() > max {
        let mut cut: String = collapsed.chars().take(max.saturating_sub(1)).collect();
        cut = cut.trim_end().to_owned();
        cut.push('…');
        cut
    } else {
        collapsed
    };
    ChatcnQuote { text, message_id }
}

/// `text` with `quote` in front as a Markdown blockquote; `text` alone without one.
#[must_use]
pub fn with_quote(text: &str, quote: Option<&ChatcnQuote>) -> String {
    match quote {
        Some(q) if !q.text.is_empty() => format!("> {}\n\n{text}", q.text),
        _ => text.to_owned(),
    }
}

/// What a trigger listens to.
#[derive(Clone)]
#[non_exhaustive]
pub struct QuoteReplyTriggerProps {
    /// What is selected inside the content now (a value or a closure); empty when nothing is.
    pub selection: Value<String>,
    /// Takes the quote: show the chip and focus the composer.
    pub on_reply: Option<Callback<ChatcnQuote>>,
    /// Hears the copied text after Copy (which confirms in place either way).
    pub on_copy: Option<Callback<String>>,
    /// Carried on the quote.
    pub message_id: Option<String>,
    /// Copy beside Reply.
    pub copy: bool,
    /// Reply's words.
    pub reply_label: String,
    /// Shorter selections are ignored.
    pub min_length: usize,
    /// Longer quotes end with an ellipsis.
    pub max_length: usize,
    /// Stop listening (a value or a closure).
    pub disabled: Value<bool>,
}

impl Default for QuoteReplyTriggerProps {
    fn default() -> Self {
        Self {
            selection: Value::Fixed(String::new()),
            on_reply: None,
            on_copy: None,
            message_id: None,
            copy: true,
            reply_label: "Reply".to_owned(),
            min_length: 2,
            max_length: DEFAULT_MAX,
            disabled: Value::Fixed(false),
        }
    }
}

impl QuoteReplyTriggerProps {
    setters!(
        message_id: Option<String>,
        copy: bool,
        reply_label: String,
        min_length: usize,
        max_length: usize,
    );

    /// Set [`selection`](Self::selection): a value or a closure.
    #[must_use]
    pub fn selection<M>(mut self, selection: impl IntoValue<String, M>) -> Self {
        self.selection = selection.into_value();
        self
    }

    /// Set [`disabled`](Self::disabled): a value or a closure.
    #[must_use]
    pub fn disabled<M>(mut self, disabled: impl IntoValue<bool, M>) -> Self {
        self.disabled = disabled.into_value();
        self
    }

    /// Set [`on_reply`](Self::on_reply).
    #[must_use]
    pub fn on_reply(mut self, f: impl Fn(ChatcnQuote) + 'static) -> Self {
        self.on_reply = Some(Callback::new(f));
        self
    }

    /// Set [`on_copy`](Self::on_copy).
    #[must_use]
    pub fn on_copy(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_copy = Some(Callback::new(f));
        self
    }
}

/// A toolbar button: an icon and words, on the toolbar's one tab stop.
fn tool(
    c: ChatcnHandle,
    name: &'static str,
    g: impl Fn() -> Icon + 'static,
    label: impl Fn() -> String + Clone + 'static,
    focus: FocusHandle,
    stop: impl Fn() -> bool + 'static,
) -> Div {
    let i = Interaction::new();
    let words = label.clone();
    let el = div()
        .named(name)
        .interaction(i)
        .role(Role::Button)
        .track_focus(focus)
        .tab_stop(stop)
        .aria_label(move || Some(label()))
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(6.0)
        .height(28.0)
        .hit_slop(8.0)
        .padding_x(8.0)
        .radius(move || c.get().radius.sm)
        .icon_size(14.0)
        .text_size(13.0)
        .font_weight(500)
        .cursor(Cursor::Pointer)
        .background(move || i.hovered().then(|| c.get().fill_hover))
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .child(gui::component::dynamic_view(g, |g| icon(*g)))
        .child(text_bound(words));
    motion::pressable(el, i, motion::PRESS_SCALE)
}

/// A trigger: `content` with the Reply and Copy toolbar over its selection.
pub fn quote_reply_trigger(props: QuoteReplyTriggerProps, content: impl IntoElement) -> Element {
    let content = content.into_element();
    once::component(move || {
        let c = use_chatcn();
        let QuoteReplyTriggerProps {
            selection,
            on_reply,
            on_copy,
            message_id,
            copy,
            reply_label,
            min_length,
            max_length,
            disabled,
        } = props.clone();
        let selected = gui::Computed::new(move || crate::read(&selection));
        let off = gui::Computed::new(move || crate::read(&disabled));
        // Escape closes the toolbar until the selection changes.
        let dismissed = Signal::new(false);
        let _changed = gui::watch(move || selected.get(), move |_, _| dismissed.set(false));
        let open =
            move || !off.get() && !dismissed.get() && selected.with(|s| s.trim().chars().count() >= min_length.max(1));
        let quote = move || create_quote(&selected.get_untracked(), message_id.clone(), max_length);
        let copier = use_copy();
        let on_second = Signal::new(false);
        let reply_focus = FocusHandle::new();
        let copy_focus = FocusHandle::new();
        let reply = {
            let quote = quote.clone();
            move || {
                call(on_reply.as_ref(), quote());
                dismissed.set(true);
            }
        };
        let do_copy = {
            move || {
                let text = quote().text;
                copier.copy(text.clone());
                call(on_copy.as_ref(), text);
            }
        };
        let keys = {
            let (reply, do_copy) = (reply.clone(), do_copy.clone());
            move |ev: &KeyEvent| {
                if ev.is(NamedKey::Escape) {
                    dismissed.set(true);
                    true
                } else if copy && (ev.is(NamedKey::ArrowRight) || ev.is(NamedKey::ArrowLeft)) {
                    let next = !on_second.get_untracked();
                    on_second.set(next);
                    if next {
                        copy_focus.focus()
                    } else {
                        reply_focus.focus()
                    }
                    true
                } else if ev.is(NamedKey::Enter) || ev.is(NamedKey::Space) {
                    if on_second.get_untracked() {
                        do_copy()
                    } else {
                        reply()
                    }
                    true
                } else {
                    false
                }
            }
        };
        div()
            .named("quote-reply")
            .position(Position::Relative)
            .child(content)
            .child(show(open, move || {
                let (reply, do_copy, keys) = (reply.clone(), do_copy.clone(), keys.clone());
                let words = reply_label.clone();
                popup_surface(div())
                    .named("quote-reply-toolbar")
                    .role(Role::Toolbar)
                    .aria_label("Selection actions".to_owned())
                    .on_key_down(keys)
                    .position(Position::Absolute)
                    .top(-40.0)
                    .right(0.0)
                    .display(Display::Flex)
                    .gap(2.0)
                    .padding(3.0)
                    .radius(move || c.get().radius.md)
                    .animation(rise(4.0, motion::FAST))
                    .child(
                        tool(
                            c,
                            "quote-reply-reply",
                            super::glyphs::reply,
                            move || words.clone(),
                            reply_focus,
                            move || !on_second.get(),
                        )
                        .on_click(move |_| reply()),
                    )
                    .when(copy, |d| {
                        d.child(
                            tool(
                                c,
                                "quote-reply-copy",
                                move || if copier.copied() { Icon::Check } else { Icon::Copy },
                                move || {
                                    if copier.copied() {
                                        "Copied".to_owned()
                                    } else {
                                        "Copy".to_owned()
                                    }
                                },
                                copy_focus,
                                move || on_second.get(),
                            )
                            .on_click(move |_| do_copy()),
                        )
                    })
                    .child(announcer("quote-reply-copied", move || {
                        if copier.copied() {
                            "Copied".to_owned()
                        } else {
                            String::new()
                        }
                    }))
            }))
    })
    .into_element()
}

/// The quiet quote text, clamped to `lines` unless `open`.
fn quote_text(c: ChatcnHandle, text: String, lines: u8, open: impl Fn() -> bool + 'static) -> gui::Text {
    text_bound(move || text.clone())
        .named("quote-reply-text")
        .text_size(13.0)
        .line_height(LineHeight::Px(20.0))
        .text_color(move || c.get().fg_muted)
        .line_clamp(move || if open() { u16::MAX } else { u16::from(lines.clamp(1, 3)) })
}

/// A chip being built: open is the caller's (`expanded`) or its own (`default_expanded`).
#[must_use]
pub struct QuoteReplyChip {
    quote: ChatcnQuote,
    on_remove: Option<Callback<()>>,
    lines: u8,
    expanded: Bind<bool>,
}

/// The quote above the composer.
pub fn quote_reply_chip(quote: ChatcnQuote) -> QuoteReplyChip {
    QuoteReplyChip {
        quote,
        on_remove: None,
        lines: 2,
        expanded: Bind::default_value(false),
    }
}

impl QuoteReplyChip {
    /// Show Remove quote, which calls `f`.
    pub fn on_remove(mut self, f: impl Fn() + 'static) -> Self {
        self.on_remove = Some(Callback::new(move |()| f()));
        self
    }

    /// Lines before the toggle: 1 to 3.
    pub fn lines(mut self, lines: u8) -> Self {
        self.lines = lines.clamp(1, 3);
        self
    }

    /// Whether it is open is the caller's, both ways.
    pub fn expanded(mut self, expanded: impl Into<Model<bool>>) -> Self {
        self.expanded = self.expanded.with_model(expanded);
        self
    }

    /// It starts open (or not), kept by the chip.
    pub fn default_expanded(mut self, expanded: bool) -> Self {
        self.expanded = self.expanded.with_default(expanded);
        self
    }

    /// Hears every change of the open state.
    pub fn on_expanded_change(mut self, f: impl Into<Callback<bool>>) -> Self {
        self.expanded = self.expanded.on_change(f);
        self
    }
}

impl IntoElement for QuoteReplyChip {
    fn into_element(self) -> Element {
        let Self {
            quote,
            on_remove,
            lines,
            expanded,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let open = once::use_model(expanded);
            let is_open = move || open.get().unwrap_or(false);
            // The quote's full height, measured off screen, says whether the clamp hides anything.
            let full = Signal::new(0.0_f32);
            let clamp = f32::from(lines) * 20.0;
            let longer = move || full.get() > clamp + 1.0;
            let text = quote.text.clone();
            let remove = on_remove.clone();
            div()
                .named("quote-reply-chip")
                .role(Role::Group)
                .aria_label("Replying to".to_owned())
                .position(Position::Relative)
                .display(Display::Flex)
                .align_items(Align::Start)
                .gap(8.0)
                .padding_y(6.0)
                .padding_left(10.0)
                .padding_right(4.0)
                .radius(8.0)
                .background(move || c.get().fill)
                .border_left(2.0)
                .border_color(move || c.get().border_strong)
                .animation(rise(4.0, motion::FAST))
                .child(
                    div()
                        .aria_hidden(true)
                        .padding_top(3.0)
                        .icon_size(14.0)
                        .text_color(move || c.get().fg_subtle)
                        .child(icon(super::glyphs::reply())),
                )
                .child(
                    div()
                        .flex_grow(1.0)
                        .min_width(0.0)
                        .position(Position::Relative)
                        .child(quote_text(c, quote.text.clone(), lines, is_open))
                        .child(
                            div()
                                .aria_hidden(true)
                                .position(Position::Absolute)
                                .left(0.0)
                                .right(0.0)
                                .top(0.0)
                                .opacity(0.0)
                                .pass_through()
                                .on_measured(move |gui::Placed { bounds: b, .. }| {
                                    if (full.get_untracked() - b.height).abs() > 0.5 {
                                        full.set(b.height);
                                    }
                                })
                                .child(gui::text(text).text_size(13.0).line_height(LineHeight::Px(20.0))),
                        ),
                )
                .child(show(longer, move || {
                    icon_button(
                        c,
                        "quote-reply-toggle",
                        24.0,
                        move || {
                            if is_open() {
                                "Show less".to_owned()
                            } else {
                                "Show more".to_owned()
                            }
                        },
                        div().child(gui::component::dynamic_view(is_open, |o| {
                            icon(if *o { Icon::ChevronUp } else { Icon::ChevronDown })
                        })),
                    )
                    .aria_expanded(move || Some(is_open()))
                    .on_click(move |_| open.set(!is_open()))
                }))
                .when(remove.is_some(), |d| {
                    d.child(
                        icon_button(
                            c,
                            "quote-reply-remove",
                            24.0,
                            || "Remove quote".to_owned(),
                            glyph(Icon::X),
                        )
                        .on_click(move |_| call(on_remove.as_ref(), ())),
                    )
                })
        })
        .into_element()
    }
}

/// What a block on a sent message shows.
#[derive(Clone)]
#[non_exhaustive]
pub struct QuoteReplyBlockProps {
    /// The quote.
    pub quote: ChatcnQuote,
    /// Makes the block a button that jumps to the source.
    pub on_select: Option<Callback<ChatcnQuote>>,
    /// Lines shown: 1 to 3 (the whole quote is still read).
    pub lines: u8,
    /// Align to the end edge, as a user bubble does.
    pub end: bool,
}

impl QuoteReplyBlockProps {
    setters!(lines: u8, end: bool);

    /// A block quoting `quote`.
    #[must_use]
    pub fn new(quote: ChatcnQuote) -> Self {
        Self {
            quote,
            on_select: None,
            lines: 2,
            end: false,
        }
    }

    /// Set [`on_select`](Self::on_select).
    #[must_use]
    pub fn on_select(mut self, f: impl Fn(ChatcnQuote) + 'static) -> Self {
        self.on_select = Some(Callback::new(f));
        self
    }
}

/// The quote on a sent message: one step down in grey and 13 px, aligned with the message.
#[must_use]
pub fn quote_reply_block(props: QuoteReplyBlockProps) -> Div {
    let c = use_chatcn();
    let QuoteReplyBlockProps {
        quote,
        on_select,
        lines,
        end,
    } = props;
    let spoken = format!("Replying to: {}", quote.text);
    let i = Interaction::new();
    let jumps = on_select.is_some();
    let picked = quote.clone();
    div()
        .named("quote-reply-block")
        .interaction(i)
        .align_self(if end { Align::End } else { Align::Start })
        .max_width(pct(80.0))
        .display(Display::Flex)
        .gap(8.0)
        .padding_left(10.0)
        .border_left(2.0)
        .border_color(move || c.get().border_strong)
        .radius(move || c.get().radius.xs)
        .when(jumps, |d| {
            d.role(Role::Button)
                .focusable()
                .aria_label("Jump to quoted message".to_owned())
                .aria_description(spoken.clone())
                .cursor(Cursor::Pointer)
                .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                .on_click(move |_| call(on_select.as_ref(), picked.clone()))
        })
        .when(!jumps, |d| d.aria_label(spoken.clone()))
        .child(quote_text(c, quote.text, lines, || false).text_color(move || {
            if i.hovered() && jumps {
                c.get().fg
            } else {
                c.get().fg_muted
            }
        }))
}
