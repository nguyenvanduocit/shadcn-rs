//! Message actions: the toolbar under a message (copy, retry, edit, feedback, share, more). Visible on the latest
//! reply, revealed at once when the pointer is over the message or focus enters the toolbar, hidden while the
//! message streams.
//!
//! The toolbar is a `toolbar` named "Message actions". Hidden actions are transparent, not removed, so Tab reaches
//! them and reveals the row. Every action is a 28 px icon button named by its label (also its tooltip) with a
//! 44 px hit area. Revealing is instant; the overflow menu opens from its trigger (chatcn's menu).

use std::rc::Rc;

use gui::component::{dynamic_view, once};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, ComponentElement, Div, Element, Icon, Role, div, icon};
use shadcn::MenuItem;

use crate::conversation::message::{MessageInfo, MessageState};
use crate::conversation::parts::{announcer, call, glyph, icon_button};
use crate::hooks::copy::use_copy;
use crate::motion;
use crate::primitives::menu::{menu, menu_content, menu_item, menu_trigger};
use crate::theme::use_chatcn;

/// A toolbar being built.
#[must_use]
pub struct MessageActions {
    visible: Option<Value<bool>>,
    children: Vec<Element>,
}

/// The toolbar. Inside a `message`, it is visible on the latest message and hidden while it streams.
pub fn message_actions() -> MessageActions {
    MessageActions {
        visible: None,
        children: Vec::new(),
    }
}

impl MessageActions {
    /// Keep it visible or not (a value or a closure), instead of following the message's `latest`.
    pub fn visible<M>(mut self, visible: impl IntoValue<bool, M>) -> Self {
        self.visible = Some(visible.into_value());
        self
    }

    /// An action, a feedback pair, a navigator.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_element());
        self
    }
}

impl IntoElement for MessageActions {
    fn into_element(self) -> Element {
        let Self { visible, children } = self;
        once::component(move || {
            let info = gui::use_context::<MessageInfo>();
            let own = Interaction::new();
            let pinned = {
                let visible = visible.clone();
                move || match (&visible, info) {
                    (Some(v), _) => crate::read(v),
                    (None, Some(i)) => i.latest.get(),
                    (None, None) => true,
                }
            };
            let streaming = move || info.is_some_and(|i| i.state.get() == MessageState::Streaming);
            let shown = move || {
                !streaming()
                    && (pinned() || own.focus_within() || own.hovered() || info.is_some_and(|i| i.over.hovered()))
            };
            let away = streaming;
            div()
                .named("message-actions")
                .interaction(own)
                .role(Role::Toolbar)
                .aria_label("Message actions".to_owned())
                // While the reply streams its actions are gone for every input: not hit, not focused, not read.
                .inert(away)
                .display(Display::Flex)
                .flex_wrap(true)
                .align_items(Align::Center)
                .gap(2.0)
                .min_height(28.0)
                .margin_left(-6.0)
                .opacity(move || if shown() { 1.0 } else { 0.0 })
                .children(children)
        })
        .into_element()
    }
}

/// An action: a 28 px icon button named `label` (its tooltip too); `on_click` runs it.
pub fn message_action(label: impl Into<String>, glyph_icon: Icon, on_click: impl Fn() + 'static) -> Element {
    let c = use_chatcn();
    let label: String = label.into();
    let tip = label.clone();
    let button =
        icon_button(c, "message-action", 28.0, move || label.clone(), glyph(glyph_icon)).on_click(move |_| on_click());
    shadcn::tooltip(button, gui::text(tip)).into_element()
}

/// Copy: puts what `value` gives at the moment of the click on the clipboard; the check shows and "Copied" is
/// said politely for two seconds.
pub fn message_action_copy(label: impl Into<String>, value: impl Fn() -> String + 'static) -> ComponentElement {
    let label: String = label.into();
    let value: Rc<dyn Fn() -> String> = Rc::new(value);
    once::component(move || {
        let c = use_chatcn();
        let copier = use_copy();
        let name = label.clone();
        let read = value.clone();
        let button = icon_button(
            c,
            "message-action-copy",
            28.0,
            move || {
                if copier.copied() {
                    "Copied".to_owned()
                } else {
                    name.clone()
                }
            },
            div().child(dynamic_view(
                move || copier.copied(),
                |copied| {
                    icon(if *copied { Icon::Check } else { Icon::Copy })
                        .when(*copied, |i| i.animation(motion::swap_in(0.9)))
                },
            )),
        )
        .on_click(move |_| copier.copy(read()))
        .child(announcer("message-action-copied", move || {
            if copier.copied() {
                "Copied".to_owned()
            } else {
                String::new()
            }
        }));
        shadcn::tooltip(button, gui::text(label.clone()))
    })
}

/// An item of the overflow menu.
#[derive(Clone)]
#[non_exhaustive]
pub struct MessageMenuItem {
    /// Its words.
    pub label: String,
    /// An icon before them.
    pub icon: Option<Icon>,
    /// What picking it does.
    pub on_select: Option<Callback<()>>,
    /// It cannot be picked.
    pub disabled: bool,
}

impl MessageMenuItem {
    setters!(icon: Option<Icon>, disabled: bool);

    /// An item saying `label` that runs `f`.
    #[must_use]
    pub fn new(label: impl Into<String>, f: impl Fn() + 'static) -> Self {
        Self {
            label: label.into(),
            icon: None,
            on_select: Some(Callback::new(move |()| f())),
            disabled: false,
        }
    }
}

/// More: an icon button opening chatcn's menu of `items` (arrows move, Escape closes).
pub fn message_action_menu(items: Vec<MessageMenuItem>) -> Div {
    let c = use_chatcn();
    let trigger = icon_button(
        c,
        "message-action-menu",
        28.0,
        || "More actions".to_owned(),
        glyph(Icon::Ellipsis),
    );
    let content = items.into_iter().fold(menu_content(), |m, item| {
        let MessageMenuItem {
            label,
            icon: glyph_icon,
            on_select,
            disabled,
        } = item;
        let row =
            menu_item(&label, MenuItem::default().disabled(disabled)).on_select(move |_| call(on_select.as_ref(), ()));
        let row = match glyph_icon {
            Some(g) => row.child(icon(g)),
            None => row,
        };
        m.child(row.child(label))
    });
    div().child(menu().child(menu_trigger(trigger)).child(content))
}
