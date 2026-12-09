//! Rewind interaction.

use super::run_check::{button, column, icon_mark, note, pointer_motion, row};
use gui::component::once;
use gui::component::show;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Icon, Role, Signal, text_bound};
use std::time::Duration;

/// One message, optionally marked as a restore point.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RewindMessage {
    /// Stable identity.
    pub id: String,
    /// Speaker label.
    pub role: String,
    /// Message text.
    pub text: String,
    /// Restore label when it is a checkpoint.
    pub checkpoint: Option<String>,
}
impl RewindMessage {
    /// Create a row in transcript order.
    pub fn new(id: impl Into<String>, role: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            role: role.into(),
            text: text.into(),
            checkpoint: None,
        }
    }
    setters!(checkpoint:Option<String>);
}
fn delay(offset: usize) -> u64 {
    let front = offset.min(12);
    let lead = (0..front)
        .map(|i| 170_u64.saturating_sub(10 * u64::try_from(i).unwrap_or(11)).max(60))
        .sum::<u64>();
    lead.saturating_add(
        u64::try_from(offset.saturating_sub(front))
            .unwrap_or(u64::MAX)
            .saturating_mul(60),
    )
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct RewindProps {
    /// messages setting.
    pub messages: Vec<RewindMessage>,
    /// rewind to setting.
    pub rewind_to: Option<String>,
    /// on restore setting.
    pub on_restore: Option<gui::Callback<String>>,
    /// on rewound setting.
    pub on_rewound: Option<gui::Callback<String>>,
}
impl Default for RewindProps {
    fn default() -> Self {
        Self {
            messages: Default::default(),
            rewind_to: Default::default(),
            on_restore: None,
            on_rewound: None,
        }
    }
}
impl RewindProps {
    setters!(messages: Vec<RewindMessage>, rewind_to: Option<String>);
    /// Install the on restore callback.
    #[must_use]
    pub fn on_restore(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_restore = Some(gui::Callback::new(f));
        self
    }
    /// Install the on rewound callback.
    #[must_use]
    pub fn on_rewound(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_rewound = Some(gui::Callback::new(f));
        self
    }
}

/// Build the rewind.
pub fn rewind<M>(props: impl IntoValue<RewindProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let messages = Computed::new(move || p.with(|p| p.messages.clone()));
        let identity = move || {
            p.with(|p| {
                (
                    p.rewind_to.clone(),
                    p.messages.iter().map(|m| m.id.clone()).collect::<Vec<_>>(),
                )
            })
        };
        let at = Signal::new(None::<(Duration, usize, usize)>);
        let complete = Signal::new(gui::untrack(|| p.with(|p| p.rewind_to.clone())));
        let timer = crate::generative_ui::parts::Timer::scoped();
        let tick = crate::agents::parts::use_now(Duration::from_millis(16), move || at.get().is_some());
        let confirm = move |target: String| {
            at.set(None);
            complete.set(Some(target.clone()));
            if let Some(f) = source.now(|p| p.on_rewound.clone()) {
                let _ = f.call(target);
            }
        };
        let _watch = gui::watch(identity, move |(target, ids), (old_target, _)| {
            timer.stop();
            at.set(None);
            if target == old_target {
                if complete.get_untracked().as_ref() != target.as_ref() {
                    complete.set(None);
                }
                return;
            }
            complete.set(None);
            let Some(target) = target.as_ref() else {
                return;
            };
            let Some(index) = ids.iter().position(|id| id == target) else {
                return;
            };
            let keep = index.saturating_add(1);
            let removed = ids.len().saturating_sub(keep);
            if !pointer_motion() || removed == 0 {
                confirm(target.clone());
                return;
            }
            let duration = delay(removed.saturating_sub(1)).saturating_add(280);
            at.set(Some((gui::clock::current_time(), keep, removed)));
            let id = target.clone();
            timer.start(Duration::from_millis(duration), move || {
                if source.now(|p| p.rewind_to.as_ref() == Some(&id)) {
                    confirm(id.clone());
                }
            });
        });
        let positions = Computed::new(move || {
            messages.with(|all| {
                all.iter()
                    .enumerate()
                    .map(|(i, m)| (m.id.clone(), i))
                    .collect::<std::collections::BTreeMap<_, _>>()
            })
        });
        let cutoff = Computed::new(move || {
            if let Some(id) = complete.get() {
                positions.with(|all| all.get(&id).map(|i| i.saturating_add(1)))
            } else if let Some((started, keep, count)) = at.get() {
                let elapsed = tick.get().saturating_sub(started).as_millis();
                let removed = (0..count.min(12))
                    .take_while(|i| elapsed >= u128::from(delay(*i).saturating_add(280)))
                    .count();
                let extra = if elapsed >= u128::from(delay(12) + 280) {
                    usize::try_from((elapsed - u128::from(delay(12) + 280)) / 60 + 1).unwrap_or(usize::MAX)
                } else {
                    0
                };
                Some(keep.saturating_add(count.saturating_sub(removed.saturating_add(extra))))
            } else {
                None
            }
        });
        let shown = Computed::new(move || {
            let cutoff = cutoff.get().unwrap_or(usize::MAX);
            messages.with(|all| all.iter().take(cutoff).cloned().collect::<Vec<_>>())
        });
        let requests = crate::evals::scores_parts::OnePress::new(|| ());
        column()
            .named("rewind")
            .role(Role::List)
            .aria_label("Conversation checkpoints")
            .child(crate::commerce::parts::windowed(
                43.0,
                330.0,
                shown,
                |m| m.id.clone(),
                move |item| {
                    let leaving = move || {
                        if crate::motion::reduced() {
                            return 0.0;
                        }
                        let Some((started, keep, count)) = at.get() else {
                            return 0.0;
                        };
                        let Some(index) = item.with(|m| positions.with(|all| all.get(&m.id).copied())) else {
                            return 0.0;
                        };
                        if index < keep || index >= keep.saturating_add(count) {
                            return 0.0;
                        }
                        let order = keep.saturating_add(count).saturating_sub(index).saturating_sub(1);
                        let begins = Duration::from_millis(delay(order));
                        let span = tick.get().saturating_sub(started).saturating_sub(begins);
                        crate::motion::EASE_OUT.at((span.as_secs_f32() / 0.28).clamp(0.0, 1.0))
                    };
                    row()
                        .named("rewind-message")
                        .role(Role::ListItem)
                        .padding(5.0)
                        .opacity(move || 1.0 - leaving())
                        .scale_y(move || 1.0 - 0.82 * leaving())
                        .translate_y(move || gui::style::Calc::px(-9.0 * leaving()))
                        .child(note(move || item.with(|m| m.role.clone())))
                        .child(text_bound(move || item.with(|m| m.text.clone())).flex(Flex::grow(1.0)))
                        .child(show(
                            move || item.with(|m| m.checkpoint.is_some()),
                            move || {
                                row()
                                    .child(
                                        icon_mark(Icon::Clock, 15.0)
                                            .rotate(move || {
                                                if at.get().is_some() {
                                                    -(tick.get().as_secs_f32() * 360.0).rem_euclid(360.0)
                                                } else {
                                                    0.0
                                                }
                                            })
                                            .text_color(move || c.get().accent),
                                    )
                                    .child(note(move || item.with(|m| m.checkpoint.clone().unwrap_or_default())))
                                    .child(show(
                                        move || p.with(|p| p.on_restore.is_some()),
                                        move || {
                                            button(
                                                "rewind-restore",
                                                move || {
                                                    item.with(|m| {
                                                        format!(
                                                            "Restore {}",
                                                            m.checkpoint.as_deref().unwrap_or_default()
                                                        )
                                                    })
                                                },
                                                move || {
                                                    requests.run(|| {
                                                        if at.get_untracked().is_some() {
                                                            return;
                                                        }
                                                        let (id, checkpoint) = item
                                                            .with_untracked(|m| (m.id.clone(), m.checkpoint.is_some()));
                                                        if checkpoint
                                                            && let Some(f) = source.now(|p| p.on_restore.clone())
                                                        {
                                                            let _ = f.call(id);
                                                        }
                                                    })
                                                },
                                            )
                                            .unavailable(move || at.get().is_some())
                                        },
                                    ))
                            },
                        ))
                },
            ))
            .into_element()
    })
    .into_element()
}
