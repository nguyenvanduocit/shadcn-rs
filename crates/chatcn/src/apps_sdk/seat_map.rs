//! Seat selection and keyboard exploration across aisles and taken seats.
use super::b31_parts::{AppWidgetStatus, money_minor, shell};
use super::widget_skeletons::{action, column, heading, line, row, status};
use crate::evals::scores_parts::OnePress;
use gui::prelude::*;
use gui::{Computed, Element, FocusHandle, NamedKey, Signal};
/// One seat in a cabin or venue.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SeatMapSeat {
    /// Stable seat ID.
    pub id: String,
    /// Seat label.
    pub label: String,
    /// Pricing tier ID.
    pub tier: String,
    /// Whether the seat is unavailable.
    pub taken: bool,
    /// Accessibility designation.
    pub accessible: bool,
}
/// A row with absent cells for aisles.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SeatMapRow {
    /// Row ID.
    pub id: String,
    /// Spoken row label.
    pub label: String,
    /// Seats and aisle positions.
    pub seats: Vec<Option<SeatMapSeat>>,
    /// This row is beside an exit.
    pub exit: bool,
}
/// A price category in minor units.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SeatMapTier {
    /// Category ID.
    pub id: String,
    /// Category name.
    pub label: String,
    /// Price in minor units.
    pub price: u64,
}
/// Surrounding seating plan.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SeatMapLayout {
    /// Plane cabin.
    #[default]
    Cabin,
    /// Venue looking toward the stage.
    Venue,
}
/// Host selection lifecycle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SeatMapStatus {
    /// The user can explore and select seats.
    #[default]
    Ready,
    /// The inventory is loading.
    Loading,
    /// Inventory failed.
    Error,
    /// A hold is being placed.
    Holding,
    /// A hold was placed.
    Held,
}

/// Inventory, selection and hold request.
#[derive(Clone)]
#[non_exhaustive]
pub struct SeatMapProps {
    /// Rows.
    pub rows: gui::value::Value<Vec<SeatMapRow>>,
    /// Tiers.
    pub tiers: gui::value::Value<Vec<SeatMapTier>>,
    /// Layout.
    pub layout: SeatMapLayout,
    /// Columns.
    pub columns: Vec<Option<String>>,
    /// Value.
    pub value: gui::Bind<Vec<String>>,
    /// Max.
    pub max: gui::value::Value<usize>,
    /// Holders.
    pub holders: Vec<String>,
    /// Status.
    pub status: gui::value::Value<SeatMapStatus>,
    /// On confirm.
    pub on_confirm: Option<gui::Callback<Vec<String>>>,
    /// Confirm label.
    pub confirm_label: String,
    /// Held note.
    pub held_note: gui::value::Value<String>,
    /// On retry.
    pub on_retry: Option<gui::Callback<()>>,
    /// Error.
    pub error: gui::value::Value<String>,
    /// Currency.
    pub currency: String,
    /// Locale.
    pub locale: String,
    /// Map height.
    pub map_height: f32,
    /// Disabled.
    pub disabled: gui::value::Value<bool>,
}
impl Default for SeatMapProps {
    fn default() -> Self {
        Self {
            rows: gui::value::Value::Fixed(Vec::new()),
            tiers: gui::value::Value::Fixed(Vec::new()),
            layout: Default::default(),
            columns: Default::default(),
            value: Default::default(),
            max: gui::value::Value::Fixed(1),
            holders: Default::default(),
            status: gui::value::Value::Fixed(SeatMapStatus::Ready),
            on_confirm: None,
            confirm_label: "Hold seats".to_owned(),
            held_note: gui::value::Value::Fixed("Seats held".to_owned()),
            on_retry: None,
            error: gui::value::Value::Fixed("Seats unavailable".to_owned()),
            currency: "EUR".to_owned(),
            locale: "en-GB".to_owned(),
            map_height: 350.0,
            disabled: gui::value::Value::Fixed(false),
        }
    }
}
impl SeatMapProps {
    setters!(layout: SeatMapLayout, columns: Vec<Option<String>>, holders: Vec<String>, confirm_label: String, currency: String, locale: String, map_height: f32);
    /// Set the rows.
    pub fn rows<M>(mut self, v: impl gui::value::IntoValue<Vec<SeatMapRow>, M>) -> Self {
        self.rows = v.into_value();
        self
    }
    /// Set the tiers.
    pub fn tiers<M>(mut self, v: impl gui::value::IntoValue<Vec<SeatMapTier>, M>) -> Self {
        self.tiers = v.into_value();
        self
    }
    /// Set the controlled or default value.
    pub fn value(mut self, v: impl Into<gui::Bind<Vec<String>>>) -> Self {
        self.value = v.into();
        self
    }
    /// Set the max.
    pub fn max<M>(mut self, v: impl gui::value::IntoValue<usize, M>) -> Self {
        self.max = v.into_value();
        self
    }
    /// Set the status.
    pub fn status<M>(mut self, v: impl gui::value::IntoValue<SeatMapStatus, M>) -> Self {
        self.status = v.into_value();
        self
    }
    /// Set the on confirm callback.
    pub fn on_confirm(mut self, f: impl Fn(Vec<String>) + 'static) -> Self {
        self.on_confirm = Some(gui::Callback::new(f));
        self
    }
    /// Set the held note.
    pub fn held_note<M>(mut self, v: impl gui::value::IntoValue<String, M>) -> Self {
        self.held_note = v.into_value();
        self
    }
    /// Set the on retry callback.
    pub fn on_retry(mut self, f: impl Fn(()) + 'static) -> Self {
        self.on_retry = Some(gui::Callback::new(f));
        self
    }
    /// Set the error.
    pub fn error<M>(mut self, v: impl gui::value::IntoValue<String, M>) -> Self {
        self.error = v.into_value();
        self
    }
    /// Set the disabled.
    pub fn disabled<M>(mut self, v: impl gui::value::IntoValue<bool, M>) -> Self {
        self.disabled = v.into_value();
        self
    }
}

