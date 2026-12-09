//! Route draw interaction.

use super::run_check::{column, note, phase, pointer_motion};
use gui::component::each;
use gui::component::once;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Computed, Element};
use gui::{Role, Signal, div, text_bound};
use std::time::Duration;

#[derive(Clone, Debug, Default, PartialEq)]
/// A named stop on the 100 by 62 route surface.
pub struct RouteStop {
    /// Stable stop id.
    pub id: String,
    /// Name of the stop.
    pub label: String,
    /// Horizontal map coordinate.
    pub x: f32,
    /// Vertical map coordinate.
    pub y: f32,
}
impl RouteStop {
    /// Create a route stop.
    pub fn new(id: impl Into<String>, label: impl Into<String>, x: f32, y: f32) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            x,
            y,
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
struct RoutePoint {
    id: String,
    label: String,
    x: f32,
    y: f32,
    along: f32,
}
impl Eq for RoutePoint {}
fn route_points(stops: &[RouteStop]) -> Vec<RoutePoint> {
    let mut points: Vec<RoutePoint> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for stop in stops {
        if !stop.x.is_finite() || !stop.y.is_finite() || !seen.insert(stop.id.as_str()) {
            continue;
        }
        let x = stop.x.clamp(0.0, 100.0);
        let y = stop.y.clamp(0.0, 62.0);
        let along = points
            .last()
            .map_or(0.0, |prev| prev.along + (x - prev.x).hypot(y - prev.y));
        points.push(RoutePoint {
            id: stop.id.clone(),
            label: stop.label.clone(),
            x,
            y,
            along,
        });
    }
    points
}

/// Configuration and current data.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub struct RouteDrawProps {
    /// stops setting.
    pub stops: Vec<RouteStop>,
    /// planned setting.
    pub planned: bool,
    /// eta setting.
    pub eta: f64,
    /// distance setting.
    pub distance: f64,
}
impl Default for RouteDrawProps {
    fn default() -> Self {
        Self {
            stops: Default::default(),
            planned: Default::default(),
            eta: Default::default(),
            distance: Default::default(),
        }
    }
}
impl RouteDrawProps {
    setters!(stops: Vec<RouteStop>, planned: bool, eta: f64, distance: f64);
}

/// Build the route draw.
pub fn route_draw<M>(props: impl IntoValue<RouteDrawProps, M>) -> Element {
    let props = props.into_value();
    once::component(move || {
        let p = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let extent = Signal::new((300.0_f32, 186.0_f32));
        let path = Computed::new(move || p.with(|x| route_points(&x.stops)));
        let state = move || p.with(|x| x.planned);
        let (at, tick) = phase(
            move || (state(), path.get()),
            Duration::from_millis(1520),
            |_, next| next.0 && !next.1.is_empty(),
        );
        let progress = move || {
            if !state() {
                0.0
            } else {
                at.get().filter(|_| !crate::motion::reduced()).map_or(1.0, |at| {
                    (tick.get().saturating_sub(at).as_secs_f32() / 1.20).clamp(0.0, 1.0)
                })
            }
        };
        let reach = move || path.with(|v| v.last().map_or(0.0, |p| p.along)) * progress();
        let map = crate::data::parts::canvas(move || {
            let (w, h) = extent.get();
            let t = c.get();
            let project = |point: &RoutePoint| (point.x * w / 100.0, point.y * h / 62.0);
            let mut shapes = vec![gui::Path::rect(0.0, 0.0, w, h).fill(t.inset)];
            for (a, b, y) in [(0.0, 1.0, 0.24), (0.0, 1.0, 0.63), (0.26, 0.9, 0.82)] {
                shapes.push(crate::data::parts::stroke(
                    gui::Path::builder()
                        .move_to(w * a, h * y)
                        .quad_to(w * 0.56, h * (y - 0.20), w * b, h * (y + 0.08)),
                    t.border,
                    2.0,
                    None,
                ));
            }
            if !state() {
                return shapes;
            }
            path.with(|pts| {
                let Some(first) = pts.first() else {
                    return;
                };
                let (x, y) = project(first);
                let mut line = gui::Path::builder().move_to(x, y);
                let end = reach();
                for (a, b) in pts.iter().zip(pts.iter().skip(1)) {
                    if end < a.along {
                        break;
                    }
                    let (x, y) = project(a);
                    let (u, v) = project(b);
                    let length = b.along - a.along;
                    let amount = if length > f32::EPSILON {
                        ((end - a.along) / length).clamp(0.0, 1.0)
                    } else {
                        1.0
                    };
                    line = line.line_to(x + (u - x) * amount, y + (v - y) * amount);
                }
                shapes.push(crate::data::parts::stroke(line, t.accent, 3.0, None));
            });
            shapes
        });
        column()
            .named("route-draw")
            .child(
                div()
                    .named("route-draw-map")
                    .position(Position::Relative)
                    .overflow(Overflow::Hidden)
                    .width(pct(100.0))
                    .height(186.0)
                    .min_width(180.0)
                    .radius(move || c.get().radius.lg)
                    .on_measured(move |gui::Placed { bounds: b, .. }| extent.set((b.width, b.height)))
                    .child(map.width(pct(100.0)).height(186.0).aria_hidden(true))
                    .child(each(
                        move || {
                            if !state() {
                                return Vec::new();
                            }
                            let end = reach();
                            path.with(|v| v.iter().take_while(|pt| pt.along <= end).cloned().collect::<Vec<_>>())
                        },
                        |pt| pt.id.clone(),
                        move |point| {
                            div()
                                .named("route-draw-stop")
                                .position(Position::Absolute)
                                .left(move || pct(point.with_item(|p| p.x).clamp(3.0, 86.0)))
                                .top(move || pct((point.with_item(|p| p.y) / 62.0 * 100.0).clamp(1.0, 86.0)))
                                .padding_x(5.0)
                                .padding_y(2.0)
                                .radius(move || c.get().radius.sm)
                                .background(move || c.get().card)
                                .border(1.0)
                                .border_color(move || c.get().accent)
                                .animation(move || pointer_motion().then(|| crate::motion::enter(0.32)))
                                .child(
                                    text_bound(move || point.with_item(|p| p.label.clone()))
                                        .font_weight(550)
                                        .text_size(11.0),
                                )
                        },
                    )),
            )
            .child(
                note(move || {
                    if !state() {
                        return "Planning route".into();
                    }
                    if path.with(Vec::is_empty) {
                        return "No route stops".into();
                    }
                    if progress() < 1.0 {
                        return "Drawing route".into();
                    }
                    p.with(|x| {
                        match (
                            x.eta.is_finite() && x.eta >= 0.0,
                            x.distance.is_finite() && x.distance >= 0.0,
                        ) {
                            (true, true) => format!("{:.0} min · {:.1} km", x.eta, x.distance),
                            (true, false) => format!("{:.0} min · Distance unavailable", x.eta),
                            (false, true) => format!("Travel time unavailable · {:.1} km", x.distance),
                            (false, false) => "Travel time and distance unavailable".into(),
                        }
                    })
                })
                .named("route-draw-summary")
                .role(Role::Status)
                .aria_live(gui::Live::Polite),
            )
            .into_element()
    })
    .into_element()
}
