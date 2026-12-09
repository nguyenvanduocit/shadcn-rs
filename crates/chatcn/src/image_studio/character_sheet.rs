//! Compare character views, pin references and regenerate failed views.

use super::studio_parts::{StudioStatus, action, button, card, checked, col, finite, picture, row, window};
use super::studio_parts::{binding, handler, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::show;
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element};
use gui::{Computed, ListState, Role, Signal, text, text_bound};

/// A character's angle or expression.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CharacterView {
    /// Stable id.
    pub id: String,
    /// View name.
    pub label: String,
    /// Category such as Angle or Expression.
    pub kind: String,
    /// Decoded view.
    pub content: Option<gui::ImageSource>,
    /// Generation state.
    pub status: StudioStatus,
    /// Failure details.
    pub error: Option<String>,
}

/// Fractions of the tile height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CharacterGuides {
    /// Eye line.
    pub eye: f32,
    /// Chin line.
    pub chin: f32,
}
fn guide_line(at: impl Fn() -> f32 + 'static) -> gui::Div {
    let c = crate::use_chatcn();
    gui::div()
        .position(Position::Absolute)
        .width(pct(100.0))
        .height(1.0)
        .top(move || pct(100.0 * finite(at(), 0.0, 1.0, 0.5)))
        .background(move || c.get().accent)
}
/// Configuration for character sheet.
#[non_exhaustive]
#[derive(Clone)]
pub struct CharacterSheetProps {
    /// Character name.
    pub name: Value<String>,
    /// Header details.
    pub meta: Option<Element>,
    /// Views in display order.
    pub views: Value<Vec<CharacterView>>,
    /// Pinned view ids.
    pub pinned: Bind<Vec<String>>,
    /// Maximum reference count.
    pub max_pinned: Value<usize>,
    /// Identity match in 0–1.
    pub consistency: Value<Option<f32>>,
    /// Retry a view.
    pub on_regenerate: Option<Callback<String>>,
    /// Eye and chin guides.
    pub guides: Value<Option<CharacterGuides>>,
    /// Disable pinning and regeneration.
    pub disabled: Value<bool>,
}

impl Default for CharacterSheetProps {
    fn default() -> Self {
        Self {
            name: Value::Fixed("Character sheet".into()),
            meta: None,
            views: Value::Fixed(Vec::new()),
            pinned: Bind::default_value(Vec::new()),
            max_pinned: Value::Fixed(4),
            consistency: Value::Fixed(None),
            on_regenerate: None,
            guides: Value::Fixed(None),
            disabled: Value::Fixed(false),
        }
    }
}

impl CharacterSheetProps {
    setters!(meta: Option<Element>);
    reactive!(name: String, views: Vec<CharacterView>, max_pinned: usize, consistency: Option<f32>, guides: Option<CharacterGuides>, disabled: bool);
    handler!(on_regenerate: String);
    binding!(pinned, Vec<String>, pinned_model, default_pinned, on_pinned_change);
}

