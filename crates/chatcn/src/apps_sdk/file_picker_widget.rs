//! File picker widget for an app response.

use super::widget_skeletons::{action, card, column, heading, line, row, toggle};
use crate::agents::parts::Latest;
use crate::commerce::parts::windowed;
use gui::component::once;
use gui::component::show;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Key, NamedKey, Role, Signal};
use gui::{Computed, Element};

/// Data for the widget.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FilePickerWidgetEntry {
    /// id value.
    pub id: String,
    /// name value.
    pub name: String,
    /// kind value.
    pub kind: FilePickerWidgetKind,
    /// children value.
    pub children: Vec<FilePickerWidgetEntry>,
    /// size value.
    pub size: Option<u64>,
    /// modified value.
    pub modified: Option<String>,
    /// owner value.
    pub owner: Option<String>,
}
impl FilePickerWidgetEntry {
    setters!(id: String, name: String, kind: FilePickerWidgetKind, children: Vec<FilePickerWidgetEntry>, size: Option<u64>, modified: Option<String>, owner: Option<String>);
}
/// Options for this widget.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct FilePickerWidgetProps {
    /// entries setting.
    pub entries: Vec<FilePickerWidgetEntry>,
    /// accept setting.
    pub accept: Vec<FilePickerWidgetKind>,
    /// max setting.
    pub max: Option<usize>,
    /// default selected setting.
    pub default_selected: Vec<String>,
    /// on attach setting.
    pub on_attach: Option<Callback<Vec<FilePickerWidgetEntry>, ()>>,
    /// loading setting.
    pub loading: bool,
    /// title setting.
    pub title: String,
    /// meta setting.
    pub meta: Vec<String>,
    /// locale setting.
    pub locale: String,
    /// attach label setting.
    pub attach_label: String,
    /// loading label setting.
    pub loading_label: String,
    /// unsupported label setting.
    pub unsupported_label: String,
}
impl Default for FilePickerWidgetProps {
    fn default() -> Self {
        Self {
            entries: Default::default(),
            accept: Default::default(),
            max: Default::default(),
            default_selected: Default::default(),
            on_attach: None,
            loading: Default::default(),
            title: "Files".to_owned(),
            meta: Default::default(),
            locale: "en".to_owned(),
            attach_label: "Attach files".to_owned(),
            loading_label: "Connecting to drive".to_owned(),
            unsupported_label: "Unsupported file type".to_owned(),
        }
    }
}
impl FilePickerWidgetProps {
    setters!(entries: Vec<FilePickerWidgetEntry>, accept: Vec<FilePickerWidgetKind>, max: Option<usize>, default_selected: Vec<String>, loading: bool, title: String, meta: Vec<String>, locale: String, attach_label: String, loading_label: String, unsupported_label: String);
    /// Install the on attach handler.
    #[must_use]
    pub fn on_attach(mut self, f: impl Fn(Vec<FilePickerWidgetEntry>) + 'static) -> Self {
        self.on_attach = Some(Callback::new(f));
        self
    }
}

/// File types the host drive can expose.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FilePickerWidgetKind {
    /// Contains other entries.
    Folder,
    /// A text document.
    Document,
    /// Spreadsheet.
    Sheet,
    /// PDF document.
    Pdf,
    /// Slides.
    Slides,
    /// Image.
    Image,
    /// Video.
    Video,
    /// Audio.
    Audio,
    /// Any other file.
    #[default]
    Other,
}

