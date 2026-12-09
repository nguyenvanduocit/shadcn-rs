//! Launcher widget: the chat bubble for a website. Closed, a launcher in a bottom corner with the unread count and
//! an optional greeting beside it (open it, or dismiss it); open, a panel that grows out of the launcher's corner,
//! and the launcher's glyph turns into a chevron that closes it from the same spot. On a host narrower than
//! [`LAUNCHER_SHEET_BELOW`] the panel is a full height sheet.
//!
//! The launcher says whether it opens or closes and how many replies are unread, and reports its expanded state.
//! Closed, the panel is not mounted, so focus and readers never land in it. Opening moves focus to the input and
//! closing (Escape, the launcher, the header's chevron) returns it to the launcher.

use std::rc::Rc;

use gui::component::{dynamic_view, once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{
    Bind, Callback, Element, FocusHandle, Icon, KeyEvent, Model, NamedKey, Role, Signal, TextField, div, icon,
    text_bound,
};

use super::core::{
    Chat, ComposerParts, Sender, ThreadParts, call, chat_setters, composer, quiet_button, starters, suggestion_setter,
    thread,
};
use super::glyphs;
use super::mini_chat::LayoutPlacement;
use crate::composer::PromptInputVariant;
use crate::motion;
use crate::theme::use_chatcn;

/// Below this host width, in px, the open panel is a full height sheet.
pub const LAUNCHER_SHEET_BELOW: f32 = 520.0;

/// Which bottom corner the launcher sits in.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum LauncherSide {
    /// The inline start.
    Start,
    /// The inline end.
    #[default]
    End,
}

/// Every string a launcher widget says.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct LauncherWidgetLabels {
    /// The launcher while closed.
    pub open: String,
    /// The launcher while open, and the header's chevron.
    pub close: String,
    /// Added to the launcher's name: `{n}` is replaced; one reply.
    pub unread_one: String,
    /// Added to the launcher's name: `{n}` is replaced; several.
    pub unread_many: String,
    /// Dismiss the greeting.
    pub dismiss: String,
    /// The input's placeholder.
    pub placeholder: String,
    /// The starters' heading.
    pub suggestions: String,
    /// Try again.
    pub try_again: String,
    /// The panel's name.
    pub panel: String,
}

impl Default for LauncherWidgetLabels {
    fn default() -> Self {
        Self {
            open: "Open chat".to_owned(),
            close: "Close chat".to_owned(),
            unread_one: "{n} unread reply".to_owned(),
            unread_many: "{n} unread replies".to_owned(),
            dismiss: "Dismiss".to_owned(),
            placeholder: "Ask a question\u{2026}".to_owned(),
            suggestions: "Common questions".to_owned(),
            try_again: "Try again".to_owned(),
            panel: "Chat".to_owned(),
        }
    }
}

/// A launcher widget being built.
#[must_use]
pub struct LauncherWidget {
    chat: Chat,
    on_send: Option<Callback<String>>,
    open: Bind<bool>,
    title: Value<String>,
    subtitle: Value<Option<String>>,
    avatar: Value<Option<String>>,
    greeting: Value<Option<String>>,
    on_greeting_dismiss: Option<Callback<()>>,
    unread: Value<usize>,
    side: LauncherSide,
    placement: LayoutPlacement,
    labels: LauncherWidgetLabels,
}

/// A launcher widget.
pub fn launcher_widget() -> LauncherWidget {
    LauncherWidget {
        chat: Chat::default(),
        on_send: None,
        open: Bind::default(),
        title: Value::Fixed("Assistant".to_owned()),
        subtitle: Value::Fixed(None),
        avatar: Value::Fixed(None),
        greeting: Value::Fixed(None),
        on_greeting_dismiss: None,
        unread: Value::Fixed(0),
        side: LauncherSide::default(),
        placement: LayoutPlacement::default(),
        labels: LauncherWidgetLabels::default(),
    }
}

impl LauncherWidget {
    chat_setters!();
    suggestion_setter!();

    /// Hears what is sent.
    pub fn on_send(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_send = Some(Callback::new(f));
        self
    }

    /// Whether the panel is open is the caller's, both ways.
    pub fn open(mut self, open: impl Into<Model<bool>>) -> Self {
        self.open = self.open.with_model(open);
        self
    }

