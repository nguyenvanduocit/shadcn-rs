//! System notice: an event inside the thread drawn as a divider (a model switch, compacted context, a memory
//! update, an agent joining). A hairline each side, the words centred, an optional 14 px icon, time and one
//! text-sized action.
//!
//! The words are ordinary content read in place with the transcript; the hairlines are decoration. The action is a
//! real button whose hit area grows to 44 px.

use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Callback, Div, Icon, Role, div, icon, text_bound};

use crate::motion;
use crate::theme::{ChatcnHandle, use_chatcn};

/// What a system notice says.
#[derive(Clone)]
#[non_exhaustive]
pub struct SystemNoticeProps {
    /// What happened, in a few words (a value or a closure).
    pub text: Value<String>,
    /// A 14 px icon before the words.
    pub icon: Option<Icon>,
    /// When it happened, after the words (a value or a closure); none when empty.
    pub time: Value<String>,
    /// The action's words; the action shows while they are not empty and [`Self::on_action`] is set.
    pub action: Value<String>,
    /// Called when the action is pressed.
    pub on_action: Option<Callback<()>>,
}

impl Default for SystemNoticeProps {
    fn default() -> Self {
        Self {
            text: Value::Fixed(String::new()),
            icon: None,
            time: Value::Fixed(String::new()),
            action: Value::Fixed(String::new()),
            on_action: None,
        }
    }
}

impl SystemNoticeProps {
    setters!(icon: Option<Icon>);

    /// A notice saying `text`.
    #[must_use]
    pub fn new<M>(text: impl IntoValue<String, M>) -> Self {
        Self::default().text(text)
    }

    /// Set [`text`](Self::text): a value or a closure.
    #[must_use]
    pub fn text<M>(mut self, text: impl IntoValue<String, M>) -> Self {
        self.text = text.into_value();
        self
    }

    /// Set [`time`](Self::time): a value or a closure.
    #[must_use]
    pub fn time<M>(mut self, time: impl IntoValue<String, M>) -> Self {
        self.time = time.into_value();
        self
    }

    /// Set the action: its words and what pressing it does.
    #[must_use]
    pub fn action<M>(mut self, label: impl IntoValue<String, M>, f: impl Fn() + 'static) -> Self {
        self.action = label.into_value();
        self.on_action = Some(Callback::new(move |()| f()));
        self
    }
}

/// A hairline that takes the rest of its side.
fn hairline(c: ChatcnHandle) -> Div {
    div()
        .aria_hidden(true)
        .height(1.0)
        .min_width(24.0)
        .flex_grow(1.0)
        .flex_basis(0.0)
        .background(move || c.get().border)
}

/// A text-sized link button: underlined, muted, its hit area 44 px.
pub(crate) fn notice_action(c: ChatcnHandle, name: &'static str, label: impl Fn() -> String + 'static) -> Div {
    let i = Interaction::new();
    div()
        .named(name)
        .interaction(i)
        .role(Role::Button)
        .focusable()
        .cursor(Cursor::Pointer)
        .hit_slop(12.0)
        .radius(move || c.get().radius.xs)
        .font_weight(500)
        .underline(true)
        .underline_offset(2.0)
        .text_color(move || if i.hovered() { c.get().fg } else { c.get().fg_muted })
        .transition(Properties::COLORS)
        .duration_ms(motion::FAST * 1000.0)
        .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
        .child(text_bound(label))
}

/// A system notice.
#[must_use]
pub fn system_notice(props: SystemNoticeProps) -> Div {
    let c = use_chatcn();
    let SystemNoticeProps {
        text,
        icon: glyph,
        time,
        action,
        on_action,
    } = props;
    let has_time = time.clone();
    let has_action = action.clone();
    let has_handler = on_action.is_some();
    div()
        .named("system-notice")
        .display(Display::Flex)
        .align_items(Align::Center)
        .gap(12.0)
        .width(pct(100.0))
        .min_width(0.0)
        .text_size(12.0)
        .line_height(LineHeight::Px(16.0))
        .text_color(move || c.get().fg_subtle)
        .child(hairline(c))
        .child(
            div()
                .named("system-notice-body")
                .display(Display::Flex)
                .flex_wrap(true)
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .column_gap(6.0)
                .row_gap(2.0)
                .max_width(pct(85.0))
                .min_width(0.0)
                .text_align(TextAlign::Center)
                .icon_size(14.0)
                .when_some(glyph, |d, g| d.child(icon(g).flex_shrink(0.0)))
                .child(text_bound(move || crate::read(&text)).named("system-notice-text"))
                .child(show(
                    move || !crate::read(&has_time).is_empty(),
                    move || {
                        let time = time.clone();
                        div()
                            .display(Display::Flex)
                            .column_gap(6.0)
                            .child(gui::text("·").aria_hidden(true))
                            .child(
                                text_bound(move || crate::read(&time))
                                    .named("system-notice-time")
                                    .tabular_nums(true),
                            )
                    },
                ))
                .child(show(
                    move || has_handler && !crate::read(&has_action).is_empty(),
                    move || {
                        let (label, on_action) = (action.clone(), on_action.clone());
                        notice_action(c, "system-notice-action", move || crate::read(&label)).on_click(move |_| {
                            if let Some(f) = &on_action {
                                let _ = f.call(());
                            }
                        })
                    },
                )),
        )
        .child(hairline(c))
}