/// Build the file picker widget.
pub fn file_picker_widget<M>(props: impl IntoValue<FilePickerWidgetProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let path = Signal::new(Vec::<String>::new());
        let search = Signal::new(String::new());
        let selected = Signal::new(gui::untrack(|| p.with(|p| p.default_selected.clone())));
        let attached = Signal::new(None::<Vec<FilePickerWidgetEntry>>);
        let allowed = move |entry: &FilePickerWidgetEntry| {
            entry.kind != FilePickerWidgetKind::Folder
                && p.with(|p| p.accept.is_empty() || p.accept.contains(&entry.kind))
        };
        let selected_files = Computed::new(move || {
            let selected = selected.get();
            let entries = p.with(|p| p.entries.clone());
            let mut stack = entries.iter().rev().collect::<Vec<_>>();
            let mut files = Vec::new();
            let max = p.with(|p| p.max.unwrap_or(usize::MAX));
            while let Some(item) = stack.pop() {
                if files.len() >= max {
                    break;
                }
                if item.kind == FilePickerWidgetKind::Folder {
                    stack.extend(item.children.iter().rev());
                } else if selected.contains(&item.id)
                    && allowed(item)
                    && !files.iter().any(|e: &FilePickerWidgetEntry| e.id == item.id)
                {
                    files.push(item.clone());
                }
            }
            files
        });
        let choices = move || selected_files.get();
        let folder = move || {
            let path = path.get();
            p.with(|p| {
                let mut folder = &p.entries;
                let mut names = Vec::new();
                for id in path {
                    let Some(entry) = folder
                        .iter()
                        .find(|e| e.id == id && e.kind == FilePickerWidgetKind::Folder)
                    else {
                        break;
                    };
                    names.push(entry.name.clone());
                    folder = &entry.children;
                }
                (folder.clone(), names)
            })
        };
        let visible = move || {
            let (items, _) = folder();
            let query = search.get().trim().to_lowercase();
            let mut out = if query.is_empty() {
                items
            } else {
                let mut stack = items.into_iter().rev().collect::<Vec<_>>();
                let mut matches = Vec::new();
                while let Some(mut item) = stack.pop() {
                    if item.kind == FilePickerWidgetKind::Folder {
                        stack.extend(std::mem::take(&mut item.children).into_iter().rev());
                    } else if item.name.to_lowercase().contains(&query) {
                        matches.push(item);
                    }
                }
                matches
            };
            out.sort_by(|a, b| {
                (a.kind != FilePickerWidgetKind::Folder)
                    .cmp(&(b.kind != FilePickerWidgetKind::Folder))
                    .then_with(|| a.name.cmp(&b.name))
            });
            out
        };
        let up = move || {
            let mut current = path.get_untracked();
            let _ = current.pop();
            path.set(current);
            search.set(String::new());
        };
        card("file-picker-widget")
            .child(heading(move || p.with(|p| p.title.clone())))
            .child(line(move || p.with(|p| p.meta.join(" · "))))
            .on_key_down(move |e| {
                if e.modifiers.alt && e.key == Key::Named(NamedKey::ArrowUp) {
                    up();
                    true
                } else {
                    false
                }
            })
            .child(
                show(
                    move || p.with(|p| p.loading),
                    move || {
                        super::widget_skeletons::status("file-picker-widget-loading", move || {
                            Some(p.with(|p| p.loading_label.clone()))
                        })
                    },
                )
                .or_else(move || {
                    column().child(
                        show(
                            move || attached.get().is_some(),
                            move || {
                                line(move || {
                                    let files = attached.get().unwrap_or_default();
                                    format!(
                                        "Attached: {}",
                                        files.iter().map(|e| e.name.as_str()).collect::<Vec<_>>().join(", ")
                                    )
                                })
                            },
                        )
                        .or_else(move || {
                            column()
                                .child(
                                    row()
                                        .child(action(
                                            "file-picker-widget-root",
                                            || "Drive".into(),
                                            move || {
                                                path.set(vec![]);
                                                search.set(String::new());
                                            },
                                        ))
                                        .child(line(move || folder().1.join(" / ")))
                                        .child(
                                            action("file-picker-widget-up", || "Up one folder".into(), up)
                                                .disabled(move || path.with(Vec::is_empty)),
                                        ),
                                )
                                .child(
                                    shadcn::input()
                                        .named("file-picker-widget-search")
                                        .placeholder("Search files".to_owned())
                                        .model(search),
                                )
                                .child(column().child(windowed(
                                    36.0,
                                    270.0,
                                    Computed::new(visible),
                                    |e| e.id.clone(),
                                    move |item| {
                                        let label = item;
                                        let state = item;
                                        let file =
                                            move || item.with(|entry| entry.kind != FilePickerWidgetKind::Folder);
                                        let checked =
                                            move || item.with(|entry| choices().iter().any(|file| file.id == entry.id));
                                        let click = item;
                                        toggle(
                                            "file-picker-widget-entry",
                                            move || {
                                                label.with(|e| {
                                                    if e.kind == FilePickerWidgetKind::Folder {
                                                        return format!("Folder · {}", e.name);
                                                    }
                                                    let detail = [
                                                        e.size.map(|n| format!("{n} bytes")),
                                                        e.modified.clone(),
                                                        e.owner.clone(),
                                                    ]
                                                    .into_iter()
                                                    .flatten()
                                                    .collect::<Vec<_>>()
                                                    .join(" · ");
                                                    if !allowed(e) {
                                                        format!(
                                                            "{} · {}",
                                                            e.name,
                                                            p.with(|p| p.unsupported_label.clone())
                                                        )
                                                    } else if detail.is_empty() {
                                                        e.name.clone()
                                                    } else {
                                                        format!("{} · {detail}", e.name)
                                                    }
                                                })
                                            },
                                            checked,
                                            move || {
                                                let entry = click.get_untracked();
                                                if entry.kind == FilePickerWidgetKind::Folder {
                                                    let mut current = path.get_untracked();
                                                    current.push(entry.id);
                                                    path.set(current);
                                                    search.set(String::new());
                                                } else if allowed(&entry) {
                                                    let mut current =
                                                        choices().into_iter().map(|e| e.id).collect::<Vec<_>>();
                                                    if current.contains(&entry.id) {
                                                        current.retain(|id| id != &entry.id);
                                                    } else if current.len() < p.with(|p| p.max.unwrap_or(usize::MAX)) {
                                                        current.push(entry.id);
                                                    }
                                                    selected.set(current);
                                                }
                                            },
                                        )
                                        .role(move || if file() { Role::CheckBox } else { Role::Button })
                                        .aria_checked(move || {
                                            file().then(|| {
                                                if checked() {
                                                    gui::Toggled::True
                                                } else {
                                                    gui::Toggled::False
                                                }
                                            })
                                        })
                                        .on_key_down(move |event| {
                                            if file() {
                                                event.key == Key::Named(NamedKey::Enter)
                                            } else {
                                                event.key == Key::Named(NamedKey::Space)
                                            }
                                        })
                                        .disabled(move || {
                                            state.with(|e| {
                                                e.kind != FilePickerWidgetKind::Folder
                                                    && (!allowed(e)
                                                        || (!choices().iter().any(|file| file.id == e.id)
                                                            && choices().len()
                                                                >= p.with(|p| p.max.unwrap_or(usize::MAX))))
                                            })
                                        })
                                    },
                                )))
                                .child(super::widget_skeletons::status("file-picker-widget-count", move || {
                                    let files = choices();
                                    let bytes = files
                                        .iter()
                                        .filter_map(|file| file.size)
                                        .fold(0_u64, u64::saturating_add);
                                    Some(format!("{} selected · {bytes} bytes", files.len()))
                                }))
                                .child(
                                    action(
                                        "file-picker-widget-attach",
                                        move || p.with(|p| p.attach_label.clone()),
                                        move || {
                                            let files = choices();
                                            if files.is_empty()
                                                || attached.get_untracked().is_some()
                                                || source.now(|p| p.loading)
                                            {
                                                return;
                                            }
                                            if let Some(f) = source.now(|p| p.on_attach.clone()) {
                                                attached.set(Some(files.clone()));
                                                let _ = f.call(files);
                                            }
                                        },
                                    )
                                    .disabled(move || choices().is_empty() || p.with(|p| p.on_attach.is_none())),
                                )
                        }),
                    )
                }),
            )
            .into_element()
    })
    .into_element()
}
