//! Draw, erase, and create shapes on a normalized sketch surface.

use super::click_segment::normal;
use super::studio_parts::{
    History, PictureKey, StudioRaster, action, button, card, character, checked, col, finite, row, undo_key,
};
use super::studio_parts::{binding, handler, reactive};
use crate::read;
use gui::component::once::{component, use_model};
use gui::component::{each, show};
use gui::prelude::*;
use gui::value::Value;
use gui::{Bind, Callback, Element};
use gui::{Computed, DragPhase, Key, NamedKey, Role, Signal, text_bound};

/// Mark tool.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SketchTool {
    /// Freehand stroke.
    #[default]
    Brush,
    /// Clear pixels along a freehand stroke.
    Eraser,
    /// Rectangle.
    Rect,
    /// Ellipse.
    Ellipse,
}
impl SketchTool {
    const ALL: [Self; 4] = [Self::Brush, Self::Eraser, Self::Rect, Self::Ellipse];
    fn label(self) -> &'static str {
        match self {
            Self::Brush => "Brush",
            Self::Eraser => "Eraser",
            Self::Rect => "Rectangle",
            Self::Ellipse => "Ellipse",
        }
    }
}
/// Named RGBA ink.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SketchColor {
    /// Stable palette id.
    pub id: String,
    /// Display name.
    pub label: String,
    /// Straight alpha bytes.
    pub rgba: [u8; 4],
}
impl Default for SketchColor {
    fn default() -> Self {
        Self {
            id: "ink".into(),
            label: "Ink".into(),
            rgba: [21, 21, 21, 255],
        }
    }
}
impl SketchColor {
    /// Stock palette.
    pub fn palette() -> Vec<Self> {
        [
            ("ink", "Ink", [21, 21, 21, 255]),
            ("gray", "Gray", [120, 120, 120, 255]),
            ("red", "Red", [222, 76, 72, 255]),
            ("orange", "Orange", [222, 126, 55, 255]),
            ("gold", "Gold", [195, 152, 44, 255]),
            ("green", "Green", [46, 145, 89, 255]),
            ("blue", "Blue", [62, 116, 207, 255]),
            ("purple", "Purple", [139, 89, 192, 255]),
        ]
        .map(|(id, label, rgba)| Self {
            id: id.into(),
            label: label.into(),
            rgba,
        })
        .to_vec()
    }
    fn ink(&self) -> gui::Color {
        let [r, g, b, a] = self.rgba;
        gui::Color::hex((u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b)).opacity(f32::from(a) / 255.0)
    }
}
/// A mark in canvas coordinates.
#[derive(Clone, Debug, PartialEq)]
pub struct SketchItem {
    /// Tool used.
    pub tool: SketchTool,
    /// Normalized path, or origin and endpoint of a shape.
    pub points: Vec<(f32, f32)>,
    /// Ink color.
    pub color: [u8; 4],
    /// Width as a fraction of the canvas width.
    pub width: f32,
    /// Fill a shape.
    pub filled: bool,
}
impl SketchItem {
    fn push(&mut self, point: (f32, f32)) {
        if matches!(self.tool, SketchTool::Rect | SketchTool::Ellipse) {
            self.points.truncate(1);
        }
        if self.points.last() != Some(&point) {
            self.points.push(point);
        }
    }
}
/// A snapshot can be retained and rendered after the pad is gone.
#[derive(Clone, Debug, PartialEq)]
pub struct SketchSnapshot {
    /// Marks in overlay order.
    pub items: Vec<SketchItem>,
    /// Requested output width.
    pub width: u32,
    /// Width over height.
    pub aspect: f32,
}
impl SketchSnapshot {
    /// Render typed pixels with a transparent background or the given paper color.
    pub fn raster(&self, paper: [u8; 4]) -> Option<StudioRaster> {
        render_marks(&self.items, self.width, self.aspect, paper)
    }
}
fn render_marks(marks: &[SketchItem], width: u32, aspect: f32, paper: [u8; 4]) -> Option<StudioRaster> {
    let width = u16::try_from(width.clamp(1, 2048)).ok()?;
    let ratio = finite(aspect, 0.25, 4.0, 1.3333334);
    let height = (1..=2048_u16)
        .find(|n| f32::from(*n) >= f32::from(width) / ratio)
        .unwrap_or(2048_u16);
    let mut pixels = Vec::with_capacity(usize::from(width).checked_mul(usize::from(height))?.checked_mul(4)?);
    for y in 0..height {
        for x in 0..width {
            let at = (
                (f32::from(x) + 0.5) / f32::from(width),
                (f32::from(y) + 0.5) / f32::from(width),
            );
            let color = marks
                .iter()
                .rev()
                .find(|mark| hit_mark(mark, at, ratio))
                .map_or(paper, |mark| {
                    if mark.tool == SketchTool::Eraser {
                        paper
                    } else {
                        mark.color
                    }
                });
            pixels.extend(color);
        }
    }
    StudioRaster::new(u32::from(width), u32::from(height), pixels)
}
/// Provide distance segment handling for sketch snapshot.
pub(super) fn distance_segment((x, y): (f32, f32), (ax, ay): (f32, f32), (bx, by): (f32, f32)) -> f32 {
    let dx = bx - ax;
    let dy = by - ay;
    let length = dx * dx + dy * dy;
    let t = if length > 0.0 {
        ((x - ax) * dx + (y - ay) * dy) / length
    } else {
        0.0
    }
    .clamp(0.0, 1.0);
    (x - ax - t * dx).hypot(y - ay - t * dy)
}
fn hit_mark(mark: &SketchItem, (x, y): (f32, f32), ratio: f32) -> bool {
    let Some(&(ax, ay)) = mark.points.first() else {
        return false;
    };
    let &(bx, by) = mark.points.last().unwrap_or(&(ax, ay));
    let half = mark.width / 2.0;
    match mark.tool {
        SketchTool::Brush | SketchTool::Eraser => {
            (x - ax).hypot(y - ay / ratio) <= half
                || mark.points.windows(2).any(|pair| {
                    let [a, b] = pair else {
                        return false;
                    };
                    distance_segment((x, y), (a.0, a.1 / ratio), (b.0, b.1 / ratio)) <= half
                })
        }
        SketchTool::Rect => {
            let (l, r, t, b) = (
                ax.min(bx),
                ax.max(bx),
                (ay / ratio).min(by / ratio),
                (ay / ratio).max(by / ratio),
            );
            x >= l - half
                && x <= r + half
                && y >= t - half
                && y <= b + half
                && (mark.filled || x <= l + half || x >= r - half || y <= t + half || y >= b - half)
        }
        SketchTool::Ellipse => {
            let (cx, cy) = ((ax + bx) / 2.0, (ay + by) / (2.0 * ratio));
            let (rx, ry) = ((ax - bx).abs() / 2.0, (ay - by).abs() / (2.0 * ratio));
            let d = ((x - cx) / (rx + half).max(0.0001)).hypot((y - cy) / (ry + half).max(0.0001));
            let inside = ((x - cx) / (rx - half).max(0.0001)).hypot((y - cy) / (ry - half).max(0.0001));
            d <= 1.0 && (mark.filled || inside >= 1.0)
        }
    }
}
/// Configuration for sketch pad.
#[non_exhaustive]
#[derive(Clone)]
pub struct SketchPadProps {
    /// Initial marks.
    pub default_items: Vec<SketchItem>,
    /// Report committed marks and history edits.
    pub on_change: Option<Callback<SketchSnapshot>>,
    /// Report drawing activity.
    pub on_draw: Option<Callback<()>>,
    /// Current tool.
    pub tool: Bind<SketchTool>,
    /// Ink color.
    pub color: Bind<SketchColor>,
    /// Stroke width in logical pixels.
    pub size: Bind<f32>,
    /// Fill shapes.
    pub fill: Bind<bool>,
    /// Color choices.
    pub palette: Value<Vec<SketchColor>>,
    /// Width over height.
    pub aspect_ratio: Value<f32>,
    /// Export width.
    pub export_width: Value<u32>,
    /// Non-exported reference image.
    pub underlay: Value<Option<StudioRaster>>,
    /// Lock the canvas.
    pub disabled: Value<bool>,
    /// Show controls.
    pub toolbar: Value<bool>,
    /// Blank canvas hint.
    pub hint: Value<String>,
    /// Brush width range.
    pub size_range: Value<(f32, f32)>,
    /// Surface name.
    pub label: Value<String>,
    /// Content below the sketch.
    pub footer: Option<Element>,
}

