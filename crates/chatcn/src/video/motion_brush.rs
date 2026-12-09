//! Paint motion masks and edit per-region displacement in frame coordinates.
use super::parts::{
    Range, VideoPoint, action, at_pointer, clamp, col, direction, local, narrow, panel, picture, range, row, status,
    title, toggle,
};
use crate::agents::parts::Latest;
use crate::observability::parts::{Mark, Sketch};
use gui::component::once::component;
use gui::component::show;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Computed, Element};
use gui::{DragPhase, NamedKey, Role, Signal, ValueRange};
/// A circular dab sized as a fraction of frame width.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct MotionDab {
    /// The center for this record.
    pub center: VideoPoint,
    /// The radius for this record.
    pub radius: f64,
}
impl Default for MotionDab {
    fn default() -> Self {
        Self {
            center: Default::default(),
            radius: 0.045,
        }
    }
}
impl MotionDab {
    setters!(center: VideoPoint, radius: f64);
}
/// A mask and its translation vector over the clip.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct MotionRegion {
    /// Stable identifier.
    pub id: String,
    /// The dabs for this record.
    pub dabs: Vec<MotionDab>,
    /// The vector for this record.
    pub vector: Option<VideoPoint>,
    /// The speed for this record.
    pub speed: f64,
}
impl Default for MotionRegion {
    fn default() -> Self {
        Self {
            id: Default::default(),
            dabs: Default::default(),
            vector: Default::default(),
            speed: 0.5,
        }
    }
}
impl MotionRegion {
    setters!(id: String, dabs: Vec<MotionDab>, vector: Option<VideoPoint>, speed: f64);
}
/// Motion brush labels.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct MotionBrushLabels {
    /// Display title.
    pub title: String,
    /// The add for this record.
    pub add: String,
    /// The empty for this record.
    pub empty: String,
    /// The hold for this record.
    pub hold: String,
}
impl Default for MotionBrushLabels {
    fn default() -> Self {
        Self {
            title: "Motion brush".into(),
            add: "Add region".into(),
            empty: "Paint a region, then set its direction".into(),
            hold: "Hold still".into(),
        }
    }
}
impl MotionBrushLabels {
    setters!(title: String, add: String, empty: String, hold: String);
}
#[derive(Clone, Debug, Default, PartialEq)]
struct Stroke {
    id: String,
    last: VideoPoint,
    mode: StrokeMode,
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum StrokeMode {
    #[default]
    Paint,
    Vector,
}

/// Inputs for [`motion_brush`].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct MotionBrushProps {
    /// The src for this configuration.
    pub src: Option<gui::ImageSource>,
    /// Alternative text.
    pub alt: String,
    /// The aspect ratio for this configuration.
    pub aspect_ratio: f64,
    /// The regions for this configuration.
    pub regions: Option<Vec<MotionRegion>>,
    /// Initial regions when uncontrolled.
    pub default_regions: Vec<MotionRegion>,
    /// Callback invoked for regions change.
    pub on_regions_change: Option<gui::Callback<Vec<MotionRegion>>>,
    /// The max regions for this configuration.
    pub max_regions: usize,
    /// Initial brush size when uncontrolled.
    pub default_brush_size: f64,
    /// The labels for this configuration.
    pub labels: MotionBrushLabels,
    /// Whether input is disabled.
    pub disabled: bool,
}
impl Default for MotionBrushProps {
    fn default() -> Self {
        Self {
            src: Default::default(),
            alt: Default::default(),
            aspect_ratio: 16.0 / 9.0,
            regions: Default::default(),
            default_regions: Default::default(),
            on_regions_change: Default::default(),
            max_regions: 5,
            default_brush_size: 0.045,
            labels: Default::default(),
            disabled: Default::default(),
        }
    }
}
impl MotionBrushProps {
    setters!(src: Option<gui::ImageSource>, alt: String, aspect_ratio: f64, regions: Option<Vec<MotionRegion>>, default_regions: Vec<MotionRegion>, max_regions: usize, default_brush_size: f64, labels: MotionBrushLabels, disabled: bool);
    /// Set the handler.
    #[must_use]
    pub fn on_regions_change(mut self, handler: impl Fn(Vec<MotionRegion>) + 'static) -> Self {
        self.on_regions_change = Some(gui::Callback::new(handler));
        self
    }
}
/// Build the motion brush.
pub fn motion_brush<M>(props: impl IntoValue<MotionBrushProps, M>) -> Element {
    let props: Value<MotionBrushProps> = props.into_value();
    component(move || {
        let latest = Latest::new(props.clone());
        let data = Computed::new(move || crate::read(&props));

        let c = crate::use_chatcn();
        let (read, set) = local(data.with_untracked(|p| p.default_regions.clone()), move || {
            data.with(|p| p.regions.clone())
        });
        let regions = Computed::new(read);
        let select = Signal::new(None::<String>);
        let cursor = Signal::new(VideoPoint { x: 0.5, y: 0.5 });
        let pressed = Signal::new(false);
        let stroke = Signal::new(None::<Stroke>);
        let active = move || {
            regions.with(|v| {
                select
                    .with(|id| id.as_ref().filter(|id| v.iter().any(|r| &r.id == *id)).cloned())
                    .or_else(|| v.first().map(|r| r.id.clone()))
            })
        };
        let active_row = move || active().and_then(|id| regions.with(|v| v.iter().find(|r| r.id == id).cloned()));
        let disabled = move || data.with(|p| p.disabled);
        let size = Signal::new(clamp(data.with_untracked(|p| p.default_brush_size), 0.005, 0.25));
        let aspect = move || clamp(data.with(|p| p.aspect_ratio), 0.4, 4.0);
        let save = move |v| set(v, latest.now(|p| p.on_regions_change.clone()));
        let update = move |id: String, edit: BrushEdit| {
            if gui::untrack(disabled) {
                return;
            }
            let mut v = regions.get_untracked();
            let Some(r) = v.iter_mut().find(|r| r.id == id) else {
                return;
            };
            match edit {
                BrushEdit::Dabs(from, to) => {
                    let radius = size.get_untracked();
                    let d = distance(from, to, gui::untrack(aspect));
                    let n = crate::observability::parts::round_count((d / radius * 2.0).ceil()).clamp(1, 1024);
                    for i in 1..=n {
                        let t = crate::observability::parts::fd64(i) / crate::observability::parts::fd64(n);
                        r.dabs.push(
                            MotionDab::default()
                                .center(VideoPoint {
                                    x: from.x + (to.x - from.x) * t,
                                    y: from.y + (to.y - from.y) * t,
                                })
                                .radius(radius),
                        );
                    }
                }
                BrushEdit::Vector(tip) => {
                    let base = center(r);
                    r.vector = Some(VideoPoint {
                        x: tip.x - base.x,
                        y: tip.y - base.y,
                    });
                }
                BrushEdit::Hold => r.vector = None,
                BrushEdit::Speed(v) => r.speed = super::parts::unit(v),
            }
            save(v);
        };
        let add = move || {
            if gui::untrack(disabled) {
                return None;
            }
            let mut v = regions.get_untracked();
            if v.len() >= data.with_untracked(|p| p.max_regions) {
                return None;
            }
            let id = (1..=v.len().saturating_add(1))
                .map(|i| format!("region-{i}"))
                .find(|id| !v.iter().any(|r| &r.id == id))?;
            v.push(MotionRegion::default().id(id.clone()));
            save(v);
            select.set(Some(id.clone()));
            Some(id)
        };
        let paint = move |from: VideoPoint, to: VideoPoint| {
            if let Some(id) = gui::untrack(active).or_else(add) {
                update(id, BrushEdit::Dabs(from, to));
            }
        };
        panel("motion-brush")
            .child(title(move || data.with(|p| p.labels.title.clone())))
            .child(
                row(5.0)
                    .child(action(
                        "motion-brush-add",
                        move || data.with(|p| p.labels.add.clone()),
                        move || disabled() || regions.with(Vec::len) >= data.with(|p| p.max_regions),
                        move || {
                            add();
                        },
                    ))
                    .child(super::parts::keyed(
                        move || regions.get(),
                        |r| r.id.clone(),
                        move |r| {
                            let id = r.key();
                            let n = move || {
                                regions
                                    .with(|v| v.iter().position(|r| r.id == id).unwrap_or_default().saturating_add(1))
                            };
                            let pick = r.key();
                            toggle(
                                action(
                                    "motion-brush-region",
                                    move || format!("Region {}", n()),
                                    disabled,
                                    move || select.set(Some(pick.clone())),
                                ),
                                move || active().as_ref() == Some(&r.key()),
                            )
                        },
                    )),
            )
            .child(
                gui::div()
                    .named("motion-brush-stage")
                    .role(Role::Group)
                    .aria_label("Paint on the frame")
                    .focusable()
                    .position(Position::Relative)
                    .overflow(Overflow::Hidden)
                    .child(picture(
                        move || data.with(|p| p.src.clone()),
                        move || data.with(|p| p.alt.clone()),
                        move || narrow(340.0 / aspect()),
                    ))
                    .child(
                        gui::drawing(move || {
                            gui::chunk::Drawing::new(BrushPicture {
                                masks: regions.with(|r| {
                                    r.iter()
                                        .enumerate()
                                        .map(|(i, r)| {
                                            let color = crate::generative_ui::parts::chart_color(c, i);
                                            (
                                                r.clone(),
                                                color.opacity(if active().as_ref() == Some(&r.id) {
                                                    0.55
                                                } else {
                                                    0.24
                                                }),
                                            )
                                        })
                                        .collect()
                                }),
                            })
                        })
                        .position(Position::Absolute)
                        .inset(0.0)
                        .aria_hidden(true)
                        .pass_through(),
                    )
                    .child(
                        gui::div()
                            .position(Position::Absolute)
                            .left(move || pct(narrow(cursor.get().x * 100.0)))
                            .top(move || pct(narrow(cursor.get().y * 100.0)))
                            .size(7.0)
                            .radius(4.0)
                            .border(1.0)
                            .border_color(move || c.get().fg)
                            .aria_hidden(true)
                            .pass_through(),
                    )
                    .on_key_down(move |e| {
                        if gui::untrack(disabled) {
                            return false;
                        }
                        if e.is(NamedKey::Space) {
                            if !e.repeat {
                                pressed.set(true);
                                let p = cursor.get_untracked();
                                paint(p, p);
                            }
                            return true;
                        }
                        let Some((dx, dy)) = direction(e) else {
                            return false;
                        };
                        let step = if e.modifiers.shift { 0.05 } else { 0.01 };
                        let from = cursor.get_untracked();
                        let to = from.offset(dx * step, dy * step);
                        cursor.set(to);
                        if pressed.get_untracked() {
                            paint(from, to);
                        }
                        true
                    })
                    .on_key_up(move |e| {
                        if e.is(NamedKey::Space) {
                            pressed.set(false);
                            true
                        } else {
                            false
                        }
                    })
                    .on_drag(move |e| {
                        if gui::untrack(disabled) || e.on_control {
                            return;
                        }
                        let at = at_pointer(e);
                        match e.phase {
                            DragPhase::Cancel | DragPhase::End => stroke.set(None),
                            DragPhase::Start => {
                                cursor.set(at);
                                let current = gui::untrack(active_row);
                                let mode = if current.as_ref().is_some_and(|r| {
                                    distance(tip(r), at, gui::untrack(aspect)) < 0.035 && !r.dabs.is_empty()
                                }) {
                                    StrokeMode::Vector
                                } else {
                                    StrokeMode::Paint
                                };
                                if let Some(id) = current.map(|r| r.id).or_else(add) {
                                    stroke.set(Some(Stroke {
                                        id: id.clone(),
                                        last: at,
                                        mode,
                                    }));
                                    if mode == StrokeMode::Paint {
                                        update(id, BrushEdit::Dabs(at, at));
                                    }
                                }
                            }
                            DragPhase::Move => {
                                let Some(mut drag) = stroke.get_untracked() else {
                                    return;
                                };
                                if distance(drag.last, at, gui::untrack(aspect)) < 0.001 {
                                    return;
                                }
                                gui::interact::claim_press();
                                update(
                                    drag.id.clone(),
                                    if drag.mode == StrokeMode::Paint {
                                        BrushEdit::Dabs(drag.last, at)
                                    } else {
                                        BrushEdit::Vector(at)
                                    },
                                );
                                drag.last = at;
                                cursor.set(at);
                                stroke.set(Some(drag));
                            }
                        }
                    }),
            )
            .child(range(
                "motion-brush-size",
                || "Brush radius".into(),
                move || size.get(),
                || Range {
                    min: 0.005,
                    max: 0.25,
                    step: 0.005,
                    shift: 0.02,
                    page: 0.05,
                },
                move || format!("{:.1}% of frame width", size.get() * 100.0),
                disabled,
                move |v| size.set(v),
            ))
            .child(show(
                move || active_row().is_some(),
                move || {
                    let vector = move || active_row().and_then(|r| r.vector);
                    let describe =
                        move || vector().map_or_else(|| data.with(|p| p.labels.hold.clone()), describe_vector);
                    col(4.0)
                        .child(
                            action("motion-brush-tip", describe, disabled, move || {
                                if let Some(id) = gui::untrack(active) {
                                    update(id, BrushEdit::Hold);
                                }
                            })
                            .role(Role::Slider)
                            .aria_label("Direction arrow tip")
                            .aria_value_range(move || {
                                ValueRange::default()
                                    .min(0.0)
                                    .max(100.0)
                                    .now(Some(vector().map_or(0.0, |v| v.x.hypot(v.y).min(1.0) * 100.0)))
                                    .text(Some(describe()))
                            })
                            .on_key_down(move |e| {
                                if gui::untrack(disabled) {
                                    return false;
                                }
                                let Some(r) = gui::untrack(active_row) else {
                                    return false;
                                };
                                if e.is(NamedKey::Delete) || e.is(NamedKey::Escape) {
                                    update(r.id, BrushEdit::Hold);
                                    return true;
                                }
                                let Some((x, y)) = direction(e) else {
                                    return false;
                                };
                                let step = if e.modifiers.shift { 0.05 } else { 0.01 };
                                let next = tip(&r).offset(x * step, y * step);
                                update(r.id, BrushEdit::Vector(next));
                                true
                            }),
                        )
                        .child(range(
                            "motion-brush-speed",
                            || "Region speed".into(),
                            move || active_row().map_or(0.0, |r| r.speed),
                            || Range {
                                min: 0.0,
                                max: 1.0,
                                step: 0.05,
                                shift: 0.1,
                                page: 0.25,
                            },
                            move || format!("{:.0}%", active_row().map_or(0.0, |r| r.speed) * 100.0),
                            disabled,
                            move |v| {
                                if let Some(id) = gui::untrack(active) {
                                    update(id, BrushEdit::Speed(v));
                                }
                            },
                        ))
                },
            ))
            .child(status(move || {
                if regions.with(Vec::is_empty) {
                    data.with(|p| p.labels.empty.clone())
                } else {
                    format!(
                        "{} painted regions",
                        regions.with(|r| r.iter().filter(|r| !r.dabs.is_empty()).count())
                    )
                }
            }))
    })
    .into_element()
}

