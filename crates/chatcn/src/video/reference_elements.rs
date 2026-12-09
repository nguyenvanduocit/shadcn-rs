//! A windowed reference library with shot selection and editable consistency tags.
use super::parts::{OnePress, action, col, local, panel, picture, quiet, row, status, title, toggle, windowed};
use crate::agents::parts::Latest;
use gui::component::once::component;
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use gui::{NamedKey, Signal};
/// Reference category.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ReferenceKind {
    /// The character case.
    #[default]
    Character,
    /// The object case.
    Object,
    /// The scene case.
    Scene,
}
/// Training state.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ReferenceStatus {
    /// The ready case.
    #[default]
    Ready,
    /// The learning case.
    Learning,
    /// The failed case.
    Failed,
}
/// A reusable visual reference and the traits it must preserve.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct ReferenceElement {
    /// Stable identifier.
    pub id: String,
    /// The kind for this record.
    pub kind: ReferenceKind,
    /// The name for this record.
    pub name: String,
    /// The handle for this record.
    pub handle: Option<String>,
    /// The images for this record.
    pub images: Vec<gui::ImageSource>,
    /// The tags for this record.
    pub tags: Vec<String>,
    /// The status for this record.
    pub status: ReferenceStatus,
    /// Error message, if any.
    pub error: Option<String>,
}