impl Default for SketchPadProps {
    fn default() -> Self {
        Self {
            default_items: Vec::new(),
            on_change: None,
            on_draw: None,
            tool: Bind::default_value(SketchTool::Brush),
            color: Bind::default_value(SketchColor::default()),
            size: Bind::default_value(6.0),
            fill: Bind::default_value(false),
            palette: Value::Fixed(SketchColor::palette()),
            aspect_ratio: Value::Fixed(1.3333334),
            export_width: Value::Fixed(1024),
            underlay: Value::Fixed(None),
            disabled: Value::Fixed(false),
            toolbar: Value::Fixed(true),
            hint: Value::Fixed("Draw a sketch".into()),
            size_range: Value::Fixed((1.0, 40.0)),
            label: Value::Fixed("Sketch pad".into()),
            footer: None,
        }
    }
}

impl SketchPadProps {
    setters!(default_items: Vec<SketchItem>, footer: Option<Element>);
    reactive!(palette: Vec<SketchColor>, aspect_ratio: f32, export_width: u32, underlay: Option<StudioRaster>, disabled: bool, toolbar: bool, hint: String, size_range: (f32,f32), label: String);
    handler!(on_change: SketchSnapshot, on_draw: ());
    binding!(tool, SketchTool, tool_model, default_tool, on_tool_change);
    binding!(color, SketchColor, color_model, default_color, on_color_change);
    binding!(size, f32, size_model, default_size, on_size_change);
    binding!(fill, bool, fill_model, default_fill, on_fill_change);
}

