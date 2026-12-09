use gui::component::show;
use gui::prelude::*;
use gui::{Callback, Computed, Div, DragPhase, ImageSource, KeyEvent, NamedKey, Signal, Toggled, ValueRange};
use shadcn::{ButtonSize, ButtonVariant, button};

/// Key structure by identity and keep partial-equality payloads in bindings.
/// The table is shared by all rows, so reading a row never scans the list.
pub(super) fn keyed<T, K, E>(
    items: impl Fn() -> Vec<T> + 'static,
    key: impl Fn(&T) -> K + 'static,
    view: impl Fn(KeyedRow<T, K>) -> E + 'static,
) -> impl IntoElement
where
    T: Clone + Default + PartialEq + 'static,
    K: Clone + Eq + std::hash::Hash + std::fmt::Debug + 'static,
    E: IntoElement,
{
    let data = Computed::new(move || {
        let mut order = Vec::new();
        let mut table = std::collections::HashMap::new();
        for item in items() {
            let id = key(&item);
            if !table.contains_key(&id) {
                order.push(id.clone());
            }
            table.insert(id, item);
        }
        (order, table)
    });
    gui::component::each(
        move || data.with(|(order, _)| order.clone()),
        Clone::clone,
        move |row| {
            let item =
                Computed::new(move || data.with(|(_, table)| table.get(&row.key()).cloned().unwrap_or_default()));
            view(KeyedRow { row, item })
        },
    )
}

/// Keyed row for this component.
pub(super) struct KeyedRow<T: 'static, K: 'static> {
    row: gui::component::Row<K, K>,
    item: Computed<T>,
}
impl<T, K> Clone for KeyedRow<T, K> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T, K> Copy for KeyedRow<T, K> {}
impl<T: Clone + PartialEq, K: Clone> KeyedRow<T, K> {
    /// Provide key handling for keyed row.
    pub(super) fn key(self) -> K {
        self.row.key()
    }
    /// Provide item handling for keyed row.
    pub(super) fn item(self) -> T {
        self.item.get()
    }
}
use std::time::Duration;

pub(super) use crate::commerce::parts::windowed;
pub(super) use crate::evals::scores_parts::OnePress;
pub(super) use crate::generative_ui::parts::{Timer, narrow};
pub(super) use crate::observability::parts::{col, quiet, row};
use crate::theme::use_chatcn;

/// Host-decoded frame with its presentation time in seconds.
#[derive(Clone, Debug, PartialEq)]
pub struct VideoFrame {
    /// The at for this record.
    pub at: f64,
    /// The image for this record.
    pub image: ImageSource,
}