/// Compare character views, pin references and regenerate failed views.
pub fn character_sheet(props: CharacterSheetProps) -> Element {
    component(move || {
        let pinned = use_model(props.pinned);
        let views = Computed::new(move || read(&props.views));
        let max = props.max_pinned;
        let disabled = props.disabled;
        let remaking = Signal::new(Vec::<String>::new());
        let _reset = gui::watch(
            move || views.get(),
            move |now, prior| {
                remaking.update(|ids| {
                    ids.retain(|id| now.iter().find(|v| &v.id == id) == prior.iter().find(|v| &v.id == id));
                })
            },
        );
        let consistency = Computed::new(move || read(&props.consistency));
        let c = crate::use_chatcn();
        let list = ListState::new(220.0);
        list.fit_rows(Some(524.0));
        card()
            .named("character-sheet")
            .child(text_bound(move || read(&props.name)).font_weight(600).text_size(16.0))
            .children(props.meta)
            .child(
                text_bound(move || {
                    let count = pinned.with(Vec::len).unwrap_or_default();
                    format!("{count} references pinned")
                })
                .role(Role::Status),
            )
            .child(show(
                move || consistency.with(Option::is_some),
                move || {
                    text_bound(move || {
                        format!(
                            "Identity match {:.0}%",
                            100.0 * finite(consistency.get().unwrap_or_default(), 0.0, 1.0, 0.0)
                        )
                    })
                    .role(Role::Meter)
                    .aria_value_range(move || {
                        gui::ValueRange::default()
                            .min(0.0)
                            .max(1.0)
                            .now(consistency.get().map(|v| f64::from(finite(v, 0.0, 1.0, 0.0))))
                    })
                },
            ))
            .child(show(
                move || views.with(Vec::is_empty),
                || text("No character views yet"),
            ))
            .child(window(
                &list,
                views,
                |v| &v.id,
                move |view| {
                    let max = max.clone();
                    let disabled = disabled.clone();
                    let retry_disabled = disabled.clone();
                    let regenerate = props.on_regenerate.clone();
                    let guides = props.guides.clone();
                    let selected = move || {
                        pinned
                            .with(|ids| view.with(|v| ids.contains(&v.id)))
                            .unwrap_or_default()
                    };
                    let at_limit = move || pinned.with(Vec::len).unwrap_or_default() >= read(&max);
                    col(5.0)
                        .padding(6.0)
                        .child(
                            row(6.0)
                                .child(
                                    text_bound(move || view.with(|v| format!("{} · {}", v.kind, v.label)))
                                        .flex_grow(1.0),
                                )
                                .child(
                                    button("character-sheet-pin", move || {
                                        if selected() { "Unpin".into() } else { "Pin".into() }
                                    })
                                    .aria_label(move || {
                                        Some(view.with(|v| {
                                            format!("{} {}", if selected() { "Unpin" } else { "Pin" }, v.label)
                                        }))
                                    })
                                    .aria_pressed(move || checked(selected()))
                                    .disabled({
                                        let at_limit = at_limit.clone();
                                        move || read(&disabled) || (!selected() && at_limit())
                                    })
                                    .on_click(move |_| {
                                        let id = view.with_untracked(|v| v.id.clone());
                                        if selected() {
                                            pinned.update(|ids| ids.retain(|k| k != &id));
                                        } else if !at_limit() {
                                            pinned.update(|ids| ids.push(id));
                                        }
                                    }),
                                ),
                        )
                        .child(
                            col(0.0)
                                .position(Position::Relative)
                                .border(1.0)
                                .radius(move || c.get().radius.lg)
                                .border_color(move || if selected() { c.get().accent } else { c.get().border })
                                .child(picture(
                                    move || view.with(|v| v.content.clone()),
                                    move || view.with(|v| v.label.clone()),
                                    160.0,
                                ))
                                .child(show(move || read(&guides).is_some(), {
                                    let guides = props.guides.clone();
                                    move || {
                                        let eye = guides.clone();
                                        let chin = guides.clone();
                                        gui::div()
                                            .position(Position::Absolute)
                                            .width(pct(100.0))
                                            .height(pct(100.0))
                                            .pass_through()
                                            .child(guide_line(move || read(&eye).map_or(0.35, |g| g.eye)))
                                            .child(guide_line(move || read(&chin).map_or(0.65, |g| g.chin)))
                                    }
                                })),
                        )
                        .child(show(
                            move || view.with(|v| v.status != StudioStatus::Ready),
                            move || {
                                let regen = regenerate.clone();
                                let disabled = retry_disabled.clone();
                                let available = regen.is_some();
                                col(5.0)
                                    .child(
                                        text_bound(move || {
                                            view.with(|v| v.error.clone().unwrap_or_else(|| v.status.label().into()))
                                        })
                                        .role(move || {
                                            if view.with(|v| v.status == StudioStatus::Failed) {
                                                Role::Alert
                                            } else {
                                                Role::Status
                                            }
                                        }),
                                    )
                                    .child(show(
                                        move || available && view.with(|v| v.status == StudioStatus::Failed),
                                        move || {
                                            let regen = regen.clone();
                                            let disabled = disabled.clone();
                                            action("character-sheet-retry", "Retry view", move || {
                                                let id = view.with_untracked(|v| v.id.clone());
                                                if !remaking.with_untracked(|ids| ids.contains(&id)) {
                                                    remaking.update(|ids| ids.push(id.clone()));
                                                    if let Some(f) = &regen {
                                                        f.call(id);
                                                    }
                                                }
                                            })
                                            .disabled(move || {
                                                read(&disabled)
                                                    || remaking.with(|ids| view.with(|v| ids.contains(&v.id)))
                                            })
                                        },
                                    ))
                            },
                        ))
                },
            ))
    })
    .into_element()
}
