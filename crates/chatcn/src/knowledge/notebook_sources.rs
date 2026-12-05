//! The sources a notebook chat answers from: select all, one checkbox per source, and how to fix a failed one.

use std::collections::HashSet;

use gui::component::{each, once, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Callback, Computed, Element, Icon, Role, icon, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, CheckedState, button, checkbox};

use super::notebook_parts::{col, row};
use crate::theme::use_chatcn;

/// What a source is, which picks its glyph.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NotebookSourceKind {
    /// A PDF or other paged document.
    #[default]
    Document,
    /// A web page.
    Web,
    /// A video or recording.
    Video,
    /// An audio file.
    Audio,
    /// A note written in the notebook.
    Note,
    /// A spreadsheet or data export.
    Data,
}

impl NotebookSourceKind {
    fn glyph(self) -> Icon {
        match self {
            Self::Document => Icon::FileText,
            Self::Web => Icon::Globe,
            Self::Video => video(),
            Self::Audio => Icon::AudioLines,
            Self::Note => Icon::Pencil,
            Self::Data => Icon::Table,
        }
    }
}

glyph! {
    /// A camera: a video source.
    video, VIDEO => "video", r#"<path d="m16 13 5.223 3.482a.5.5 0 0 0 .777-.416V7.87a.5.5 0 0 0-.752-.432L16 10.5"/><rect x="2" y="6" width="14" height="12" rx="2"/>"#;
}

/// Whether a source can answer yet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum NotebookSourceStatus {
    /// Read and selectable.
    #[default]
    Ready,
    /// Still being read; not selectable.
    Processing,
    /// Could not be read; not selectable until fixed.
    Failed,
}

/// A source in the notebook.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct NotebookSource {
    /// Unique id.
    pub id: String,
    /// Title shown in the list.
    pub title: String,
    /// What it is.
    pub kind: NotebookSourceKind,
    /// Whether it can answer.
    pub status: NotebookSourceStatus,
    /// A short detail under the title (`24 pages`).
    pub meta: Option<String>,
    /// For a failed source: what went wrong and how to fix it.
    pub error: Option<String>,
}

impl NotebookSource {
    /// A ready source.
    #[must_use]
    pub fn new(id: impl Into<String>, title: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            title: title.into(),
            ..Self::default()
        }
    }
    setters!(kind: NotebookSourceKind, status: NotebookSourceStatus, meta: Option<String>, error: Option<String>);
}

/// The notebook's sources.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct NotebookSourcesProps {
    /// The sources, in list order.
    pub sources: Vec<NotebookSource>,
}

impl NotebookSourcesProps {
    setters!(sources: Vec<NotebookSource>);
}

/// The ids among `selected` that can answer now: ready sources of `sources`, in list order.
#[must_use]
pub fn notebook_answering(sources: &[NotebookSource], selected: &[String]) -> Vec<String> {
    let chosen: HashSet<&str> = selected.iter().map(String::as_str).collect();
    sources
        .iter()
        .filter(|s| s.status == NotebookSourceStatus::Ready && chosen.contains(s.id.as_str()))
        .map(|s| s.id.clone())
        .collect()
}

/// A notebook sources list being built.
#[must_use]
pub struct NotebookSources {
    props: gui::value::Value<NotebookSourcesProps>,
    selected: Bind<Vec<String>>,
    on_add: Option<Callback<()>>,
}

/// List the sources a notebook chat answers from.
pub fn notebook_sources<M>(props: impl IntoValue<NotebookSourcesProps, M>) -> NotebookSources {
    NotebookSources {
        props: props.into_value(),
        selected: Bind::default_value(Vec::new()),
        on_add: None,
    }
}

