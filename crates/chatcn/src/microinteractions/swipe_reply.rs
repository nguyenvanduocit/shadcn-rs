//! Swipe reply interaction.

use super::run_check::{icon_mark, pointer_motion, row};
use gui::component::once;
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::style::Calc;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{DragPhase, Icon, Key, NamedKey, Signal, div, text_bound};

/// The reading edge from which the reply mark appears.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SwipeReplySide {
    /// Left edge in a left-to-right layout.
    #[default]
    Start,
    /// Right edge in a left-to-right layout.
    End,
}

/// A retained description supplied to an interaction by its host.
#[derive(Clone)]
pub struct MicrointeractionContent(std::rc::Rc<Element>);
impl MicrointeractionContent {
    /// Keep the description stable while its interaction changes state.
    pub fn new(content: impl IntoElement) -> Self {
        Self(std::rc::Rc::new(content.into_element()))
    }
    /// Build the interactive gallery example.
    pub(super) fn render(&self) -> Element {
        self.0.as_ref().clone()
    }
}
impl PartialEq for MicrointeractionContent {
    fn eq(&self, other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &other.0)
    }
}
impl Eq for MicrointeractionContent {}
impl std::fmt::Debug for MicrointeractionContent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("MicrointeractionContent")
    }
}

/// Provide pixels handling for microinteraction content.
pub(super) fn pixels(value: f32, fallback: f32) -> f32 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        fallback
    }
}

/// Provide fraction handling for microinteraction content.
pub(super) fn fraction(value: f64) -> f32 {
    if value.is_finite() {
        crate::generative_ui::parts::narrow(value.clamp(0.0, 1.0))
    } else {
        0.0
    }
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct SwipeReplyProps {
    /// on reply setting.
    pub on_reply: Option<gui::Callback<()>>,
    /// side setting.
    pub side: SwipeReplySide,
    /// threshold setting.
    pub threshold: f32,
    /// label setting.
    pub label: String,
    /// content setting.
    pub content: Option<MicrointeractionContent>,
}
impl Default for SwipeReplyProps {
    fn default() -> Self {
        Self {
            on_reply: None,
            side: Default::default(),
            threshold: 56.0,
            label: "Message".into(),
            content: Default::default(),
        }
    }
}
impl SwipeReplyProps {
    setters!(side: SwipeReplySide, threshold: f32, label: String, content: Option<MicrointeractionContent>);
    /// Install the on reply callback.
    #[must_use]
    pub fn on_reply(mut self, f: impl Fn() + 'static) -> Self {
        self.on_reply = Some(gui::Callback::new(move |()| f()));
        self
    }
}

/// Build the swipe reply.
pub fn swipe_reply<M>(props: impl IntoValue<SwipeReplyProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let origin = Signal::new(None::<(f32, f32)>);
        let claimed = Signal::new(false);
        let distance = Signal::new(0.0_f32);
        let threshold = move || p.with(|p| pixels(p.threshold, 56.0));
        let side = move || p.with(|p| if p.side == SwipeReplySide::Start { 1.0 } else { -1.0 });
        let armed = move || distance.get() >= threshold();
        let invoke = move || {
            if let Some(f) = source.now(|p| p.on_reply.clone()) {
                let _ = f.call(());
            }
        };
        let available = move || p.with(|p| p.on_reply.is_some());
        div()
            .named("swipe-reply")
            .position(Position::Relative)
            .overflow(Overflow::Hidden)
            .focusable()
            .aria_label(move || p.with(|p| p.label.clone()))
            .aria_description("Pull sideways or press Enter or R to reply")
            .on_key_down(move |e| {
                if !available() || e.repeat {
                    return false;
                }
                let reply = match &e.key {
                    Key::Named(NamedKey::Enter) => true,
                    Key::Character(k) => k.eq_ignore_ascii_case("r"),
                    _ => false,
                };
                if reply {
                    invoke();
                }
                reply
            })
            .on_drag(move |e| match e.phase {
                DragPhase::Start => {
                    origin.set((available() && !e.on_control).then_some((e.x, e.y)));
                    claimed.set(false);
                }
                DragPhase::Move => {
                    let Some((x, y)) = origin.get_untracked() else {
                        return;
                    };
                    let dx = (e.x - x) * side();
                    let dy = (e.y - y).abs();
                    if !claimed.get_untracked() {
                        if dy > primitives::carousel::CLICK_SLOP && dy >= dx {
                            origin.set(None);
                            return;
                        }
                        if dx <= primitives::carousel::CLICK_SLOP {
                            return;
                        }
                        gui::interact::claim_press();
                        claimed.set(true);
                    }
                    distance.set(dx.max(0.0));
                }
                DragPhase::End | DragPhase::Cancel => {
                    let reply = e.phase == DragPhase::End && claimed.get_untracked() && armed();
                    origin.set(None);
                    claimed.set(false);
                    distance.set(0.0);
                    if reply {
                        invoke();
                    }
                }
            })
            .child(show(
                move || distance.get() > 0.0,
                move || {
                    row()
                        .position(Position::Absolute)
                        .top(6.0)
                        .left(move || if side() > 0.0 { px(8.0) } else { Length::Auto })
                        .right(move || if side() < 0.0 { px(8.0) } else { Length::Auto })
                        .aria_hidden(true)
                        .child(
                            crate::data::parts::canvas(move || {
                                let color = if armed() { c.get().accent } else { c.get().border };
                                vec![
                                    crate::agents::parts::arc(
                                        11.0,
                                        11.0,
                                        8.0,
                                        0.0,
                                        (distance.get() / threshold()).min(1.0),
                                    )
                                    .stroke(color, 2.0),
                                ]
                            })
                            .size(22.0),
                        )
                        .child(icon_mark(Icon::CornerDownLeft, 15.0))
                },
            ))
            .child(
                div()
                    .padding(10.0)
                    .background(move || c.get().card)
                    .radius(move || c.get().radius.md)
                    .translate_x(move || {
                        Calc::px(side() * threshold() * 1.6 * (distance.get() / threshold() / 1.6).tanh())
                    })
                    .transition(move || {
                        if !claimed.get() && pointer_motion() {
                            Properties::TRANSFORM
                        } else {
                            Properties::NONE
                        }
                    })
                    .duration_ms(240.0)
                    .ease(crate::motion::EASE_OUT)
                    .child(dynamic_view(
                        move || p.with(|p| p.content.clone()),
                        move |content| {
                            content.as_ref().map_or_else(
                                || text_bound(move || p.with(|p| p.label.clone())).into_element(),
                                MicrointeractionContent::render,
                            )
                        },
                    )),
            )
            .into_element()
    })
    .into_element()
}
