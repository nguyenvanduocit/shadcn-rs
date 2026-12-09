//! A windowed place list paired with a local, normalized map.
use super::b31_parts::{AppWidgetStatus, shell};
use super::location_picker::{LocationPickerBase, LocationPickerFeatureKind, LocationPickerPoint};
use super::widget_skeletons::{card, column, heading, line, row, status};
use gui::prelude::*;
use gui::{Computed, Element, FocusHandle, NamedKey, Signal};

/// A place in the unit map rectangle.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MapPlace {
    /// Stable location ID.
    pub id: String,
    /// Display name.
    pub name: String,
    /// Horizontal map coordinate from 0 through 1.
    pub x: f32,
    /// Vertical map coordinate from 0 through 1.
    pub y: f32,
    /// Place category.
    pub category: String,
    /// Short description.
    pub detail: String,
    /// Rating when known.
    pub rating: Option<f32>,
    /// Price level.
    pub price: Option<u8>,
    /// Formatted distance.
    pub distance: String,
}

#[derive(Clone, PartialEq, Eq)]
struct MapPin {
    id: String,
    name: String,
    x: u32,
    y: u32,
}
/// Place inventory, map data and selection.
#[derive(Clone)]
#[non_exhaustive]
pub struct ListMapWidgetProps {
    /// Places.
    pub places: gui::value::Value<Vec<MapPlace>>,
    /// Base.
    pub base: LocationPickerBase,
    /// You.
    pub you: Option<LocationPickerPoint>,
    /// Value.
    pub value: gui::Bind<Option<String>>,
    /// Status.
    pub status: gui::value::Value<AppWidgetStatus>,
    /// Empty.
    pub empty: String,
    /// Error.
    pub error: String,
    /// On retry.
    pub on_retry: Option<gui::Callback<()>>,
    /// Currency.
    pub currency: String,
}
impl Default for ListMapWidgetProps {
    fn default() -> Self {
        Self {
            places: gui::value::Value::Fixed(Vec::new()),
            base: Default::default(),
            you: Default::default(),
            value: Default::default(),
            status: gui::value::Value::Fixed(AppWidgetStatus::Ready),
            empty: "No places found".to_owned(),
            error: "The map did not load".to_owned(),
            on_retry: None,
            currency: "€".to_owned(),
        }
    }
}
impl ListMapWidgetProps {
    setters!(base: LocationPickerBase, you: Option<LocationPickerPoint>, empty: String, error: String, currency: String);
    /// Set the places.
    pub fn places<M>(mut self, v: impl gui::value::IntoValue<Vec<MapPlace>, M>) -> Self {
        self.places = v.into_value();
        self
    }
    /// Set the controlled or default value.
    pub fn value(mut self, v: impl Into<gui::Bind<Option<String>>>) -> Self {
        self.value = v.into();
        self
    }
    /// Set the status.
    pub fn status<M>(mut self, v: impl gui::value::IntoValue<AppWidgetStatus, M>) -> Self {
        self.status = v.into_value();
        self
    }
    /// Set the on retry callback.
    pub fn on_retry(mut self, f: impl Fn(()) + 'static) -> Self {
        self.on_retry = Some(gui::Callback::new(f));
        self
    }
}

