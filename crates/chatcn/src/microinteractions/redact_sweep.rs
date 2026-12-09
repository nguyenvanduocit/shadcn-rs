//! Redact sweep interaction.

use super::run_check::pointer_motion;
use gui::component::once;
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{DragPhase, FocusHandle, Key, NamedKey, Role, Signal, div, text_bound};
use std::time::Duration;

#[derive(Clone, Debug, PartialEq, Eq)]
/// Visible prose or a protected span.
pub enum RedactSweepPart {
    /// A run that always stays visible.
    Text(String),
    /// Text that a hold can reveal.
    Secret {
        /// The contents, absent from paint and accessibility while covered.
        secret: String,
        /// A publicly shareable description of the contents.
        label: String,
    },
}
impl RedactSweepPart {
    /// Build a protected span.
    pub fn secret(secret: impl Into<String>, label: impl Into<String>) -> Self {
        Self::Secret {
            secret: secret.into(),
            label: label.into(),
        }
    }
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct RedactSweepProps {
    /// parts setting.
    pub parts: Vec<RedactSweepPart>,
    /// redacted setting.
    pub redacted: bool,
    /// peek setting.
    pub peek: bool,
}
impl Default for RedactSweepProps {
    fn default() -> Self {
        Self {
            parts: Default::default(),
            redacted: Default::default(),
            peek: true,
        }
    }
}
impl RedactSweepProps {
    setters!(parts: Vec<RedactSweepPart>, redacted: bool, peek: bool);
}

/// Build the redact sweep.
pub fn redact_sweep<M>(props: impl IntoValue<RedactSweepProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let parts = Computed::new(move || {
            let mut sensitive = 0usize;
            p.with(|x| {
                x.parts
                    .iter()
                    .enumerate()
                    .map(|(index, part)| match part {
                        RedactSweepPart::Text(text) => (index, text.clone(), None, 0usize),
                        RedactSweepPart::Secret { secret, label } => {
                            let ordinal = sensitive;
                            sensitive = sensitive.saturating_add(1);
                            (index, secret.clone(), Some(label.clone()), ordinal)
                        }
                    })
                    .collect::<Vec<_>>()
            })
        });
        let (begin, tick) = super::run_check::timed_phase(
            move || {
                (
                    p.with(|x| x.redacted),
                    parts.with(|rows| rows.iter().filter(|r| r.2.is_some()).count()),
                )
            },
            |old, new| {
                (!old.0 && new.0 && new.1 != 0).then(|| {
                    Duration::from_millis(
                        360_u64.saturating_add(
                            u64::try_from(new.1.saturating_sub(1))
                                .unwrap_or(u64::MAX)
                                .saturating_mul(140),
                        ),
                    )
                })
            },
        );
        div()
            .named("redact-sweep")
            .display(Display::Flex)
            .flex_wrap(true)
            .align_items(Align::Center)
            .gap(4.0)
            .child(each(
                move || parts.get(),
                |part| part.0,
                move |item| {
                    let mask = move || p.with(|x| x.redacted) && item.with_item(|x| x.2.is_some());
                    let can_peek = move || mask() && p.with(|x| x.peek);
                    let held = Signal::new(None::<Option<NamedKey>>);
                    let focus = FocusHandle::new();
                    let _value = gui::watch(move || (item.item(), can_peek()), move |_, _| held.set(None));
                    let _blur = gui::watch(
                        move || focus.is_focused(),
                        move |on, _| {
                            if !on && held.with_untracked(|x| x.is_some_and(|key| key.is_some())) {
                                held.set(None);
                            }
                        },
                    );
                    let peeking = move || can_peek() && held.get().is_some();
                    let label = move || item.with_item(|x| x.2.clone().unwrap_or_default());
                    let words = move || item.with_item(|x| x.1.clone());
                    div()
                        .child(show(move || !mask(), move || text_bound(words)))
                        .child(show(mask, move || {
                            div()
                                .named("redact-sweep-span")
                                .track_focus(focus)
                                .role(move || if can_peek() { Role::Button } else { Role::Note })
                                .focusable()
                                .tab_stop(can_peek)
                                .aria_label(move || {
                                    if can_peek() {
                                        format!("Hidden {}. Hold to peek", label())
                                    } else {
                                        format!("Hidden {}", label())
                                    }
                                })
                                .on_drag(move |e| match e.phase {
                                    DragPhase::Start if can_peek() && held.get_untracked().is_none() => {
                                        held.set(Some(None))
                                    }
                                    DragPhase::Move
                                        if e.x < e.bounds.x
                                            || e.x > e.bounds.right()
                                            || e.y < e.bounds.y
                                            || e.y > e.bounds.bottom() =>
                                    {
                                        if held.get_untracked() == Some(None) {
                                            held.set(None);
                                        }
                                    }
                                    DragPhase::End | DragPhase::Cancel => {
                                        if held.get_untracked() == Some(None) {
                                            held.set(None);
                                        }
                                    }
                                    _ => {}
                                })
                                .on_key_down(move |e| match e.key {
                                    Key::Named(k @ (NamedKey::Space | NamedKey::Enter)) if can_peek() => {
                                        if !e.repeat && held.get_untracked().is_none() {
                                            held.set(Some(Some(k)));
                                        }
                                        true
                                    }
                                    Key::Named(NamedKey::Escape) if held.get_untracked().is_some() => {
                                        held.set(None);
                                        true
                                    }
                                    _ => false,
                                })
                                .on_key_up(move |e| {
                                    if let Key::Named(k) = e.key
                                        && held.get_untracked() == Some(Some(k))
                                    {
                                        held.set(None);
                                        return true;
                                    }
                                    false
                                })
                                .position(Position::Relative)
                                .overflow(Overflow::Hidden)
                                .padding_x(6.0)
                                .padding_y(2.0)
                                .radius(move || c.get().radius.sm)
                                .background(move || if peeking() { c.get().inset } else { c.get().fill_active })
                                .child(show(
                                    move || !peeking(),
                                    move || {
                                        div()
                                            .child(
                                                div()
                                                    .aria_hidden(true)
                                                    .inert(true)
                                                    .position(Position::Absolute)
                                                    .top(0.0)
                                                    .bottom(0.0)
                                                    .left(0.0)
                                                    .width(move || {
                                                        let amt = begin
                                                            .get()
                                                            .filter(|_| !crate::motion::reduced())
                                                            .map_or(1.0, |at| {
                                                                let wait = item.with_item(|x| {
                                                                    crate::generative_ui::parts::fcount(x.3)
                                                                }) * 0.14;
                                                                ((tick.get().saturating_sub(at).as_secs_f32() - wait)
                                                                    / 0.36)
                                                                    .clamp(0.0, 1.0)
                                                            });
                                                        pct(100.0 * amt)
                                                    })
                                                    .background(move || c.get().inset),
                                            )
                                            .child(
                                                text_bound(label)
                                                    .text_size(12.0)
                                                    .position(Position::Relative)
                                                    .aria_hidden(true)
                                                    .animation(move || {
                                                        pointer_motion().then(|| crate::motion::fade_in(0.15))
                                                    }),
                                            )
                                    },
                                ))
                                .child(show(peeking, move || text_bound(words)))
                        }))
                },
            ))
            .into_element()
    })
    .into_element()
}