    /// The panel starts open (or not), kept by the widget.
    pub fn default_open(mut self, open: bool) -> Self {
        self.open = self.open.with_default(open);
        self
    }

    /// Hears every open and close.
    pub fn on_open_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.open = self.open.on_change(Callback::new(f));
        self
    }

    /// Who answers (a value or a closure).
    pub fn title<M>(mut self, title: impl IntoValue<String, M>) -> Self {
        self.title = title.into_value();
        self
    }

    /// How fast, and whether a person or the assistant answers (a value or a closure).
    pub fn subtitle<M>(mut self, subtitle: impl IntoValue<Option<String>, M>) -> Self {
        self.subtitle = subtitle.into_value();
        self
    }

    /// The avatar's letters; the title's first letter when `None` (a value or a closure).
    pub fn avatar<M>(mut self, avatar: impl IntoValue<Option<String>, M>) -> Self {
        self.avatar = avatar.into_value();
        self
    }

    /// A note beside the closed launcher (a value or a closure).
    pub fn greeting<M>(mut self, greeting: impl IntoValue<Option<String>, M>) -> Self {
        self.greeting = greeting.into_value();
        self
    }

    /// Hears the greeting dismissed.
    pub fn on_greeting_dismiss(mut self, f: impl Fn() + 'static) -> Self {
        self.on_greeting_dismiss = Some(Callback::new(move |()| f()));
        self
    }

    /// Unread replies, on the closed launcher and in its name (a value or a closure).
    pub fn unread<M>(mut self, unread: impl IntoValue<usize, M>) -> Self {
        self.unread = unread.into_value();
        self
    }

    /// Which bottom corner.
    pub fn side(mut self, side: LauncherSide) -> Self {
        self.side = side;
        self
    }

    /// Over the viewport, or inside the parent.
    pub fn placement(mut self, placement: LayoutPlacement) -> Self {
        self.placement = placement;
        self
    }

    /// Every string, for translation.
    pub fn labels(mut self, labels: LauncherWidgetLabels) -> Self {
        self.labels = labels;
        self
    }
}

/// The launcher's name: open or close, then the unread count in words.
#[must_use]
pub fn launcher_label(labels: &LauncherWidgetLabels, open: bool, unread: usize) -> String {
    if open {
        return labels.close.clone();
    }
    match unread {
        0 => labels.open.clone(),
        1 => format!("{}, {}", labels.open, labels.unread_one.replace("{n}", "1")),
        n => format!("{}, {}", labels.open, labels.unread_many.replace("{n}", &n.to_string())),
    }
}

