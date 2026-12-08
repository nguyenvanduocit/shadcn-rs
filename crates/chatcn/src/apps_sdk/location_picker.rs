//! Location picker for an app response.

use super::widget_skeletons::{action, card, column, heading, line, row, toggle};
use crate::agents::parts::Latest;
use gui::component::once;
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Callback, Key, NamedKey, Signal};
use gui::{Computed, Element};
use gui::{DragPhase, Role, div};

/// Data for the widget.
#[derive(Clone, Debug, Default)]
pub struct LocationPickerPoint {
    /// x value.
    pub x: f32,
    /// y value.
    pub y: f32,
}
impl LocationPickerPoint {
    setters!(x: f32, y: f32);
}

/// Data for the widget.
#[derive(Clone, Debug, Default)]
pub struct LocationPickerSpot {
    /// id value.
    pub id: String,
    /// name value.
    pub name: String,
    /// detail value.
    pub detail: Option<String>,
    /// x value.
    pub x: f32,
    /// y value.
    pub y: f32,
}
impl LocationPickerSpot {
    setters!(id: String, name: String, detail: Option<String>, x: f32, y: f32);
}

/// Data for the widget.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LocationPickerPosition {
    /// point value.
    pub point: LocationPickerPoint,
    /// accuracy value.
    pub accuracy: Option<f32>,
}
impl LocationPickerPosition {
    setters!(point: LocationPickerPoint, accuracy: Option<f32>);
}

/// Data for the widget.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LocationPickerDescription {
    /// title value.
    pub title: String,
    /// detail value.
    pub detail: Option<String>,
}
impl LocationPickerDescription {
    setters!(title: String, detail: Option<String>);
}

/// Data for the widget.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LocationPickerBase {
    /// features value.
    pub features: Vec<LocationPickerFeature>,
}
impl LocationPickerBase {
    setters!(features: Vec<LocationPickerFeature>);
}

/// Data for the widget.
#[derive(Clone, Debug, Default)]
pub struct LocationPickerFeature {
    /// id value.
    pub id: String,
    /// point value.
    pub point: LocationPickerPoint,
    /// width value.
    pub width: f32,
    /// height value.
    pub height: f32,
    /// kind value.
    pub kind: LocationPickerFeatureKind,
    /// name value.
    pub name: Option<String>,
}
impl LocationPickerFeature {
    setters!(id: String, point: LocationPickerPoint, width: f32, height: f32, kind: LocationPickerFeatureKind, name: Option<String>);
}
/// Options for this widget.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct LocationPickerProps {
    /// title setting.
    pub title: String,
    /// base setting.
    pub base: LocationPickerBase,
    /// spots setting.
    pub spots: Vec<LocationPickerSpot>,
    /// you setting.
    pub you: Option<LocationPickerPosition>,
    /// default center setting.
    pub default_center: Option<LocationPickerPoint>,
    /// default zoom setting.
    pub default_zoom: f32,
    /// min zoom setting.
    pub min_zoom: f32,
    /// max zoom setting.
    pub max_zoom: f32,
    /// meters per unit setting.
    pub meters_per_unit: f32,
    /// describe setting.
    pub describe: Option<Callback<(LocationPickerPoint, Option<LocationPickerSpot>), LocationPickerDescription>>,
    /// on center change setting.
    pub on_center_change: Option<Callback<(LocationPickerPoint, Option<LocationPickerSpot>), ()>>,
    /// on confirm setting.
    pub on_confirm: Option<Callback<(LocationPickerPoint, Option<LocationPickerSpot>), ()>>,
    /// height setting.
    pub height: f32,
    /// confirm label setting.
    pub confirm_label: String,
    /// change label setting.
    pub change_label: String,
}
impl Default for LocationPickerProps {
    fn default() -> Self {
        Self {
            title: "Location".to_owned(),
            base: Default::default(),
            spots: Default::default(),
            you: Default::default(),
            default_center: Default::default(),
            default_zoom: 1.0,
            min_zoom: 1.0,
            max_zoom: 3.5,
            meters_per_unit: 1.5,
            describe: None,
            on_center_change: None,
            on_confirm: None,
            height: 260.0,
            confirm_label: "Set point".to_owned(),
            change_label: "Change point".to_owned(),
        }
    }
}
impl LocationPickerProps {
    setters!(title: String, base: LocationPickerBase, spots: Vec<LocationPickerSpot>, you: Option<LocationPickerPosition>, default_center: Option<LocationPickerPoint>, default_zoom: f32, min_zoom: f32, max_zoom: f32, meters_per_unit: f32, height: f32, confirm_label: String, change_label: String);
    /// Install the describe handler.
    #[must_use]
    pub fn describe(
        mut self,
        f: impl Fn((LocationPickerPoint, Option<LocationPickerSpot>)) -> LocationPickerDescription + 'static,
    ) -> Self {
        self.describe = Some(Callback::new(f));
        self
    }
    /// Install the on center change handler.
    #[must_use]
    pub fn on_center_change(mut self, f: impl Fn((LocationPickerPoint, Option<LocationPickerSpot>)) + 'static) -> Self {
        self.on_center_change = Some(Callback::new(f));
        self
    }
    /// Install the on confirm handler.
    #[must_use]
    pub fn on_confirm(mut self, f: impl Fn((LocationPickerPoint, Option<LocationPickerSpot>)) + 'static) -> Self {
        self.on_confirm = Some(Callback::new(f));
        self
    }
}

