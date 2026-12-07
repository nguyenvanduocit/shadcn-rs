//! Memory-chip.
use super::parts::button_label;
use super::parts::{action, col, heading, quiet, row, windowed};
use crate::agents::parts::Latest;
use crate::evals::scores_parts::OnePress;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use gui::{Live, Role};
/// What the assistant did with memory.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MemoryChipKind {
    /// It saved or changed a memory.
    #[default]
    Updated,
    /// It forgot a memory.
    Forgotten,
    /// It used a memory in its answer.
    Referenced,
}
/// Where the memory change stands.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum MemoryChipStatus {
    /// The change is saved.
    #[default]
    Done,
    /// The change is being saved.
    Saving,
    /// The user undid the change.
    Undone,
    /// The change failed.
    Error,
}
/// One memory the chip names.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct MemoryChipEntry {
    /// Its stable id.
    pub id: String,
    /// What is remembered now.
    pub text: String,
    /// What was remembered before the change.
    pub previous: Option<String>,
}

impl MemoryChipEntry {
    setters!(id: String, text: String, previous: Option<String>);
}
/// Options and live data for memory-chip.
#[derive(Clone, Default, Debug, PartialEq)]
#[non_exhaustive]
pub struct MemoryChipProps {
    /// What happened to memory.
    pub kind: MemoryChipKind,
    /// Where the change stands.
    pub status: MemoryChipStatus,
    /// The memories it concerns.
    pub memories: Vec<MemoryChipEntry>,
    /// The chip's words, in place of the kind's own.
    pub label: Option<String>,
    /// Undo the change.
    pub on_undo: Option<gui::Callback<()>>,
    /// Open the memory settings.
    pub on_manage: Option<gui::Callback<()>>,
    /// Try a failed change again.
    pub on_retry: Option<gui::Callback<()>>,
}

impl MemoryChipProps {
    setters!(kind: MemoryChipKind, status: MemoryChipStatus, memories: Vec<MemoryChipEntry>, label: Option<String>);
    /// Install the handler for this action.
    #[must_use]
    pub fn on_undo(mut self, f: impl Fn() + 'static) -> Self {
        self.on_undo = Some(gui::Callback::new(move |()| f()));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_manage(mut self, f: impl Fn() + 'static) -> Self {
        self.on_manage = Some(gui::Callback::new(move |()| f()));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_retry(mut self, f: impl Fn() + 'static) -> Self {
        self.on_retry = Some(gui::Callback::new(move |()| f()));
        self
    }
}
/// Build the memory-chip.
pub fn memory_chip<M>(props: impl IntoValue<MemoryChipProps, M>) -> Element {
    let props: Value<MemoryChipProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let entries = Computed::new(move || data.with(|p| p.memories.clone()));
        let undo = OnePress::new(move || data.with(|p| (p.kind, p.status, p.memories.clone())));
        row(8.0)
            .named("memory-chip")
            .animation(crate::motion::fade_in(0.2))
            .child(
                col(0.0)
                    .role(Role::Status)
                    .aria_live(Live::Polite)
                    .child(quiet(c, move || {
                        data.with(|p| {
                            p.label.clone().unwrap_or_else(|| {
                                match (p.status, p.kind) {
                                    (MemoryChipStatus::Saving, _) => "Saving memory",
                                    (MemoryChipStatus::Undone, _) => "Change undone",
                                    (MemoryChipStatus::Error, _) => "Memory change failed",
                                    (_, MemoryChipKind::Updated) => "Memory updated",
                                    (_, MemoryChipKind::Forgotten) => "Memory forgotten",
                                    (_, MemoryChipKind::Referenced) => "Memories referenced",
                                }
                                .into()
                            })
                        })
                    })),
            )
            .child(show(
                move || !entries.with(Vec::is_empty) && data.with(|p| p.status == MemoryChipStatus::Done),
                move || {
                    crate::primitives::popover::popover(
                        button_label("memory-chip-view", || "View".into()).hit_slop(8.0),
                        move |panel| {
                            panel.child(
                                col(8.0)
                                    .padding(8.0)
                                    .child(windowed(
                                        46.0,
                                        240.0,
                                        entries,
                                        |m| m.id.clone(),
                                        move |m| {
                                            col(3.0)
                                                .child(
                                                    quiet(c, move || {
                                                        m.with(|m| {
                                                            m.previous
                                                                .as_ref()
                                                                .map(|s| format!("Previously: {s}"))
                                                                .unwrap_or_default()
                                                        })
                                                    })
                                                    .line_through(true),
                                                )
                                                .child(heading(move || m.with(|m| m.text.clone())))
                                        },
                                    ))
                                    .child(show(
                                        move || data.with(|p| p.on_manage.is_some()),
                                        move || {
                                            action("memory-chip-manage", "Manage memories", move || {
                                                if let Some(f) = latest.now(|p| p.on_manage.clone()) {
                                                    f.call(());
                                                }
                                            })
                                        },
                                    )),
                            )
                        },
                    )
                },
            ))
            .child(show(
                move || data.with(|p| p.status == MemoryChipStatus::Done && p.on_undo.is_some()),
                move || {
                    action("memory-chip-undo", "Undo", move || {
                        if let Some(f) = latest.now(|p| p.on_undo.clone())
                            && undo.take()
                        {
                            f.call(());
                        }
                    })
                    .hit_slop(8.0)
                },
            ))
            .child(show(
                move || data.with(|p| p.status == MemoryChipStatus::Error && p.on_retry.is_some()),
                move || {
                    action("memory-chip-retry", "Retry", move || {
                        if let Some(f) = latest.now(|p| p.on_retry.clone()) {
                            undo.run(|| {
                                f.call(());
                            });
                        }
                    })
                },
            ))
    })
    .into_element()
}
