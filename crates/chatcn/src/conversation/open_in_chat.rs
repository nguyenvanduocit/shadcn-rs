//! Open in chat: hand a prompt (the current question, a page, an answer) to another assistant. A trigger opens
//! chatcn's menu: the prompt itself at the top, so nobody wonders what leaves the page, then the assistants that
//! take a prompt in their address (ChatGPT, Claude, Perplexity, T3 Chat and v0 by default), then Copy prompt for
//! anything else.
//!
//! Assistants are listed by name (no third-party marks ship; pass your own `icon`). Each says it opens in a new
//! tab; Copy prompt says "Copied" politely. gui opens no addresses: `on_open` gets the provider and the address to
//! open. Enter or Space opens the menu, arrows and Enter choose.

use std::rc::Rc;

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, ComponentElement, Icon, div, icon, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, MenuItem, button};

use crate::conversation::parts::{announcer, call};
use crate::hooks::copy::use_copy;
use crate::primitives::menu::{menu, menu_content, menu_item, menu_separator, menu_trigger};
use crate::theme::use_chatcn;

/// An assistant that takes a prompt in its address.
#[derive(Clone)]
#[non_exhaustive]
pub struct ChatProvider {
    /// Its id (`chatgpt`).
    pub id: String,
    /// Its name, as listed.
    pub name: String,
    /// The address that opens it with `query` in place.
    pub href: Rc<dyn Fn(&str) -> String>,
    /// Its mark, when the app has one.
    pub icon: Option<Icon>,
}

impl ChatProvider {
    setters!(icon: Option<Icon>);

    /// A provider whose address is `prefix` followed by the encoded prompt.
    #[must_use]
    pub fn new(id: impl Into<String>, name: impl Into<String>, prefix: &'static str) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            href: Rc::new(move |q| format!("{prefix}{}", encode_query(q))),
            icon: None,
        }
    }
}

impl std::fmt::Debug for ChatProvider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChatProvider")
            .field("id", &self.id)
            .field("name", &self.name)
            .finish()
    }
}

/// `q` percent-encoded for a query string (unreserved characters kept, everything else as UTF-8 bytes).
#[must_use]
pub fn encode_query(q: &str) -> String {
    let mut out = String::with_capacity(q.len());
    for b in q.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The assistants listed by default.
#[must_use]
pub fn chat_providers() -> Vec<ChatProvider> {
    vec![
        ChatProvider::new("chatgpt", "ChatGPT", "https://chatgpt.com/?q="),
        ChatProvider::new("claude", "Claude", "https://claude.ai/new?q="),
        ChatProvider::new("perplexity", "Perplexity", "https://www.perplexity.ai/search?q="),
        ChatProvider::new("t3", "T3 Chat", "https://t3.chat/new?q="),
        ChatProvider::new("v0", "v0", "https://v0.dev/chat?q="),
    ]
}

/// Every string, for translation.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct OpenInChatLabels {
    /// The trigger.
    pub trigger: String,
    /// Copy prompt.
    pub copy: String,
    /// Said after a copy.
    pub copied: String,
    /// After an assistant's name, to the reader.
    pub new_tab: String,
    /// Above the prompt.
    pub prompt: String,
}

impl Default for OpenInChatLabels {
    fn default() -> Self {
        Self {
            trigger: "Open in chat".to_owned(),
            copy: "Copy prompt".to_owned(),
            copied: "Copied".to_owned(),
            new_tab: "opens in a new tab".to_owned(),
            prompt: "Prompt".to_owned(),
        }
    }
}

impl OpenInChatLabels {
    setters!(trigger: String, copy: String, copied: String, new_tab: String, prompt: String);
}

/// What open in chat hands over and how it looks.
#[derive(Clone)]
#[non_exhaustive]
pub struct OpenInChatProps {
    /// The prompt handed over (a value or a closure, read when chosen).
    pub query: Value<String>,
    /// The assistants listed.
    pub providers: Vec<ChatProvider>,
    /// The trigger's look.
    pub variant: ButtonVariant,
    /// The trigger's size.
    pub size: ButtonSize,
    /// The menu's side alignment.
    pub align: gui::SideAlign,
    /// The trigger is off (a value or a closure).
    pub disabled: Value<bool>,
    /// Every string.
    pub labels: OpenInChatLabels,
    /// Called with the provider's id and the address to open.
    pub on_open: Option<Callback<(String, String)>>,
    /// Called with the prompt after Copy prompt.
    pub on_copy: Option<Callback<String>>,
}