/// A sorted set of decoded frames, shared by all consumers of a take.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClipSource {
    duration: f64,
    /// Frame rate used for time conversion.
    pub fps: super::timecode::FrameRate,
    frames: std::sync::Arc<Vec<VideoFrame>>,
}
impl ClipSource {
    /// Create a source from decoded frames. Invalid timestamps are discarded.
    #[must_use]
    pub fn new(duration: f64, fps: super::timecode::FrameRate, mut frames: Vec<VideoFrame>) -> Self {
        let duration = positive(duration);
        frames.retain(|f| f.at.is_finite() && (0.0..=duration).contains(&f.at));
        frames.sort_by(|a, b| a.at.total_cmp(&b.at));
        Self {
            duration,
            fps,
            frames: std::sync::Arc::new(frames),
        }
    }
    /// A still of a given duration.
    #[must_use]
    pub fn still(duration: f64, image: ImageSource) -> Self {
        Self::new(
            duration,
            super::timecode::FrameRate::default(),
            vec![VideoFrame { at: 0.0, image }],
        )
    }
    /// Clip duration in seconds.
    #[must_use]
    pub fn duration(&self) -> f64 {
        self.duration
    }
    /// Last frame at or before the requested time, or the first frame.
    #[must_use]
    pub fn frame_at(&self, at: f64) -> Option<ImageSource> {
        self.frames
            .get(self.frames.partition_point(|f| f.at <= at).saturating_sub(1))
            .map(|f| f.image.clone())
    }
}
/// A labelled time point on a clip.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct VideoMarker {
    /// Stable identifier.
    pub id: String,
    /// The at for this record.
    pub at: f64,
    /// Display label.
    pub label: String,
}
impl VideoMarker {
    setters!(id:String,at:f64,label:String);
}
/// In and out points in seconds.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VideoSpan {
    /// The start for this record.
    pub start: f64,
    /// The end for this record.
    pub end: f64,
}
impl VideoSpan {
    /// Clamp endpoints and put them in chronological order.
    #[must_use]
    pub fn bounded(self, duration: f64) -> Self {
        let a = clamp(self.start, 0.0, duration);
        let b = clamp(self.end, 0.0, duration);
        Self {
            start: a.min(b),
            end: a.max(b),
        }
    }
    /// Length of the span.
    #[must_use]
    pub fn length(self) -> f64 {
        positive(self.end - self.start)
    }
}
/// Coordinates relative to a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VideoPoint {
    /// The x for this record.
    pub x: f64,
    /// The y for this record.
    pub y: f64,
}
impl VideoPoint {
    /// Provide unit handling for video point.
    pub(super) fn unit(self) -> Self {
        Self {
            x: unit(self.x),
            y: unit(self.y),
        }
    }
    /// Provide offset handling for video point.
    pub(super) fn offset(self, x: f64, y: f64) -> Self {
        Self {
            x: self.x + x,
            y: self.y + y,
        }
        .unit()
    }
}
/// Provide positive handling for video point.
pub(super) fn positive(v: f64) -> f64 {
    if v.is_finite() { v.max(0.0) } else { 0.0 }
}
/// Provide clamp handling for video point.
pub(super) fn clamp(v: f64, min: f64, max: f64) -> f64 {
    let min = if min.is_finite() { min } else { 0.0 };
    let max = if max.is_finite() { max.max(min) } else { min };
    if v.is_finite() { v.clamp(min, max) } else { min }
}
/// Provide unit handling for video point.
pub(super) fn unit(v: f64) -> f64 {
    clamp(v, 0.0, 1.0)
}
/// Provide ratio handling for video point.
pub(super) fn ratio(v: f64, total: f64) -> f64 {
    if total > 0.0 { unit(v / total) } else { 0.0 }
}
/// Provide at pointer handling for video point.
pub(super) fn at_pointer(e: &gui::DragEvent) -> VideoPoint {
    VideoPoint {
        x: ratio(f64::from(e.x - e.bounds.x), f64::from(e.bounds.width)),
        y: ratio(f64::from(e.y - e.bounds.y), f64::from(e.bounds.height)),
    }
}
/// Provide panel handling for video point.
pub(super) fn panel(name: &'static str) -> Div {
    let c = use_chatcn();
    col(8.0)
        .named(name)
        .width(pct(100.0))
        .padding(12.0)
        .radius(move || c.get().radius.lg)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().card)
}
/// Provide title handling for video point.
pub(super) fn title(label: impl Fn() -> String + 'static) -> gui::Text {
    let c = use_chatcn();
    gui::text_bound(label)
        .text_size(14.0)
        .font_weight(600)
        .text_color(move || c.get().fg)
}
/// Provide action handling for video point.
pub(super) fn action(
    name: &'static str,
    label: impl Fn() -> String + 'static,
    blocked: impl Fn() -> bool + Copy + 'static,
    run: impl Fn() + 'static,
) -> Div {
    button(ButtonVariant::Outline, ButtonSize::Sm)
        .named(name)
        .disabled(blocked)
        .on_click(move |_| {
            if !gui::untrack(blocked) {
                run();
            }
        })
        .child(gui::text_bound(label))
        .into_div()
}
/// Provide simple handling for video point.
pub(super) fn simple(name: &'static str, label: &'static str, run: impl Fn() + 'static) -> Div {
    action(name, move || label.into(), || false, run)
}
/// Provide toggle handling for video point.
pub(super) fn toggle(d: Div, checked: impl Fn() -> bool + 'static) -> Div {
    d.aria_pressed(move || Some(if checked() { Toggled::True } else { Toggled::False }))
}
/// Provide status handling for video point.
pub(super) fn status(words: impl Fn() -> String + 'static) -> Div {
    col(0.0)
        .role(gui::Role::Status)
        .aria_live(gui::Live::Polite)
        .child(quiet(use_chatcn(), words))
}
/// Provide picture handling for video point.
pub(super) fn picture(
    read: impl Fn() -> Option<ImageSource> + 'static,
    alt: impl Fn() -> String + 'static,
    height: impl Fn() -> f32 + 'static,
) -> Div {
    let c = use_chatcn();
    gui::div()
        .height(height)
        .width(pct(100.0))
        .overflow(Overflow::Hidden)
        .background(move || c.get().inset)
        .role(gui::Role::Image)
        .aria_label(move || Some(alt()))
        .position(Position::Relative)
        .child(
            gui::drawing(move || gui::chunk::Drawing::new(PictureFrame(read())))
                .position(Position::Absolute)
                .inset(0.0)
                .aria_hidden(true)
                .pass_through(),
        )
}

