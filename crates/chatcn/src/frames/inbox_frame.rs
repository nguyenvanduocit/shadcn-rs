//! A resizable inbox with a windowed thread list and controlled draft actions.
use super::plain_screen::*;
use crate::{read, use_chatcn};
use gui::component::once::{component, use_model};
use gui::component::show;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Callback, Computed, Element, ListState, NamedKey, Role, Signal, div, text, text_bound};
/// Inbox row data.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InboxThread {
    /// Stable thread identifier.
    pub id: String,
    /// Sender.
    pub from: String,
    /// Thread subject.
    pub subject: String,
    /// First line of the message.
    pub snippet: String,
    /// Displayed time.
    pub time: String,
    /// Whether sender and subject should be emphasized.
    pub unread: bool,
    /// Visible categorization chips.
    pub labels: Vec<String>,
}
/// Draft delivery state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum InboxDraftState {
    /// A draft is coming in.
    #[default]
    Writing,
    /// Can be reviewed and sent.
    Ready,
    /// Confirmed sent.
    Sent,
}
/// An agent draft.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InboxDraft {
    /// Text received so far.
    pub text: String,
    /// Current state.
    pub state: InboxDraftState,
}
/// Configuration for InboxFrame.
#[derive(Clone, PartialEq)]
#[non_exhaustive]
pub struct InboxFrameProps {
    /// The threads.
    pub threads: Vec<InboxThread>,
    /// The selected id.
    pub selected_id: Bind<Option<String>>,
    /// The summary.
    pub summary: Vec<String>,
    /// The body.
    pub body: Option<FrameSlot>,
    /// The draft.
    pub draft: Option<InboxDraft>,
    /// The on send.
    pub on_send: Option<Callback<()>>,
    /// The on edit.
    pub on_edit: Option<Callback<()>>,
    /// The on discard.
    pub on_discard: Option<Callback<()>>,
    /// The chrome.
    pub chrome: FrameChrome,
    /// The address.
    pub address: String,
    /// The account.
    pub account: String,
    /// The clearing.
    pub clearing: bool,
    /// The frame.
    pub frame: FrameOptions,
}
impl Default for InboxFrameProps {
    fn default() -> Self {
        Self {
            threads: Default::default(),
            selected_id: Default::default(),
            summary: Default::default(),
            body: Default::default(),
            draft: Default::default(),
            on_send: Default::default(),
            on_edit: Default::default(),
            on_discard: Default::default(),
            chrome: Default::default(),
            address: Default::default(),
            account: "JD".into(),
            clearing: Default::default(),
            frame: FrameOptions::desktop(1280.0, 800.0),
        }
    }
}
impl InboxFrameProps {
    setters!(threads: Vec<InboxThread>, selected_id: Bind<Option<String>>, summary: Vec<String>, body: Option<FrameSlot>, draft: Option<InboxDraft>, on_send: Option<Callback<()>>, on_edit: Option<Callback<()>>, on_discard: Option<Callback<()>>, chrome: FrameChrome, address: String, account: String, clearing: bool, frame: FrameOptions);
}