enum BrushEdit {
    Dabs(VideoPoint, VideoPoint),
    Vector(VideoPoint),
    Hold,
    Speed(f64),
}
fn distance(a: VideoPoint, b: VideoPoint, aspect: f64) -> f64 {
    (a.x - b.x).hypot((a.y - b.y) / aspect)
}
fn center(r: &MotionRegion) -> VideoPoint {
    if r.dabs.is_empty() {
        return VideoPoint { x: 0.5, y: 0.5 };
    }
    let sum = r.dabs.iter().fold(VideoPoint::default(), |acc, d| VideoPoint {
        x: acc.x + d.center.x,
        y: acc.y + d.center.y,
    });
    let n = crate::observability::parts::fd(r.dabs.len());
    VideoPoint {
        x: sum.x / n,
        y: sum.y / n,
    }
    .unit()
}
fn tip(r: &MotionRegion) -> VideoPoint {
    let v = r.vector.unwrap_or_default();
    center(r).offset(v.x, v.y)
}
fn describe_vector(v: VideoPoint) -> String {
    let x = if v.x > 0.005 {
        "right"
    } else if v.x < -0.005 {
        "left"
    } else {
        ""
    };
    let y = if v.y > 0.005 {
        "down"
    } else if v.y < -0.005 {
        "up"
    } else {
        ""
    };
    match (x, y) {
        ("", "") => "Hold still".into(),
        (x, "") => x.into(),
        ("", y) => y.into(),
        (x, y) => format!("{y} and {x}"),
    }
}
#[derive(Clone, Debug, PartialEq)]
struct BrushPicture {
    masks: Vec<(MotionRegion, gui::Color)>,
}
impl gui::chunk::Picture for BrushPicture {
    fn draw(&self, area: gui::Bounds, _scale: f32, _key: u64, out: &mut Vec<gui::scene::Item>) {
        for (r, color) in &self.masks {
            for d in &r.dabs {
                let p = d.center.unit();
                let path = gui::Path::circle(
                    narrow(p.x) * area.width,
                    narrow(p.y) * area.height,
                    narrow(clamp(d.radius, 0.0, 1.0)) * area.width,
                )
                .build();
                out.push(gui::scene::Item::Path {
                    origin: (area.x, area.y),
                    path,
                    style: gui::PathStyle::fill(gui::scene::Gradient::Solid(*color)),
                });
            }
            if r.vector.is_some() {
                let a = center(r);
                let b = tip(r);
                let sketch = Sketch {
                    relative: true,
                    marks: vec![
                        Mark::Line {
                            pts: vec![(narrow(a.x), narrow(a.y)), (narrow(b.x), narrow(b.y))],
                            color: *color,
                            width: 2.0,
                            dash: None,
                        },
                        Mark::Dot {
                            at: (narrow(b.x), narrow(b.y)),
                            r: 5.0,
                            color: *color,
                        },
                    ],
                };
                gui::chunk::Picture::draw(&sketch, area, _scale, _key, out);
            }
        }
    }
}
/// Rasterize one alpha mask per region, preserving region order. Returns none for invalid or oversized images.
#[must_use]
pub fn rasterize_regions(regions: &[MotionRegion], width: u32, height: u32) -> Option<Vec<gui::ImageSource>> {
    if width == 0 || height == 0 {
        return None;
    }
    let pixels = usize::try_from(u64::from(width).checked_mul(u64::from(height))?).ok()?;
    let bytes = pixels.checked_mul(4)?;
    if bytes.checked_mul(regions.len())? > 64 * 1024 * 1024 {
        return None;
    }
    let w = f64::from(width);
    let h = f64::from(height);
    regions
        .iter()
        .map(|r| {
            let mut rgba = vec![0_u8; bytes];
            for d in &r.dabs {
                let p = d.center.unit();
                let x = p.x * w;
                let y = p.y * h;
                let radius = clamp(d.radius, 0.0, 1.0) * w;
                let integer = |v: f64| u32::try_from(crate::observability::parts::round_count(v)).unwrap_or(u32::MAX);
                let x0 = integer((x - radius).floor()).min(width);
                let x1 = integer((x + radius).ceil()).min(width);
                let y0 = integer((y - radius).floor()).min(height);
                let y1 = integer((y + radius).ceil()).min(height);
                for row in y0..y1 {
                    for col in x0..x1 {
                        if (f64::from(col) + 0.5 - x).hypot(f64::from(row) + 0.5 - y) > radius {
                            continue;
                        }
                        let i = usize::try_from(
                            u64::from(row)
                                .checked_mul(u64::from(width))?
                                .checked_add(u64::from(col))?
                                .checked_mul(4)?,
                        )
                        .ok()?;
                        rgba.get_mut(i..i.checked_add(4)?)?.fill(255);
                    }
                }
            }
            gui::ImageSource::from_rgba(width, height, &rgba)
        })
        .collect()
}
