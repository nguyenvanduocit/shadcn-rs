//! Mark normalized rectangles or brush strokes and submit them with an edit prompt.
use super::image_loader::{MediaRatio, column, picture, row, unit};
use crate::evals::scores_parts::OnePress;
use crate::observability::parts::{Mark, Sketch, sketch};
use crate::{read, use_chatcn};
use gui::component::once::component;
use gui::component::{once::use_model, show};
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Bounds, DragPhase, ImageSource, Key, NamedKey, Role, Signal, TextField};
use gui::{Callback, Element, div, text, text_bound};
use shadcn::{ButtonSize, ButtonVariant, button};

/// Component state or visual treatment.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ImageEditMode {
    /// Rect.
    #[default]
    Rect,
    /// Brush.
    Brush,
}

/// A normalized point in the image.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MaskPoint {
    /// Fraction across the image.
    pub x: f32,
    /// Fraction down the image.
    pub y: f32,
}

/// A normalized rectangle.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MaskRect {
    /// Left edge as a fraction.
    pub x: f32,
    /// Top edge as a fraction.
    pub y: f32,
    /// Width as a fraction.
    pub width: f32,
    /// Height as a fraction.
    pub height: f32,
}

/// A stroke made with one screen-sized circular brush.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MaskStroke {
    /// Path points in image coordinates.
    pub points: Vec<MaskPoint>,
    /// Normalized radii on each axis.
    pub radius: (f32, f32),
}

/// Selected region, expressed in coordinates independent of the frame size.
#[derive(Clone, Debug, PartialEq)]
pub enum ChatcnMaskSelection {
    /// Rectangle mask.
    Rect(MaskRect),
    /// Paint composed of strokes.
    Brush(Vec<MaskStroke>),
}

/// One requested edit.
#[derive(Clone, Debug, PartialEq)]
pub struct ImageRegionEdit {
    /// Prompt, including any intentional line breaks.
    pub prompt: String,
    /// Region the model should modify.
    pub selection: ChatcnMaskSelection,
}

/// Inputs and actions for this component.
#[non_exhaustive]
#[derive(Clone)]
pub struct ImageEditRegionProps {
    /// Src.
    pub src: Value<Option<ImageSource>>,
    /// Alt.
    pub alt: Value<String>,
    /// Width.
    pub width: Value<Option<u32>>,
    /// Height.
    pub height: Value<Option<u32>>,
    /// Aspect ratio.
    pub aspect_ratio: Value<MediaRatio>,
    /// Mode.
    pub mode: Bind<ImageEditMode>,
    /// Default selection.
    pub default_selection: Option<ChatcnMaskSelection>,
    /// On selection change.
    pub on_selection_change: Option<Callback<Option<ChatcnMaskSelection>>>,
    /// Default brush size.
    pub default_brush_size: f32,
    /// Value.
    pub value: Bind<String>,
    /// On submit.
    pub on_submit: Option<Callback<ImageRegionEdit>>,
    /// Submitting.
    pub submitting: Value<bool>,
    /// Disabled.
    pub disabled: Value<bool>,
    /// Submit label.
    pub submit_label: Value<String>,
}
impl Default for ImageEditRegionProps {
    fn default() -> Self {
        Self {
            src: Value::Fixed(None),
            alt: Value::Fixed("".to_owned()),
            width: Value::Fixed(None),
            height: Value::Fixed(None),
            aspect_ratio: Value::Fixed(MediaRatio::default()),
            mode: Bind::default(),
            default_selection: None,
            on_selection_change: None,
            default_brush_size: 32.0,
            value: Bind::default(),
            on_submit: None,
            submitting: Value::Fixed(false),
            disabled: Value::Fixed(false),
            submit_label: Value::Fixed("Edit region".to_owned()),
        }
    }
}
impl ImageEditRegionProps {
    setters!(mode: Bind<ImageEditMode>, default_selection: Option<ChatcnMaskSelection>, default_brush_size: f32, value: Bind<String>);
    /// Bind src to a value or getter.
    #[must_use]
    pub fn src<M>(mut self, value: impl IntoValue<Option<ImageSource>, M>) -> Self {
        self.src = value.into_value();
        self
    }