impl NotebookSources {
    /// Bind the selected ids.
    pub fn selected(mut self, model: impl Into<gui::Model<Vec<String>>>) -> Self {
        self.selected = self.selected.with_model(model);
        self
    }
    /// Show selected ids the caller keeps.
    pub fn selected_value<M>(mut self, value: impl IntoValue<Vec<String>, M>) -> Self {
        self.selected = self.selected.with_value(value);
        self
    }
    /// The ids selected at first, kept by the list.
    pub fn default_selected(mut self, ids: Vec<String>) -> Self {
        self.selected = self.selected.with_default(ids);
        self
    }
    /// Hear each selection change.
    pub fn on_selected_change(mut self, f: impl Fn(Vec<String>) + 'static) -> Self {
        self.selected = self.selected.on_change(f);
        self
    }
    /// Add the Add source button, calling `f` when pressed.
    pub fn on_add(mut self, f: impl Fn() + 'static) -> Self {
        self.on_add = Some(Callback::new(move |()| f()));
        self
    }
}

impl IntoElement for NotebookSources {
    fn into_element(self) -> Element {
        once::component(move || {
            let source = self.props.clone();
            let data = Computed::new(move || crate::read(&source));
            let model = once::use_model(self.selected.clone());
            let c = use_chatcn();
            let answering = Computed::new(move || {
                let selected = model.get().unwrap_or_default();
                data.with(|p| notebook_answering(&p.sources, &selected))
            });
            let ready = Computed::new(move || {
                data.with(|p| {
                    p.sources
                        .iter()
                        .filter(|s| s.status == NotebookSourceStatus::Ready)
                        .map(|s| s.id.clone())
                        .collect::<Vec<_>>()
                })
            });
            let on_add = self.on_add;
            let can_add = on_add.is_some();
            let add = move || {
                let on_add = on_add.clone();
                button(ButtonVariant::Outline, ButtonSize::Sm)
                    .named("notebook-sources-add")
                    .child(icon(Icon::Plus).size(14.0).aria_hidden(true))
                    .child(text("Add source"))
                    .on_click(move |_| {
                        if let Some(f) = &on_add {
                            let _called = f.call(());
                        }
                    })
            };
            let all_state = move || {
                let on = answering.with(Vec::len);
                let total = ready.with(Vec::len);
                if on == 0 {
                    CheckedState::Unchecked
                } else if on == total {
                    CheckedState::Checked
                } else {
                    CheckedState::Indeterminate
                }
            };
            col(8.0)
                .named("notebook-sources")
                .role(Role::Group)
                .aria_label("Sources")
                .min_width(0.0)
                .max_width(384.0)
                .child(
                    row(12.0)
                        .justify_content(Justify::Between)
                        .padding_x(4.0)
                        .child(
                            text("Sources")
                                .text_size(14.0)
                                .font_weight(500)
                                .text_color(move || c.get().fg),
                        )
                        .child(show(move || can_add, add)),
                )
                .child(show(
                    move || data.with(|p| p.sources.is_empty()),
                    move || {
                        text("Add PDFs, links, videos or notes. Answers only come from the sources you add.")
                            .named("notebook-sources-empty")
                            .text_size(13.0)
                            .padding(8.0)
                            .text_color(move || c.get().fg_muted)
                    },
                ))
                .child(show(
                    move || data.with(|p| !p.sources.is_empty()),
                    move || {
                        col(0.0)
                            .child(
                                row(12.0)
                                    .padding_x(8.0)
                                    .padding_y(8.0)
                                    .radius(move || c.get().radius.md)
                                    .child(
                                        checkbox()
                                            .checked(all_state)
                                            .disabled(move || ready.with(Vec::is_empty))
                                            .class(|control| {
                                                control.named("notebook-sources-all").aria_label("Select all")
                                            })
                                            .on_change(move |on: bool| {
                                                // Only the ready sources change; a selected source still
                                                // processing stays selected.
                                                let ready = ready.get_untracked();
                                                let mut next = model.get_untracked().unwrap_or_default();
                                                next.retain(|id| !ready.contains(id));
                                                if on {
                                                    next.extend(ready);
                                                }
                                                model.set(next);
                                            }),
                                    )
                                    .child(
                                        text("Select all")
                                            .flex_grow(1.0)
                                            .text_size(13.0)
                                            .font_weight(500)
                                            .text_color(move || c.get().fg),
                                    )
                                    .child(
                                        text_bound(move || {
                                            let total = data.with(|p| p.sources.len());
                                            format!("{} of {total}", answering.with(Vec::len))
                                        })
                                        .named("notebook-sources-count")
                                        .text_size(12.0)
                                        .tabular_nums(true)
                                        .text_color(move || c.get().fg_muted),
                                    ),
                            )
                            .child(each(
                                move || data.with(|p| p.sources.clone()),
                                |s| s.id.clone(),
                                move |item| source_row(item, model, answering),
                            ))
                    },
                ))
        })
        .into_element()
    }
}

