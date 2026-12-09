//! Message delete interaction.

use super::run_check::{button, note, pointer_motion, row};
use super::swipe_reply::MicrointeractionContent;
use crate::generative_ui::parts::Timer;
use gui::component::once;
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Role, Signal, div};
use std::time::Duration;

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct MessageDeleteProps {
    /// deleted setting.
    pub deleted: bool,
    /// on undo setting.
    pub on_undo: Option<gui::Callback<()>>,
    /// on gone setting.
    pub on_gone: Option<gui::Callback<()>>,
    /// undo ms setting.
    pub undo_ms: u64,
    /// content setting.
    pub content: Option<MicrointeractionContent>,
}
impl Default for MessageDeleteProps {
    fn default() -> Self {
        Self {
            deleted: Default::default(),
            on_undo: None,
            on_gone: None,
            undo_ms: 4_000,
            content: Default::default(),
        }
    }
}
impl MessageDeleteProps {
    setters!(deleted: bool, undo_ms: u64, content: Option<MicrointeractionContent>);
    /// Install the on undo callback.
    #[must_use]
    pub fn on_undo(mut self, f: impl Fn() + 'static) -> Self {
        self.on_undo = Some(gui::Callback::new(move |()| f()));
        self
    }
    /// Install the on gone callback.
    #[must_use]
    pub fn on_gone(mut self, f: impl Fn() + 'static) -> Self {
        self.on_gone = Some(gui::Callback::new(move |()| f()));
        self
    }
}

/// Build the message delete.
pub fn message_delete<M>(props: impl IntoValue<MessageDeleteProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let timer = Timer::scoped();
        let removed = Signal::new(false);
        let deadline = Signal::new(None::<(Duration, Duration)>);
        let undo = crate::evals::scores_parts::OnePress::new(move || p.with(|p| p.deleted));
        let gone = move || {
            if removed.get_untracked() || !source.now(|p| p.deleted) {
                return;
            }
            removed.set(true);
            deadline.set(None);
            if let Some(f) = source.now(|p| p.on_gone.clone()) {
                let _ = f.call(());
            }
        };
        let owned_timer = timer.clone();
        let arm = move |ms| {
            let span = Duration::from_millis(ms);
            deadline.set(Some((gui::clock::current_time().saturating_add(span), span)));
            owned_timer.start(span, gone);
        };
        let initial = p.with_untracked(|p| p.deleted);
        if initial {
            arm(p.with_untracked(|p| p.undo_ms));
        }
        let _watch = gui::watch(
            move || p.with(|p| p.deleted),
            move |&deleted, _| {
                timer.stop();
                removed.set(false);
                deadline.set(None);
                if deleted {
                    arm(p.with_untracked(|p| p.undo_ms));
                }
            },
        );
        let tick = crate::agents::parts::use_now(Duration::from_millis(30), move || deadline.get().is_some());
        let hidden = move || p.with(|p| p.deleted);
        let fraction = move || {
            deadline.get().map_or(0.0, |(end, span)| {
                if span.is_zero() {
                    0.0
                } else {
                    (end.saturating_sub(tick.get()).as_secs_f32() / span.as_secs_f32()).clamp(0.0, 1.0)
                }
            })
        };
        div()
            .named("message-delete")
            .overflow(Overflow::Hidden)
            .child(
                div()
                    .height(move || if hidden() { px(0.0) } else { Length::Auto })
                    .opacity(move || if hidden() { 0.0 } else { 1.0 })
                    .transition(move || {
                        if pointer_motion() {
                            Properties::HEIGHT | Properties::OPACITY
                        } else {
                            Properties::NONE
                        }
                    })
                    .duration_ms(420.0)
                    .ease(crate::motion::EASE_OUT)
                    .overflow(Overflow::Hidden)
                    .aria_hidden(hidden)
                    .inert(hidden)
                    .child(dynamic_view(
                        move || p.with(|p| p.content.clone()),
                        |child| {
                            child
                                .as_ref()
                                .map_or_else(|| div().into_element(), MicrointeractionContent::render)
                        },
                    )),
            )
            .child(show(
                move || hidden() && !removed.get(),
                move || {
                    let notice = row()
                        .named("message-delete-notice")
                        .padding(8.0)
                        .background(move || c.get().status.red.bg)
                        .radius(move || c.get().radius.md)
                        .child(
                            note(|| "Message deleted".into())
                                .role(Role::Status)
                                .aria_live(gui::Live::Polite),
                        )
                        .child(show(
                            move || p.with(|p| p.on_undo.is_some()),
                            move || {
                                div()
                                    .position(Position::Relative)
                                    .child(
                                        button(
                                            "message-delete-undo",
                                            || "Undo".into(),
                                            move || {
                                                if deadline
                                                    .get_untracked()
                                                    .is_some_and(|(end, _)| gui::clock::current_time() < end)
                                                    && source.now(|p| p.deleted)
                                                    && let Some(f) = source.now(|p| p.on_undo.clone())
                                                    && undo.take()
                                                {
                                                    let _ = f.call(());
                                                }
                                            },
                                        )
                                        .unavailable(move || undo.held()),
                                    )
                                    .child(
                                        div()
                                            .position(Position::Absolute)
                                            .bottom(0.0)
                                            .left(0.0)
                                            .height(2.0)
                                            .width(move || pct(fraction() * 100.0))
                                            .background(move || c.get().accent)
                                            .aria_hidden(true),
                                    )
                            },
                        ));
                    if gui::untrack(pointer_motion) {
                        notice.animation(crate::motion::enter(0.26))
                    } else {
                        notice
                    }
                },
            ))
            .into_element()
    })
    .into_element()
}
