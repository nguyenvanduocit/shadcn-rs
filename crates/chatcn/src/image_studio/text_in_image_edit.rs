//! Edit detected image lettering through independent, versioned line requests.

use super::generation_parts::StudioAnswer;
use super::studio_parts::{
    StudioStatus, action, button, card, checked, col, delay, finite, heading, picture_height, row,
};
use super::studio_parts::{binding, handler, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element};
use gui::{Computed, FocusHandle, Key, NamedKey, Role, Signal, TextField, text_bound};
use std::collections::BTreeMap;

/// Normalized bounds of one line.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ImageTextBounds {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
}
/// Detected image lettering.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ImageTextRegion {
    /// Stable line id.
    pub id: String,
    /// Detected or applied text.
    pub text: String,
    /// Normalized rectangle.
    pub bounds: ImageTextBounds,
    /// Rotation in degrees.
    pub angle: f32,
    /// Detected type size.
    pub font_size: Option<f32>,
    /// Optional accessible label.
    pub label: Option<String>,
    /// Writing direction.
    pub rtl: bool,
    /// Rendering status.
    pub status: StudioStatus,
    /// Model failure.
    pub error: Option<String>,
    /// Text awaiting application.
    pub pending_text: Option<String>,
}
/// Host edit request.
#[derive(Clone, Debug)]
pub struct ImageTextRequest {
    /// Original line.
    pub region: ImageTextRegion,
    /// Requested text.
    pub text: String,
    /// Deliver rendered image or failure.
    pub answer: StudioAnswer<Option<gui::ImageSource>>,
}
/// An applied line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImageTextChange {
    /// Stable line id.
    pub id: String,
    /// The text as drawn.
    pub text: String,
    /// Text before application.
    pub original: String,
}
/// Configuration for text in image edit.
#[non_exhaustive]
#[derive(Clone)]
pub struct TextInImageEditProps {
    /// Image containing the lettering.
    pub src: Value<Option<gui::ImageSource>>,
    /// Image description.
    pub alt: Value<String>,
    /// Original width.
    pub width: Value<u32>,
    /// Original height.
    pub height: Value<u32>,
    /// Frame aspect before loading.
    pub aspect_ratio: Value<f32>,
    /// Detected regions.
    pub regions: Value<Vec<ImageTextRegion>>,
    /// Text detection pending.
    pub detecting: Value<bool>,
    /// Detection announcement.
    pub detecting_label: Value<String>,
    /// Edit one detected line.
    pub on_edit: Option<Callback<ImageTextRequest>>,
    /// Report the applied line.
    pub on_region_change: Option<Callback<ImageTextChange>>,
    /// Always outline regions.
    pub show_boxes: Bind<bool>,
    /// Show line list.
    pub list: Value<bool>,
    /// Lock editing.
    pub disabled: Value<bool>,
    /// Empty state title.
    pub empty_title: Value<String>,
    /// Empty state explanation.
    pub empty_description: Value<String>,
    /// Extra content.
    pub footer: Option<Element>,
}

impl Default for TextInImageEditProps {
    fn default() -> Self {
        Self {
            src: Value::Fixed(None),
            alt: Value::Fixed(String::new()),
            width: Value::Fixed(0),
            height: Value::Fixed(0),
            aspect_ratio: Value::Fixed(1.6),
            regions: Value::Fixed(Vec::new()),
            detecting: Value::Fixed(false),
            detecting_label: Value::Fixed("Finding text".into()),
            on_edit: None,
            on_region_change: None,
            show_boxes: Bind::default_value(false),
            list: Value::Fixed(true),
            disabled: Value::Fixed(false),
            empty_title: Value::Fixed("No text found".into()),
            empty_description: Value::Fixed("Try a sharper image with visible lettering.".into()),
            footer: None,
        }
    }
}

impl TextInImageEditProps {
    setters!(footer: Option<Element>);
    reactive!(src: Option<gui::ImageSource>, alt: String, width: u32, height: u32, aspect_ratio: f32, regions: Vec<ImageTextRegion>, detecting: bool, detecting_label: String, list: bool, disabled: bool, empty_title: String, empty_description: String);
    handler!(on_edit: ImageTextRequest, on_region_change: ImageTextChange);
    binding!(
        show_boxes,
        bool,
        show_boxes_model,
        default_show_boxes,
        on_show_boxes_change
    );
}

