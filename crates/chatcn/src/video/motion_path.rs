//! A spatial path and a CSS-style cubic timing curve with a shared preview.
use super::parts::{
    Range, VideoPoint, action, animate, at_pointer, clamp, clock_text, direction, local, narrow, panel, picture,
    positive, range, row, status, title, unit,
};
use crate::agents::parts::Latest;
use crate::observability::parts::{Mark, Sketch, sketch};
use gui::component::once::component;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use gui::{DragPhase, NamedKey, Role, Signal};
/// A stable point in frame fractions.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct MotionPathPoint {
    /// Stable identifier.
    pub id: String,
    /// The point for this record.
    pub point: VideoPoint,
}

impl MotionPathPoint {
    setters!(id: String, point: VideoPoint);
}
/// Path editor labels.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct MotionPathLabels {
    /// Display title.
    pub title: String,
    /// The add for this record.
    pub add: String,
    /// The empty for this record.
    pub empty: String,
}
impl Default for MotionPathLabels {
    fn default() -> Self {
        Self {
            title: "Motion path".into(),
            add: "Add point".into(),
            empty: "Click the frame to start the path".into(),
        }
    }
}
impl MotionPathLabels {
    setters!(title: String, add: String, empty: String);
}
/// A cubic Bézier in CSS timing-function coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EasingCurve {
    /// The x1 for this record.
    pub x1: f64,
    /// The y1 for this record.
    pub y1: f64,
    /// The x2 for this record.
    pub x2: f64,
    /// The y2 for this record.
    pub y2: f64,
}
impl Default for EasingCurve {
    fn default() -> Self {
        Self {
            x1: 0.42,
            y1: 0.0,
            x2: 0.58,
            y2: 1.0,
        }
    }
}