impl IntoElement for LauncherWidget {
    fn into_element(self) -> Element {
        let Self {
            chat,
            on_send,
            open,
            title,
            subtitle,
            avatar,
            greeting,
            on_greeting_dismiss,
            unread,
            side,
            placement,
            labels,
        } = self;
        once::component(move || {
            let c = use_chatcn();
            let open = once::use_model(open);
            let is_open = move || open.get().unwrap_or(false);
            let field = TextField::new("");
            let launcher_focus = FocusHandle::new();
            // Whoever opens or closes it (a key, a click, the caller's model), focus follows.
            let _focus = gui::watch(is_open, move |now, _| {
                if *now {
                    field.focus.focus();
                } else {
                    launcher_focus.focus();
                }
            });
            let narrow = Signal::new(false);
            // The greeting dismissed, by its text: a new greeting shows again.
            let dismissed: Signal<Option<String>> = Signal::new(None);
            let greeting_now = {
                let greeting = greeting.clone();
                move || crate::read(&greeting).filter(|g| dismissed.get().as_ref() != Some(g))
            };
            let end = side == LauncherSide::End;
            let labels = Rc::new(labels);
            let launcher = {
                let labels = labels.clone();
                let unread = unread.clone();
                let i = Interaction::new();
                let count = unread.clone();
                let badge = unread.clone();
                div()
                    .named("launcher-widget-launcher")
                    .interaction(i)
                    .track_focus(launcher_focus)
                    .role(Role::Button)
                    .focusable()
                    .aria_expanded(move || Some(is_open()))
                    .aria_label(move || Some(launcher_label(&labels, is_open(), crate::read(&unread))))
                    .position(Position::Absolute)
                    .bottom(16.0)
                    .when(end, |d| d.right(16.0))
                    .when(!end, |d| d.left(16.0))
                    .size(52.0)
                    .display(Display::Flex)
                    .align_items(Align::Center)
                    .justify_content(Justify::Center)
                    .radius(26.0)
                    .cursor(Cursor::Pointer)
                    .background(move || Some(c.get().primary))
                    .text_color(move || c.get().primary_fg)
                    .shadow(move || c.shadcn().shadow(shadcn::theme::ShadowStep::Lg))
                    .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
                    .on_click(move |_| open.set(!is_open()))
                    .child(dynamic_view(is_open, move |o| {
                        let g = if *o {
                            Icon::ChevronDown
                        } else {
                            glyphs::message_circle()
                        };
                        let el = icon(g).size(20.0);
                        if motion::reduced() {
                            el.animation(motion::fade_in(motion::FAST))
                        } else {
                            el.animation(motion::swap_in(0.6))
                        }
                    }))
                    .child(show(
                        move || !is_open() && crate::read(&count) > 0,
                        move || {
                            let badge = badge.clone();
                            text_bound(move || crate::read(&badge).to_string())
                                .named("launcher-widget-unread")
                                .aria_hidden(true)
                                .position(Position::Absolute)
                                .top(-4.0)
                                .right(-4.0)
                                .min_width(18.0)
                                .height(18.0)
                                .padding_x(4.0)
                                .radius(9.0)
                                .text_size(11.0)
                                .font_weight(600)
                                .text_align(TextAlign::Center)
                                .background(move || Some(c.get().status.blue.fg))
                                .text_color(move || c.get().primary_fg)
                        },
                    ))
            };
            let note = {
                let labels = labels.clone();
                let greeting_now = greeting_now.clone();
                let dismiss = on_greeting_dismiss.clone();
                move || {
                    let words = greeting_now.clone();
                    let labels = labels.clone();
                    let dismiss = dismiss.clone();
                    let greeting_now = greeting_now.clone();
                    div()
                        .named("launcher-widget-greeting")
                        .position(Position::Absolute)
                        .bottom(80.0)
                        .when(end, |d| d.right(16.0))
                        .when(!end, |d| d.left(16.0))
                        .max_width(260.0)
                        .display(Display::Flex)
                        .gap(8.0)
                        .padding(12.0)
                        .radius(move || c.get().radius.lg)
                        .border(1.0)
                        .border_color(move || c.get().border)
                        .background(move || Some(c.get().card))
                        .shadow(move || c.shadcn().shadow(shadcn::theme::ShadowStep::Md))
                        .text_size(13.0)
                        .animation(motion::enter(motion::PANEL))
                        .child(
                            text_bound(move || words().unwrap_or_default())
                                .named("launcher-widget-greeting-open")
                                .role(Role::Button)
                                .focusable()
                                .cursor(Cursor::Pointer)
                                .flex_grow(1.0)
                                .on_click(move |_| open.set(true)),
                        )
                        .child(quiet_button(
                            c,
                            "launcher-widget-dismiss",
                            labels.dismiss.clone(),
                            Icon::X,
                            move || {
                                dismissed.set(gui::untrack(&greeting_now));
                                call(dismiss.as_ref(), ());
                            },
                        ))
                }
            };
            let panel = {
                let chat = chat.clone();
                let send = on_send.clone();
                move || {
                    let (title, subtitle, avatar) = (title.clone(), subtitle.clone(), avatar.clone());
                    let initial = title.clone();
                    let stop = chat.clone();
                    let send = send.clone();
                    let sender = Sender::new(&chat, move |t| call(send.as_ref(), t));
                    let pick = sender.clone();
                    let items = chat.suggestions.clone();
                    let heading = labels.suggestions.clone();
                    let header = div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(10.0)
                        .padding_x(12.0)
                        .height(52.0)
                        .border_bottom(1.0)
                        .border_color(move || c.get().border)
                        .child(
                            text_bound(move || {
                                crate::read(&avatar).unwrap_or_else(|| {
                                    crate::read(&initial)
                                        .chars()
                                        .next()
                                        .map(String::from)
                                        .unwrap_or_default()
                                })
                            })
                            .aria_hidden(true)
                            .size(28.0)
                            .flex_shrink(0.0)
                            .radius(move || c.get().radius.md)
                            .background(move || Some(c.get().fg))
                            .text_color(move || c.get().bg)
                            .text_size(12.0)
                            .font_weight(600)
                            .text_align(TextAlign::Center)
                            .padding_top(6.0),
                        )
                        .child(
                            div()
                                .display(Display::Flex)
                                .flex_direction(FlexDirection::Column)
                                .flex_grow(1.0)
                                .min_width(0.0)
                                .child(
                                    text_bound(move || crate::read(&title))
                                        .named("launcher-widget-title")
                                        .text_size(13.0)
                                        .font_weight(600),
                                )
                                .child(
                                    text_bound(move || crate::read(&subtitle).unwrap_or_default())
                                        .named("launcher-widget-subtitle")
                                        .text_size(11.0)
                                        .line_clamp(1)
                                        .text_color(move || c.get().fg_muted),
                                ),
                        )
                        .child(quiet_button(
                            c,
                            "launcher-widget-close",
                            labels.close.clone(),
                            Icon::ChevronDown,
                            move || {
                                open.set(false);
                            },
                        ));
                    div()
                        .named("launcher-widget-panel")
                        .role(Role::Dialog)
                        .aria_label(labels.panel.clone())
                        .position(Position::Absolute)
                        .display(Display::Flex)
                        .flex_direction(FlexDirection::Column)
                        .overflow(Overflow::Hidden)
                        .background(move || Some(c.get().bg))
                        .border(1.0)
                        .border_color(move || c.get().border)
                        .radius(move || if narrow.get() { 0.0 } else { c.get().radius.xl })
                        .shadow(move || c.shadcn().shadow(shadcn::theme::ShadowStep::Lg))
                        // A sheet covers the host; otherwise the panel stands over the launcher, in its corner.
                        .top(move || if narrow.get() { Length::Px(0.0) } else { Length::Auto })
                        .bottom(move || if narrow.get() { 0.0 } else { 80.0 })
                        .left(move || {
                            if narrow.get() || !end {
                                Length::Px(if narrow.get() { 0.0 } else { 16.0 })
                            } else {
                                Length::Auto
                            }
                        })
                        .right(move || {
                            if narrow.get() || end {
                                Length::Px(if narrow.get() { 0.0 } else { 16.0 })
                            } else {
                                Length::Auto
                            }
                        })
                        .width(move || if narrow.get() { pct(100.0) } else { Length::Px(360.0) })
                        .height(move || if narrow.get() { pct(100.0) } else { Length::Px(440.0) })
                        .max_height(pct(100.0))
                        .origin(Origin::At([
                            gui::Calc::fraction(if end { 1.0 } else { 0.0 }),
                            gui::Calc::fraction(1.0),
                        ]))
                        .animation(if motion::reduced() {
                            motion::fade_in(motion::FAST)
                        } else {
                            motion::enter(motion::PANEL)
                        })
                        .exit_animation(motion::exit(motion::exit_of(motion::PANEL)))
                        .on_key_down(move |e: &KeyEvent| {
                            if e.is(NamedKey::Escape) {
                                if !stop.stop() {
                                    open.set(false);
                                }
                                return true;
                            }
                            false
                        })
                        .child(header)
                        .child(thread(
                            c,
                            &chat,
                            ThreadParts {
                                names: [
                                    "launcher-widget-thread",
                                    "launcher-widget-error",
                                    "launcher-widget-retry",
                                ],
                                label: labels.panel.clone(),
                                try_again: labels.try_again.clone(),
                                max_width: 720.0,
                                gap: 16.0,
                                empty: Some(Rc::new(move || starters(items.clone(), heading.clone(), &pick))),
                                dim: None,
                                below: None,
                                overlay: None,
                                parts: None,
                            },
                        ))
                        .child(div().padding(8.0).child(composer(
                            &chat,
                            ComposerParts {
                                label: labels.placeholder.clone(),
                                placeholder: Value::Fixed(labels.placeholder.clone()),
                                variant: PromptInputVariant::Default,
                                field,
                            },
                            &sender,
                        )))
                }
            };
            placement.host(
                div()
                    .named("launcher-widget")
                    .on_measured(move |gui::Placed { bounds: b, .. }| {
                        let now = b.width < LAUNCHER_SHEET_BELOW;
                        if narrow.get_untracked() != now {
                            narrow.set(now);
                        }
                    })
                    .child(show(move || !is_open() && greeting_now().is_some(), note))
                    .child(show(is_open, panel))
                    .child(show(move || !(is_open() && narrow.get()), move || launcher.clone())),
            )
        })
        .into_element()
    }
}
