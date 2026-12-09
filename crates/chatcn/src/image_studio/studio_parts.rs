use gui::component::once::UseModel;
use gui::prelude::*;
use gui::{Computed, Div, ImageSource, Key, KeyEvent, NamedKey, Role, Signal, Toggled, div, text, text_bound};
use std::time::Duration;

pub(super) use crate::observability::parts::{col, row};

macro_rules! binding {
    ($field:ident, $ty:ty, $model:ident, $default:ident, $change:ident) => {
        /// Set the corresponding property.
        #[doc = "Bind to a writable model."]
        pub fn $model(mut self, model: impl Into<gui::Model<$ty>>) -> Self {
            self.$field = self.$field.with_model(model);
            self
        }
        /// Set the corresponding property.
        #[doc = "Set a controlled value."]
        pub fn $field<M>(mut self, value: impl gui::value::IntoValue<$ty, M>) -> Self {
            self.$field = self.$field.with_value(value);
            self
        }
        /// Set the corresponding property.
        #[doc = "Set the starting value."]
        pub fn $default(mut self, value: $ty) -> Self {
            self.$field = self.$field.with_default(value);
            self
        }
        /// Set the corresponding property.
        #[doc = "Report changes."]
        pub fn $change(mut self, callback: impl Fn($ty) + 'static) -> Self {
            self.$field = self.$field.on_change(callback);
            self
        }
    };
}
pub(super) use binding;

macro_rules! reactive {
    ($($field:ident: $ty:ty),+ $(,)?) => {$(
        /// Set the corresponding property.
        #[doc = concat!("Bind ", stringify!($field), ".")]
        pub fn $field<M>(mut self, value: impl gui::value::IntoValue<$ty, M>) -> Self {
            self.$field = value.into_value();
            self
        }
    )+}
}
pub(super) use reactive;

macro_rules! handler {
    ($($field:ident: $ty:ty),+ $(,)?) => {$(
        /// Set the corresponding property.
        #[doc = concat!("Set ", stringify!($field), ".")]
        pub fn $field(mut self, callback: impl Fn($ty) + 'static) -> Self {
            self.$field = Some(gui::Callback::new(callback));
            self
        }
    )+}
}
pub(super) use handler;

/// An image with original straight-alpha pixels for local editing and analysis.
///
/// The GUI image is built once, so every read of one raster yields the same [`ImageSource`]: a view keyed
/// by that image keeps its row when the raster is read again, live or by the cold rebuild.
#[derive(Clone, Debug)]
pub struct StudioRaster {
    width: u32,
    height: u32,
    rgba: std::sync::Arc<[u8]>,
    image: ImageSource,
}

impl PartialEq for StudioRaster {
    fn eq(&self, other: &Self) -> bool {
        self.width == other.width && self.height == other.height && self.rgba == other.rgba
    }
}

impl Eq for StudioRaster {}

impl StudioRaster {
    /// Validate an RGBA buffer and its dimensions.
    pub fn new(width: u32, height: u32, rgba: impl Into<std::sync::Arc<[u8]>>) -> Option<Self> {
        let rgba = rgba.into();
        let len = usize::try_from(width)
            .ok()?
            .checked_mul(usize::try_from(height).ok()?)?
            .checked_mul(4)?;
        if len == 0 || rgba.len() != len {
            return None;
        }
        let image = ImageSource::from_rgba(width, height, &rgba)?;
        Some(Self { width, height, rgba, image })
    }

    /// Original dimensions.
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Straight-alpha RGBA rows.
    pub fn rgba(&self) -> &[u8] {
        &self.rgba
    }

    /// A decoded GUI image of the raster.
    pub fn image(&self) -> Option<ImageSource> {
        Some(self.image.clone())
    }

    /// Encode the straight-alpha pixels as PNG.
    pub fn png(&self) -> Option<Vec<u8>> {
        gui::Pixels::from_straight(self.width, self.height, &self.rgba)?
            .encode_png()
            .ok()
    }
}

/// State of one tile or node.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StudioStatus {
    /// Waiting for a result.
    Queued,
    /// Rendering.
    Running,
    /// Result available.
    #[default]
    Ready,
    /// The operation failed.
    Failed,
}

impl StudioStatus {
    /// Provide label handling for studio status.
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Queued => "Queued",
            Self::Running => "Generating…",
            Self::Ready => "Ready",
            Self::Failed => "Failed",
        }
    }
}

/// Provide card handling for studio status.
pub(super) fn card() -> Div {
    let c = crate::use_chatcn();
    col(10.0)
        .padding(14.0)
        .min_width(0.0)
        .background(move || c.get().card)
        .text_color(move || c.get().fg)
        .border(1.0)
        .border_color(move || c.get().border)
        .radius(move || c.get().radius.lg)
}

