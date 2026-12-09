//! Inbox sweep interaction.

use super::run_check::{button, column, icon_mark, note, pointer_motion, row};
use gui::component::once;
use gui::component::show;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Icon, Role, Signal, div, text_bound};
use std::{
    collections::{HashMap, HashSet},
    time::Duration,
};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
/// One approval waiting in the inbox.
pub struct InboxSweepItem {
    /// Stable request id.
    pub id: String,
    /// What needs approval.
    pub title: String,
    /// Supporting detail.
    pub detail: Option<String>,
}
impl InboxSweepItem {
    /// Create a request.
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            detail: None,
        }
    }
}
fn unique_inbox(mut items: Vec<InboxSweepItem>) -> Vec<InboxSweepItem> {
    let mut seen = HashSet::new();
    items.reverse();
    items.retain(|item| seen.insert(item.id.clone()));
    items.reverse();
    items
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct InboxSweepProps {
    /// items setting.
    pub items: Vec<InboxSweepItem>,
    /// approved today setting.
    pub approved_today: u64,
    /// on approve setting.
    pub on_approve: Option<gui::Callback<String>>,
}
impl Default for InboxSweepProps {
    fn default() -> Self {
        Self {
            items: Default::default(),
            approved_today: Default::default(),
            on_approve: None,
        }
    }
}
impl InboxSweepProps {
    setters!(items: Vec<InboxSweepItem>, approved_today: u64);
    /// Install the on approve callback.
    #[must_use]
    pub fn on_approve(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_approve = Some(gui::Callback::new(f));
        self
    }
}

/// Build the inbox sweep.
pub fn inbox_sweep<M>(props: impl IntoValue<InboxSweepProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let all = Computed::new(move || unique_inbox(p.with(|p| p.items.clone())));
        let approved = Signal::new(HashSet::<String>::new());
        let pending = Signal::new(HashMap::<String, u64>::new());
        let revision = Signal::new(0_u64);
        let scope = gui::Scope::new();
        let rows = Computed::new(move || {
            all.with(|all| {
                approved.with(|done| {
                    all.iter()
                        .filter(|item| !done.contains(&item.id))
                        .cloned()
                        .collect::<Vec<_>>()
                })
            })
        });
        let _prune = gui::watch(
            move || all.get(),
            move |items, _| {
                let live = items.iter().map(|item| item.id.as_str()).collect::<HashSet<_>>();
                approved.update(|done| done.retain(|id| live.contains(id.as_str())));
                pending.update(|requests| requests.retain(|id, _| live.contains(id.as_str())));
            },
        );
        let approve = move |id: String| {
            if source.now(|p| p.on_approve.is_none() || !p.items.iter().any(|item| item.id == id))
                || pending.with_untracked(|m| m.contains_key(&id))
                || approved.with_untracked(|m| m.contains(&id))
            {
                return;
            }
            let token = revision.get_untracked().wrapping_add(1);
            revision.set(token);
            pending.update(|m| {
                m.insert(id.clone(), token);
            });
            let finish = move || {
                if pending.with_untracked(|m| m.get(&id).copied()) != Some(token) {
                    return;
                }
                gui::batch(|| {
                    approved.update(|m| {
                        m.insert(id.clone());
                    });
                    pending.update(|m| {
                        m.remove(&id);
                    });
                });
                if let Some(f) = source.now(|p| {
                    p.items
                        .iter()
                        .any(|item| item.id == id)
                        .then(|| p.on_approve.clone())
                        .flatten()
                }) {
                    let _ = f.call(id.clone());
                }
            };
            if pointer_motion() {
                scope.run(move || {
                    let _ = gui::clock::after(Duration::from_millis(520), finish);
                });
            } else {
                finish();
            }
        };
        let empty = move || rows.with(Vec::is_empty);
        column()
            .named("inbox-sweep")
            .padding(12.0)
            .border(1.0)
            .border_color(move || c.get().border)
            .radius(move || c.get().radius.lg)
            .child(
                row()
                    .child(text_bound(|| "Waiting for you".into()).font_weight(650))
                    .child(note(move || rows.with(Vec::len).to_string())),
            )
            .child(crate::commerce::parts::windowed(
                48.0,
                288.0,
                rows,
                |item| item.id.clone(),
                move |item| {
                    let id = move || item.with(|x| x.id.clone());
                    let outgoing = move || pending.with(|m| m.contains_key(&id()));
                    row()
                        .named("inbox-sweep-row")
                        .height(48.0)
                        .padding_x(8.0)
                        .overflow(Overflow::Hidden)
                        .background(move || outgoing().then(|| c.get().status.green.bg))
                        .translate_x(move || {
                            gui::style::Calc::px(if outgoing() && !crate::motion::reduced() {
                                96.0
                            } else {
                                0.0
                            })
                        })
                        .opacity(move || if outgoing() { 0.0 } else { 1.0 })
                        .transition(move || {
                            if pointer_motion() {
                                Properties::TRANSFORM | Properties::OPACITY
                            } else {
                                Properties::NONE
                            }
                        })
                        .duration_ms(520.0)
                        .child(
                            column()
                                .gap(2.0)
                                .flex_grow(1.0)
                                .child(text_bound(move || item.with(|x| x.title.clone())).font_weight(550))
                                .child(note(move || item.with(|x| x.detail.clone().unwrap_or_default()))),
                        )
                        .child(
                            button("inbox-sweep-approve", || "Approve".into(), move || approve(id()))
                                .aria_label(move || item.with(|x| format!("Approve {}", x.title)))
                                .unavailable(move || outgoing() || p.with(|p| p.on_approve.is_none())),
                        )
                },
            ))
            .child(show(empty, move || {
                column()
                    .named("inbox-sweep-empty")
                    .align_items(Align::Center)
                    .padding(20.0)
                    .child(
                        div()
                            .child(icon_mark(Icon::Check, 28.0).text_color(move || c.get().status.green.fg))
                            .animation(move || pointer_motion().then(|| crate::motion::enter(0.42))),
                    )
                    .child(
                        text_bound(|| "All caught up".into())
                            .role(Role::Status)
                            .aria_live(gui::Live::Polite)
                            .font_weight(650),
                    )
                    .child(note(move || p.with(|p| format!("{} approved today", p.approved_today))))
            }))
            .into_element()
    })
    .into_element()
}