impl Default for OpenInChatProps {
    fn default() -> Self {
        Self {
            query: Value::Fixed(String::new()),
            providers: chat_providers(),
            variant: ButtonVariant::Outline,
            size: ButtonSize::Sm,
            align: gui::SideAlign::End,
            disabled: Value::Fixed(false),
            labels: OpenInChatLabels::default(),
            on_open: None,
            on_copy: None,
        }
    }
}

impl OpenInChatProps {
    setters!(
        providers: Vec<ChatProvider>,
        variant: ButtonVariant,
        size: ButtonSize,
        align: gui::SideAlign,
        labels: OpenInChatLabels,
    );

    /// Hand over `query` (a value or a closure).
    #[must_use]
    pub fn new<M>(query: impl IntoValue<String, M>) -> Self {
        Self {
            query: query.into_value(),
            ..Self::default()
        }
    }

    /// Set [`disabled`](Self::disabled): a value or a closure.
    #[must_use]
    pub fn disabled<M>(mut self, disabled: impl IntoValue<bool, M>) -> Self {
        self.disabled = disabled.into_value();
        self
    }

    /// Set [`on_open`](Self::on_open): `f(provider_id, address)`.
    #[must_use]
    pub fn on_open(mut self, f: impl Fn(String, String) + 'static) -> Self {
        self.on_open = Some(Callback::new(move |(id, url)| f(id, url)));
        self
    }

    /// Set [`on_copy`](Self::on_copy).
    #[must_use]
    pub fn on_copy(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_copy = Some(Callback::new(f));
        self
    }
}

/// Open in chat: an instance that keeps the copy confirmation.
#[must_use]
pub fn open_in_chat(props: OpenInChatProps) -> ComponentElement {
    once::component(move || {
        let c = use_chatcn();
        let copier = use_copy();
        let OpenInChatProps {
            query,
            providers,
            variant,
            size,
            align,
            disabled,
            labels,
            on_open,
            on_copy,
        } = props;
        let shown_query = query.clone();
        let copy_query = query.clone();
        let trigger = button(variant, size)
            .named("open-in-chat")
            .child(labels.trigger.clone())
            .icon_end(icon(Icon::ChevronDown))
            .disabled(move || crate::read(&disabled));
        let content = menu_content()
            .align(align)
            .width(300.0)
            .child(
                div()
                    .named("open-in-chat-prompt")
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(4.0)
                    .padding_x(8.0)
                    .padding_y(6.0)
                    .child(
                        text(labels.prompt.clone())
                            .text_size(12.0)
                            .font_weight(500)
                            .text_color(move || c.get().fg_subtle),
                    )
                    .child(
                        text_bound(move || crate::read(&shown_query))
                            .named("open-in-chat-query")
                            .text_size(13.0)
                            .line_height(LineHeight::Px(18.0))
                            .max_height(72.0)
                            .overflow(Overflow::Hidden)
                            .text_color(move || c.get().fg_muted),
                    ),
            )
            .child(menu_separator());
        let new_tab = labels.new_tab.clone();
        let content = providers.into_iter().fold(content, |m, p| {
            let (query, on_open) = (query.clone(), on_open.clone());
            let ChatProvider {
                id,
                name,
                href,
                icon: mark,
            } = p;
            let row = menu_item(&name, MenuItem::default()).on_select(move |_| {
                let q = gui::untrack(|| crate::read(&query));
                call(on_open.as_ref(), (id.clone(), href(&q)));
            });
            let row = match mark {
                Some(g) => row.child(icon(g)),
                None => row,
            };
            m.child(
                row.child(name)
                    .child(
                        // The reader hears that it leaves the page; the eye sees the arrow.
                        text(format!(", {new_tab}"))
                            .position(Position::Absolute)
                            .size(1.0)
                            .overflow(Overflow::Hidden)
                            .opacity(0.0),
                    )
                    .child(div().flex_grow(1.0))
                    .child(
                        icon(Icon::ArrowUpRight)
                            .aria_hidden(true)
                            .text_color(move || c.get().fg_subtle),
                    ),
            )
        });
        let copied = labels.copied.clone();
        let content = content.child(menu_separator()).child(
            menu_item(&labels.copy, MenuItem::default())
                .on_select(move |_| {
                    let q = gui::untrack(|| crate::read(&copy_query));
                    copier.copy(q.clone());
                    call(on_copy.as_ref(), q);
                })
                .child(icon(Icon::Copy))
                .child(labels.copy.clone()),
        );
        div()
            .named("open-in-chat-root")
            .child(menu().child(menu_trigger(trigger)).child(content))
            .child(announcer("open-in-chat-copied", move || {
                if copier.copied() { copied.clone() } else { String::new() }
            }))
    })
}
