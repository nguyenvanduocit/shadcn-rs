//! Share-dialog.
use super::parts::{action, button_label, col, heading, quiet, row, windowed};
use crate::agents::parts::Latest;
use gui::Signal;
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
/// A file format a chat exports to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ShareFormat {
    /// Markdown text.
    #[default]
    Markdown,
    /// A PDF document.
    Pdf,
}
/// Who can open a shared chat.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ShareVisibility {
    /// Only its owner.
    #[default]
    Private,
    /// Members of the workspace.
    Workspace,
    /// Anyone with the link.
    Link,
}
/// Options and live data for share-dialog.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ShareDialogProps {
    /// Whether the dialog is open, when the app owns it.
    pub open: Option<bool>,
    /// Whether it starts open, when the dialog owns it.
    pub default_open: bool,
    /// Called with the dialog's new open state.
    pub on_open_change: Option<gui::Callback<bool>>,
    /// The trigger button's words.
    pub trigger: String,
    /// The chat's title.
    pub chat_title: String,
    /// The chat's messages, for the snapshot preview.
    pub messages: Vec<crate::contract::ChatcnMessage>,
    /// How many messages the snapshot holds, when not all are given.
    pub message_count: Option<usize>,
    /// A preview line in place of the messages.
    pub preview: Option<String>,
    /// Who can open it, when the app owns it.
    pub visibility: Option<ShareVisibility>,
    /// Who can open it first, when the dialog owns it.
    pub default_visibility: ShareVisibility,
    /// Called with the new visibility.
    pub on_visibility_change: Option<gui::Callback<ShareVisibility>>,
    /// The workspace's name.
    pub workspace: Option<String>,
    /// The share link, once made.
    pub link: Option<String>,
    /// Messages sent since the link was made (the link shows the snapshot without them).
    pub new_messages: usize,
    /// Make a link with the given visibility.
    pub on_create_link: Option<gui::Callback<ShareVisibility>>,
    /// Delete the link.
    pub on_delete_link: Option<gui::Callback<()>>,
    /// Export the chat in the given format.
    pub on_export: Option<gui::Callback<ShareFormat>>,
}
impl Default for ShareDialogProps {
    fn default() -> Self {
        Self {
            open: Default::default(),
            default_open: Default::default(),
            on_open_change: Default::default(),
            trigger: "Share".into(),
            chat_title: Default::default(),
            messages: Default::default(),
            message_count: Default::default(),
            preview: Default::default(),
            visibility: Default::default(),
            default_visibility: Default::default(),
            on_visibility_change: Default::default(),
            workspace: Default::default(),
            link: Default::default(),
            new_messages: Default::default(),
            on_create_link: Default::default(),
            on_delete_link: Default::default(),
            on_export: Default::default(),
        }
    }
}
impl ShareDialogProps {
    setters!(open: Option<bool>, default_open: bool, trigger: String, chat_title: String, messages: Vec<crate::contract::ChatcnMessage>, message_count: Option<usize>, preview: Option<String>, visibility: Option<ShareVisibility>, default_visibility: ShareVisibility, workspace: Option<String>, link: Option<String>, new_messages: usize);
    /// Install the handler for this action.
    #[must_use]
    pub fn on_open_change(mut self, f: impl Fn(bool) + 'static) -> Self {
        self.on_open_change = Some(gui::Callback::new(f));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_visibility_change(mut self, f: impl Fn(ShareVisibility) + 'static) -> Self {
        self.on_visibility_change = Some(gui::Callback::new(f));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_create_link(mut self, f: impl Fn(ShareVisibility) + 'static) -> Self {
        self.on_create_link = Some(gui::Callback::new(f));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_delete_link(mut self, f: impl Fn() + 'static) -> Self {
        self.on_delete_link = Some(gui::Callback::new(move |()| f()));
        self
    }
    /// Install the handler for this action.
    #[must_use]
    pub fn on_export(mut self, f: impl Fn(ShareFormat) + 'static) -> Self {
        self.on_export = Some(gui::Callback::new(f));
        self
    }
}
/// Build the share-dialog.
pub fn share_dialog<M>(props: impl IntoValue<ShareDialogProps, M>) -> Element {
    let props: Value<ShareDialogProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let open = Signal::new(data.with_untracked(|p| p.open.unwrap_or(p.default_open)));
        let _open_sync = gui::watch(
            move || data.with(|p| p.open),
            move |open_value, _| {
                if let Some(value) = open_value {
                    open.set(*value);
                }
            },
        );
        let visible = Signal::new(data.with_untracked(|p| p.default_visibility));
        let copier = crate::hooks::use_copy();
        let current = move || data.with(|p| p.visibility).unwrap_or_else(|| visible.get());
        let pick = move |v| {
            if latest.now(|p| p.visibility.is_none()) {
                visible.set(v);
            }
            if let Some(f) = latest.now(|p| p.on_visibility_change.clone()) {
                f.call(v);
            }
        };
        // Each message as its id and its text, the two things a preview row shows.
        let preview = Computed::new(move || {
            data.with(|p| {
                p.messages
                    .iter()
                    .map(|m| {
                        let text = m
                            .parts
                            .iter()
                            .filter_map(|part| match part {
                                crate::contract::ChatcnPart::Text { text, .. } => Some(text.as_str()),
                                _ => None,
                            })
                            .collect::<Vec<_>>()
                            .join(" ");
                        (m.id.clone(), text)
                    })
                    .collect::<Vec<_>>()
            })
        });
        let guard = crate::evals::scores_parts::OnePress::new(current);
        crate::primitives::dialog::dialog(crate::primitives::dialog::DialogSize::Lg, "Share chat", move |panel| {
            panel.child(
                col(8.0)
                    .named("share-dialog")
                    .child(heading(move || data.with(|p| p.chat_title.clone())))
                    .child(quiet(c, move || {
                        data.with(|p| format!("Snapshot · {} messages", p.message_count.unwrap_or(p.messages.len())))
                    }))
                    .child(
                        col(5.0)
                            .aria_hidden(true)
                            .child(quiet(c, move || data.with(|p| p.preview.clone().unwrap_or_default())))
                            .child(show(
                                move || data.with(|p| p.preview.is_none()),
                                move || {
                                    windowed(
                                        38.0,
                                        135.0,
                                        preview,
                                        |m: &(String, String)| m.0.clone(),
                                        move |m| col(3.0).child(quiet(c, move || m.with(|m| m.1.clone()))),
                                    )
                                },
                            )),
                    )
                    .child(crate::observability::parts::segmented(
                        c,
                        "share-dialog-visibility",
                        "Who can open it",
                        vec![
                            ("Private", ShareVisibility::Private),
                            ("Workspace", ShareVisibility::Workspace),
                            ("Anyone with the link", ShareVisibility::Link),
                        ],
                        current,
                        pick,
                    ))
                    .child(quiet(c, move || {
                        data.with(|p| {
                            if current() == ShareVisibility::Workspace {
                                p.workspace
                                    .as_ref()
                                    .map(|w| format!("People in {w}"))
                                    .unwrap_or_default()
                            } else {
                                String::new()
                            }
                        })
                    }))
                    .child(quiet(c, || {
                        "Messages added later stay private until the link is updated.".into()
                    }))
                    .child(show(
                        move || data.with(|p| p.link.is_some()),
                        move || {
                            col(5.0)
                                .child(quiet(c, move || data.with(|p| p.link.clone().unwrap_or_default())))
                                .child(
                                    button_label("share-dialog-copy", move || {
                                        if copier.copied() {
                                            "Copied".into()
                                        } else {
                                            "Copy link".into()
                                        }
                                    })
                                    .aria_live(gui::Live::Polite)
                                    .on_click(move |_| {
                                        if let Some(link) = latest.now(|p| p.link.clone()) {
                                            copier.copy(link);
                                        }
                                    }),
                                )
                                .child(show(
                                    move || data.with(|p| p.on_delete_link.is_some()),
                                    move || {
                                        action("share-dialog-delete", "Delete link", move || {
                                            if let Some(f) = latest.now(|p| p.on_delete_link.clone()) {
                                                f.call(());
                                            }
                                        })
                                    },
                                ))
                        },
                    ))
                    .child(show(
                        move || data.with(|p| p.on_create_link.is_some() && (p.link.is_none() || p.new_messages > 0)),
                        move || {
                            button_label("share-dialog-create", move || {
                                data.with(|p| {
                                    if p.link.is_some() {
                                        format!("Update link · {} new", p.new_messages)
                                    } else {
                                        "Create link".into()
                                    }
                                })
                            })
                            .on_click(move |_| {
                                if let Some(f) = latest.now(|p| p.on_create_link.clone()) {
                                    guard.run(|| {
                                        f.call(gui::untrack(current));
                                    });
                                }
                            })
                        },
                    ))
                    .child(show(
                        move || data.with(|p| p.on_export.is_some()),
                        move || {
                            row(6.0)
                                .child(action("share-dialog-markdown", "Export Markdown", move || {
                                    if let Some(f) = latest.now(|p| p.on_export.clone()) {
                                        f.call(ShareFormat::Markdown);
                                    }
                                }))
                                .child(action("share-dialog-pdf", "Export PDF", move || {
                                    if let Some(f) = latest.now(|p| p.on_export.clone()) {
                                        f.call(ShareFormat::Pdf);
                                    }
                                }))
                        },
                    )),
            )
        })
        .trigger(button_label("share-dialog-trigger", move || {
            data.with(|p| p.trigger.clone())
        }))
        .open(gui::Model::bind(open).on_change(move |v| {
            if let Some(f) = latest.now(|p| p.on_open_change.clone()) {
                f.call(v);
            }
            if let Some(value) = latest.now(|p| p.open) {
                open.set(value);
            }
        }))
    })
    .into_element()
}
