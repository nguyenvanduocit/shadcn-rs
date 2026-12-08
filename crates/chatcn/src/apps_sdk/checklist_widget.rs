//! Checklist widget for an app response.

use super::widget_skeletons::{action, card, column, heading, line, row, toggle};
use crate::agents::parts::Latest;
use crate::commerce::parts::windowed;
use gui::component::once;
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Key, NamedKey, Signal};
use gui::{Computed, Element};
use gui::{DragPhase, Role};

/// Data for the widget.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChecklistWidgetItem {
    /// id value.
    pub id: String,
    /// label value.
    pub label: String,
    /// detail value.
    pub detail: Option<String>,
    /// done value.
    pub done: bool,
}
impl ChecklistWidgetItem {
    setters!(id: String, label: String, detail: Option<String>, done: bool);
}
/// Options for this widget.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ChecklistWidgetProps {
    /// title setting.
    pub title: String,
    /// meta setting.
    pub meta: Vec<String>,
    /// items setting.
    pub items: Option<Vec<ChecklistWidgetItem>>,
    /// default items setting.
    pub default_items: Vec<ChecklistWidgetItem>,
    /// on items change setting.
    pub on_items_change: Option<Callback<Vec<ChecklistWidgetItem>, ()>>,
    /// reorderable setting.
    pub reorderable: bool,
    /// addable setting.
    pub addable: bool,
    /// add label setting.
    pub add_label: String,
}
impl Default for ChecklistWidgetProps {
    fn default() -> Self {
        Self {
            title: "Checklist".to_owned(),
            meta: Default::default(),
            items: Default::default(),
            default_items: Default::default(),
            on_items_change: None,
            reorderable: true,
            addable: Default::default(),
            add_label: "Add step".to_owned(),
        }
    }
}
impl ChecklistWidgetProps {
    setters!(title: String, meta: Vec<String>, items: Option<Vec<ChecklistWidgetItem>>, default_items: Vec<ChecklistWidgetItem>, reorderable: bool, addable: bool, add_label: String);
    /// Install the on items change handler.
    #[must_use]
    pub fn on_items_change(mut self, f: impl Fn(Vec<ChecklistWidgetItem>) + 'static) -> Self {
        self.on_items_change = Some(Callback::new(f));
        self
    }
}