/// Provide button handling for studio status.
pub(super) fn button(name: &'static str, words: impl Fn() -> String + 'static) -> Div {
    shadcn::button(shadcn::ButtonVariant::Ghost, shadcn::ButtonSize::Sm)
        .named(name)
        .min_height(28.0)
        .hit_slop(5.0)
        .child(text_bound(words))
        .into()
}

/// Provide action handling for studio status.
pub(super) fn action(name: &'static str, words: &'static str, run: impl Fn() + 'static) -> Div {
    button(name, move || words.to_owned()).on_click(move |_| run())
}

/// Picture key for this component.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct PictureKey(
    /// Image source used as the view key.
    pub(super) ImageSource,
);
impl Eq for PictureKey {}

/// A picture of a raster computed from other state, keyed by its pixels: recomputing equal pixels keeps the
/// mounted image, where a key by [`ImageSource`] identity would remount on every recompute.
pub(super) fn picture_raster_height(
    src: impl Fn() -> Option<StudioRaster> + 'static,
    alt: impl Fn() -> String + 'static,
    height: impl Fn() -> f32 + 'static,
) -> Div {
    let c = crate::use_chatcn();
    div()
        .height(height)
        .width(pct(100.0))
        .overflow(Overflow::Hidden)
        .background(move || c.get().inset)
        .radius(move || c.get().radius.md)
        .role(Role::Image)
        .aria_label(move || Some(alt()))
        .child(gui::component::dynamic_view(src, move |raster| match raster {
            Some(raster) => gui::image(raster.image.clone())
                .width(pct(100.0))
                .height(pct(100.0))
                .into_element(),
            None => div()
                .height(pct(100.0))
                .align_items(Align::Center)
                .justify_content(Justify::Center)
                .child(text("Image unavailable"))
                .into_element(),
        }))
}

/// Provide picture handling for picture key.
pub(super) fn picture(
    src: impl Fn() -> Option<ImageSource> + 'static,
    alt: impl Fn() -> String + 'static,
    h: f32,
) -> Div {
    picture_height(src, alt, move || h)
}

/// Provide picture height handling for picture key.
pub(super) fn picture_height(
    src: impl Fn() -> Option<ImageSource> + 'static,
    alt: impl Fn() -> String + 'static,
    height: impl Fn() -> f32 + 'static,
) -> Div {
    let c = crate::use_chatcn();
    div()
        .height(height)
        .width(pct(100.0))
        .overflow(Overflow::Hidden)
        .background(move || c.get().inset)
        .radius(move || c.get().radius.md)
        .role(Role::Image)
        .aria_label(move || Some(alt()))
        .child(gui::component::dynamic_view(
            move || src().map(PictureKey),
            move |source| {
                source.as_ref().map_or_else(
                    || {
                        div()
                            .height(pct(100.0))
                            .align_items(Align::Center)
                            .justify_content(Justify::Center)
                            .child(text("Image unavailable"))
                            .into_element()
                    },
                    |image| {
                        gui::image(image.0.clone())
                            .width(pct(100.0))
                            .height(pct(100.0))
                            .into_element()
                    },
                )
            },
        ))
}

/// Provide heading handling for picture key.
pub(super) fn heading(text: &'static str) -> gui::Text {
    gui::text(text).font_weight(600).text_size(15.0)
}

/// Provide finite handling for picture key.
pub(super) fn finite(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

/// Provide checked handling for picture key.
pub(super) fn checked(value: bool) -> Option<Toggled> {
    Some(if value { Toggled::True } else { Toggled::False })
}

/// Provide character handling for picture key.
pub(super) fn character(event: &KeyEvent, key: &str) -> bool {
    matches!(&event.key, Key::Character(s) if s.eq_ignore_ascii_case(key))
}

/// Provide undo key handling for picture key.
pub(super) fn undo_key(event: &KeyEvent) -> Option<bool> {
    if !event.modifiers.primary() || event.modifiers.alt {
        return None;
    }
    if character(event, "z") {
        return Some(event.modifiers.shift);
    }
    character(event, "y").then_some(true)
}

/// Provide arrow handling for picture key.
pub(super) fn arrow(event: &KeyEvent) -> Option<(f32, f32)> {
    match event.key {
        Key::Named(NamedKey::ArrowLeft) => Some((-1.0, 0.0)),
        Key::Named(NamedKey::ArrowRight) => Some((1.0, 0.0)),
        Key::Named(NamedKey::ArrowUp) => Some((0.0, -1.0)),
        Key::Named(NamedKey::ArrowDown) => Some((0.0, 1.0)),
        _ => None,
    }
}

/// Provide step index handling for picture key.
pub(super) fn step_index(index: usize, length: usize, event: &KeyEvent) -> Option<usize> {
    let end = length.checked_sub(1)?;
    match event.key {
        Key::Named(NamedKey::Home) => Some(0),
        Key::Named(NamedKey::End) => Some(end),
        Key::Named(NamedKey::ArrowRight | NamedKey::ArrowDown) => Some(index.saturating_add(1).min(end)),
        Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowUp) => Some(index.saturating_sub(1)),
        Key::Named(NamedKey::PageDown) => Some(index.saturating_add(8).min(end)),
        Key::Named(NamedKey::PageUp) => Some(index.saturating_sub(8)),
        _ => None,
    }
}

