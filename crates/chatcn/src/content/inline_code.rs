//! Inline code: mono at 0.9 of the text size on a quiet fill. A copyable one (a command, an id) is a real
//! button that copies on click or Enter, says so in a tooltip, and is heard as Copied.
//!
//! Inside running prose ([`crate::content::markdown`]) inline code is a span of its paragraph
//! ([`inline_code_span`]), so it wraps with the words around it.

use gui::component::{dynamic_view, once};
use gui::prelude::*;
use gui::value::Value;
use gui::{Callback, Element, Span, div, span, text_bound};

use crate::hooks::copy::use_copy;
use crate::theme::{ChatcnHandle, use_chatcn};

/// What inline code shows and copies.
#[derive(Clone)]
#[non_exhaustive]
pub struct InlineCodeProps {
    /// The code.
    pub code: Value<String>,
    /// A button that copies it.
    pub copyable: Value<bool>,
    /// What a copy puts on the clipboard; the code when `None`.
    pub copy_value: Value<Option<String>>,
    /// Hears every copy, with what was copied.
    pub on_copy: Option<Callback<String>>,
}

impl Default for InlineCodeProps {
    fn default() -> Self {
        Self {
            code: Value::Fixed(String::new()),
            copyable: Value::Fixed(false),
            copy_value: Value::Fixed(None),
            on_copy: None,
        }
    }
}

impl InlineCodeProps {
    value_setters!(
        /// Set [`code`](Self::code): a value or a closure.
        code: String,
        /// Set [`copyable`](Self::copyable): a value or a closure.
        copyable: bool,
        /// Set [`copy_value`](Self::copy_value): a value or a closure.
        copy_value: Option<String>,
    );

    /// Set [`on_copy`](Self::on_copy).
    #[must_use]
    pub fn on_copy(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_copy = Some(Callback::new(f));
        self
    }
}

/// Inline code: `inline_code(InlineCodeProps::default().code("getSession()".to_owned()))`.
#[must_use]
pub fn inline_code(props: InlineCodeProps) -> Element {
    once::component(move || {
        let c = use_chatcn();
        let copyable = props.copyable.clone();
        dynamic_view(
            move || crate::read(&copyable),
            move |copyable| {
                if *copyable {
                    copy_button(c, props.clone())
                } else {
                    let code = props.code.clone();
                    chip(c, "inline-code").child(text_bound(move || crate::read(&code)))
                }
            },
        )
    })
    .into_element()
}

/// The quiet fill and mono face every inline code shares.
fn chip(c: ChatcnHandle, name: &'static str) -> gui::Div {
    div()
        .named(name)
        .inline(true)
        .padding_x(5.0)
        .padding_y(1.0)
        .radius(move || c.get().radius.sm)
        .background(move || c.get().fill)
        .text_color(move || c.get().fg)
        .font_family(move || c.mono())
        .text_size(13.5)
}

fn copy_button(c: ChatcnHandle, props: InlineCodeProps) -> gui::Div {
    let copier = use_copy();
    let InlineCodeProps {
        code,
        copy_value,
        on_copy,
        ..
    } = props;
    let shown = code.clone();
    let value = move || crate::read(&copy_value).unwrap_or_else(|| crate::read(&code));
    let label_value = value.clone();
    let i = Interaction::new();
    let button = chip(c, "inline-code-copy")
        .interaction(i)
        .role(gui::Role::Button)
        .focusable()
        .cursor(Cursor::Pointer)
        .aria_label(move || {
            Some(if copier.copied() {
                "Copied".to_owned()
            } else {
                format!("Copy {}", label_value())
            })
        })
        .background(move || Some(if i.hovered() { c.get().fill_hover } else { c.get().fill }))
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .on_click(move |_| {
            let v = value();
            copier.copy(v.clone());
            if let Some(f) = &on_copy {
                let _ = f.call(v);
            }
        })
        .child(text_bound(move || crate::read(&shown)));
    let tip = dynamic_view(
        move || copier.copied(),
        |copied| gui::text(if *copied { "Copied" } else { "Copy" }),
    );
    div().inline(true).child(shadcn::tooltip(button, tip))
}

/// Inline code as a span of a paragraph: mono on the quiet fill, wrapping with its words.
#[must_use]
pub fn inline_code_span(c: ChatcnHandle, code: impl Into<String>) -> Span {
    let t = c.get();
    span(code.into())
        .font_family(c.mono())
        .text_size(13.5)
        .background(t.fill)
        .radius(t.radius.sm)
        .padding_x(4.0)
}