/// Build the local map and its accessible list.
pub fn list_map_widget(props: ListMapWidgetProps) -> Element {
    gui::component::once::component(move || {
        let p = props;
        let places = Computed::new(move || crate::read(&p.places));
        let load = Computed::new(move || crate::read(&p.status));
        let model = gui::use_model(p.value);
        let value = Computed::new(move || {
            model
                .get()
                .flatten()
                .filter(|id| places.with(|places| places.iter().any(|p| &p.id == id)))
        });
        let hovered = Signal::new(None::<String>);
        let active = Signal::new(None::<String>);
        let focused_pin = Signal::new(None::<String>);
        let focus = gui::Members::<(String, FocusHandle)>::new();
        let focus_rows = focus.clone();
        let choose = move |id: String| {
            if load.get() == AppWidgetStatus::Ready && places.with(|places| places.iter().any(|p| p.id == id)) {
                model.set(if value.get_untracked().as_ref() == Some(&id) {
                    None
                } else {
                    Some(id)
                });
            }
        };
        let currency = std::rc::Rc::<str>::from(p.currency);
        let c = crate::use_chatcn();
        let viewport_width = Signal::new(0.0_f32);
        let selected = Computed::new(move || {
            value
                .get()
                .and_then(|id| places.with(|places| places.iter().find(|place| place.id == id).cloned()))
        });
        let list_state = gui::ListState::new(66.0);
        list_state.fit_rows(Some(330.0));
        let waiting = Signal::new(None::<String>);
        focus.on_laid_out(move |items| {
            if let Some(id) = waiting.get_untracked()
                && let Some((_, focus)) = items.iter().find(|(item, _)| item == &id)
            {
                waiting.set(None);
                focus.focus();
            }
        });
        let place_list = gui::virtual_each(
            &list_state,
            move || places.with(|all| u64::try_from(all.len()).unwrap_or(u64::MAX)),
            move |index| {
                places.with(|all| {
                    usize::try_from(index)
                        .ok()
                        .and_then(|index| all.get(index))
                        .map_or(index, |p| gui::key_of(&p.id))
                })
            },
            move |virtual_row| {
                let model = Computed::new(move || {
                    places.with(|all| {
                        usize::try_from(virtual_row.index())
                            .ok()
                            .and_then(|i| all.get(i))
                            .cloned()
                    })
                });
                let id = model.with_untracked(|p| p.as_ref().map_or_else(String::new, |p| p.id.clone()));
                let target = id.clone();
                let pressed = id.clone();
                let hot = id.clone();
                let click = id.clone();
                let tab = id.clone();
                let tracking = id.clone();
                let state = gui::Interaction::new();
                let _focused = gui::watch(
                    move || state.focused(),
                    move |focused, _| {
                        if *focused {
                            focused_pin.set(Some(tracking.clone()));
                        } else if focused_pin.with_untracked(|id| id.as_ref() == Some(&tracking)) {
                            focused_pin.set(None);
                        }
                    },
                );
                let currency = currency.clone();
                let f = FocusHandle::new();
                let members = focus_rows.clone();
                let description = move || {
                    model.with(|p| {
                        p.as_ref().map_or_else(String::new, |p| {
                            let rating = p
                                .rating
                                .map_or_else(|| "No rating".to_owned(), |r| format!("{r:.1} stars"));
                            let price = p.price.map_or_else(String::new, |level| {
                                format!("Price level {level} {}", currency.repeat(usize::from(level.min(5))))
                            });
                            format!("{} · {} · {rating} · {price} · {}", p.name, p.category, p.distance)
                        })
                    })
                };
                gui::div()
                    .named("list-map-place")
                    .interaction(state)
                    .role(gui::Role::Button)
                    .focusable()
                    .track_focus(f)
                    .tab_stop(move || {
                        active
                            .get()
                            .or_else(|| places.with(|all| all.first().map(|p| p.id.clone())))
                            .as_ref()
                            == Some(&tab)
                    })
                    .aria_label({
                        let description = description.clone();
                        move || Some(description())
                    })
                    .aria_pressed(move || {
                        Some(if value.get().as_ref() == Some(&pressed) {
                            gui::Toggled::True
                        } else {
                            gui::Toggled::False
                        })
                    })
                    .member(&focus_rows, (id, f))
                    .padding(10.0)
                    .min_height(48.0)
                    .border_bottom(1.0)
                    .border_color(move || c.get().border)
                    .child(heading(move || {
                        model.with(|p| p.as_ref().map_or_else(String::new, |p| p.name.clone()))
                    }))
                    .child(line(description))
                    .on_hover(move |on| hovered.set(on.then(|| hot.clone())))
                    .on_click(move |_| {
                        active.set(Some(click.clone()));
                        choose(click.clone());
                    })
                    .on_key_down(move |event| {
                        if event.is(NamedKey::Enter) || event.is(NamedKey::Space) {
                            choose(target.clone());
                            return true;
                        }
                        let up = event.is(NamedKey::ArrowUp);
                        let down = event.is(NamedKey::ArrowDown);
                        if !(up || down) {
                            return false;
                        }
                        if let Some((index, id)) = places.with(|all| {
                            let current = all.iter().position(|p| p.id == target)?;
                            let index = if up {
                                current.saturating_sub(1)
                            } else {
                                current.saturating_add(1).min(all.len().saturating_sub(1))
                            };
                            Some((index, all.get(index)?.id.clone()))
                        }) {
                            active.set(Some(id.clone()));
                            if let Some(handle) =
                                members.with(|m| m.iter().find(|(destination, _)| destination == &id).map(|(_, f)| *f))
                            {
                                handle.focus();
                            } else {
                                waiting.set(Some(id));
                                if let Ok(index) = u64::try_from(index) {
                                    list_state.scroll_into_view(index);
                                }
                            }
                        }
                        true
                    })
            },
        );
        let mut map = gui::div()
            .named("list-map-surface")
            .position(Position::Relative)
            .display(move || {
                if viewport_width.get() >= 560.0 {
                    Display::Block
                } else {
                    Display::None
                }
            })
            .flex_grow(1.0)
            .min_width(180.0)
            .height(320.0)
            .aria_hidden(true)
            .overflow(Overflow::Hidden)
            .border(1.0)
            .border_color(move || c.get().border)
            .radius(move || c.get().radius.md)
            .background(move || c.get().inset);
        for feature in p.base.features {
            let kind = feature.kind;
            let feature_name = feature.name.unwrap_or_default();
            map = map.child(
                gui::div()
                    .position(Position::Absolute)
                    .left(pct(feature.point.x / 6.0))
                    .top(pct(feature.point.y / 4.0))
                    .width(pct(feature.width / 6.0))
                    .height(pct(feature.height / 4.0))
                    .background(move || match kind {
                        LocationPickerFeatureKind::Water => c.get().status.blue.fg.opacity(0.18),
                        LocationPickerFeatureKind::Park => c.get().status.green.fg.opacity(0.16),
                        _ => c.get().border,
                    })
                    .child(gui::text(feature_name).text_size(10.0)),
            );
        }
        if let Some(you) = p.you {
            map = map.child(
                gui::div()
                    .position(Position::Absolute)
                    .left(pct(you.x * 100.0))
                    .top(pct(you.y * 100.0))
                    .child(gui::text("• You").text_size(12.0)),
            );
        }
        map = map.child(gui::component::each(
            move || {
                places.with(|all| {
                    all.iter()
                        .map(|p| MapPin {
                            id: p.id.clone(),
                            name: p.name.clone(),
                            x: p.x.to_bits(),
                            y: p.y.to_bits(),
                        })
                        .collect::<Vec<_>>()
                })
            },
            |p| p.id.clone(),
            move |place| {
                let id = place.key();
                let which = id.clone();
                gui::div()
                    .position(Position::Absolute)
                    .left(move || pct(place.with_item(|p| f32::from_bits(p.x).clamp(0.0, 1.0)) * 100.0))
                    .top(move || pct(place.with_item(|p| f32::from_bits(p.y).clamp(0.0, 1.0)) * 100.0))
                    .radius(12.0)
                    .padding(5.0)
                    .border(1.0)
                    .border_color(move || c.get().border)
                    .background(move || {
                        if hovered
                            .get()
                            .or_else(|| focused_pin.get())
                            .or_else(|| value.get())
                            .as_ref()
                            == Some(&which)
                        {
                            c.get().primary
                        } else {
                            c.get().card
                        }
                    })
                    .child(line(move || place.with_item(|p| p.name.clone())))
                    .on_click(move |_| choose(id.clone()))
            },
        ));
        let empty = p.empty;
        let content = column()
            .on_measured(move |gui::Placed { bounds, .. }| viewport_width.set(bounds.width))
            .child(gui::component::show(
                move || places.with(Vec::is_empty),
                move || {
                    line({
                        let empty = empty.clone();
                        move || empty.clone()
                    })
                },
            ))
            .child(
                row()
                    .flex_wrap(false)
                    .child(column().flex_grow(1.0).min_width(0.0).child(place_list))
                    .child(map),
            )
            .child(status("list-map-selected", move || {
                selected.with(|place| place.as_ref().map(|p| format!("Selected {}", p.name)))
            }))
            .child(gui::component::show(
                move || selected.with(Option::is_some),
                move || {
                    card("list-map-place-detail")
                        .child(heading(move || {
                            selected.with(|p| p.as_ref().map_or_else(String::new, |p| p.name.clone()))
                        }))
                        .child(line(move || {
                            selected.with(|p| p.as_ref().map_or_else(String::new, |p| p.detail.clone()))
                        }))
                },
            ));
        shell(
            "list-map-widget",
            move || load.get(),
            move || p.error.clone(),
            p.on_retry,
            content,
        )
    })
    .into_element()
}