/// Color treatment of a map feature.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LocationPickerFeatureKind {
    /// Road or street.
    #[default]
    Road,
    /// Lake, river, or ocean.
    Water,
    /// Open park.
    Park,
    /// Named landmark.
    Label,
}
fn spot_point(spot: &LocationPickerSpot) -> LocationPickerPoint {
    LocationPickerPoint { x: spot.x, y: spot.y }
}
fn distance(a: &LocationPickerPoint, b: &LocationPickerPoint) -> f32 {
    (a.x - b.x).hypot(a.y - b.y)
}

/// Build the location picker.
pub fn location_picker<M>(props: impl IntoValue<LocationPickerProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let source = Latest::new(props.clone());
        let p = Computed::new(move || crate::read(&props));

        let point = Signal::new(gui::untrack(|| {
            p.with(|p| {
                p.default_center
                    .clone()
                    .or_else(|| p.spots.first().map(spot_point))
                    .unwrap_or(LocationPickerPoint { x: 300.0, y: 200.0 })
            })
        }));
        let zoom = Signal::new(gui::untrack(|| p.with(|p| p.default_zoom)));
        let locked = Signal::new(false);
        let drag = Signal::new(None::<(f32, f32, LocationPickerPoint)>);
        let moved = Signal::new(false);
        let clamped_zoom = move || {
            p.with(|p| {
                let min = if p.min_zoom.is_finite() {
                    p.min_zoom.max(0.1)
                } else {
                    1.0
                };
                let max = if p.max_zoom.is_finite() {
                    p.max_zoom.max(min)
                } else {
                    min
                };
                let z = zoom.get();
                if z.is_finite() { z.clamp(min, max) } else { min }
            })
        };
        let nearest = move |at: &LocationPickerPoint| {
            p.with(|p| {
                p.spots
                    .iter()
                    .filter(|s| s.x.is_finite() && s.y.is_finite())
                    .min_by(|a, b| distance(at, &spot_point(a)).total_cmp(&distance(at, &spot_point(b))))
                    .cloned()
            })
        };
        let snapped = move |at: &LocationPickerPoint| {
            nearest(at).filter(|s| distance(at, &spot_point(s)) <= 24.0 / clamped_zoom())
        };
        let set = move |at: LocationPickerPoint, settle: bool| {
            if locked.get_untracked() || !at.x.is_finite() || !at.y.is_finite() {
                return;
            }
            let at = LocationPickerPoint {
                x: at.x.clamp(0.0, 600.0),
                y: at.y.clamp(0.0, 400.0),
            };
            let spot = settle.then(|| snapped(&at)).flatten();
            let at = spot.as_ref().map_or(at, spot_point);
            point.set(at.clone());
            if settle && let Some(f) = source.now(|p| p.on_center_change.clone()) {
                let _ = f.call((at, spot));
            }
        };
        let confirm = move || {
            if locked.get_untracked() {
                locked.set(false);
                return;
            }
            let point = point.get_untracked();
            let spot = snapped(&point);
            locked.set(true);
            if let Some(f) = source.now(|p| p.on_confirm.clone()) {
                let _ = f.call((point, spot));
            }
        };
        let described = Signal::new(None::<LocationPickerDescription>);
        let description = Computed::new(move || {
            let at = point.get();
            if let Some(words) = described.get() {
                return words;
            }
            let near = nearest(&at);
            if let Some(s) = snapped(&at) {
                return LocationPickerDescription {
                    title: s.name,
                    detail: s.detail,
                };
            }
            near.map_or_else(
                || LocationPickerDescription {
                    title: format!("{:.0}, {:.0}", at.x, at.y),
                    detail: None,
                },
                |s| {
                    let meters = distance(&at, &spot_point(&s)) * p.with(|p| p.meters_per_unit);
                    LocationPickerDescription {
                        title: format!("{meters:.0} m from {}", s.name),
                        detail: None,
                    }
                },
            )
        });
        let _describe = gui::watch(
            move || (point.get(), p.with(|p| p.describe.is_some())),
            move |(point, _), _| {
                let words = source
                    .now(|p| p.describe.clone())
                    .and_then(|f| f.call((point.clone(), nearest(point))));
                described.set(words);
            },
        );
        let c = crate::use_chatcn();
        let map = div()
            .named("location-picker-map")
            .position(Position::Relative)
            .overflow(Overflow::Hidden)
            .height(move || p.with(|p| p.height.max(44.0)))
            .background(move || c.get().inset)
            .role(Role::Group)
            .aria_label("Map · Arrow keys move; plus and minus zoom; Enter sets the point")
            .focusable()
            .on_key_down(move |e| {
                if e.key == Key::Named(NamedKey::Enter) {
                    confirm();
                    return true;
                }
                if locked.get_untracked() {
                    return false;
                }
                let step = (if e.modifiers.shift { 48.0 } else { 12.0 }) / clamped_zoom();
                let mut at = point.get_untracked();
                match &e.key {
                    Key::Named(NamedKey::ArrowLeft) => at.x -= step,
                    Key::Named(NamedKey::ArrowRight) => at.x += step,
                    Key::Named(NamedKey::ArrowUp) => at.y -= step,
                    Key::Named(NamedKey::ArrowDown) => at.y += step,
                    Key::Character(key) if key.as_str() == "+" || key.as_str() == "=" => {
                        zoom.set(clamped_zoom() * 1.25);
                        return true;
                    }
                    Key::Character(key) if key.as_str() == "-" => {
                        zoom.set(clamped_zoom() / 1.25);
                        return true;
                    }
                    _ => return false,
                }
                set(at, false);
                if let Some(f) = source.now(|p| p.on_center_change.clone()) {
                    let at = point.get_untracked();
                    let _ = f.call((at.clone(), snapped(&at)));
                }
                true
            })
            .on_drag(move |event| {
                if locked.get_untracked() {
                    return;
                }
                match event.phase {
                    DragPhase::Start => {
                        moved.set(false);
                        drag.set(Some((event.x, event.y, point.get_untracked())));
                    }
                    DragPhase::Move => {
                        if let Some((x, y, start)) = drag.get_untracked() {
                            let dx = event.x - x;
                            let dy = event.y - y;
                            if moved.get_untracked() || dx.hypot(dy) > primitives::carousel::CLICK_SLOP {
                                gui::interact::claim_press();
                                moved.set(true);
                                set(
                                    LocationPickerPoint {
                                        x: start.x - dx * 600.0 / event.bounds.width.max(1.0) / clamped_zoom(),
                                        y: start.y - dy * 400.0 / event.bounds.height.max(1.0) / clamped_zoom(),
                                    },
                                    false,
                                );
                            }
                        }
                    }
                    DragPhase::End => {
                        if drag.get_untracked().is_some() {
                            let mut at = point.get_untracked();
                            if !moved.get_untracked() {
                                at.x += ((event.x - event.bounds.x) / event.bounds.width.max(1.0) - 0.5) * 600.0
                                    / clamped_zoom();
                                at.y += ((event.y - event.bounds.y) / event.bounds.height.max(1.0) - 0.5) * 400.0
                                    / clamped_zoom();
                            }
                            set(at, true);
                        }
                        drag.set(None);
                    }
                    DragPhase::Cancel => {
                        if let Some((_, _, start)) = drag.get_untracked() {
                            set(start, false);
                        }
                        drag.set(None);
                    }
                }
            })
            .child(each(
                move || p.with(|p| p.base.features.clone()),
                |f| f.id.clone(),
                move |feature| {
                    let y = feature;
                    let w = feature;
                    let h = feature;
                    let paint = feature;
                    let label = feature;
                    div()
                        .position(Position::Absolute)
                        .left(move || {
                            pct(50.0 + feature.with_item(|f| f.point.x - point.with(|p| p.x)) * clamped_zoom() / 6.0)
                        })
                        .top(
                            move || pct(50.0 + y.with_item(|f| f.point.y - point.with(|p| p.y)) * clamped_zoom() / 4.0),
                        )
                        .width(move || pct(w.with_item(|f| f.width.max(0.0)) * clamped_zoom() / 6.0))
                        .height(move || pct(h.with_item(|f| f.height.max(0.0)) * clamped_zoom() / 4.0))
                        .background(move || {
                            paint.with_item(|f| match f.kind {
                                LocationPickerFeatureKind::Water => c.get().status.blue.fg,
                                LocationPickerFeatureKind::Park => c.get().status.green.fg,
                                LocationPickerFeatureKind::Road => c.get().border,
                                LocationPickerFeatureKind::Label => c.get().inset,
                            })
                        })
                        .aria_hidden(true)
                        .child(line(move || label.with_item(|f| f.name.clone().unwrap_or_default())))
                },
            ))
            .child(show(
                move || p.with(|p| p.you.is_some()),
                move || {
                    let marker = move || p.with(|p| p.you.clone().unwrap_or_default());
                    div()
                        .position(Position::Absolute)
                        .left(move || pct(50.0 + (marker().point.x - point.with(|p| p.x)) * clamped_zoom() / 6.0))
                        .top(move || pct(50.0 + (marker().point.y - point.with(|p| p.y)) * clamped_zoom() / 4.0))
                        .size(move || marker().accuracy.unwrap_or(10.0).clamp(10.0, 90.0))
                        .radius(100.0)
                        .border(2.0)
                        .border_color(move || c.get().status.blue.fg)
                        .background(move || c.get().status.blue.bg)
                        .aria_hidden(true)
                },
            ))
            .child(
                div()
                    .position(Position::Absolute)
                    .left(pct(50.0))
                    .top(pct(50.0))
                    .width(14.0)
                    .height(14.0)
                    .radius(7.0)
                    .border(2.0)
                    .border_color(move || c.get().card)
                    .background(move || {
                        if locked.get() {
                            c.get().status.green.fg
                        } else {
                            c.get().accent
                        }
                    })
                    .aria_hidden(true),
            );
        card("location-picker")
            .child(heading(move || p.with(|p| p.title.clone())))
            .child(map)
            .child(
                row()
                    .child(
                        action(
                            "location-picker-zoom-in",
                            || "Zoom in".into(),
                            move || zoom.set(clamped_zoom() * 1.25),
                        )
                        .disabled(move || locked.get()),
                    )
                    .child(
                        action(
                            "location-picker-zoom-out",
                            || "Zoom out".into(),
                            move || zoom.set(clamped_zoom() / 1.25),
                        )
                        .disabled(move || locked.get()),
                    )
                    .child(show(
                        move || p.with(|p| p.you.is_some()),
                        move || {
                            action(
                                "location-picker-locate",
                                || "My location".into(),
                                move || {
                                    if let Some(you) = p.with(|p| p.you.clone()) {
                                        set(you.point, true);
                                    }
                                },
                            )
                            .disabled(move || locked.get())
                        },
                    )),
            )
            .child(row().child(each(
                move || p.with(|p| p.spots.clone()),
                |s| s.id.clone(),
                move |item| {
                    let id = Signal::new(item.key());
                    let label = item;
                    toggle(
                        "location-picker-spot",
                        move || label.with_item(|s| s.name.clone()),
                        move || snapped(&point.get()).is_some_and(|s| s.id == id.get()),
                        move || set(spot_point(&item.item_untracked()), true),
                    )
                    .disabled(move || locked.get())
                },
            )))
            .child(
                column()
                    .child(super::widget_skeletons::status("location-picker-place", move || {
                        Some(description.with(|d| d.title.clone()))
                    }))
                    .child(line(move || description.with(|d| d.detail.clone().unwrap_or_default()))),
            )
            .child(action(
                "location-picker-confirm",
                move || {
                    p.with(|p| {
                        if locked.get() {
                            p.change_label.clone()
                        } else {
                            p.confirm_label.clone()
                        }
                    })
                },
                confirm,
            ))
            .into_element()
    })
    .into_element()
}

impl PartialEq for LocationPickerPoint {
    fn eq(&self, other: &Self) -> bool {
        self.x.to_bits() == other.x.to_bits() && self.y.to_bits() == other.y.to_bits()
    }
}

impl Eq for LocationPickerPoint {}

impl PartialEq for LocationPickerSpot {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.name == other.name
            && self.detail == other.detail
            && self.x.to_bits() == other.x.to_bits()
            && self.y.to_bits() == other.y.to_bits()
    }
}

impl Eq for LocationPickerSpot {}

impl PartialEq for LocationPickerFeature {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.point == other.point
            && self.width.to_bits() == other.width.to_bits()
            && self.height.to_bits() == other.height.to_bits()
            && self.kind == other.kind
            && self.name == other.name
    }
}

impl Eq for LocationPickerFeature {}