/// Draw the inbox, keeping the selected id independent of row positions.
pub fn inbox_frame<M>(props: impl IntoValue<InboxFrameProps, M>) -> Element {
    let props = props.into_value();
    component(move || {
        let init = gui::untrack(|| read(&props));
        let latest = crate::agents::parts::Latest::new(props.clone());
        let data = Computed::new(move || read(&props));
        let selection = use_model(init.selected_id);
        let sent = Signal::new(Vec::<String>::new());
        let toast = Signal::new(false);
        let t = std::rc::Rc::new(std::cell::Cell::new(None));
        let cleanup = t.clone();
        gui::on_unmounted(move || {
            if let Some(id) = cleanup.take() {
                gui::clock::cancel(id);
            }
        });
        let _sent = gui::watch(
            move || data.with(|p| p.draft.as_ref().map(|d| d.state)),
            move |s, _| {
                if *s == Some(InboxDraftState::Sent)
                    && let Some(id) = selection.get_untracked().flatten()
                {
                    sent.update(|items| {
                        if !items.contains(&id) {
                            items.push(id);
                        }
                    });
                    selection.set(None);
                    if let Some(id) = t.take() {
                        gui::clock::cancel(id);
                    }
                    toast.set(true);
                    t.set(Some(gui::clock::after(
                        std::time::Duration::from_millis(1600),
                        move || toast.set(false),
                    )));
                }
            },
        );
        let _prune = gui::watch(
            move || {
                data.with(|p| {
                    p.threads
                        .iter()
                        .map(|t| t.id.clone())
                        .collect::<std::collections::BTreeSet<_>>()
                })
            },
            move |ids, _| sent.update(|sent| sent.retain(|id| ids.contains(id))),
        );
        let items = Computed::new(move || {
            data.with(|p| {
                sent.with(|sent| {
                    p.threads
                        .iter()
                        .filter(|t| !sent.contains(&t.id))
                        .cloned()
                        .collect::<Vec<_>>()
                })
            })
        });
        let narrow = move || data.with(|p| p.frame.viewport.width < 900.0);
        let selected = Computed::new(move || {
            selection
                .get()
                .flatten()
                .and_then(|id| items.with(|items| items.iter().find(|t| t.id == id).cloned()))
        });
        let list = ListState::new(76.0);
        let root = gui::FocusHandle::new();
        let nav = move |key: &gui::KeyEvent| {
            let id = selection.get_untracked().flatten();
            let current = items.with_untracked(|v| v.iter().position(|i| Some(&i.id) == id.as_ref()));
            let at = if key.is(NamedKey::Home) {
                0
            } else if key.is(NamedKey::End) {
                items.with_untracked(|v| v.len().saturating_sub(1))
            } else if key.is(NamedKey::ArrowDown) {
                current.map_or(0, |i| i.saturating_add(1))
            } else if key.is(NamedKey::ArrowUp) {
                current.map_or(0, |i| i.saturating_sub(1))
            } else {
                return false;
            };
            if let Some(id) = items.with_untracked(|v| v.get(at).map(|t| t.id.clone())) {
                selection.set(Some(id));
                list.scroll_into_view(u64::try_from(at).unwrap_or(u64::MAX));
            }
            true
        };
        let c = use_chatcn();
        let guard = crate::evals::scores_parts::OnePress::new(move || {
            (selection.get().flatten(), data.with(|p| p.draft.clone()))
        });
        frame_viewport(
            move || data.with(|p| p.frame),
            col(0.0)
                .named("inbox-frame")
                .height(pct(100.0))
                .position(Position::Relative)
                .child(chrome(
                    move || data.with(|p| p.chrome),
                    move || data.with(|p| p.address.clone()),
                ))
                .child(
                    row(0.0)
                        .min_height(0.0)
                        .flex_grow(1.0)
                        .align_items(Align::Stretch)
                        .opacity(move || if data.with(|p| p.clearing) { 0.0 } else { 1.0 })
                        .child(show(
                            move || !narrow(),
                            move || {
                                col(12.0)
                                    .width(90.0)
                                    .padding(10.0)
                                    .background(move || c.get().surface)
                                    .child(text("Inbox").font_weight(600))
                                    .child(muted(|| "Drafts".into()))
                                    .child(muted(|| "Sent".into()))
                                    .child(div().flex_grow(1.0))
                                    .child(text_bound(move || data.with(|p| p.account.clone())))
                            },
                        ))
                        .child(show(
                            move || !narrow() || selected.with(Option::is_none),
                            move || {
                                col(0.0)
                                    .named("inbox-frame-list")
                                    .role(Role::ListBox)
                                    .aria_label("Threads")
                                    .track_focus(root)
                                    .focusable()
                                    .on_key_down(nav)
                                    .width(move || {
                                        if narrow() {
                                            Length::Fraction(1.0)
                                        } else {
                                            Length::Px(400.0)
                                        }
                                    })
                                    .border_right(1.0)
                                    .border_color(move || c.get().border)
                                    .min_height(0.0)
                                    .child(
                                        windowed(
                                            list,
                                            items,
                                            |t| &t.id,
                                            move |t| {
                                                let active = move || {
                                                    t.with(|t| selection.get().flatten().as_ref() == Some(&t.id))
                                                };
                                                col(4.0)
                                                    .named("inbox-frame-thread")
                                                    .role(Role::ListBoxOption)
                                                    .focusable()
                                                    .tab_stop(false)
                                                    .aria_selected(move || Some(active()))
                                                    .height(76.0)
                                                    .padding(8.0)
                                                    .border_bottom(1.0)
                                                    .border_color(move || c.get().border)
                                                    .background(move || active().then(|| c.get().fill_active))
                                                    .on_click(move |_| selection.set(Some(t.with(|t| t.id.clone()))))
                                                    .child(
                                                        row(5.0)
                                                            .justify_content(Justify::Between)
                                                            .child(
                                                                text_bound(move || t.with(|t| t.from.clone()))
                                                                    .font_weight(move || {
                                                                        if t.with(|t| t.unread) { 650 } else { 400 }
                                                                    }),
                                                            )
                                                            .child(muted(move || t.with(|t| t.time.clone()))),
                                                    )
                                                    .child(
                                                        text_bound(move || {
                                                            t.with(|t| {
                                                                format!("{} {}", t.subject, t.labels.join(" · "))
                                                            })
                                                        })
                                                        .truncate(true),
                                                    )
                                                    .child(muted(move || t.with(|t| t.snippet.clone())).truncate(true))
                                            },
                                        )
                                        .flex_grow(1.0)
                                        .min_height(0.0),
                                    )
                            },
                        ))
                        .child(show(
                            move || selected.with(Option::is_some),
                            move || {
                                col(12.0)
                                    .named("inbox-frame-reader")
                                    .flex_grow(1.0)
                                    .min_width(0.0)
                                    .overflow(Overflow::Scroll)
                                    .padding(16.0)
                                    .child(show(narrow, move || {
                                        button(
                                            "inbox-frame-back",
                                            || "Back to inbox".into(),
                                            || false,
                                            move || {
                                                selection.set(None);
                                                gui::after_layout(move || root.focus());
                                            },
                                        )
                                    }))
                                    .child(
                                        text_bound(move || {
                                            selected
                                                .with(|t| t.as_ref().map_or_else(String::new, |t| t.subject.clone()))
                                        })
                                        .text_size(24.0)
                                        .font_weight(600),
                                    )
                                    .child(show(
                                        move || data.with(|p| !p.summary.is_empty()),
                                        move || {
                                            panel(6.0)
                                                .named("inbox-frame-summary")
                                                .animation(crate::motion::fade_in(0.2))
                                                .child(text("Summary").font_weight(600))
                                                .child(text_bound(move || data.with(|p| p.summary.join("\n"))))
                                        },
                                    ))
                                    .child(slot(move || data.with(|p| p.body.clone())))
                                    .child(show(
                                        move || {
                                            data.with(|p| {
                                                p.draft.as_ref().is_some_and(|d| d.state != InboxDraftState::Sent)
                                            })
                                        },
                                        move || {
                                            let draft_source = move || {
                                                data.with(|p| {
                                                    p.draft.as_ref().map_or_else(
                                                        || (String::new(), false),
                                                        |d| (d.text.clone(), d.state == InboxDraftState::Writing),
                                                    )
                                                })
                                            };
                                            let visible =
                                                reveal_words(draft_source, std::time::Duration::from_millis(28));
                                            let ready = move || {
                                                data.with(|p| {
                                                    p.draft.as_ref().is_some_and(|d| d.state == InboxDraftState::Ready)
                                                })
                                            };
                                            panel(8.0)
                                                .named("inbox-frame-draft")
                                                .child(
                                                    text_bound(move || {
                                                        if ready() { "Draft reply" } else { "Writing reply…" }.into()
                                                    })
                                                    .font_weight(600),
                                                )
                                                .child(
                                                    gui::text_spans(move || {
                                                        reveal_spans(&draft_source().0, visible.get(), c.get().fg)
                                                    })
                                                    .opacity(move || if ready() { 1.0 } else { 0.6 }),
                                                )
                                                .child(show(ready, move || {
                                                    row(6.0).children(["Send", "Edit", "Discard"].into_iter().map(
                                                        |verb| {
                                                            button(
                                                                "inbox-frame-draft-action",
                                                                move || verb.to_owned(),
                                                                move || verb == "Send" && guard.held(),
                                                                move || {
                                                                    let cb = latest.now(|p| match verb {
                                                                        "Send" => p.on_send.clone(),
                                                                        "Edit" => p.on_edit.clone(),
                                                                        _ => p.on_discard.clone(),
                                                                    });
                                                                    if let Some(cb) = cb
                                                                        && (verb != "Send" || guard.take())
                                                                    {
                                                                        cb.call(());
                                                                    }
                                                                },
                                                            )
                                                        },
                                                    ))
                                                }))
                                        },
                                    ))
                            },
                        )),
                )
                .child(show(
                    move || toast.get(),
                    move || {
                        panel(0.0)
                            .named("inbox-frame-sent")
                            .role(Role::Status)
                            .position(Position::Absolute)
                            .bottom(12.0)
                            .left(12.0)
                            .child(text("Sent"))
                    },
                )),
        )
    })
    .into_element()
}