/// Edit detected image lettering through independent, versioned line requests.
pub fn text_in_image_edit(props: TextInImageEditProps) -> Element {
    component(move || {
        let regions = Computed::new(move || read(&props.regions));
        let source = Computed::new(move || read(&props.src));
        let boxes = use_model(props.show_boxes);
        let detecting = Computed::new(move || read(&props.detecting));
        let pending = delay(move || detecting.get(), std::time::Duration::from_millis(300));
        let disabled = Computed::new(move || read(&props.disabled));
        let draft = TextField::new("");
        let target = Signal::new(None::<ImageTextRegion>);
        let return_focus = Signal::new(None::<FocusHandle>);
        let applied = Signal::new(BTreeMap::<String, (String, String)>::new());
        let rendered = Signal::new(None::<gui::ImageSource>);
        let faults = Signal::new(BTreeMap::<String, String>::new());
        let working = Signal::new(None::<(u64, String)>);
        let epoch = Signal::new(0_u64);
        let _source = gui::watch(
            move || source.get(),
            move |_, _| {
                epoch.update(|n| *n = n.saturating_add(1));
                target.set(None);
                working.set(None);
                applied.set(BTreeMap::new());
                faults.set(BTreeMap::new());
                rendered.set(None);
            },
        );
        let edit = props.on_edit;
        let can_edit = edit.is_some();
        let changed = props.on_region_change;
        let submit = Callback::new(move |()| {
            if disabled.get() || working.with(Option::is_some) || draft.edit.with_untracked(|e| e.preedit().is_some()) {
                return;
            }
            let Some(region) = target.get_untracked() else {
                return;
            };
            let value = draft.text();
            let baseline = applied
                .with_untracked(|all| {
                    all.get(&region.id)
                        .filter(|(original, _)| original == &region.text)
                        .map(|(_, text)| text.clone())
                })
                .unwrap_or_else(|| region.text.clone());
            if value == baseline || value.trim().is_empty() {
                return;
            }
            let version = epoch.get_untracked().saturating_add(1);
            epoch.set(version);
            working.set(Some((version, region.id.clone())));
            if let Some(edit) = &edit {
                let old = region.clone();
                let new = value.clone();
                let changed = changed.clone();
                edit.call(ImageTextRequest {
                    region,
                    text: value,
                    answer: StudioAnswer(Callback::new(
                        move |result: Result<Option<gui::ImageSource>, String>| {
                            if !working.is_alive()
                                || working.get_untracked().as_ref() != Some(&(version, old.id.clone()))
                            {
                                return;
                            }
                            working.set(None);
                            if !regions.with_untracked(|all| {
                                all.iter()
                                    .any(|r| r.id == old.id && r.text == old.text && r.bounds == old.bounds)
                            }) {
                                return;
                            }
                            match result {
                                Ok(src) => {
                                    faults.update(|all| {
                                        all.remove(&old.id);
                                    });
                                    applied.update(|all| {
                                        all.insert(old.id.clone(), (old.text.clone(), new.clone()));
                                    });
                                    if src.is_some() {
                                        rendered.set(src);
                                    }
                                    target.set(None);
                                    if let Some(f) = &changed {
                                        f.call(ImageTextChange {
                                            id: old.id.clone(),
                                            text: new.clone(),
                                            original: old.text.clone(),
                                        });
                                    }
                                    if let Some(focus) = return_focus.get_untracked() {
                                        focus.focus();
                                    }
                                }
                                Err(error) => faults.update(|all| {
                                    all.insert(old.id.clone(), error);
                                }),
                            }
                        },
                    )),
                });
            }
        });
        let begin = move |id: &str, focus: FocusHandle| {
            if !can_edit || disabled.get() || working.with(Option::is_some) {
                return;
            }
            if let Some(region) = regions.with_untracked(|all| all.iter().find(|r| r.id == id).cloned()) {
                let words = applied
                    .with_untracked(|all| {
                        all.get(id)
                            .filter(|(base, _)| base == &region.text)
                            .map(|(_, text)| text.clone())
                    })
                    .unwrap_or_else(|| region.text.clone());
                draft.set_text(words);
                target.set(Some(region));
                return_focus.set(Some(focus));
                draft.focus.focus();
            }
        };
        let cancel = move || {
            if working.with(Option::is_none) {
                target.set(None);
                if let Some(focus) = return_focus.get_untracked() {
                    focus.focus();
                }
            }
        };
        let c = crate::use_chatcn();
        let editor = submit.clone();
        let bounds = Computed::new(move || {
            let (w, h) = (read(&props.width), read(&props.height));
            if w > 0 && h > 0 {
                crate::observability::parts::narrow(f64::from(w) / f64::from(h))
            } else {
                read(&props.aspect_ratio)
            }
        });
        card()
            .named("text-in-image-edit")
            .child(
                row(6.0).child(heading("Image lettering")).child(
                    action("text-in-image-edit-boxes", "Show boxes", move || {
                        boxes.set(!boxes.get_untracked().unwrap_or_default())
                    })
                    .aria_pressed(move || checked(boxes.get().unwrap_or_default()))
                    .disabled(move || disabled.get()),
                ),
            )
            .child(
                col(0.0)
                    .position(Position::Relative)
                    .child(picture_height(
                        move || rendered.get().or_else(|| source.get()),
                        move || read(&props.alt),
                        move || finite(360.0 / finite(bounds.get(), 0.45, 3.0, 1.6), 144.0, 360.0, 220.0),
                    ))
                    .child(each(
                        move || regions.with(|all| all.iter().map(|r| r.id.clone()).collect()),
                        Clone::clone,
                        move |item| {
                            let id = item.key();
                            let click = id.clone();
                            let hover = Signal::new(false);
                            let focus = FocusHandle::new();
                            let found = Computed::new(move || {
                                regions
                                    .with(|all| all.iter().find(|r| r.id == id).cloned())
                                    .unwrap_or_default()
                            });
                            let region = move || found.get();
                            button("text-in-image-edit-region", String::new)
                                .position(Position::Absolute)
                                .track_focus(focus)
                                .aria_label(move || Some(region().text))
                                .disabled(move || disabled.get() || !can_edit)
                                .left(move || pct(100.0 * finite(region().bounds.x, 0.0, 1.0, 0.0)))
                                .top(move || pct(100.0 * finite(region().bounds.y, 0.0, 1.0, 0.0)))
                                .width(move || pct(100.0 * finite(region().bounds.width, 0.01, 1.0, 0.1)))
                                .height(move || pct(100.0 * finite(region().bounds.height, 0.01, 1.0, 0.1)))
                                .border(move || {
                                    if !disabled.get()
                                        && (boxes.get().unwrap_or_default() || hover.get() || focus.is_focused())
                                    {
                                        1.0
                                    } else {
                                        0.0
                                    }
                                })
                                .border_color(move || c.get().accent)
                                .on_hover(move |on| hover.set(on))
                                .on_click(move |_| begin(&click, focus))
                        },
                    )),
            )
            .child(show(
                move || pending.get(),
                move || {
                    let label = props.detecting_label.clone();
                    text_bound(move || read(&label)).role(Role::Status)
                },
            ))
            .child(show(
                move || !detecting.get() && regions.with(Vec::is_empty),
                move || {
                    let title = props.empty_title.clone();
                    let description = props.empty_description.clone();
                    col(4.0)
                        .child(text_bound(move || read(&title)).font_weight(600))
                        .child(text_bound(move || read(&description)))
                },
            ))
            .child(show(
                move || read(&props.list),
                move || {
                    col(4.0).child(each(
                        move || regions.with(|all| all.iter().map(|r| r.id.clone()).collect()),
                        Clone::clone,
                        move |item| {
                            let id = item.key();
                            let click = id.clone();
                            let focus = FocusHandle::new();
                            button("text-in-image-edit-line", move || {
                                regions.with(|all| {
                                    all.iter()
                                        .find(|r| r.id == id)
                                        .map(|r| {
                                            applied
                                                .with(|a| {
                                                    a.get(&id)
                                                        .filter(|(base, _)| base == &r.text)
                                                        .map(|(_, v)| format!("{v} · Edited"))
                                                })
                                                .unwrap_or_else(|| format!("{} · {}", r.text, r.status.label()))
                                        })
                                        .unwrap_or_default()
                                })
                            })
                            .track_focus(focus)
                            .disabled(move || disabled.get() || !can_edit)
                            .on_click(move |_| begin(&click, focus))
                        },
                    ))
                },
            ))
            .child(show(
                move || target.with(Option::is_some),
                move || {
                    let submit = submit.clone();
                    let editor = editor.clone();
                    let revert = editor.clone();
                    col(4.0)
                        .named("text-in-image-edit-editor")
                        .on_key_down(move |e| match e.key {
                            Key::Named(NamedKey::Escape) => {
                                cancel();
                                true
                            }
                            Key::Named(NamedKey::Enter) if !draft.edit.with_untracked(|e| e.preedit().is_some()) => {
                                editor.call(());
                                true
                            }
                            _ => false,
                        })
                        .child(
                            shadcn::input()
                                .field(draft)
                                .named("text-in-image-edit-input")
                                .disabled(move || disabled.get() || working.with(Option::is_some)),
                        )
                        .child(
                            text_bound(move || {
                                target
                                    .with(|r| r.as_ref().and_then(|r| faults.with(|f| f.get(&r.id).cloned())))
                                    .unwrap_or_default()
                            })
                            .role(Role::Alert),
                        )
                        .child(
                            row(4.0)
                                .child(
                                    button("text-in-image-edit-apply", move || {
                                        if working.with(Option::is_some) {
                                            "Applying…".into()
                                        } else {
                                            "Apply".into()
                                        }
                                    })
                                    .disabled(move || disabled.get() || working.with(Option::is_some))
                                    .on_click(move |_| {
                                        submit.call(());
                                    }),
                                )
                                .child(action("text-in-image-edit-cancel", "Cancel", cancel))
                                .child(show(
                                    move || {
                                        target.with(|r| {
                                            r.as_ref().is_some_and(|r| applied.with(|all| all.contains_key(&r.id)))
                                        })
                                    },
                                    {
                                        let revert = revert.clone();
                                        move || {
                                            let revert = revert.clone();
                                            action("text-in-image-edit-revert", "Revert", move || {
                                                if let Some(line) = target.get_untracked() {
                                                    draft.set_text(line.text);
                                                    revert.call(());
                                                }
                                            })
                                            .disabled(move || working.with(Option::is_some) || disabled.get())
                                        }
                                    },
                                )),
                        )
                },
            ))
            .children(props.footer)
    })
    .into_element()
}