/// Inputs for [`motion_path`].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct MotionPathProps {
    /// The src for this configuration.
    pub src: Option<gui::ImageSource>,
    /// Alternative text.
    pub alt: String,
    /// The aspect ratio for this configuration.
    pub aspect_ratio: f64,
    /// The points for this configuration.
    pub points: Option<Vec<MotionPathPoint>>,
    /// Initial points when uncontrolled.
    pub default_points: Vec<MotionPathPoint>,
    /// Callback invoked for points change.
    pub on_points_change: Option<gui::Callback<Vec<MotionPathPoint>>>,
    /// The easing for this configuration.
    pub easing: Option<EasingCurve>,
    /// Initial easing when uncontrolled.
    pub default_easing: EasingCurve,
    /// Callback invoked for easing change.
    pub on_easing_change: Option<gui::Callback<EasingCurve>>,
    /// The duration for this configuration.
    pub duration: f64,
    /// The max points for this configuration.
    pub max_points: usize,
    /// The labels for this configuration.
    pub labels: MotionPathLabels,
    /// Whether input is disabled.
    pub disabled: bool,
    /// Locale for formatting.
    pub locale: String,
}
impl Default for MotionPathProps {
    fn default() -> Self {
        Self {
            src: Default::default(),
            alt: Default::default(),
            aspect_ratio: 16.0 / 9.0,
            points: Default::default(),
            default_points: Default::default(),
            on_points_change: Default::default(),
            easing: Default::default(),
            default_easing: Default::default(),
            on_easing_change: Default::default(),
            duration: 5.0,
            max_points: 12,
            labels: Default::default(),
            disabled: Default::default(),
            locale: Default::default(),
        }
    }
}
impl MotionPathProps {
    setters!(src: Option<gui::ImageSource>, alt: String, aspect_ratio: f64, points: Option<Vec<MotionPathPoint>>, default_points: Vec<MotionPathPoint>, easing: Option<EasingCurve>, default_easing: EasingCurve, duration: f64, max_points: usize, labels: MotionPathLabels, disabled: bool, locale: String);
    /// Set the handler.
    #[must_use]
    pub fn on_points_change(mut self, handler: impl Fn(Vec<MotionPathPoint>) + 'static) -> Self {
        self.on_points_change = Some(gui::Callback::new(handler));
        self
    }
    /// Set the handler.
    #[must_use]
    pub fn on_easing_change(mut self, handler: impl Fn(EasingCurve) + 'static) -> Self {
        self.on_easing_change = Some(gui::Callback::new(handler));
        self
    }
}
/// Build the motion path.
pub fn motion_path<M>(props: impl IntoValue<MotionPathProps, M>) -> Element {
    let props: Value<MotionPathProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let (read, set) = local(data.with_untracked(|p| p.default_points.clone()), move || {
            data.with(|p| p.points.clone())
        });
        let (easing, set_easing) = local(data.with_untracked(|p| p.default_easing), move || {
            data.with(|p| p.easing)
        });
        let points = Computed::new(read);
        let coordinates = Computed::new(move || points.with(|p| p.iter().map(|v| v.point.unit()).collect::<Vec<_>>()));
        let time = Signal::new(0.0_f64);
        let playing = Signal::new(false);
        let duration = move || positive(data.with(|p| p.duration));
        let active = Signal::new(None::<String>);
        let grabbed = Signal::new(None::<String>);
        let handle = Signal::new(None::<bool>);
        let disabled = move || data.with(|p| p.disabled);
        let stage_height = move || narrow(360.0 / clamp(data.with(|p| p.aspect_ratio), 0.4, 4.0));
        let save = move |v| set(v, latest.now(|p| p.on_points_change.clone()));
        let adjust = move |id: String, op: Option<VideoPoint>| {
            if gui::untrack(disabled) {
                return;
            }
            let mut v = points.get_untracked();
            if let Some(r) = v.iter_mut().find(|r| r.id == id) {
                if let Some(p) = op {
                    r.point = p.unit();
                } else {
                    v.retain(|r| r.id != id);
                }
                save(v);
            }
        };
        let add = move |at: Option<VideoPoint>| {
            if gui::untrack(disabled) {
                return None;
            }
            let mut v = points.get_untracked();
            if v.len() >= data.with_untracked(|p| p.max_points) {
                return None;
            }
            let id = (1..=v.len().saturating_add(1))
                .map(|i| format!("point-{i}"))
                .find(|id| !v.iter().any(|r| &r.id == id))?;
            let point = at
                .or_else(|| v.last().map(|p| p.point.offset(0.1, 0.0)))
                .unwrap_or(VideoPoint { x: 0.2, y: 0.5 });
            v.push(MotionPathPoint::default().id(id.clone()).point(point));
            active.set(Some(id.clone()));
            save(v);
            Some(id)
        };
        let curve = move |v: EasingCurve| set_easing(v.normalized(), latest.now(|p| p.on_easing_change.clone()));
        let change_handle = move |first: bool, p: VideoPoint| {
            if gui::untrack(disabled) {
                return;
            }
            let mut v = gui::untrack(easing);
            if first {
                v.x1 = p.x;
                v.y1 = p.y;
            } else {
                v.x2 = p.x;
                v.y2 = p.y;
            }
            curve(v);
        };
        let can_play = move || {
            !disabled() && !gui::environment::reduced_motion() && duration() > 0.0 && points.with(Vec::len) >= 2
        };
        let at = move || clamp(time.get(), 0.0, duration());
        animate(
            move || can_play() && playing.get(),
            move |delta| {
                let next = gui::untrack(at) + delta;
                let end = gui::untrack(duration);
                time.set(next.min(end));
                if next >= end {
                    playing.set(false);
                }
            },
        );
        let object = Computed::new(move || {
            coordinates.with(|v| sample_path(v, cubic_bezier(easing(), super::parts::ratio(at(), duration()))))
        });
        panel("motion-path")
            .child(title(move || data.with(|p| p.labels.title.clone())))
            .child(action(
                "motion-path-add",
                move || data.with(|p| p.labels.add.clone()),
                move || disabled() || points.with(Vec::len) >= data.with(|p| p.max_points),
                move || {
                    add(None);
                },
            ))
            .child(
                gui::div()
                    .named("motion-path-stage")
                    .role(Role::Group)
                    .aria_label("Motion path frame")
                    .position(Position::Relative)
                    .height(stage_height)
                    .child(picture(
                        move || data.with(|p| p.src.clone()),
                        move || data.with(|p| p.alt.clone()),
                        stage_height,
                    ))
                    .child(sketch(move || {
                        let ink = c.get().accent;
                        let points = coordinates.with(|v| {
                            (0_u8..=64)
                                .filter_map(|i| sample_path(v, f64::from(i) / 64.0))
                                .map(coords)
                                .collect()
                        });
                        let mut marks = vec![Mark::Line {
                            pts: points,
                            color: ink,
                            width: 2.0,
                            dash: None,
                        }];
                        if let Some(p) = object.get() {
                            marks.push(Mark::Dot {
                                at: coords(p),
                                r: 7.0,
                                color: ink,
                            });
                        }
                        Sketch { marks, relative: true }
                    }))
                    .on_drag(move |e| {
                        if gui::untrack(disabled) || e.on_control {
                            return;
                        }
                        let pos = at_pointer(e);
                        match e.phase {
                            DragPhase::Start => {
                                let hit = points.with_untracked(|points| {
                                    points
                                        .iter()
                                        .filter(|p| near(p.point, pos) < 0.06)
                                        .min_by(|a, b| near(a.point, pos).total_cmp(&near(b.point, pos)))
                                        .map(|p| p.id.clone())
                                });
                                grabbed.set(hit);
                                active.set(grabbed.get_untracked());
                            }
                            DragPhase::Move => {
                                if let Some(id) = grabbed.get_untracked() {
                                    gui::interact::claim_press();
                                    adjust(id, Some(pos));
                                }
                            }
                            DragPhase::End => {
                                if grabbed.with_untracked(Option::is_none) {
                                    add(Some(pos));
                                }
                                grabbed.set(None);
                            }
                            DragPhase::Cancel => grabbed.set(None),
                        }
                    }),
            )
            .child(row(5.0).flex_wrap(true).child(super::parts::keyed(
                move || points.get(),
                |p| p.id.clone(),
                move |p| {
                    let id = p.key();
                    let focus = gui::FocusHandle::new();
                    if active.with_untracked(|a| a.as_ref() == Some(&id)) {
                        gui::component::after_layout(move || focus.focus());
                    }
                    let label = move || {
                        points.with(|v| {
                            let n = v.iter().position(|x| x.id == p.key()).unwrap_or_default();
                            if n == 0 {
                                "Start: Object".into()
                            } else {
                                format!("Point {} of {}", n.saturating_add(1), v.len())
                            }
                        })
                    };
                    action("motion-path-point", label, disabled, move || active.set(Some(p.key())))
                        .track_focus(focus)
                        .on_key_down(move |e| {
                            if gui::untrack(disabled) {
                                return false;
                            }
                            let p = gui::untrack(|| p.item());
                            if e.is(NamedKey::Delete) {
                                adjust(p.id, None);
                                return true;
                            }
                            let Some((x, y)) = direction(e) else {
                                return false;
                            };
                            let step = if e.modifiers.shift { 0.05 } else { 0.01 };
                            adjust(p.id, Some(p.point.offset(x * step, y * step)));
                            true
                        })
                },
            )))
            .child(
                gui::div()
                    .named("motion-path-easing")
                    .role(Role::Image)
                    .aria_label(move || {
                        let v = easing();
                        Some(format!(
                            "Cubic Bézier {:.2}, {:.2}, {:.2}, {:.2}",
                            v.x1, v.y1, v.x2, v.y2
                        ))
                    })
                    .position(Position::Relative)
                    .height(100.0)
                    .background(move || c.get().inset)
                    .child(sketch(move || {
                        let v = easing().normalized();
                        let pt = |x, y| (narrow(x), narrow(graph_y(y)));
                        let a = pt(v.x1, v.y1);
                        let b = pt(v.x2, v.y2);
                        Sketch {
                            relative: true,
                            marks: vec![
                                Mark::Curve {
                                    from: pt(0.0, 0.0),
                                    c1: a,
                                    c2: b,
                                    to: pt(1.0, 1.0),
                                    color: c.get().accent,
                                    width: 2.0,
                                    dash: None,
                                },
                                Mark::Dot {
                                    at: a,
                                    r: 4.0,
                                    color: c.get().fg,
                                },
                                Mark::Dot {
                                    at: b,
                                    r: 4.0,
                                    color: c.get().fg,
                                },
                                Mark::Dot {
                                    at: pt(
                                        super::parts::ratio(at(), duration()),
                                        cubic_bezier(v, super::parts::ratio(at(), duration())),
                                    ),
                                    r: 5.0,
                                    color: c.get().accent,
                                },
                            ],
                        }
                    }))
                    .on_drag(move |e| {
                        if gui::untrack(disabled) {
                            return;
                        }
                        let point = at_pointer(e);
                        let v = gui::untrack(easing);
                        let p = VideoPoint {
                            x: point.x,
                            y: (1.0 - point.y) * 3.0 - 1.0,
                        };
                        match e.phase {
                            DragPhase::Start => handle.set(Some(
                                near(p, VideoPoint { x: v.x1, y: v.y1 }) <= near(p, VideoPoint { x: v.x2, y: v.y2 }),
                            )),
                            DragPhase::Move | DragPhase::End => {
                                if let Some(first) = handle.get_untracked() {
                                    if e.phase == DragPhase::Move {
                                        gui::interact::claim_press();
                                    }
                                    change_handle(first, p);
                                    if e.phase == DragPhase::End {
                                        handle.set(None);
                                    }
                                }
                            }
                            DragPhase::Cancel => handle.set(None),
                        }
                    }),
            )
            .child(row(5.0).children([true, false].map(|first| {
                let point = move || {
                    let a = easing();
                    if first {
                        VideoPoint { x: a.x1, y: a.y1 }
                    } else {
                        VideoPoint { x: a.x2, y: a.y2 }
                    }
                };
                action(
                    "motion-path-handle",
                    move || {
                        let p = point();
                        format!("Handle {} · {:.2}, {:.2}", if first { 1 } else { 2 }, p.x, p.y)
                    },
                    disabled,
                    || {},
                )
                .on_key_down(move |e| {
                    if gui::untrack(disabled) {
                        return false;
                    }
                    let Some((dx, dy)) = direction(e) else {
                        return false;
                    };
                    let step = if e.modifiers.shift { 0.05 } else { 0.01 };
                    let p = gui::untrack(point);
                    change_handle(
                        first,
                        VideoPoint {
                            x: p.x + dx * step,
                            y: p.y - dy * step,
                        },
                    );
                    true
                })
            })))
            .child(
                row(5.0).children(
                    [
                        (
                            "Linear",
                            EasingCurve {
                                x1: 0.0,
                                y1: 0.0,
                                x2: 1.0,
                                y2: 1.0,
                            },
                        ),
                        ("Ease in out", EasingCurve::default()),
                        (
                            "Ease out",
                            EasingCurve {
                                x1: 0.0,
                                y1: 0.0,
                                x2: 0.58,
                                y2: 1.0,
                            },
                        ),
                    ]
                    .map(|(label, v)| action("motion-path-preset", move || label.into(), disabled, move || curve(v))),
                ),
            )
            .child(range(
                "motion-path-time",
                || "Preview time".into(),
                at,
                move || Range::time(duration(), 0.1),
                move || clock_text(at()),
                disabled,
                move |v| {
                    playing.set(false);
                    time.set(v);
                },
            ))
            .child(action(
                "motion-path-play",
                move || if playing.get() { "Pause".into() } else { "Play".into() },
                move || !can_play(),
                move || {
                    if playing.get_untracked() {
                        playing.set(false);
                    } else {
                        if gui::untrack(at) >= gui::untrack(duration) {
                            time.set(0.0);
                        }
                        playing.set(true);
                    }
                },
            ))
            .child(status(move || {
                if points.with(Vec::is_empty) {
                    data.with(|p| p.labels.empty.clone())
                } else {
                    format!("{} path points", points.with(Vec::len))
                }
            }))
    })
    .into_element()
}

