//! Dust delete interaction.

use super::run_check::{button, column, icon_mark, note, pointer_motion, row};
use gui::component::once;
use gui::component::{dynamic_view, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Icon, Role, Signal, div, text_bound};
use std::{collections::BTreeMap, time::Duration};

#[derive(Clone, Debug, Default, PartialEq)]
/// An item that can be moved to Trash.
pub struct DustDeleteItem {
    /// Stable identity.
    pub id: String,
    /// File name.
    pub name: String,
    /// Secondary metadata.
    pub detail: Option<String>,
    /// File type glyph.
    pub icon: Option<gui::Icon>,
    /// Particle colour.
    pub tint: Option<gui::Color>,
    /// Byte size.
    pub size: Option<u64>,
}
impl DustDeleteItem {
    /// Create a named item with an id.
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            ..Self::default()
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
struct DustPending {
    revision: u64,
    until: Duration,
    item: DustDeleteItem,
    committed: bool,
}
fn particles(elapsed: f32, ink: gui::Color, backwards: bool) -> Vec<gui::Figure> {
    (0_u16..112)
        .filter_map(|i| {
            let x = f32::from(i % 28) * 7.0 + 10.0;
            let y = f32::from(i / 28) * 7.0 + 37.0;
            let start = (1.0 - x / 210.0) * 0.62;
            let time = if backwards { 1.4 - elapsed } else { elapsed };
            if time < start {
                return None;
            }
            let t = ((time - start) / (1.4 - start)).clamp(0.0, 1.0);
            let lift = (std::f32::consts::PI * t).sin() * (12.0 + f32::from(i % 13));
            let x = x + (225.0 - x) * t;
            let y = y + (16.0 - y) * t - lift;
            Some(gui::Path::rect(x, y, 2.0, 2.0).fill(ink.opacity(1.0 - t)))
        })
        .collect()
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct DustDeleteProps {
    /// items setting.
    pub items: Vec<DustDeleteItem>,
    /// on delete setting.
    pub on_delete: Option<gui::Callback<String>>,
    /// title setting.
    pub title: String,
    /// on open trash setting.
    pub on_open_trash: Option<gui::Callback<()>>,
    /// trash count setting.
    pub trash_count: u64,
    /// undo ms setting.
    pub undo_ms: u64,
}
impl Default for DustDeleteProps {
    fn default() -> Self {
        Self {
            items: Default::default(),
            on_delete: None,
            title: "Knowledge".into(),
            on_open_trash: None,
            trash_count: Default::default(),
            undo_ms: 6000,
        }
    }
}
impl DustDeleteProps {
    setters!(items: Vec<DustDeleteItem>, title: String, trash_count: u64, undo_ms: u64);
    /// Install the on delete callback.
    #[must_use]
    pub fn on_delete(mut self, f: impl Fn(String) + 'static) -> Self {
        self.on_delete = Some(gui::Callback::new(f));
        self
    }
    /// Install the on open trash callback.
    #[must_use]
    pub fn on_open_trash(mut self, f: impl Fn() + 'static) -> Self {
        self.on_open_trash = Some(gui::Callback::new(move |()| f()));
        self
    }
}

/// Build the dust delete.
pub fn dust_delete<M>(props: impl IntoValue<DustDeleteProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = crate::agents::parts::Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let items = Computed::new(move || {
            p.with(|p| {
                let mut seen = std::collections::HashSet::new();
                p.items
                    .iter()
                    .rev()
                    .filter(|x| seen.insert(x.id.as_str()))
                    .cloned()
                    .collect::<Vec<_>>()
                    .into_iter()
                    .rev()
                    .collect::<Vec<_>>()
            })
        });
        let gone = Signal::new(BTreeMap::<String, DustPending>::new());
        let next = Signal::new(0_u64);
        let focus_next = Signal::new(None::<String>);
        let root_focus = gui::FocusHandle::new();
        let scope = gui::Scope::new();
        let _prune = gui::watch(
            move || items.get(),
            move |items, _| {
                gone.update(|gone| gone.retain(|id, _| items.iter().any(|x| x.id == *id)));
            },
        );
        let rows = Computed::new(move || {
            items.with(|items| {
                gone.with(|gone| {
                    items
                        .iter()
                        .filter(|x| !gone.contains_key(&x.id))
                        .cloned()
                        .collect::<Vec<_>>()
                })
            })
        });
        let most_recent = move || {
            gone.with(|v| {
                v.iter()
                    .filter(|(_, x)| !x.committed)
                    .max_by_key(|(_, x)| x.revision)
                    .map(|(id, x)| (id.clone(), x.clone()))
            })
        };
        let dust = Signal::new(None::<(u64, Option<gui::Color>, bool)>);
        let motion = crate::generative_ui::parts::Timer::scoped();
        let paint = move |revision, tint, backwards| {
            if pointer_motion() {
                dust.set(Some((revision, tint, backwards)));
                motion.start(Duration::from_millis(1400), move || dust.set(None));
            }
        };
        let animate_delete = paint.clone();
        let erase = move |item: DustDeleteItem| {
            if gone.with_untracked(|m| m.contains_key(&item.id))
                || source.now(|p| p.on_delete.is_none() || !p.items.iter().any(|x| x.id == item.id))
            {
                return;
            }
            let revision = next.get_untracked().wrapping_add(1);
            next.set(revision);
            let flight = if pointer_motion() {
                Duration::from_millis(1400)
            } else {
                Duration::ZERO
            };
            let span = flight.saturating_add(Duration::from_millis(source.now(|p| p.undo_ms)));
            let until = gui::clock::current_time().saturating_add(span);
            if gui::focus::modality() == gui::focus::Modality::Keyboard {
                let neighbor = rows.with(|rows| {
                    let at = rows.iter().position(|x| x.id == item.id)?;
                    rows.get(at.saturating_add(1))
                        .or_else(|| at.checked_sub(1).and_then(|i| rows.get(i)))
                        .map(|x| x.id.clone())
                });
                if neighbor.is_none() {
                    root_focus.focus();
                }
                focus_next.set(neighbor);
            }
            gone.update(|m| {
                m.insert(
                    item.id.clone(),
                    DustPending {
                        revision,
                        until,
                        item: item.clone(),
                        committed: false,
                    },
                );
            });
            animate_delete(revision, item.tint, false);
            scope.run(move || {
                let _ = gui::clock::after(span, move || {
                    let valid = gone
                        .with_untracked(|m| m.get(&item.id).is_some_and(|p| p.revision == revision && !p.committed));
                    if !valid {
                        return;
                    }
                    gone.update(|m| {
                        if let Some(row) = m.get_mut(&item.id) {
                            row.committed = true;
                        }
                    });
                    if let Some(f) = source.now(|p| {
                        p.items
                            .iter()
                            .any(|x| x.id == item.id)
                            .then(|| p.on_delete.clone())
                            .flatten()
                    }) {
                        let _ = f.call(item.id.clone());
                    }
                });
            });
        };
        let (start, tick) = super::run_check::phase(
            move || dust.get(),
            Duration::from_millis(1400),
            |_, next| next.is_some(),
        );
        let undo = move || {
            if let Some((id, entry)) = most_recent()
                && gui::clock::current_time() < entry.until
                && source.now(|p| p.items.iter().any(|x| x.id == id))
            {
                gone.update(|m| {
                    m.remove(&id);
                });
                paint(entry.revision, entry.item.tint, true);
            }
        };
        column()
            .named("dust-delete")
            .position(Position::Relative)
            .overflow(Overflow::Hidden)
            .padding(12.0)
            .border(1.0)
            .border_color(move || c.get().border)
            .radius(move || c.get().radius.lg)
            .child(
                row()
                    .child(
                        text_bound(move || p.with(|p| p.title.clone()))
                            .font_weight(650)
                            .flex_grow(1.0),
                    )
                    .child(
                        button(
                            "dust-delete-trash",
                            move || {
                                p.with(|p| {
                                    let committed = gone.with(|m| m.values().filter(|item| !item.committed).count());
                                    format!(
                                        "Trash · {}",
                                        p.trash_count
                                            .saturating_add(u64::try_from(committed).unwrap_or(u64::MAX))
                                    )
                                })
                            },
                            move || {
                                if let Some(f) = source.now(|p| p.on_open_trash.clone()) {
                                    let _ = f.call(());
                                }
                            },
                        )
                        .track_focus(root_focus)
                        .unavailable(move || p.with(|p| p.on_open_trash.is_none()))
                        .child(icon_mark(Icon::Trash2, 15.0)),
                    ),
            )
            .child(note(move || {
                rows.with(|rows| {
                    let sum = rows.iter().filter_map(|x| x.size).fold(0_u64, u64::saturating_add);
                    format!("{} items · {}", rows.len(), crate::content::format_size(sum))
                })
            }))
            .child(crate::commerce::parts::windowed(
                52.0,
                312.0,
                rows,
                |item| item.id.clone(),
                move |item| {
                    let focus = gui::FocusHandle::new();
                    let request = move || focus_next.with(|x| item.with(|item| x.as_ref() == Some(&item.id)));
                    gui::component::on_mounted(move || {
                        if request() {
                            focus.focus();
                            focus_next.set(None);
                        }
                    });
                    let _focus = gui::watch(request, move |requested, _| {
                        if *requested {
                            focus.focus();
                            focus_next.set(None);
                        }
                    });
                    let action = erase.clone();
                    row()
                        .named("dust-delete-row")
                        .height(52.0)
                        .padding_x(8.0)
                        .border_bottom(1.0)
                        .border_color(move || c.get().border)
                        .child(dynamic_view(
                            move || item.with(|p| p.icon),
                            |mark| icon_mark(mark.unwrap_or(Icon::FileText), 16.0),
                        ))
                        .child(
                            column()
                                .flex_grow(1.0)
                                .gap(0.0)
                                .child(text_bound(move || item.with(|p| p.name.clone())).font_weight(550))
                                .child(note(move || {
                                    item.with(|p| {
                                        p.detail
                                            .clone()
                                            .or_else(|| p.size.map(crate::content::format_size))
                                            .unwrap_or_default()
                                    })
                                })),
                        )
                        .child(
                            button("dust-delete-delete", || "Delete".into(), move || action(item.get()))
                                .aria_label(move || item.with(|p| format!("Delete {}", p.name)))
                                .track_focus(focus)
                                .unavailable(move || p.with(|p| p.on_delete.is_none())),
                        )
                },
            ))
            .child(show(
                move || most_recent().is_some(),
                move || {
                    let undo = undo.clone();
                    row()
                        .child(
                            note(move || {
                                most_recent()
                                    .map_or_else(String::new, |(_, x)| format!("Moved {} to Trash", x.item.name))
                            })
                            .role(Role::Status)
                            .aria_live(gui::Live::Polite),
                        )
                        .child(button("dust-delete-undo", || "Undo".into(), undo))
                },
            ))
            .child(show(
                move || dust.get().is_some() && !crate::motion::reduced(),
                move || {
                    div()
                        .position(Position::Absolute)
                        .width(240.0)
                        .height(78.0)
                        .right(12.0)
                        .top(8.0)
                        .inert(true)
                        .aria_hidden(true)
                        .child(
                            crate::data::parts::canvas(move || {
                                let elapsed = start.get().map_or(0.0, |t| tick.get().saturating_sub(t).as_secs_f32());
                                let (tint, backwards) = dust.with(|x| x.as_ref().map_or((None, false), |x| (x.1, x.2)));
                                particles(elapsed, tint.unwrap_or_else(|| c.get().fg_muted), backwards)
                            })
                            .width(240.0)
                            .height(78.0),
                        )
                },
            ))
            .into_element()
    })
    .into_element()
}
