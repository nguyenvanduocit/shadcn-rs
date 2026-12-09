//! Branch fork interaction.

use super::run_check::{button, column, note, phase, row};
use super::swipe_reply::MicrointeractionContent;
use gui::component::once;
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Role, div, text_bound};
use std::time::Duration;

/// A visible message in the thread map.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BranchForkMessage {
    /// Stable message identifier.
    pub id: String,
    /// Speaker label.
    pub role: String,
    /// One-line text.
    pub text: String,
}
impl BranchForkMessage {
    /// Make a line in the map.
    pub fn new(id: impl Into<String>, role: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            role: role.into(),
            text: text.into(),
        }
    }
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct BranchForkProps {
    /// messages setting.
    pub messages: Vec<BranchForkMessage>,
    /// fork at setting.
    pub fork_at: Option<String>,
    /// on fork setting.
    pub on_fork: Option<gui::Callback<Option<String>>>,
    /// branch label setting.
    pub branch_label: String,
    /// children setting.
    pub children: Option<MicrointeractionContent>,
}
impl Default for BranchForkProps {
    fn default() -> Self {
        Self {
            messages: Default::default(),
            fork_at: Default::default(),
            on_fork: None,
            branch_label: "New branch".into(),
            children: Default::default(),
        }
    }
}
impl BranchForkProps {
    setters!(messages: Vec<BranchForkMessage>, fork_at: Option<String>, branch_label: String, children: Option<MicrointeractionContent>);
    /// Install the on fork callback.
    #[must_use]
    pub fn on_fork(mut self, f: impl Fn(Option<String>) + 'static) -> Self {
        self.on_fork = Some(gui::Callback::new(f));
        self
    }
}

/// Build the branch fork.
pub fn branch_fork<M>(props: impl IntoValue<BranchForkProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let data = Computed::new(move || p.with(|p| p.messages.clone()));
        let fork = move || {
            p.with(|p| p.fork_at.clone())
                .filter(|id| data.with(|all| all.iter().any(|m| m.id == *id)))
        };
        let (start, tick) = phase(fork, Duration::from_millis(520), |_, new| new.is_some());
        let fill = move || {
            if crate::motion::reduced() {
                1.0
            } else {
                start.get().map_or(1.0, |at| {
                    crate::motion::EASE_IN_OUT.at((tick.get().saturating_sub(at).as_secs_f32() / 0.52).min(1.0))
                })
            }
        };
        let report = move |id| {
            if let Some(f) = source.now(|p| p.on_fork.clone()) {
                let _ = f.call(id);
            }
        };
        column()
            .named("branch-fork")
            .child(
                column()
                    .role(Role::List)
                    .aria_label("Conversation map")
                    .child(crate::commerce::parts::windowed(
                        36.0,
                        300.0,
                        data,
                        |m| m.id.clone(),
                        move |item| {
                            let current = move || fork().as_ref() == Some(&item.with(|m| m.id.clone()));
                            row()
                                .named("branch-fork-message")
                                .role(Role::ListItem)
                                .padding_left(9.0)
                                .border_left(2.0)
                                .border_color(move || if current() { c.get().accent } else { c.get().border })
                                .child(
                                    div()
                                        .size(7.0)
                                        .radius(4.0)
                                        .background(move || if current() { c.get().accent } else { c.get().fg_muted })
                                        .aria_hidden(true),
                                )
                                .child(note(move || item.with(|m| m.role.clone())))
                                .child(
                                    text_bound(move || item.with(|m| m.text.clone()))
                                        .truncate(true)
                                        .flex(Flex::grow(1.0)),
                                )
                                .child(show(
                                    move || p.with(|p| p.on_fork.is_some()),
                                    move || {
                                        button(
                                            "branch-fork-branch",
                                            || "Branch".into(),
                                            move || report(Some(item.with_untracked(|m| m.id.clone()))),
                                        )
                                    },
                                ))
                                .child(show(current, move || {
                                    div()
                                        .width(move || 30.0 * fill())
                                        .height(2.0)
                                        .background(move || c.get().accent)
                                        .aria_hidden(true)
                                }))
                        },
                    )),
            )
            .child(show(
                move || fork().is_some(),
                move || {
                    column()
                        .named("branch-fork-lane")
                        .padding_left(14.0)
                        .border_left(2.0)
                        .border_color(move || c.get().accent)
                        .child(
                            note(move || p.with(|p| p.branch_label.clone()))
                                .role(Role::Status)
                                .aria_live(gui::Live::Polite),
                        )
                        .child(dynamic_view(
                            move || p.with(|p| p.children.clone()),
                            |child| child.as_ref().map(MicrointeractionContent::render),
                        ))
                        .child(show(
                            move || p.with(|p| p.on_fork.is_some()),
                            move || button("branch-fork-back", || "Back to main".into(), move || report(None)),
                        ))
                },
            ))
            .into_element()
    })
    .into_element()
}