/// History for this component.
pub(super) struct History<T: 'static> {
    past: Signal<Vec<T>>,
    future: Signal<Vec<T>>,
}
impl<T> Copy for History<T> {}
impl<T> Clone for History<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T: Clone + PartialEq + 'static> History<T> {
    /// Provide new handling for history.
    pub(super) fn new() -> Self {
        Self {
            past: Signal::new(Vec::new()),
            future: Signal::new(Vec::new()),
        }
    }

    /// Provide push handling for history.
    pub(super) fn push(self, before: T, after: &T) {
        if &before != after {
            self.past.update(|past| {
                if past.len() == 64 {
                    past.remove(0);
                }
                past.push(before);
            });
            self.future.set(Vec::new());
        }
    }

    /// Provide can handling for history.
    pub(super) fn can(self, redo: bool) -> bool {
        !(if redo { self.future } else { self.past }).with(Vec::is_empty)
    }

    /// Provide travel handling for history.
    pub(super) fn travel(self, current: T, redo: bool) -> Option<T> {
        let (from, to) = if redo {
            (self.future, self.past)
        } else {
            (self.past, self.future)
        };
        let next = from.with_untracked(|entries| entries.last().cloned())?;
        from.update(|entries| {
            entries.pop();
        });
        to.update(|entries| entries.push(current));
        Some(next)
    }
}

/// Provide window handling for history.
pub(super) fn window<T: Clone + Default + PartialEq + 'static, E: IntoElement>(
    list: &gui::ListState,
    rows: Computed<Vec<T>>,
    id: impl Fn(&T) -> &str + Copy + 'static,
    view: impl Fn(Computed<T>) -> E + 'static,
) -> Div {
    gui::virtual_each(
        list,
        move || rows.with(|rows| u64::try_from(rows.len()).unwrap_or(u64::MAX)),
        move |at| {
            rows.with(|rows| {
                usize::try_from(at)
                    .ok()
                    .and_then(|n| rows.get(n))
                    .map_or(0, |r| gui::key_of(id(r)))
            })
        },
        move |row| {
            view(Computed::new(move || {
                rows.with(|rows| {
                    usize::try_from(row.index())
                        .ok()
                        .and_then(|n| rows.get(n))
                        .filter(|item| gui::key_of(id(item)) == row.key())
                        .cloned()
                        .unwrap_or_default()
                })
            }))
        },
    )
}

/// Provide delay handling for history.
pub(super) fn delay(pending: impl Fn() -> bool + 'static, duration: Duration) -> Signal<bool> {
    let visible = Signal::new(false);
    let timer = Signal::new(None);
    let update = move |on| {
        if let Some(id) = timer.get_untracked() {
            gui::clock::cancel(id);
            timer.set(None);
        }
        visible.set(false);
        if on {
            timer.set(Some(gui::clock::after(duration, move || {
                timer.set(None);
                visible.set(true);
            })));
        }
    };
    let initial = gui::untrack(&pending);
    if initial {
        gui::on_mounted(move || update(true));
    }
    let _watch = gui::watch(pending, move |on, _| update(*on));
    visible
}

/// Provide input field handling for history.
pub(super) fn input_field(model: UseModel<String>) -> gui::TextField {
    let read = move || model.get().unwrap_or_default();
    let field = gui::TextField::new(gui::untrack(read));
    let _sync = gui::watch(read, move |value, _| {
        if field.text() != *value {
            field.set_text(value.clone());
        }
    });
    let _edit = gui::watch(move || field.text(), move |value, _| model.set(value.clone()));
    field
}

/// Record one press and consume a second press on the same stable id.
pub(super) fn double_press(last: Signal<Option<(String, Duration)>>, id: &str) -> bool {
    let now = gui::clock::current_time();
    if last.with_untracked(|press| {
        press
            .as_ref()
            .is_some_and(|(before, time)| before == id && now.saturating_sub(*time) <= Duration::from_millis(350))
    }) {
        last.set(None);
        true
    } else {
        last.set(Some((id.to_owned(), now)));
        false
    }
}
