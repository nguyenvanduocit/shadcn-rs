use gui::component::once::UseModel;
use gui::prelude::*;
use gui::{Div, Key, KeyEvent, NamedKey, Signal, text_bound};
use shadcn::{ButtonSize, ButtonVariant, DialogProps, ModalRoot};

pub(super) use crate::observability::parts::{col, row};

macro_rules! binding {
    ($field:ident, $ty:ty, $model:ident, $default:ident, $change:ident) => {
        #[doc = "Bind to a writable model."]
        pub fn $model(mut self, model: impl Into<gui::Model<$ty>>) -> Self {
            self.$field = self.$field.with_model(model);
            self
        }
        #[doc = "Set a controlled value."]
        pub fn $field<M>(mut self, value: impl gui::value::IntoValue<$ty, M>) -> Self {
            self.$field = self.$field.with_value(value);
            self
        }
        #[doc = "Set the initial uncontrolled value."]
        pub fn $default(mut self, value: $ty) -> Self {
            self.$field = self.$field.with_default(value);
            self
        }
        #[doc = "Report requested changes."]
        pub fn $change(mut self, callback: impl Fn($ty) + 'static) -> Self {
            self.$field = self.$field.on_change(callback);
            self
        }
    };
}
pub(super) use binding;

macro_rules! reactive {
    ($($field:ident: $ty:ty),+ $(,)?) => {$(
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
        #[doc = concat!("Set ", stringify!($field), ".")]
        pub fn $field(mut self, callback: impl Fn($ty) + 'static) -> Self {
            self.$field = Some(gui::Callback::from(callback));
            self
        }
    )+}
}
pub(super) use handler;

pub(super) fn card() -> Div {
    let c = crate::use_chatcn();
    col(8.0)
        .padding(12.0)
        .min_width(0.0)
        .border(1.0)
        .border_color(move || c.get().border)
        .background(move || c.get().card)
        .text_color(move || c.get().fg)
        .radius(move || c.get().radius.lg)
}

pub(super) fn control(name: &'static str, label: impl Fn() -> String + 'static) -> Div {
    shadcn::button(ButtonVariant::Ghost, ButtonSize::Default)
        .named(name)
        .min_height(32.0)
        .child(text_bound(label))
        .into()
}

pub(super) fn action(name: &'static str, label: &'static str, run: impl Fn() + 'static) -> Div {
    control(name, move || label.to_owned()).on_click(move |_| run())
}

pub(super) fn modal(root: ModalRoot<DialogProps>, open: UseModel<bool>) -> ModalRoot<DialogProps> {
    let current = move || open.get().unwrap_or_default();
    let shown = Signal::new(gui::untrack(current));
    let _sync = gui::watch(current, move |value, _| shown.set(*value));
    root.open(shown).on_open_change(move |value| {
        shown.set(gui::untrack(current));
        open.set(value);
    })
}

pub(super) fn shortcut(event: &KeyEvent, key: char, shift: bool) -> bool {
    !event.repeat
        && event.modifiers.primary()
        && event.modifiers.shift == shift
        && !event.modifiers.alt
        && matches!(&event.key, Key::Character(s) if s.eq_ignore_ascii_case(&key.to_string()))
}

pub(super) fn adjacent<'a, T>(rows: &'a [T], active: impl Fn(&T) -> bool, key: &Key) -> Option<&'a T> {
    let cursor = rows.iter().position(active);
    match key {
        Key::Named(NamedKey::Home) => rows.first(),
        Key::Named(NamedKey::End) => rows.last(),
        Key::Named(NamedKey::ArrowDown | NamedKey::ArrowRight) => cursor
            .and_then(|n| rows.get(n.saturating_add(1)))
            .or_else(|| rows.first()),
        Key::Named(NamedKey::ArrowUp | NamedKey::ArrowLeft) => cursor
            .and_then(|n| n.checked_sub(1))
            .and_then(|n| rows.get(n))
            .or_else(|| rows.last()),
        _ => None,
    }
}

pub(super) fn field(model: UseModel<String>) -> gui::TextField {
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

pub(super) fn window_rows<T: Clone + Default + PartialEq + 'static, E: gui::IntoElement>(
    state: &gui::list::ListState,
    rows: gui::Computed<Vec<T>>,
    id: impl Fn(&T) -> &str + Copy + 'static,
    view: impl Fn(gui::Computed<T>) -> E + 'static,
) -> Div {
    gui::list::virtual_each(
        state,
        move || rows.with(|rows| u64::try_from(rows.len()).unwrap_or(u64::MAX)),
        move |index| {
            rows.with(|rows| {
                usize::try_from(index)
                    .ok()
                    .and_then(|index| rows.get(index))
                    .map_or(0, |item| gui::key_of(id(item)))
            })
        },
        move |row| {
            view(gui::Computed::new(move || {
                let at = usize::try_from(row.index()).ok();
                rows.with(|rows| {
                    at.and_then(|at| rows.get(at))
                        .filter(|r| gui::key_of(id(r)) == row.key())
                        .cloned()
                        .unwrap_or_default()
                })
            }))
        },
    )
}

pub(super) fn reveal_row<T>(list: gui::list::ListState, rows: &[T], matches: impl Fn(&T) -> bool) {
    if let Some(index) = rows.iter().position(matches).and_then(|n| u64::try_from(n).ok()) {
        list.scroll_to_row(index);
    }
}

pub(super) fn marked_spans(words: String, mut ranges: Vec<std::ops::Range<usize>>, fill: gui::Color) -> Vec<gui::Span> {
    ranges.retain(|r| r.start < r.end && words.get(r.clone()).is_some());
    ranges.sort_by_key(|r| r.start);
    let mut spans = Vec::new();
    let mut previous = 0;
    for range in ranges {
        if range.end <= previous {
            continue;
        }
        let start = previous.max(range.start);
        if let Some(prefix) = words.get(previous..start).filter(|s| !s.is_empty()) {
            spans.push(gui::span(prefix));
        }
        if let Some(hit) = words.get(start..range.end) {
            spans.push(gui::span(hit).background(fill).font_weight(600));
        }
        previous = range.end;
    }
    if let Some(tail) = words.get(previous..).filter(|s| !s.is_empty()) {
        spans.push(gui::span(tail));
    }
    spans
}

pub(super) fn match_ranges(words: &str, query: &str) -> Vec<std::ops::Range<usize>> {
    let query = query.to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    let mut folded = String::new();
    let mut boundaries = Vec::new();
    for (at, ch) in words.char_indices() {
        boundaries.push((folded.len(), at));
        folded.extend(ch.to_lowercase());
    }
    boundaries.push((folded.len(), words.len()));
    folded
        .match_indices(&query)
        .filter_map(|(start, found)| {
            let end = start.checked_add(found.len())?;
            let first_boundary = boundaries
                .partition_point(|(offset, _)| *offset <= start)
                .saturating_sub(1);
            let end_boundary = boundaries.partition_point(|(offset, _)| *offset < end);
            Some(boundaries.get(first_boundary)?.1..boundaries.get(end_boundary)?.1)
        })
        .collect()
}