fn neighbor(rows: &[SeatMapRow], id: &str, key: NamedKey, rtl: bool) -> Option<String> {
    let (r, c) = rows.iter().enumerate().find_map(|(r, row)| {
        row.seats
            .iter()
            .position(|seat| seat.as_ref().is_some_and(|s| s.id == id))
            .map(|c| (r, c))
    })?;
    let row = rows.get(r)?;
    let next = match key {
        NamedKey::Home => row.seats.iter().flatten().next(),
        NamedKey::End => row.seats.iter().rev().flatten().next(),
        NamedKey::ArrowLeft | NamedKey::ArrowRight => {
            let previous = (key == NamedKey::ArrowLeft) != rtl;
            if previous {
                row.seats.iter().take(c).rev().flatten().next()
            } else {
                row.seats.iter().skip(c.saturating_add(1)).flatten().next()
            }
        }
        NamedKey::ArrowUp | NamedKey::ArrowDown => {
            let mut rows: Box<dyn Iterator<Item = &SeatMapRow>> = if key == NamedKey::ArrowUp {
                Box::new(rows.iter().take(r).rev())
            } else {
                Box::new(rows.iter().skip(r.saturating_add(1)))
            };
            rows.find_map(|row| {
                row.seats
                    .iter()
                    .enumerate()
                    .filter_map(|(at, seat)| seat.as_ref().map(|seat| (at.abs_diff(c), seat)))
                    .min_by_key(|(distance, _)| *distance)
                    .map(|(_, seat)| seat)
            })
        }
        _ => None,
    };
    next.map(|s| s.id.clone())
}
/// Build a keyed seat grid.
pub fn seat_map(props: SeatMapProps) -> Element {
    gui::component::once::component(move || {
        let p = props;
        let rows = Computed::new(move || crate::read(&p.rows));
        let tiers = Computed::new(move || crate::read(&p.tiers));
        let stage = Computed::new(move || crate::read(&p.status));
        let max = Computed::new(move || crate::read(&p.max));
        let model = gui::use_model(p.value);
        let focused = Signal::new(None::<String>);
        let members = gui::Members::<(String, FocusHandle)>::new();
        let notice = Signal::new(None::<String>);
        let gate = OnePress::new(move || stage.get());
        let disabled = move || crate::read(&p.disabled);
        let disabled = Computed::new(disabled);
        let can_pick = move || !disabled.get() && !gate.held() && stage.get() == SeatMapStatus::Ready;
        let selected = Computed::new(move || {
            let mut current = model.get().unwrap_or_default();
            current.retain(|id| {
                rows.with(|rows| {
                    rows.iter()
                        .flat_map(|row| row.seats.iter().flatten())
                        .any(|seat| &seat.id == id && (!seat.taken || stage.get() == SeatMapStatus::Held))
                })
            });
            let mut seen = std::collections::BTreeSet::new();
            current.retain(|id| seen.insert(id.clone()));
            current
        });
        let pick = move |id: String| {
            if !can_pick()
                || !rows.with(|rows| {
                    rows.iter()
                        .flat_map(|row| row.seats.iter().flatten())
                        .any(|s| s.id == id && !s.taken)
                })
            {
                return;
            }
            let mut next = selected.get_untracked();
            if next.contains(&id) {
                next.retain(|seat| seat != &id);
            } else if max.get() == 1 {
                next = vec![id];
            } else if next.len() < max.get() {
                next.push(id);
            } else {
                notice.set(Some("Remove a selected seat before adding another.".to_owned()));
                return;
            }
            notice.set(None);
            model.set(next);
        };
        let first = Computed::new(move || {
            rows.with(|r| {
                r.iter()
                    .flat_map(|r| r.seats.iter().flatten())
                    .next()
                    .map(|s| s.id.clone())
            })
        });
        let c = crate::use_chatcn();
        let direction = primitives::use_direction(None);
        let currency = std::rc::Rc::<str>::from(p.currency);
        let locale = std::rc::Rc::<str>::from(p.locale);
        let cost = move |n| money_minor(n, &currency, &locale);
        let map_cost = cost.clone();
        let state = gui::ListState::new(43.0);
        state.fit_rows(Some(p.map_height));
        let waiting = Signal::new(None::<String>);
        let member_keys = members.clone();
        members.on_laid_out(move |members| {
            if let Some(id) = waiting.get_untracked()
                && let Some((_, focus)) = members.iter().find(|(seat, _)| seat == &id)
            {
                waiting.set(None);
                focus.focus();
            }
        });
        let grid = gui::virtual_each(
            &state,
            move || rows.with(|all| u64::try_from(all.len()).unwrap_or(u64::MAX)),
            move |index| {
                rows.with(|rows| {
                    usize::try_from(index)
                        .ok()
                        .and_then(|i| rows.get(i))
                        .map_or(index, |row| gui::key_of(&row.id))
                })
            },
            move |virtual_row| {
                let member_keys = member_keys.clone();
                let recorded = virtual_row;
                let row_data = Computed::new(move || {
                    rows.with(|rows| {
                        usize::try_from(recorded.index())
                            .ok()
                            .and_then(|i| rows.get(i))
                            .cloned()
                    })
                });
                let cost = map_cost.clone();
                row()
                    .role(gui::Role::Row)
                    .align_items(Align::Center)
                    .child(line(move || {
                        row_data.with(|row| {
                            row.as_ref().map_or_else(String::new, |r| {
                                if r.exit {
                                    format!("Exit · {}", r.label)
                                } else {
                                    r.label.clone()
                                }
                            })
                        })
                    }))
                    .child(gui::component::each(
                        move || {
                            row_data.with(|row| {
                                row.as_ref()
                                    .map_or_else(Vec::new, |r| r.seats.iter().cloned().enumerate().collect())
                            })
                        },
                        |(index, seat)| {
                            seat.as_ref()
                                .map_or_else(|| format!("aisle:{index}"), |seat| format!("seat:{}", seat.id))
                        },
                        move |cell| {
                            let Some(id) = cell.key().strip_prefix("seat:").map(str::to_owned) else {
                                return gui::div().width(20.0).height(32.0).aria_hidden(true);
                            };
                            let focus = FocusHandle::new();
                            let nav_members = member_keys.clone();
                            let press = id.clone();
                            let nav = id.clone();
                            let chosen = id.clone();
                            let tab = id.clone();
                            let member = id;
                            let cost = cost.clone();
                            let spoken = move || {
                                cell.with_item(|(_, seat)| {
                                    seat.as_ref().map_or_else(String::new, |seat| {
                                        let rate = tiers.with(|tiers| {
                                            tiers.iter().find(|tier| tier.id == seat.tier).map_or_else(
                                                || "Price unavailable".to_owned(),
                                                |tier| format!("{} · {}", tier.label, cost(tier.price)),
                                            )
                                        });
                                        format!(
                                            "{} · {rate} · {}{}",
                                            seat.label,
                                            if seat.taken { "Taken" } else { "Available" },
                                            if seat.accessible { " · Accessible" } else { "" }
                                        )
                                    })
                                })
                            };
                            let choice = std::rc::Rc::new(move || selected.with(|all| all.contains(&chosen)));
                            let choice_pressed = choice.clone();
                            let choice_border = choice.clone();
                            let speak = spoken.clone();
                            gui::div()
                                .named("seat-map-seat")
                                .role(gui::Role::GridCell)
                                .focusable()
                                .track_focus(focus)
                                .tab_stop(move || focused.get().or_else(|| first.get()).as_ref() == Some(&tab))
                                .aria_label(move || Some(speak()))
                                .aria_selected(move || Some(choice()))
                                .aria_pressed(move || {
                                    Some(if choice_pressed() {
                                        gui::Toggled::True
                                    } else {
                                        gui::Toggled::False
                                    })
                                })
                                .member(&member_keys, (member, focus))
                                .width(36.0)
                                .height(34.0)
                                .border(1.0)
                                .border_color(move || {
                                    if choice_border() {
                                        c.get().primary
                                    } else {
                                        c.get().border
                                    }
                                })
                                .radius(move || c.get().radius.sm)
                                .padding(4.0)
                                .with_interaction(|node, i| {
                                    node.ring(move || i.focus_visible().then(|| Ring::new(2.0, c.get().primary)))
                                })
                                .child(line(move || {
                                    cell.with_item(|(_, seat)| {
                                        seat.as_ref().map_or_else(String::new, |seat| {
                                            format!("{}{}", if seat.taken { "╱ " } else { "" }, seat.label)
                                        })
                                    })
                                }))
                                .on_click(move |_| {
                                    focused.set(Some(press.clone()));
                                    notice.set(Some(spoken()));
                                    pick(press.clone());
                                })
                                .on_key_down(move |event| {
                                    if event.is(NamedKey::Space) || event.is(NamedKey::Enter) {
                                        pick(nav.clone());
                                        return true;
                                    }
                                    let gui::Key::Named(key) = event.key else {
                                        return false;
                                    };
                                    let Some(target) =
                                        rows.with(|rows| neighbor(rows, &nav, key, direction.get() == Direction::Rtl))
                                    else {
                                        return false;
                                    };
                                    focused.set(Some(target.clone()));
                                    if let Some(handle) = nav_members.with(|members| {
                                        members.iter().find(|(id, _)| id == &target).map(|(_, handle)| *handle)
                                    }) {
                                        handle.focus();
                                    } else if let Some(index) = rows.with(|rows| {
                                        rows.iter()
                                            .position(|r| r.seats.iter().flatten().any(|seat| seat.id == target))
                                    }) {
                                        waiting.set(Some(target));
                                        if let Ok(index) = u64::try_from(index) {
                                            state.scroll_into_view(index);
                                        }
                                    }
                                    true
                                })
                        },
                    ))
            },
        )
        .role(gui::Role::Grid)
        .aria_label("Seat map");
        let selected_cost = cost.clone();
        let holders = p.holders;
        let summary = move || {
            selected.with(|ids| {
                let total = ids.iter().try_fold(0_u64, |total, id| {
                    let tier = rows.with(|rows| {
                        rows.iter()
                            .flat_map(|r| r.seats.iter().flatten())
                            .find(|s| &s.id == id)
                            .map(|s| s.tier.clone())
                    })?;
                    let price = tiers.with(|tiers| tiers.iter().find(|t| t.id == tier).map(|t| t.price))?;
                    total.checked_add(price)
                });
                let seats = ids
                    .iter()
                    .enumerate()
                    .map(|(index, id)| {
                        holders
                            .get(index)
                            .map_or_else(|| id.clone(), |name| format!("{id} · {name}"))
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                format!(
                    "{seats} · {}",
                    total.map_or_else(|| "Price unavailable".to_owned(), &selected_cost)
                )
            })
        };
        let held = Computed::new(move || crate::read(&p.held_note));
        let mut view = column()
            .child(heading(move || {
                if p.layout == SeatMapLayout::Cabin {
                    "Cabin"
                } else {
                    "Stage"
                }
                .to_owned()
            }))
            .child(
                row().children(
                    p.columns
                        .into_iter()
                        .map(|label| gui::text(label.unwrap_or_default()).width(36.0)),
                ),
            )
            .child(grid)
            .child(row().child(gui::component::each(
                move || tiers.get(),
                |tier| tier.id.clone(),
                move |tier| {
                    let cost = cost.clone();
                    line(move || tier.with_item(|t| format!("{} · {}", t.label, cost(t.price))))
                },
            )))
            .child(status("seat-map-status", move || match stage.get() {
                SeatMapStatus::Holding => Some("Holding seats…".to_owned()),
                SeatMapStatus::Held => Some(held.get()),
                _ => notice.get(),
            }))
            .child(
                gui::div()
                    .named("seat-map-summary")
                    .aria_live(gui::Live::Polite)
                    .child(line(summary)),
            );
        if let Some(confirm) = p.on_confirm {
            view = view.child(
                action(
                    "seat-map-confirm",
                    move || p.confirm_label.clone(),
                    move || {
                        let ids = selected.get_untracked();
                        if can_pick() && !ids.is_empty() && ids.len() <= max.get() && gate.take() {
                            confirm.call(ids);
                        }
                    },
                )
                .disabled(move || !can_pick() || selected.with(Vec::is_empty) || selected.with(Vec::len) > max.get()),
            );
        }
        let error = Computed::new(move || crate::read(&p.error));
        shell(
            "seat-map",
            move || match stage.get() {
                SeatMapStatus::Loading => AppWidgetStatus::Loading,
                SeatMapStatus::Error => AppWidgetStatus::Error,
                _ => AppWidgetStatus::Ready,
            },
            move || error.get(),
            p.on_retry,
            view,
        )
    })
    .into_element()
}