    /// Bind alt to a value or getter.
    #[must_use]
    pub fn alt<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.alt = value.into_value();
        self
    }

    /// Bind width to a value or getter.
    #[must_use]
    pub fn width<M>(mut self, value: impl IntoValue<Option<u32>, M>) -> Self {
        self.width = value.into_value();
        self
    }

    /// Bind height to a value or getter.
    #[must_use]
    pub fn height<M>(mut self, value: impl IntoValue<Option<u32>, M>) -> Self {
        self.height = value.into_value();
        self
    }

    /// Bind aspect ratio to a value or getter.
    #[must_use]
    pub fn aspect_ratio<M>(mut self, value: impl IntoValue<MediaRatio, M>) -> Self {
        self.aspect_ratio = value.into_value();
        self
    }

    /// Register the selection change handler.
    #[must_use]
    pub fn on_selection_change(mut self, f: impl Fn(Option<ChatcnMaskSelection>) + 'static) -> Self {
        self.on_selection_change = Some(Callback::from(f));
        self
    }

    /// Register the submit handler.
    #[must_use]
    pub fn on_submit(mut self, f: impl Fn(ImageRegionEdit) + 'static) -> Self {
        self.on_submit = Some(Callback::from(f));
        self
    }

    /// Bind submitting to a value or getter.
    #[must_use]
    pub fn submitting<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.submitting = value.into_value();
        self
    }

    /// Bind disabled to a value or getter.
    #[must_use]
    pub fn disabled<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.disabled = value.into_value();
        self
    }

    /// Bind submit label to a value or getter.
    #[must_use]
    pub fn submit_label<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.submit_label = value.into_value();
        self
    }
}
impl ImageEditRegionProps {
    /// Initial mode when locally owned.
    pub fn default_mode(mut self, value: ImageEditMode) -> Self {
        self.mode = self.mode.with_default(value);
        self
    }
    /// Observe mode changes.
    pub fn on_mode_change(mut self, action: impl Into<Callback<ImageEditMode>>) -> Self {
        self.mode = self.mode.on_change(action);
        self
    }
}
impl ImageEditRegionProps {
    /// Initial value when locally owned.
    pub fn default_value(mut self, value: String) -> Self {
        self.value = self.value.with_default(value);
        self
    }
    /// Observe value changes.
    pub fn on_value_change(mut self, action: impl Into<Callback<String>>) -> Self {
        self.value = self.value.on_change(action);
        self
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Marks {
    rect: Option<MaskRect>,
    brush: Vec<MaskStroke>,
}
impl Marks {
    fn selected(&self, mode: ImageEditMode) -> Option<ChatcnMaskSelection> {
        match mode {
            ImageEditMode::Rect => self
                .rect
                .filter(|r| r.width > 0.0 && r.height > 0.0)
                .map(ChatcnMaskSelection::Rect),
            ImageEditMode::Brush if !self.brush.is_empty() => Some(ChatcnMaskSelection::Brush(self.brush.clone())),
            ImageEditMode::Brush => None,
        }
    }

    fn clear(&mut self, mode: ImageEditMode) {
        match mode {
            ImageEditMode::Rect => self.rect = None,
            ImageEditMode::Brush => self.brush.clear(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Gesture {
    before: Marks,
    origin: MaskPoint,
    mode: ImageEditMode,
    moved: bool,
    operation: RectOperation,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum RectOperation {
    Draw,
    Move(MaskRect),
    Resize(MaskPoint),
}

fn point(x: f32, y: f32, bounds: Bounds) -> MaskPoint {
    MaskPoint {
        x: unit((x - bounds.x) / bounds.width.max(1.0)),
        y: unit((y - bounds.y) / bounds.height.max(1.0)),
    }
}
fn between(a: MaskPoint, b: MaskPoint) -> MaskRect {
    MaskRect {
        x: a.x.min(b.x),
        y: a.y.min(b.y),
        width: (a.x - b.x).abs(),
        height: (a.y - b.y).abs(),
    }
}
fn operation(p: MaskPoint, r: Option<MaskRect>, bounds: Bounds, hit: f32) -> RectOperation {
    let Some(r) = r else {
        return RectOperation::Draw;
    };
    let pairs = [
        ((r.x, r.y), (r.x + r.width, r.y + r.height)),
        ((r.x + r.width, r.y), (r.x, r.y + r.height)),
        ((r.x, r.y + r.height), (r.x + r.width, r.y)),
        ((r.x + r.width, r.y + r.height), (r.x, r.y)),
    ];
    for ((x, y), (opposite_x, opposite_y)) in pairs {
        if ((p.x - x) * bounds.width).hypot((p.y - y) * bounds.height) <= hit {
            return RectOperation::Resize(MaskPoint {
                x: opposite_x,
                y: opposite_y,
            });
        }
    }
    if (r.x..=r.x + r.width).contains(&p.x) && (r.y..=r.y + r.height).contains(&p.y) {
        RectOperation::Move(r)
    } else {
        RectOperation::Draw
    }
}
fn locked(p: &ImageEditRegionProps) -> bool {
    read(&p.disabled) || read(&p.submitting)
}
fn center() -> MaskRect {
    MaskRect {
        x: 0.3,
        y: 0.3,
        width: 0.4,
        height: 0.4,
    }
}
fn arrows(ev: &gui::KeyEvent) -> Option<(f32, f32)> {
    if ev.is(NamedKey::ArrowLeft) {
        Some((-1.0, 0.0))
    } else if ev.is(NamedKey::ArrowRight) {
        Some((1.0, 0.0))
    } else if ev.is(NamedKey::ArrowUp) {
        Some((0.0, -1.0))
    } else if ev.is(NamedKey::ArrowDown) {
        Some((0.0, 1.0))
    } else {
        None
    }
}
fn key_is(ev: &gui::KeyEvent, ch: &str) -> bool {
    matches!(&ev.key,Key::Character(key) if key.eq_ignore_ascii_case(ch))
}

fn overlay(
    marks: Marks,
    mode: ImageEditMode,
    brush_px: f32,
    hover: Option<MaskPoint>,
    c: crate::ChatcnHandle,
) -> Sketch {
    let ink = c.get().fg;
    let mut out = Vec::new();
    let mut line = |pts, width, color| {
        out.push(Mark::Line {
            pts,
            width,
            color,
            dash: None,
        })
    };
    if mode == ImageEditMode::Rect {
        if let Some(r) = marks.rect {
            let (x, y, w, h) = (r.x, r.y, r.width, r.height);
            line(vec![(x, y), (x + w, y), (x + w, y + h), (x, y + h), (x, y)], 1.5, ink);
            for step in 0..=18_u16 {
                let q = f32::from(step) / 18.0;
                let a = (x + w * (q * 2.0 - 1.0).max(0.0), y + h * (1.0 - q * 2.0).max(0.0));
                let b = (x + w * (q * 2.0).min(1.0), y + h * (2.0 - q * 2.0).min(1.0));
                line(vec![a, b], 1.0, ink.opacity(0.42));
            }
            for at in [(x, y), (x + w, y), (x, y + h), (x + w, y + h)] {
                out.push(Mark::Dot { at, r: 3.5, color: ink });
            }
        }
    } else {
        for stroke in marks.brush {
            if let Some(p) = stroke.points.first() {
                let path: Vec<_> = stroke.points.iter().map(|p| (p.x, p.y)).collect();
                let width = (stroke.radius.0.max(stroke.radius.1) * 480.0).clamp(2.0, 160.0);
                if path.len() == 1 {
                    out.push(Mark::Dot {
                        at: (p.x, p.y),
                        r: width * 0.5,
                        color: ink.opacity(0.38),
                    });
                } else {
                    out.push(Mark::Line {
                        pts: path,
                        color: ink.opacity(0.38),
                        width,
                        dash: None,
                    });
                }
            }
        }
        if let Some(p) = hover {
            out.push(Mark::Dot {
                at: (p.x, p.y),
                r: brush_px * 0.5,
                color: ink.opacity(0.20),
            });
        }
    }
    Sketch {
        marks: out,
        relative: true,
    }
}

/// Build the editor. Undo records one entry per gesture or held arrow key.
pub fn image_edit_region(p: ImageEditRegionProps) -> Element {
    component(move || {
        let c = use_chatcn();
        let mode = use_model(p.mode.clone());
        let mode_now = move || mode.get().unwrap_or_default();
        let value = use_model(p.value.clone());
        let field = TextField::new("");
        gui::on_mounted(move || field.set_text(value.get_untracked().unwrap_or_default()));
        let _source = gui::watch(
            move || value.get(),
            move |next, _| {
                if let Some(next) = next {
                    if field.edit.with_untracked(|edit| edit.text() != next) {
                        field.set_text(next.clone());
                    }
                }
            },
        );
        let _draft = gui::watch(
            move || field.text(),
            move |next, _| {
                if value.get_untracked().as_deref() != Some(next.as_str()) {
                    value.set(next.clone());
                    if value.is_controlled() {
                        let accepted = value.get_untracked().unwrap_or_default();
                        if accepted != *next {
                            field.set_text(accepted);
                        }
                    }
                }
            },
        );
        let mut initial = Marks::default();
        match &p.default_selection {
            Some(ChatcnMaskSelection::Rect(r)) => {
                let (x, y) = (unit(r.x), unit(r.y));
                initial.rect = Some(MaskRect {
                    x,
                    y,
                    width: unit(r.width).min(1.0 - x),
                    height: unit(r.height).min(1.0 - y),
                });
            }
            Some(ChatcnMaskSelection::Brush(strokes)) => initial.brush = strokes.clone(),
            None => {}
        }
        let marks = Signal::new(initial);
        let undo = Signal::new(Vec::<Marks>::new());
        let redo = Signal::new(Vec::<Marks>::new());
        let gesture = Signal::new(None::<Gesture>);
        let held = Signal::new(None::<Marks>);
        let hover = Signal::new(None::<MaskPoint>);
        let brush = Signal::new(if p.default_brush_size.is_finite() {
            p.default_brush_size.clamp(8.0, 96.0)
        } else {
            32.0
        });
        let focus = gui::FocusHandle::new();
        let interaction = Interaction::new();
        let direction = primitives::use_direction(None);
        let send_guard = OnePress::new(|| ());
        let announce = Signal::new(String::new());
        let on_change = p.on_selection_change.clone();
        let report = move || {
            let selected = marks.with_untracked(|m| m.selected(mode.get_untracked().unwrap_or_default()));
            if let Some(f) = &on_change {
                f.call(selected);
            }
        };
        let report_mode = report.clone();
        let _mode = gui::watch(mode_now, move |_, _| report_mode());
        let record = move |before: Marks| {
            if marks.with_untracked(|m| *m != before) {
                undo.update(|history| history.push(before));
                redo.set(Vec::new());
            }
        };
        let leave_report = report.clone();
        let _leave = gui::watch(
            move || interaction.focused(),
            move |focused, _| {
                if !focused {
                    if let Some(before) = held.get_untracked() {
                        held.set(None);
                        record(before);
                        leave_report();
                    }
                }
            },
        );
        let travel = move |back: bool| {
            let (from, to) = if back { (undo, redo) } else { (redo, undo) };
            let mut past = from.get_untracked();
            if let Some(previous) = past.pop() {
                to.update(|v| v.push(marks.get_untracked()));
                marks.set(previous);
                from.set(past);
            }
        };
        let send_props = p.clone();
        let submit = move || {
            if locked(&send_props) || field.edit.with_untracked(|edit| edit.preedit().is_some()) {
                return false;
            }
            let prompt = field.text();
            let found = marks.with_untracked(|m| m.selected(mode.get_untracked().unwrap_or_default()));
            if let (Some(selection), Some(action)) = (found, &send_props.on_submit) {
                if !prompt.trim().is_empty() {
                    send_guard.run(|| {
                        action.call(ImageRegionEdit { prompt, selection });
                    });
                    return true;
                }
            }
            false
        };
        let button_submit = submit.clone();
        let (img, alt, ratio, tools, tool_brush, down, up, drag, tap, ready, label, buttons, brush_state, input) = (
            p.src.clone(),
            p.alt.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
            p.clone(),
        );
        let (point_report, key_report, end_report, undo_report, redo_report, clear_report) = (
            report.clone(),
            report.clone(),
            report.clone(),
            report.clone(),
            report.clone(),
            report.clone(),
        );
        let (undo_lock, redo_lock, clear_lock) = (buttons.clone(), buttons.clone(), buttons.clone());
        let clear_click_lock = buttons.clone();
        let undo_click_lock = buttons.clone();
        let redo_click_lock = buttons;
        let caption = p.alt;
        let ready_state = move || {
            !locked(&ready) && marks.with(|m| m.selected(mode_now()).is_some()) && !field.text().trim().is_empty()
        };
        let stage = div()
            .named("image-edit-region-image")
            .role(Role::Group)
            .focusable()
            .track_focus(focus)
            .interaction(interaction)
            .aria_label(move || {
                Some(format!(
                    "{} · Edit region. Enter adds a rectangle. Arrows move it; Alt resizes it.",
                    read(&caption)
                ))
            })
            .position(Position::Relative)
            .width(pct(100.0))
            .aspect_ratio(move || match (read(&ratio.width), read(&ratio.height)) {
                (Some(w), Some(h)) if w > 0 && h > 0 => MediaRatio::Size(w, h).value(),
                _ => read(&ratio.aspect_ratio).value(),
            })
            .overflow(Overflow::Hidden)
            .radius(move || c.get().radius.lg)
            .ring(move || interaction.focus_visible().then(|| Ring::new(2.0, c.get().accent)))
            .background(move || Some(c.get().inset))
            .on_click(move |e| {
                if locked(&tap) {
                    return;
                }
                focus.focus();
                if mode.get_untracked() == Some(ImageEditMode::Brush) {
                    let before = marks.get_untracked();
                    let r = brush.get_untracked() * 0.5;
                    marks.update(|m| {
                        m.brush.push(MaskStroke {
                            points: vec![point(e.x, e.y, e.bounds)],
                            radius: (r / e.bounds.width.max(1.0), r / e.bounds.height.max(1.0)),
                        })
                    });
                    record(before);
                    point_report();
                }
            })
            .on_drag(move |e| {
                if locked(&drag) {
                    if let Some(g) = gesture.get_untracked() {
                        marks.set(g.before);
                        gesture.set(None);
                    }
                    return;
                }
                let at = point(e.x, e.y, e.bounds);
                match e.phase {
                    DragPhase::Start => {
                        let before = marks.get_untracked();
                        let wide = if e.kind == gui::layer::PointerKind::Touch {
                            22.0
                        } else {
                            12.0
                        };
                        gesture.set(Some(Gesture {
                            operation: operation(at, before.rect, e.bounds, wide),
                            before,
                            origin: at,
                            mode: mode.get_untracked().unwrap_or_default(),
                            moved: false,
                        }));
                    }
                    DragPhase::Move => {
                        let Some(mut g) = gesture.get_untracked() else {
                            return;
                        };
                        if mode.get_untracked().unwrap_or_default() != g.mode {
                            marks.set(g.before);
                            gesture.set(None);
                            return;
                        }
                        if !g.moved
                            && ((at.x - g.origin.x) * e.bounds.width).hypot((at.y - g.origin.y) * e.bounds.height)
                                < primitives::carousel::CLICK_SLOP
                        {
                            return;
                        }
                        gui::interact::claim_press();
                        if !g.moved && g.mode == ImageEditMode::Brush {
                            let r = brush.get_untracked() * 0.5;
                            marks.update(|m| {
                                m.brush.push(MaskStroke {
                                    points: vec![g.origin],
                                    radius: (r / e.bounds.width.max(1.0), r / e.bounds.height.max(1.0)),
                                })
                            });
                        }
                        g.moved = true;
                        marks.update(|m| match g.mode {
                            ImageEditMode::Rect => {
                                m.rect = Some(match g.operation {
                                    RectOperation::Draw => between(g.origin, at),
                                    RectOperation::Resize(anchor) => between(anchor, at),
                                    RectOperation::Move(r) => MaskRect {
                                        x: (r.x + at.x - g.origin.x).clamp(0.0, (1.0 - r.width).max(0.0)),
                                        y: (r.y + at.y - g.origin.y).clamp(0.0, (1.0 - r.height).max(0.0)),
                                        ..r
                                    },
                                })
                            }
                            ImageEditMode::Brush => {
                                if let Some(stroke) = m.brush.last_mut() {
                                    stroke.points.push(at);
                                }
                            }
                        });
                        gesture.set(Some(g));
                    }
                    DragPhase::End => {
                        if let Some(g) = gesture.get_untracked().filter(|g| g.moved) {
                            record(g.before);
                            end_report();
                        }
                        gesture.set(None);
                    }
                    DragPhase::Cancel => {
                        if let Some(g) = gesture.get_untracked() {
                            marks.set(g.before);
                        }
                        gesture.set(None);
                    }
                }
            })
            .on_pointer_move(move |e| hover.set(Some(point(e.x, e.y, e.bounds))))
            .on_hover(move |inside| {
                if !inside {
                    hover.set(None);
                }
            })
            .on_key_down(move |ev| {
                if locked(&down) {
                    return false;
                }
                let command = ev.modifiers.primary();
                let active = mode.get_untracked().unwrap_or_default();
                if command && (key_is(ev, "z") || key_is(ev, "y")) {
                    if !ev.repeat {
                        travel(key_is(ev, "z") && !ev.modifiers.shift);
                        key_report();
                    }
                } else if (ev.is(NamedKey::Delete) || ev.is(NamedKey::Backspace)) && !ev.repeat {
                    let before = marks.get_untracked();
                    marks.update(|m| m.clear(active));
                    record(before);
                    key_report();
                } else if ev.is(NamedKey::Enter) && active == ImageEditMode::Rect {
                    if marks.with_untracked(|m| m.rect.is_none()) {
                        let before = marks.get_untracked();
                        marks.update(|m| m.rect = Some(center()));
                        record(before);
                        key_report();
                    }
                } else if let Some((x, y)) = arrows(ev).filter(|_| active == ImageEditMode::Rect) {
                    let previous = marks.get_untracked();
                    let Some(mut r) = previous.rect else {
                        return false;
                    };
                    if held.get_untracked().is_none() {
                        held.set(Some(previous));
                    }
                    let step = if ev.modifiers.shift { 0.1 } else { 0.01 };
                    let dx = if direction.get() == Direction::Rtl {
                        -x * step
                    } else {
                        x * step
                    };
                    if ev.modifiers.alt {
                        r.width = (r.width + dx).clamp(0.0, 1.0 - r.x);
                        r.height = (r.height + y * step).clamp(0.0, 1.0 - r.y);
                    } else {
                        r.x = (r.x + dx).clamp(0.0, 1.0 - r.width);
                        r.y = (r.y + y * step).clamp(0.0, 1.0 - r.height);
                    }
                    marks.update(|m| m.rect = Some(r));
                    announce.set(format!(
                        "{:.0}% wide, {:.0}% high, at {:.0}% across and {:.0}% down",
                        r.width * 100.0,
                        r.height * 100.0,
                        r.x * 100.0,
                        r.y * 100.0
                    ));
                } else {
                    return false;
                }
                true
            })
            .on_key_up(move |ev| {
                if arrows(ev).is_some() {
                    if let Some(before) = held.get_untracked() {
                        held.set(None);
                        if locked(&up) {
                            marks.set(before);
                        } else {
                            record(before);
                            report();
                        }
                        return true;
                    }
                }
                false
            })
            .child(picture(move || read(&img), move || read(&alt)))
            .child(sketch(move || {
                overlay(marks.get(), mode_now(), brush.get(), hover.get(), c)
            }));
        column(8.0)
            .named("image-edit-region")
            .child(
                row(6.0)
                    .role(Role::Group)
                    .aria_label(Some("Selection tool".to_owned()))
                    .children(
                        [(ImageEditMode::Rect, "Rectangle"), (ImageEditMode::Brush, "Brush")].map(|(kind, caption)| {
                            let p = tools.clone();
                            button(ButtonVariant::Outline, ButtonSize::Sm)
                                .named(if kind == ImageEditMode::Rect {
                                    "image-edit-region-rect"
                                } else {
                                    "image-edit-region-brush"
                                })
                                .disabled(move || locked(&p))
                                .into_div()
                                .aria_pressed(move || Some(gui::Toggled::from(mode_now() == kind)))
                                .child(text(caption))
                                .on_click(move |_| mode.set(kind))
                        }),
                    )
                    .child(show(
                        move || mode_now() == ImageEditMode::Brush,
                        move || {
                            let (blocked_a, blocked_b) = (tool_brush.clone(), brush_state.clone());
                            row(4.0)
                                .child(
                                    button(ButtonVariant::Ghost, ButtonSize::Xs)
                                        .disabled(move || locked(&blocked_a))
                                        .aria_label("Smaller brush")
                                        .child(text("−"))
                                        .on_click(move |_| brush.update(|n| *n = (*n - 4.0).max(8.0))),
                                )
                                .child(text_bound(move || format!("Brush {:.0} px", brush.get())))
                                .child(
                                    button(ButtonVariant::Ghost, ButtonSize::Xs)
                                        .disabled(move || locked(&blocked_b))
                                        .aria_label("Larger brush")
                                        .child(text("+"))
                                        .on_click(move |_| brush.update(|n| *n = (*n + 4.0).min(96.0))),
                                )
                        },
                    ))
                    .child(
                        button(ButtonVariant::Ghost, ButtonSize::Sm)
                            .named("image-edit-region-undo")
                            .disabled(move || locked(&undo_lock) || undo.with(Vec::is_empty))
                            .child(text("Undo"))
                            .on_click(move |_| {
                                if !locked(&undo_click_lock) {
                                    travel(true);
                                    undo_report();
                                }
                            }),
                    )
                    .child(
                        button(ButtonVariant::Ghost, ButtonSize::Sm)
                            .named("image-edit-region-redo")
                            .disabled(move || locked(&redo_lock) || redo.with(Vec::is_empty))
                            .child(text("Redo"))
                            .on_click(move |_| {
                                if !locked(&redo_click_lock) {
                                    travel(false);
                                    redo_report();
                                }
                            }),
                    )
                    .child(
                        button(ButtonVariant::Ghost, ButtonSize::Sm)
                            .named("image-edit-region-clear")
                            .disabled(move || locked(&clear_lock) || marks.with(|m| m.selected(mode_now()).is_none()))
                            .child(text("Clear"))
                            .on_click(move |_| {
                                if !locked(&clear_click_lock) {
                                    let before = marks.get_untracked();
                                    marks.update(|m| m.clear(mode.get_untracked().unwrap_or_default()));
                                    record(before);
                                    clear_report();
                                }
                            }),
                    ),
            )
            .child(stage)
            .child(
                gui::text_input(&field)
                    .multiline()
                    .named("image-edit-region-prompt")
                    .disabled(move || locked(&input))
                    .aria_label("Describe the edit")
                    .placeholder("Describe the edit".to_owned())
                    .padding(8.0)
                    .border(1.0)
                    .border_color(move || c.get().border)
                    .radius(move || c.get().radius.md)
                    .on_key_down(move |ev| ev.is(NamedKey::Enter) && !ev.modifiers.shift && submit()),
            )
            .child(
                button(ButtonVariant::Default, ButtonSize::Sm)
                    .named("image-edit-region-submit")
                    .disabled(move || !ready_state())
                    .child(text_bound(move || {
                        if read(&label.submitting) {
                            "Editing region".into()
                        } else {
                            read(&label.submit_label)
                        }
                    }))
                    .on_click(move |_| {
                        button_submit();
                    }),
            )
            .child(crate::conversation::parts::announcer(
                "image-edit-region-announcement",
                move || announce.get(),
            ))
    })
    .into_element()
}