impl ReferenceElement {
    setters!(id: String, kind: ReferenceKind, name: String, handle: Option<String>, images: Vec<gui::ImageSource>, tags: Vec<String>, status: ReferenceStatus, error: Option<String>);
}
/// Inputs for [`reference_elements`].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ReferenceElementsProps {
    /// The elements for this configuration.
    pub elements: Vec<ReferenceElement>,
    /// Callback invoked for elements change.
    pub on_elements_change: Option<gui::Callback<Vec<ReferenceElement>>>,
    /// The selected for this configuration.
    pub selected: Option<Vec<String>>,
    /// Initial selected when uncontrolled.
    pub default_selected: Vec<String>,
    /// Callback invoked for selected change.
    pub on_selected_change: Option<gui::Callback<Vec<String>>>,
    /// The max selected for this configuration.
    pub max_selected: usize,
    /// Callback invoked for add.
    pub on_add: Option<gui::Callback<ReferenceKind>>,
    /// Callback invoked for retry.
    pub on_retry: Option<gui::Callback<String>>,
    /// Whether data is loading.
    pub loading: bool,
    /// Whether input is disabled.
    pub disabled: bool,
}
impl Default for ReferenceElementsProps {
    fn default() -> Self {
        Self {
            elements: Default::default(),
            on_elements_change: Default::default(),
            selected: Default::default(),
            default_selected: Default::default(),
            on_selected_change: Default::default(),
            max_selected: 4,
            on_add: Default::default(),
            on_retry: Default::default(),
            loading: Default::default(),
            disabled: Default::default(),
        }
    }
}
impl ReferenceElementsProps {
    setters!(elements: Vec<ReferenceElement>, selected: Option<Vec<String>>, default_selected: Vec<String>, max_selected: usize, loading: bool, disabled: bool);
    /// Set the handler.
    #[must_use]
    pub fn on_elements_change(mut self, handler: impl Fn(Vec<ReferenceElement>) + 'static) -> Self {
        self.on_elements_change = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_selected_change(mut self, handler: impl Fn(Vec<String>) + 'static) -> Self {
        self.on_selected_change = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_add(mut self, handler: impl Fn(ReferenceKind) + 'static) -> Self {
        self.on_add = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_retry(mut self, handler: impl Fn(String) + 'static) -> Self {
        self.on_retry = Some(gui::Callback::new(handler));
        self
    }
}
/// Build the reference elements.
pub fn reference_elements<M>(props: impl IntoValue<ReferenceElementsProps, M>) -> Element {
    let props: Value<ReferenceElementsProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let (selection, set) = local(data.with_untracked(|p| p.default_selected.clone()), move || {
            data.with(|p| p.selected.clone())
        });
        let elements = Computed::new(move || data.with(|p| p.elements.clone()));
        let selected = Computed::new(move || {
            let ids = selection();
            let max = data.with(|p| p.max_selected);
            elements.with(|e| {
                e.iter()
                    .filter(|r| r.status == ReferenceStatus::Ready && ids.contains(&r.id))
                    .map(|r| r.id.clone())
                    .take(max)
                    .collect::<Vec<_>>()
            })
        });
        let blocked = move || data.with(|p| p.disabled || p.loading);
        let full = move || selected.with(Vec::len) >= data.with(|p| p.max_selected);
        let toggle_ref = move |id: String| {
            if gui::untrack(blocked) {
                return;
            }
            let mut next = selected.get_untracked();
            if next.contains(&id) {
                next.retain(|r| r != &id);
            } else if !gui::untrack(full)
                && elements.with_untracked(|r| r.iter().any(|r| r.id == id && r.status == ReferenceStatus::Ready))
            {
                next.push(id);
            } else {
                return;
            }
            set(next, latest.now(|p| p.on_selected_change.clone()));
        };
        panel("reference-elements")
            .child(title(|| "Reference library".into()))
            .child(status(move || {
                format!(
                    "{} of {} references in this shot",
                    selected.with(Vec::len),
                    data.with(|p| p.max_selected)
                )
            }))
            .child(show(full, move || {
                quiet(c, || "Remove a reference to make room for another.".into())
            }))
            .child(row(5.0).children(
                [ReferenceKind::Character, ReferenceKind::Object, ReferenceKind::Scene].map(|kind| {
                    show(
                        move || data.with(|p| p.on_add.is_some()),
                        move || {
                            action(
                                "reference-elements-add",
                                move || format!("Add {kind:?}"),
                                blocked,
                                move || {
                                    if let Some(f) = latest.now(|p| p.on_add.clone()) {
                                        f.call(kind);
                                    }
                                },
                            )
                        },
                    )
                }),
            ))
            .child(show(
                move || data.with(|p| p.loading),
                move || status(|| "Loading references".into()),
            ))
            .child(show(
                move || !data.with(|p| p.loading) && elements.with(Vec::is_empty),
                move || status(|| "No references yet".into()),
            ))
            .child(show(
                move || !data.with(|p| p.loading),
                move || {
                    windowed(
                        170.0,
                        460.0,
                        elements,
                        |r| r.id.clone(),
                        move |r| {
                            let id = move || r.with(|r| r.id.clone());
                            let use_it = move || selected.with(|v| v.contains(&id()));
                            let unavailable =
                                move || r.with(|r| r.status != ReferenceStatus::Ready) || full() && !use_it();
                            let tag = Signal::new(String::new());
                            let angle = Signal::new(0_usize);
                            let copier = crate::hooks::use_copy();
                            let retry = OnePress::new(move || r.with(|r| r.status));
                            let edit_tags = move |op: TagEdit| {
                                if gui::untrack(blocked) {
                                    return;
                                }
                                let mut v = elements.get_untracked();
                                let id = gui::untrack(id);
                                let Some(r) = v.iter_mut().find(|r| r.id == id) else {
                                    return;
                                };
                                match op {
                                    TagEdit::Add(s) => {
                                        let s = s.trim().trim_end_matches(',').trim();
                                        if s.is_empty() || r.tags.iter().any(|t| t == s) {
                                            return;
                                        }
                                        r.tags.push(s.into());
                                    }
                                    TagEdit::Remove(s) => r.tags.retain(|t| t != &s),
                                    TagEdit::Last => {
                                        r.tags.pop();
                                    }
                                }
                                if let Some(f) = latest.now(|p| p.on_elements_change.clone()) {
                                    f.call(v);
                                }
                            };
                            col(5.0)
                                .child(
                                    row(8.0)
                                        .child(
                                            picture(
                                                move || {
                                                    r.with(|r| {
                                                        r.images.get(angle.get()).or_else(|| r.images.first()).cloned()
                                                    })
                                                },
                                                move || r.with(|r| r.name.clone()),
                                                || 62.0,
                                            )
                                            .width(104.0),
                                        )
                                        .child(
                                            col(5.0)
                                                .child(title(move || r.with(|r| r.name.clone())))
                                                .child(toggle(
                                                    action(
                                                        "reference-elements-use",
                                                        move || r.with(|r| format!("Use {} in this shot", r.name)),
                                                        blocked,
                                                        move || {
                                                            if !gui::untrack(unavailable) {
                                                                toggle_ref(gui::untrack(id));
                                                            }
                                                        },
                                                    )
                                                    .unavailable(unavailable),
                                                    use_it,
                                                ))
                                                .child(show(
                                                    move || r.with(|r| r.images.len() > 1),
                                                    move || {
                                                        action(
                                                            "reference-elements-angle",
                                                            || "Next angle".into(),
                                                            || false,
                                                            move || {
                                                                let len = r.with_untracked(|r| r.images.len());
                                                                if len > 0 {
                                                                    angle.set(
                                                                        angle.get_untracked().saturating_add(1) % len,
                                                                    );
                                                                }
                                                            },
                                                        )
                                                    },
                                                )),
                                        ),
                                )
                                .child(show(
                                    move || r.with(|r| r.kind == ReferenceKind::Character && r.images.len() == 1),
                                    move || quiet(c, || "Add another angle for a more consistent face.".into()),
                                ))
                                .child(show(
                                    move || r.with(|r| r.handle.is_some()),
                                    move || {
                                        action(
                                            "reference-elements-copy",
                                            move || {
                                                if copier.copied() {
                                                    "Copied".into()
                                                } else {
                                                    r.with(|r| r.handle.clone().unwrap_or_default())
                                                }
                                            },
                                            || false,
                                            move || {
                                                if let Some(handle) = r.with_untracked(|r| r.handle.clone()) {
                                                    copier.copy(handle);
                                                }
                                            },
                                        )
                                    },
                                ))
                                .child(show(
                                    move || r.with(|r| r.status != ReferenceStatus::Ready),
                                    move || {
                                        status(move || {
                                            r.with(|r| match r.status {
                                                ReferenceStatus::Learning => "Learning reference".into(),
                                                ReferenceStatus::Failed => {
                                                    r.error.clone().unwrap_or_else(|| "Learning failed".into())
                                                }
                                                ReferenceStatus::Ready => String::new(),
                                            })
                                        })
                                    },
                                ))
                                .child(show(
                                    move || {
                                        r.with(|r| r.status == ReferenceStatus::Failed)
                                            && data.with(|p| p.on_retry.is_some())
                                    },
                                    move || {
                                        action(
                                            "reference-elements-retry",
                                            || "Retry".into(),
                                            blocked,
                                            move || {
                                                if let Some(f) = latest.now(|p| p.on_retry.clone()) {
                                                    retry.run(|| {
                                                        f.call(gui::untrack(id));
                                                    });
                                                }
                                            },
                                        )
                                    },
                                ))
                                .child(row(4.0).role(gui::Role::List).flex_wrap(true).child(each(
                                    move || r.with(|r| r.tags.clone()),
                                    Clone::clone,
                                    move |r| {
                                        let tag = r.key();
                                        let label = tag.clone();
                                        action(
                                            "reference-elements-remove-tag",
                                            move || label.clone(),
                                            move || blocked() || data.with(|p| p.on_elements_change.is_none()),
                                            move || edit_tags(TagEdit::Remove(tag.clone())),
                                        )
                                    },
                                )))
                                .child(show(
                                    move || data.with(|p| p.on_elements_change.is_some()),
                                    move || {
                                        shadcn::input()
                                            .model(tag)
                                            .disabled(blocked)
                                            .placeholder("Add a tag")
                                            .on_change(move |s: String| {
                                                if s.ends_with(',') {
                                                    edit_tags(TagEdit::Add(s));
                                                    tag.set(String::new());
                                                }
                                            })
                                            .map(move |i| {
                                                i.aria_label("New reference tag").on_key_down(move |e| {
                                                    if e.is(NamedKey::Enter) {
                                                        edit_tags(TagEdit::Add(tag.get_untracked()));
                                                        tag.set(String::new());
                                                        true
                                                    } else if e.is(NamedKey::Backspace)
                                                        && tag.with_untracked(String::is_empty)
                                                    {
                                                        edit_tags(TagEdit::Last);
                                                        true
                                                    } else {
                                                        false
                                                    }
                                                })
                                            })
                                    },
                                ))
                        },
                    )
                },
            ))
    })
    .into_element()
}
enum TagEdit {
    Add(String),
    Remove(String),
    Last,
}
