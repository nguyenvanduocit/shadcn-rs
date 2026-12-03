//! Scroll to bottom: the jump-to-latest pill floating at the bottom centre of a `conversation`. It appears once the
//! reader is a viewport away or when something new lands below (`Far`), or as soon as they leave the bottom
//! (`Away`); it counts what they missed and, pressed, sticks to the bottom again.
//!
//! Its name carries the count ("3 new messages, scroll to latest"). Hidden, it is `aria-hidden` and out of the tab
//! order; its hit area grows to 44 px. It fades in with 4 px of travel over 150 ms and leaves in 110 ms, at once
//! under reduced motion. Outside a conversation it renders nothing.

use gui::component::{once, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Calc, ComponentElement, Icon, Role, div, icon, text_bound};

use crate::conversation::conversation::use_conversation;
use crate::motion;
use crate::theme::use_chatcn;

/// When the pill shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum ScrollToBottomWhen {
    /// Past one viewport above the bottom, or when new turns land below.
    #[default]
    Far,
    /// As soon as the reader leaves the bottom.
    Away,
}

/// What the pill does.
#[derive(Clone)]
#[non_exhaustive]
pub struct ScrollToBottomProps {
    /// When it shows.
    pub when: ScrollToBottomWhen,
    /// Show the count of new turns.
    pub show_unread: bool,
    /// Force it on or off (a value or a closure).
    pub visible: Option<Value<bool>>,
    /// Its distance from the bottom, in px (move it above a docked composer).
    pub bottom: f32,
}

impl Default for ScrollToBottomProps {
    fn default() -> Self {
        Self {
            when: ScrollToBottomWhen::Far,
            show_unread: true,
            visible: None,
            bottom: 16.0,
        }
    }
}

impl ScrollToBottomProps {
    setters!(when: ScrollToBottomWhen, show_unread: bool, bottom: f32);

    /// Set [`visible`](Self::visible): a value or a closure.
    #[must_use]
    pub fn visible<M>(mut self, visible: impl IntoValue<bool, M>) -> Self {
        self.visible = Some(visible.into_value());
        self
    }
}

/// The pill's name for `unread` new turns.
#[must_use]
pub fn scroll_to_bottom_label(unread: usize) -> String {
    match unread {
        0 => "Scroll to latest".to_owned(),
        1 => "1 new message, scroll to latest".to_owned(),
        n => format!("{n} new messages, scroll to latest"),
    }
}

/// The pill, inside a conversation (`conversation(..).overlay(|| scroll_to_bottom(Default::default()))`).
#[must_use]
pub fn scroll_to_bottom(props: ScrollToBottomProps) -> ComponentElement {
    once::component(move || {
        let c = use_chatcn();
        let Some(thread) = use_conversation() else {
            return div();
        };
        let ScrollToBottomProps {
            when,
            show_unread,
            visible,
            bottom,
        } = props;
        let (t1, t2, t3) = (thread.clone(), thread.clone(), thread);
        let shown = move || match &visible {
            Some(v) => crate::read(v),
            None => match when {
                ScrollToBottomWhen::Away => !t1.is_at_bottom(),
                ScrollToBottomWhen::Far => t1.is_far() || (t1.unread() > 0 && !t1.is_at_bottom()),
            },
        };
        let (s1, s2, s3, s4, s5) = (
            shown.clone(),
            shown.clone(),
            shown.clone(),
            shown.clone(),
            shown.clone(),
        );
        let i = Interaction::new();
        let count = move || if show_unread { t2.unread() } else { 0 };
        let (label_count, pad_count) = (count.clone(), count.clone());
        let pill = div()
            .named("scroll-to-bottom")
            .interaction(i)
            .role(Role::Button)
            .focusable()
            .tab_stop(s1)
            .aria_hidden(move || !s2())
            .unavailable(move || !s3())
            .aria_label(move || Some(scroll_to_bottom_label(label_count())))
            .display(Display::Flex)
            .align_items(Align::Center)
            .gap(6.0)
            .height(32.0)
            .min_width(32.0)
            .hit_slop(6.0)
            .padding_x(move || if pad_count() > 0 { 12.0 } else { 0.0 })
            .justify_content(Justify::Center)
            .radius(16.0)
            .border(1.0)
            .border_color(move || c.get().border)
            .background(move || if i.hovered() { c.get().fill_hover } else { c.get().card })
            .text_color(move || c.get().fg)
            .text_size(12.0)
            .font_weight(500)
            .icon_size(14.0)
            .cursor(Cursor::Pointer)
            .shadow(move || c.shadcn().shadow(shadcn::theme::ShadowStep::Md))
            .ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
            .opacity(move || if s4() { 1.0 } else { 0.0 })
            .translate_y(move || Calc::px(if s5() || motion::reduced() { 0.0 } else { 4.0 }))
            .transition(Properties::OPACITY | Properties::TRANSFORM)
            .duration_ms(move || {
                if motion::reduced() {
                    0.0
                } else if shown() {
                    motion::FAST * 1000.0
                } else {
                    110.0
                }
            })
            .ease(motion::EASE_OUT)
            .on_click(move |_| t3.scroll_to_bottom())
            .child(icon(Icon::ArrowDown))
            .child(show(
                {
                    let count = count.clone();
                    move || count() > 0
                },
                move || {
                    let count = count.clone();
                    text_bound(move || {
                        let n = count();
                        if n == 1 {
                            "1 new message".to_owned()
                        } else {
                            format!("{n} new messages")
                        }
                    })
                    .named("scroll-to-bottom-count")
                    .tabular_nums(true)
                },
            ));
        div()
            .position(Position::Absolute)
            .left(0.0)
            .right(0.0)
            .bottom(bottom)
            .display(Display::Flex)
            .justify_content(Justify::Center)
            .pass_through()
            .child(pill)
    })
}