/// Build the checklist widget.
pub fn checklist_widget<M>(props: impl IntoValue<ChecklistWidgetProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let owned = Signal::new(gui::untrack(|| p.with(|p| p.default_items.clone())));
        let draft = Signal::new(String::new());
        let announcement = Signal::new(None::<String>);
        let data = move || p.with(|p| p.items.clone()).unwrap_or_else(|| owned.get());
        let write = move |items: Vec<ChecklistWidgetItem>| {
            if source.now(|p| p.items.is_none()) {
                owned.set(items.clone());
            }
            if let Some(f) = source.now(|p| p.on_items_change.clone()) {
                let _ = f.call(items);
            }
        };
        let move_item = move |id: &str, previous: bool| {
            if !source.now(|p| p.reorderable) {
                return;
            }
            let mut items = data();
            if let Some(i) = items.iter().position(|item| item.id == id) {
                let target = if previous {
                    i.saturating_sub(1)
                } else {
                    i.saturating_add(1).min(items.len().saturating_sub(1))
                };
                if target != i {
                    let message = format!(
                        "Moved {} to position {}",
                        items.get(i).map_or("", |item| item.label.as_str()),
                        target.saturating_add(1)
                    );
                    items.swap(i, target);
                    write(items);
                    announcement.set(Some(message));
                }
            }
        };
        let next = Signal::new(0_u64);
        let add = move || {
            let label = draft.get_untracked().trim().to_owned();
            if label.is_empty() || !source.now(|p| p.addable) {
                return;
            }
            let mut list = data();
            let id = loop {
                let n = next.get_untracked();
                next.set(n.wrapping_add(1));
                let id = format!("checklist-local-{n}");
                if !list.iter().any(|item| item.id == id) {
                    break id;
                }
            };
            list.push(ChecklistWidgetItem::default().id(id).label(label));
            write(list);
            draft.set(String::new());
        };
        card("checklist-widget")
            .child(heading(move || p.with(|p| p.title.clone())))
            .child(line(move || p.with(|p| p.meta.join(" · "))))
            .child(line(move || {
                let items = data();
                format!(
                    "{} of {} complete",
                    items.iter().filter(|item| item.done).count(),
                    items.len()
                )
            }))
            .child(row().aria_hidden(true).child(each(
                data,
                |it| it.id.clone(),
                |it| {
                    let c = crate::use_chatcn();
                    gui::div().width(18.0).height(4.0).background(move || {
                        if it.with_item(|i| i.done) {
                            c.get().status.green.fg
                        } else {
                            c.get().border
                        }
                    })
                },
            )))
            .child(column().child(windowed(
                34.0,
                290.0,
                Computed::new(data),
                |it| it.id.clone(),
                move |it| {
                    let key = it;
                    let details = it;
                    let selected = it;
                    let drag_origin = Signal::new(None::<f32>);
                    row()
                        .child(
                            toggle(
                                "checklist-widget-item",
                                move || it.with(|i| i.label.clone()),
                                move || selected.with(|i| i.done),
                                move || {
                                    let mut list = data();
                                    if let Some(item) =
                                        list.iter_mut().find(|i| i.id == key.with_untracked(|it| it.id.clone()))
                                    {
                                        item.done = !item.done;
                                        write(list);
                                    }
                                },
                            )
                            .role(Role::CheckBox)
                            .aria_checked(move || {
                                Some(if selected.with(|i| i.done) {
                                    gui::Toggled::True
                                } else {
                                    gui::Toggled::False
                                })
                            })
                            .on_key_down(move |event| {
                                if !event.modifiers.alt {
                                    return false;
                                }
                                match event.key {
                                    Key::Named(NamedKey::ArrowUp) => {
                                        move_item(&key.with_untracked(|it| it.id.clone()), true)
                                    }
                                    Key::Named(NamedKey::ArrowDown) => {
                                        move_item(&key.with_untracked(|it| it.id.clone()), false)
                                    }
                                    _ => return false,
                                }
                                true
                            }),
                        )
                        .child(line(move || details.with(|i| i.detail.clone().unwrap_or_default())))
                        .child(show(
                            move || p.with(|p| p.reorderable),
                            move || {
                                action(
                                    "checklist-widget-move",
                                    move || key.with(|i| format!("Reorder {}", i.label)),
                                    || {},
                                )
                                .on_key_down(move |event| {
                                    match event.key {
                                        Key::Named(NamedKey::ArrowUp) => {
                                            move_item(&key.with_untracked(|it| it.id.clone()), true)
                                        }
                                        Key::Named(NamedKey::ArrowDown) => {
                                            move_item(&key.with_untracked(|it| it.id.clone()), false)
                                        }
                                        _ => return false,
                                    }
                                    true
                                })
                                .on_drag(move |event| match event.phase {
                                    DragPhase::Start => drag_origin.set(Some(event.y)),
                                    DragPhase::Move => {
                                        if let Some(y) = drag_origin.get_untracked()
                                            && (event.y - y).abs() > primitives::carousel::CLICK_SLOP
                                        {
                                            gui::interact::claim_press();
                                            move_item(&key.with_untracked(|it| it.id.clone()), event.y < y);
                                            drag_origin.set(Some(event.y));
                                        }
                                    }
                                    DragPhase::End | DragPhase::Cancel => drag_origin.set(None),
                                })
                            },
                        ))
                },
            )))
            .child(show(
                move || p.with(|p| p.addable),
                move || {
                    row()
                        .child(
                            shadcn::input()
                                .named("checklist-widget-draft")
                                .model(draft)
                                .map(move |field| {
                                    field.on_key_down(move |event| {
                                        if event.key == Key::Named(NamedKey::Enter) {
                                            add();
                                            true
                                        } else {
                                            false
                                        }
                                    })
                                }),
                        )
                        .child(action(
                            "checklist-widget-add",
                            move || p.with(|p| p.add_label.clone()),
                            add,
                        ))
                },
            ))
            .child(crate::agents::parts::announcer("checklist-widget-moved", move || {
                announcement.get()
            }))
            .into_element()
    })
    .into_element()
}
