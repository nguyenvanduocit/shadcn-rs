//! Erase wipe interaction.

use super::run_check::{button, pointer_motion};
use gui::component::once;
use gui::component::show;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Signal, div, text_bound};
use std::time::Duration;

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, PartialEq)]
pub struct EraseWipeProps {
    /// field setting.
    pub field: Option<gui::TextField>,
    /// revision setting.
    pub revision: u64,
    /// duration setting.
    pub duration: Option<u64>,
    /// on cleared setting.
    pub on_cleared: Option<gui::Callback<()>>,
    /// label setting.
    pub label: String,
}
impl Default for EraseWipeProps {
    fn default() -> Self {
        Self {
            field: Default::default(),
            revision: Default::default(),
            duration: Default::default(),
            on_cleared: None,
            label: "Clear draft".into(),
        }
    }
}
impl EraseWipeProps {
    setters!(field: Option<gui::TextField>, revision: u64, duration: Option<u64>, label: String);
    /// Install the on cleared callback.
    #[must_use]
    pub fn on_cleared(mut self, f: impl Fn() + 'static) -> Self {
        self.on_cleared = Some(gui::Callback::new(move |()| f()));
        self
    }
}

/// Build the erase wipe.
pub fn erase_wipe<M>(props: impl IntoValue<EraseWipeProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let timer = crate::generative_ui::parts::Timer::scoped();
        let active = Signal::new(None::<(String, Duration, Duration)>);
        let revision = Signal::new(0_u64);
        let tick = crate::agents::parts::use_now(Duration::from_millis(16), move || {
            active.get().is_some() && !crate::motion::reduced()
        });
        let clear = move || {
            let (field, duration) = source.now(|p| (p.field, p.duration));
            let Some(field) = field.filter(gui::TextField::is_alive) else {
                return;
            };
            let old = field.text();
            if old.is_empty() || field.edit.with_untracked(|e| e.preedit().is_some()) {
                return;
            }
            let id = revision.get_untracked().wrapping_add(1);
            revision.set(id);
            let edit = field.revision();
            let finish = move || {
                if revision.get_untracked() != id {
                    return;
                }
                active.set(None);
                if !field.is_alive()
                    || field.revision() != edit
                    || field.edit.with_untracked(|e| e.preedit().is_some())
                    || !source.now(|p| p.field == Some(field))
                {
                    return;
                }
                field.set_text("");
                field.focus.focus();
                if let Some(cb) = source.now(|p| p.on_cleared.clone()) {
                    let _ = cb.call(());
                }
            };
            let ms =
                duration.unwrap_or_else(|| 280 + u64::try_from(old.chars().count().min(120)).unwrap_or_default() * 2);
            if ms > 0 && pointer_motion() {
                let span = Duration::from_millis(ms);
                active.set(Some((old, gui::clock::current_time(), span)));
                timer.start(span, finish);
            } else {
                timer.stop();
                finish();
            }
        };
        let _requested = gui::watch(move || p.with(|p| p.revision), {
            let clear = clear.clone();
            move |_, _| clear()
        });
        let c = crate::use_chatcn();
        div()
            .named("erase-wipe")
            .position(Position::Relative)
            .child(
                button("erase-wipe-clear", move || p.with(|p| p.label.clone()), clear).unavailable(move || {
                    active.get().is_some()
                        || p.with(|p| p.field.is_none_or(|f| !f.is_alive() || f.with_value(str::is_empty)))
                }),
            )
            .child(show(
                move || active.get().is_some() && !crate::motion::reduced(),
                move || {
                    let remaining = move || {
                        active.with(|state| {
                            state.as_ref().map_or(0.0, |(_, start, span)| {
                                1.0 - crate::motion::EASE_OUT
                                    .at((tick.get().saturating_sub(*start).as_secs_f32() / span.as_secs_f32())
                                        .clamp(0.0, 1.0))
                            })
                        })
                    };
                    div()
                        .position(Position::Absolute)
                        .bottom(34.0)
                        .left(0.0)
                        .width(220.0)
                        .height(25.0)
                        .background(move || c.get().card)
                        .aria_hidden(true)
                        .inert(true)
                        .child(
                            div()
                                .width(move || pct(remaining() * 100.0))
                                .overflow(Overflow::Hidden)
                                .child(
                                    text_bound(move || {
                                        active.with(|s| s.as_ref().map_or_else(String::new, |(s, _, _)| s.clone()))
                                    })
                                    .nowrap(true),
                                ),
                        )
                        .child(
                            div()
                                .position(Position::Absolute)
                                .left(move || pct(remaining() * 100.0))
                                .top(4.0)
                                .width(12.0)
                                .height(15.0)
                                .radius(3.0)
                                .background(move || c.get().accent),
                        )
                },
            ))
            .into_element()
    })
    .into_element()
}