impl EasingCurve {
    fn normalized(self) -> Self {
        Self {
            x1: unit(self.x1),
            y1: clamp(self.y1, -1.0, 2.0),
            x2: unit(self.x2),
            y2: clamp(self.y2, -1.0, 2.0),
        }
    }
}
fn coords(p: VideoPoint) -> (f32, f32) {
    (narrow(p.x), narrow(p.y))
}
fn near(a: VideoPoint, b: VideoPoint) -> f64 {
    (a.x - b.x).hypot(a.y - b.y)
}
fn graph_y(y: f64) -> f64 {
    1.0 - (y + 1.0) / 3.0
}
/// Evaluate the timing curve by inverting its monotone x coordinate.
#[must_use]
pub fn cubic_bezier(curve: EasingCurve, t: f64) -> f64 {
    let v = curve.normalized();
    let t = unit(t);
    if t == 0.0 || t == 1.0 {
        return t;
    }
    let cubic = |p: f64, a: f64, b: f64| {
        let q = 1.0 - p;
        3.0 * q * q * p * a + 3.0 * q * p * p * b + p * p * p
    };
    let (mut lo, mut hi) = (0.0, 1.0);
    for _ in 0..28 {
        let mid = (lo + hi) * 0.5;
        if cubic(mid, v.x1, v.x2) < t {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    cubic((lo + hi) * 0.5, v.y1, v.y2)
}
/// Sample a Catmull–Rom spline. Permit extrapolation along its end tangents for easing overshoot.
#[must_use]
pub fn sample_path(points: &[VideoPoint], t: f64) -> Option<VideoPoint> {
    let first = *points.first()?;
    let last = points.len().saturating_sub(1);
    if last == 0 {
        return Some(first);
    }
    let t = if t.is_finite() { t } else { 0.0 };
    let position = t * crate::observability::parts::fd(last);
    let i = usize::try_from(crate::observability::parts::round_count(position.floor()))
        .unwrap_or(usize::MAX)
        .min(last.saturating_sub(1));
    let a = *points.get(i.saturating_sub(1))?;
    let b = *points.get(i)?;
    let c = *points.get(i.saturating_add(1))?;
    let d = *points.get(i.saturating_add(2).min(last))?;
    let u = position - crate::observability::parts::fd(i);
    let one = |a: f64, b: f64, c: f64, d: f64| {
        if u < 0.0 {
            return b + (c - b) * u;
        }
        if u > 1.0 {
            return c + (c - b) * (u - 1.0);
        }
        0.5 * (2.0 * b
            + (c - a) * u
            + (2.0 * a - 5.0 * b + 4.0 * c - d) * u * u
            + (3.0 * b - a - 3.0 * c + d) * u * u * u)
    };
    Some(VideoPoint {
        x: one(a.x, b.x, c.x, d.x),
        y: one(a.y, b.y, c.y, d.y),
    })
}