#[derive(Clone, Debug, PartialEq)]
struct PictureFrame(Option<ImageSource>);

impl gui::chunk::Picture for PictureFrame {
    fn draw(&self, area: gui::Bounds, _: f32, _: u64, out: &mut Vec<gui::scene::Item>) {
        if let Some(source) = &self.0 {
            out.push(gui::scene::Item::Image {
                source: source.clone(),
                bounds: area,
                radius: gui::Corners::default(),
                curve: 2.0,
            });
        }
    }
}

/// Provide envelope handling for picture frame.
pub(super) fn envelope(peaks: impl Fn() -> Vec<f32> + 'static, elapsed: impl Fn() -> f64 + 'static) -> gui::Drawn {
    use crate::observability::parts::{Mark, Sketch, sketch};
    let c = use_chatcn();
    let samples = Computed::new(move || crate::conversation::resample_peaks(&peaks(), 72));
    sketch(move || {
        let t = c.get();
        let elapsed = unit(elapsed());
        let marks = samples.with(|samples| {
            samples
                .iter()
                .enumerate()
                .map(|(i, &height)| {
                    let x = crate::observability::parts::fd(i) / 72.0;
                    let half = f32::from(height) / 510.0;
                    Mark::Line {
                        pts: vec![(narrow(x), 0.5 - half), (narrow(x), 0.5 + half)],
                        color: if x <= elapsed { t.accent } else { t.fg_subtle },
                        width: 1.0,
                        dash: None,
                    }
                })
                .collect()
        });
        Sketch { relative: true, marks }
    })
}
/// Provide clock text handling for picture frame.
pub(super) fn clock_text(seconds: f64) -> String {
    let seconds = crate::observability::parts::round_count(positive(seconds).floor());
    let h = seconds / 3600;
    let m = seconds / 60 % 60;
    let s = seconds % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}