/// Draw, erase, and create shapes on a normalized sketch surface.
pub fn sketch_pad(props: SketchPadProps) -> Element {
    component(move || {
        let items = Signal::new(props.default_items);
        let draft = Signal::new(None::<SketchItem>);
        let history = History::new();
        let tool = use_model(props.tool);
        let color = use_model(props.color);
        let size = use_model(props.size);
        let filled = use_model(props.fill);
        let aspect = props.aspect_ratio.clone();
        let export = props.export_width;
        let report = props.on_change;
        let finish = move || {
            if let Some(f) = &report {
                f.call(SketchSnapshot {
                    items: items.get_untracked(),
                    width: read(&export),
                    aspect: read(&aspect),
                });
            }
        };
        let publish = finish.clone();
        let report_gesture = finish.clone();
        let clear = move || {
            let next = Vec::new();
            history.push(items.get_untracked(), &next);
            items.set(next);
            finish();
        };
        let back = move |redo| {
            if let Some(next) = history.travel(items.get_untracked(), redo) {
                items.set(next);
                publish();
            }
        };
        let disabled = props.disabled;
        let gesture_disabled = disabled.clone();
        let sizes = props.size_range;
        let limit = move |value| {
            let (lo, hi) = read(&sizes);
            let lo = finite(lo, 0.5, 120.0, 1.0);
            finite(value, lo, finite(hi, lo, 120.0, 40.0), lo)
        };
        let gesture_size = limit.clone();
        let key_size = limit.clone();
        let palette = props.palette;
        let key_palette = palette.clone();
        let c = crate::use_chatcn();
        let underlay = props.underlay;
        let tracing = Computed::new(move || read(&underlay).and_then(|i| i.image()));
        let view_aspect = props.aspect_ratio.clone();
        let preview = Computed::new(move || {
            let mut marks = items.get();
            marks.extend(draft.get());
            if marks.is_empty() {
                None
            } else {
                render_marks(&marks, 320, read(&view_aspect), [0, 0, 0, 0])
            }
        });
        let draw = props.on_draw;
        let last_draw = Signal::new(None::<std::time::Duration>);
        let clear_key = clear.clone();
        let toolbar_back = back.clone();
        card()
            .named("sketch-pad")
            .child(show(
                move || read(&props.toolbar),
                move || {
                    let disabled = disabled.clone();
                    let palette = palette.clone();
                    let clear = clear.clone();
                    let undo = toolbar_back.clone();
                    let redo = toolbar_back.clone();
                    let shrink = limit.clone();
                    let grow = limit.clone();
                    col(6.0)
                        .disabled(move || read(&disabled))
                        .child(
                            row(4.0)
                                .role(Role::Group)
                                .aria_label("Drawing tools")
                                .children(SketchTool::ALL.map(|t| {
                                    action("sketch-pad-tool", t.label(), move || tool.set(t))
                                        .aria_pressed(move || checked(tool.get() == Some(t)))
                                }))
                                .child(
                                    action("sketch-pad-fill", "Fill", move || {
                                        filled.set(!filled.get_untracked().unwrap_or_default())
                                    })
                                    .aria_pressed(move || checked(filled.get().unwrap_or_default())),
                                ),
                        )
                        .child(row(4.0).role(Role::Group).aria_label("Ink colors").child(each(
                            move || read(&palette),
                            |c| c.id.clone(),
                            move |item| {
                                button("sketch-pad-color", move || item.with_item(|c| c.label.clone()))
                                    .aria_pressed(move || {
                                        checked(
                                            color
                                                .with(|current| item.with_item(|c| c.id == current.id))
                                                .unwrap_or_default(),
                                        )
                                    })
                                    .child(
                                        gui::div()
                                            .size(16.0)
                                            .radius(8.0)
                                            .background(move || item.with_item(|c| c.ink())),
                                    )
                                    .on_click(move |_| color.set(item.item()))
                            },
                        )))
                        .child(
                            row(4.0)
                                .child(action("sketch-pad-thinner", "Thinner", move || {
                                    size.set(shrink(size.get_untracked().unwrap_or(6.0) - 2.0))
                                }))
                                .child(
                                    text_bound(move || format!("{:.0} px", size.get().unwrap_or(6.0)))
                                        .role(Role::Slider)
                                        .aria_label("Brush width")
                                        .aria_value_range(move || {
                                            gui::ValueRange::default()
                                                .min(1.0)
                                                .max(120.0)
                                                .now(size.get().map(f64::from))
                                        }),
                                )
                                .child(action("sketch-pad-thicker", "Thicker", move || {
                                    size.set(grow(size.get_untracked().unwrap_or(6.0) + 2.0))
                                }))
                                .child(
                                    action("sketch-pad-undo", "Undo", move || undo(false))
                                        .disabled(move || !history.can(false)),
                                )
                                .child(
                                    action("sketch-pad-redo", "Redo", move || redo(true))
                                        .disabled(move || !history.can(true)),
                                )
                                .child(action("sketch-pad-clear", "Clear", clear)),
                        )
                },
            ))
            .child(
                col(0.0)
                    .named("sketch-pad-surface")
                    .height(220.0)
                    .focusable()
                    .aria_label(move || Some(read(&props.label)))
                    .role(Role::Group)
                    .position(Position::Relative)
                    .radius(move || c.get().radius.md)
                    .overflow(Overflow::Hidden)
                    .background(move || c.get().bg)
                    .disabled(move || read(&gesture_disabled))
                    .on_key_down(move |e| {
                        if let Some(redo) = undo_key(e) {
                            back(redo);
                            return true;
                        }
                        if e.modifiers.primary() || e.modifiers.alt {
                            return false;
                        }
                        let selected = if character(e, "b") {
                            Some(SketchTool::Brush)
                        } else if character(e, "x") || character(e, "e") {
                            Some(SketchTool::Eraser)
                        } else if character(e, "r") {
                            Some(SketchTool::Rect)
                        } else if character(e, "c") || character(e, "o") {
                            Some(SketchTool::Ellipse)
                        } else {
                            None
                        };
                        if let Some(t) = selected {
                            tool.set(t);
                            return true;
                        }
                        if character(e, "f") {
                            filled.set(!filled.get_untracked().unwrap_or_default());
                            return true;
                        }
                        if character(e, "[") || character(e, "]") {
                            let step = if e.modifiers.shift { 8.0 } else { 2.0 };
                            let sign = if character(e, "]") { 1.0 } else { -1.0 };
                            size.set(key_size(size.get_untracked().unwrap_or(6.0) + sign * step));
                            return true;
                        }
                        if e.key == Key::Named(NamedKey::Delete) {
                            clear_key();
                            return true;
                        }
                        if let Key::Character(key) = &e.key {
                            if let Some(i) = key.parse::<usize>().ok().and_then(|n| n.checked_sub(1)) {
                                if let Some(swatch) = read(&key_palette).get(i) {
                                    color.set(swatch.clone());
                                    return true;
                                }
                            }
                        }
                        false
                    })
                    .on_drag(move |e| {
                        let point = normal(e.x, e.y, e.bounds);
                        match e.phase {
                            DragPhase::Start => draft.set(Some(SketchItem {
                                tool: tool.get_untracked().unwrap_or_default(),
                                points: vec![point],
                                color: color.get_untracked().unwrap_or_default().rgba,
                                width: gesture_size(size.get_untracked().unwrap_or(6.0)) / e.bounds.width.max(1.0),
                                filled: filled.get_untracked().unwrap_or_default(),
                            })),
                            DragPhase::Move => {
                                draft.update(|mark| {
                                    if let Some(mark) = mark {
                                        mark.push(point);
                                    }
                                });
                                let time = gui::clock::current_time();
                                if last_draw.get_untracked().is_none_or(|last| {
                                    time.saturating_sub(last) >= std::time::Duration::from_millis(16)
                                }) {
                                    last_draw.set(Some(time));
                                    if let Some(f) = &draw {
                                        f.call(());
                                    }
                                }
                            }
                            DragPhase::End => {
                                if let Some(mut mark) = draft.get_untracked() {
                                    mark.push(point);
                                    let before = items.get_untracked();
                                    let mut next = before.clone();
                                    next.push(mark);
                                    history.push(before, &next);
                                    items.set(next);
                                    report_gesture();
                                }
                                draft.set(None);
                            }
                            DragPhase::Cancel => draft.set(None),
                        }
                    })
                    .child(gui::component::dynamic_view(
                        move || tracing.get().map(PictureKey),
                        |src| {
                            col(0.0)
                                .position(Position::Absolute)
                                .width(pct(100.0))
                                .height(pct(100.0))
                                .pass_through()
                                .children(src.iter().map(|image| {
                                    gui::image(image.0.clone())
                                        .width(pct(100.0))
                                        .height(pct(100.0))
                                        .opacity(0.35)
                                }))
                        },
                    ))
                    .child(gui::component::dynamic_view(
                        move || preview.get(),
                        |src| {
                            col(0.0)
                                .position(Position::Absolute)
                                .width(pct(100.0))
                                .height(pct(100.0))
                                .pass_through()
                                .children(
                                    src.iter()
                                        .filter_map(StudioRaster::image)
                                        .map(|image| gui::image(image).width(pct(100.0)).height(pct(100.0))),
                                )
                        },
                    ))
                    .child(show(
                        move || items.with(Vec::is_empty) && draft.get().is_none(),
                        move || {
                            let hint = props.hint.clone();
                            text_bound(move || read(&hint))
                                .padding(12.0)
                                .text_color(move || c.get().fg_muted)
                        },
                    )),
            )
            .child(crate::conversation::parts::announcer("sketch-pad-live", move || {
                format!("{} marks", items.with(Vec::len))
            }))
            .children(props.footer)
    })
    .into_element()
}