fn source_row(
    item: gui::component::Row<NotebookSource, String>,
    model: once::UseModel<Vec<String>>,
    answering: Computed<Vec<String>>,
) -> gui::Div {
    let c = use_chatcn();
    let ready = move || item.with_item(|s| s.status == NotebookSourceStatus::Ready);
    row(12.0)
        .named("notebook-sources-source")
        .align_items(Align::Start)
        .padding_x(8.0)
        .padding_y(8.0)
        .radius(move || c.get().radius.md)
        .child(
            checkbox()
                .checked(move || {
                    let id = item.with_item(|s| s.id.clone());
                    if answering.with(|on| on.contains(&id)) {
                        CheckedState::Checked
                    } else {
                        CheckedState::Unchecked
                    }
                })
                .disabled(move || !ready())
                .class(move |control| {
                    control
                        .named("notebook-sources-check")
                        .margin_top(2.0)
                        .aria_label(move || Some(item.with_item(|s| s.title.clone())))
                })
                .on_change(move |on: bool| {
                    let (id, ok) = item.with_item(|s| (s.id.clone(), s.status == NotebookSourceStatus::Ready));
                    if !ok {
                        return;
                    }
                    // The full model, not only the ready part: a selected source still processing stays selected.
                    let mut next = model.get_untracked().unwrap_or_default();
                    next.retain(|other| *other != id);
                    if on {
                        next.push(id);
                    }
                    model.set(next);
                }),
        )
        .child(
            col(2.0)
                .flex_grow(1.0)
                .min_width(0.0)
                .child(
                    row(8.0)
                        .min_width(0.0)
                        .child(gui::component::dynamic_view(
                            move || item.with_item(|s| s.kind),
                            move |kind| {
                                icon(kind.glyph())
                                    .size(14.0)
                                    .aria_hidden(true)
                                    .text_color(move || c.get().fg_muted)
                            },
                        ))
                        .child(
                            text_bound(move || item.with_item(|s| s.title.clone()))
                                .text_size(13.0)
                                .truncate(true)
                                .text_color(move || if ready() { c.get().fg } else { c.get().fg_muted }),
                        ),
                )
                .child(
                    row(8.0)
                        .align_items(Align::Start)
                        .padding_left(22.0)
                        .child(show(
                            move || item.with_item(|s| s.status == NotebookSourceStatus::Processing),
                            || shadcn::spinner().size(12.0),
                        ))
                        .child(show(
                            move || item.with_item(|s| s.status == NotebookSourceStatus::Failed),
                            move || {
                                icon(Icon::CircleX)
                                    .size(12.0)
                                    .aria_hidden(true)
                                    .text_color(move || c.get().status.red.fg)
                            },
                        ))
                        .child(
                            text_bound(move || {
                                item.with_item(|s| match s.status {
                                    NotebookSourceStatus::Ready => s.meta.clone().unwrap_or_default(),
                                    NotebookSourceStatus::Processing => "Reading the source".to_owned(),
                                    NotebookSourceStatus::Failed => s.error.clone().unwrap_or_else(|| {
                                        "This source could not be read. Try adding it again.".into()
                                    }),
                                })
                            })
                            .named("notebook-sources-detail")
                            .text_size(12.0)
                            .text_color(move || {
                                if item.with_item(|s| s.status == NotebookSourceStatus::Failed) {
                                    c.get().status.red.fg
                                } else {
                                    c.get().fg_muted
                                }
                            }),
                        ),
                ),
        )
}