/// Provide key step handling for picture frame.
pub(super) fn key_step(e: &KeyEvent, at: f64, lo: f64, hi: f64, step: f64, shift: f64, page: f64) -> Option<f64> {
    let by = if e.modifiers.shift { shift } else { step };
    let next = match e.key {
        gui::Key::Named(NamedKey::ArrowRight | NamedKey::ArrowUp) => at + by,
        gui::Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowDown) => at - by,
        gui::Key::Named(NamedKey::Home) => lo,
        gui::Key::Named(NamedKey::End) => hi,
        gui::Key::Named(NamedKey::PageUp) => at + page,
        gui::Key::Named(NamedKey::PageDown) => at - page,
        _ => return None,
    };
    Some(clamp(next, lo, hi))
}
/// Provide direction handling for picture frame.
pub(super) fn direction(e: &KeyEvent) -> Option<(f64, f64)> {
    match e.key {
        gui::Key::Named(NamedKey::ArrowLeft) => Some((-1.0, 0.0)),
        gui::Key::Named(NamedKey::ArrowRight) => Some((1.0, 0.0)),
        gui::Key::Named(NamedKey::ArrowUp) => Some((0.0, -1.0)),
        gui::Key::Named(NamedKey::ArrowDown) => Some((0.0, 1.0)),
        _ => None,
    }
}
/// Range for this component.
#[derive(Clone, Copy)]
pub(super) struct Range {
    /// The min for this record.
    pub min: f64,
    /// The max for this record.
    pub max: f64,
    /// The step for this record.
    pub step: f64,
    /// The shift for this record.
    pub shift: f64,
    /// The page for this record.
    pub page: f64,
}
impl Range {
    /// Provide time handling for range.
    pub fn time(max: f64, step: f64) -> Self {
        Self {
            min: 0.0,
            max,
            step,
            shift: 1.0,
            page: 5.0,
        }
    }
}
/// Provide range handling for range.
pub(super) fn range(
    name: &'static str,
    label: impl Fn() -> String + 'static,
    value: impl Fn() -> f64 + Copy + 'static,
    spec: impl Fn() -> Range + Copy + 'static,
    words: impl Fn() -> String + 'static,
    disabled: impl Fn() -> bool + Copy + 'static,
    change: impl Fn(f64) + Copy + 'static,
) -> Div {
    let c = use_chatcn();
    let i = Interaction::new();
    let t = move || {
        let s = spec();
        ratio(value() - s.min, s.max - s.min)
    };
    gui::div()
        .named(name)
        .role(gui::Role::Slider)
        .aria_label(move || Some(label()))
        .aria_value_range(move || {
            let s = spec();
            ValueRange::default()
                .min(s.min)
                .max(s.max)
                .now(Some(value()))
                .text(Some(words()))
        })
        .focusable()
        .disabled(disabled)
        .interaction(i)
        .height(22.0)
        .width(pct(100.0))
        .display(Display::Flex)
        .align_items(Align::Center)
        .ring(move || i.focus_visible().then(|| Ring::new(1.0, c.get().accent)))
        .child(
            gui::div()
                .width(pct(100.0))
                .height(4.0)
                .radius(2.0)
                .background(move || c.get().fill)
                .child(
                    gui::div()
                        .width(move || pct(narrow(t() * 100.0)))
                        .height(4.0)
                        .radius(2.0)
                        .background(move || c.get().primary),
                ),
        )
        .on_key_down(move |e| {
            if gui::untrack(disabled) {
                return false;
            }
            let s = gui::untrack(spec);
            if let Some(next) = key_step(e, gui::untrack(value), s.min, s.max, s.step, s.shift, s.page) {
                change(next);
                true
            } else {
                false
            }
        })
        .on_drag(move |e| {
            if gui::untrack(disabled) || e.phase == DragPhase::Cancel || e.bounds.width <= 0.0 {
                return;
            }
            if e.phase == DragPhase::Move {
                gui::interact::claim_press();
            }
            let s = gui::untrack(spec);
            change(s.min + (s.max - s.min) * at_pointer(e).x);
        })
}
/// Own only the uncontrolled value. All decision callbacks are supplied by the live props at the event.
pub(super) fn local<T: Clone + PartialEq + 'static>(
    default: T,
    controlled: impl Fn() -> Option<T> + Copy + 'static,
) -> (
    impl Fn() -> T + Copy + 'static,
    impl Fn(T, Option<Callback<T>>) + Copy + 'static,
) {
    let local = Signal::new(default);
    let get = move || controlled().unwrap_or_else(|| local.get());
    let set = move |next: T, cb: Option<Callback<T>>| {
        if gui::untrack(get) == next {
            return;
        }
        if gui::untrack(controlled).is_none() {
            local.set(next.clone());
        }
        if let Some(cb) = cb {
            cb.call(next);
        }
    };
    (get, set)
}
/// Provide synced field handling for range.
pub(super) fn synced_field(
    value: impl Fn() -> String + Copy + 'static,
    changed: impl Fn(String) + Copy + 'static,
) -> shadcn::Input {
    let s = Signal::new(gui::untrack(value));
    let _watch = gui::watch(value, move |value, _| s.set(value.clone()));
    shadcn::input().model(s).on_change(move |text: String| {
        changed(text);
        s.set(gui::untrack(value));
    })
}
/// Provide animate handling for range.
pub(super) fn animate(active: impl Fn() -> bool + Copy + 'static, tick: impl Fn(f64) + Copy + 'static) {
    fn schedule(
        timer: Timer,
        previous: u64,
        active: impl Fn() -> bool + Copy + 'static,
        tick: impl Fn(f64) + Copy + 'static,
    ) {
        let next = timer.clone();
        timer.start(Duration::from_millis(16), move || {
            if !gui::untrack(active) {
                return;
            }
            let now = gui::clock::frame_nanos();
            let delta = crate::observability::parts::fd64(now.saturating_sub(previous)) / 1_000_000_000.0;
            if delta > 0.0 {
                tick(delta);
            }
            if gui::untrack(active) {
                schedule(next.clone(), now, active, tick);
            }
        });
    }
    let timer = Timer::scoped();
    if gui::untrack(active) {
        schedule(timer.clone(), gui::clock::frame_nanos(), active, tick);
    }
    let _watch = gui::watch(active, move |&on, _| {
        if on {
            schedule(timer.clone(), gui::clock::frame_nanos(), active, tick);
        } else {
            timer.stop();
        }
    });
}
/// Provide controls handling for range.
pub(super) fn controls(
    disabled: impl Fn() -> bool + Copy + 'static,
    run: impl Fn() + Copy + 'static,
    stop: impl Fn() + Copy + 'static,
    field: gui::TextField,
) -> impl Fn(&KeyEvent) -> bool + Copy + 'static {
    move |e| {
        if e.is(NamedKey::Escape) {
            stop();
            return true;
        }
        if !gui::untrack(disabled)
            && e.is(NamedKey::Enter)
            && !e.modifiers.shift
            && !e.repeat
            && !field.edit.with_untracked(|s| s.preedit().is_some())
        {
            run();
            return true;
        }
        false
    }
}
/// Provide move index handling for range.
pub(super) fn move_index<T>(items: &mut Vec<T>, from: usize, to: usize) -> bool {
    if from >= items.len() || to >= items.len() || from == to {
        return false;
    }
    let value = items.remove(from);
    items.insert(to, value);
    true
}
/// Provide alt target handling for range.
pub(super) fn alt_target(e: &KeyEvent, from: usize, len: usize) -> Option<usize> {
    if !e.modifiers.alt {
        return None;
    }
    let last = len.saturating_sub(1);
    match e.key {
        gui::Key::Named(NamedKey::ArrowUp | NamedKey::ArrowLeft) => Some(from.saturating_sub(1)),
        gui::Key::Named(NamedKey::ArrowDown | NamedKey::ArrowRight) => Some(from.saturating_add(1).min(last)),
        gui::Key::Named(NamedKey::Home) => Some(0),
        gui::Key::Named(NamedKey::End) => Some(last),
        _ => None,
    }
}
/// Provide optional action handling for range.
pub(super) fn optional_action(
    visible: impl Fn() -> bool + 'static,
    name: &'static str,
    label: &'static str,
    run: impl Fn() + Copy + 'static,
) -> impl IntoElement {
    show(visible, move || simple(name, label, run))
}
