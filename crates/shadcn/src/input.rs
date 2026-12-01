//! Input (`ui/input`): a one-line text field, and the same frame around a
//! time input (`type="time"`) and a file picker (`type="file"`).
//!
//! As shadcn-vue's `Input` (`useVModel(props, 'modelValue', emits, {
//! passive: true, defaultValue })`), [`input`](fn@crate::input) keeps its own text
//! (`default_value`) or the caller's (`model`, `v-model`); `on_change`
//! hears each edit. What it edits with (the caret, the selection, an IME's
//! composition, focus) is the instance's own, unless the caller hands it a
//! [`TextField`](gui::edit::TextField) to share (`field`), as a form or an input group does.

use std::rc::Rc;

use gui::layout::engine::typed::{Align as StackAlign, Place as StackPlace};
use gui::prelude::*;

const SEGMENT_START: StackPlace = StackPlace {
    x: StackAlign::Start,
    y: StackAlign::Center,
};
use gui::value::Bindings;
use gui::{
    Bind, Color, Div, Element, InputType, Interaction, Model, Properties, Signal, Style, TextField, TextInput, div,
    text, text_input,
};
use primitives::Availability;
use primitives::date::DateStrings;
use primitives::date_field::{HourCycle, Piece, Precision};
use primitives::direction::ReadDirection;
use primitives::time_field::{Time, TimeField, TimeFieldOptions};

use crate::design::use_design;
use crate::focus::StateLook;
use crate::form::Prop;
use crate::theme::{ColorRole, use_theme};
use gui::value::IntoValue;

/// A one-line text input (`<Input>`): empty, and keeping its own text, until
/// told otherwise. Style it as any node; its own classes come first.
#[must_use]
pub fn input() -> Input {
    frame(Input::new("input", Style::default()))
}

/// A text input being built: [`input`] or [`crate::textarea()`].
#[derive(Clone)]
pub struct Input {
    value: Bind<String>,
    field: Option<TextField>,
    name: &'static str,
    style: Style,
    /// The closures given to its setters, bound to the text input's node.
    bindings: Bindings,
    placeholder: Prop<String>,
    input_type: Prop<InputType>,
    read_only: Prop<bool>,
    disabled: Prop<bool>,
    multiline: bool,
    refine: Option<Refine>,
}

/// A caller's change to the text input, after its own styles.
type Refine = Rc<dyn Fn(TextInput) -> TextInput>;

impl Input {
    pub(crate) fn new(name: &'static str, style: Style) -> Self {
        Self {
            value: Bind::default(),
            field: None,
            name,
            // A browser's own `input, textarea { text-align: start }`, and its text cursor.
            style: style.text_align(TextAlign::Left).cursor(Cursor::Text),
            bindings: Bindings::default(),
            placeholder: Prop::fixed(String::new()),
            input_type: Prop::fixed(InputType::Text),
            read_only: Prop::fixed(false),
            disabled: Prop::fixed(false),
            multiline: false,
            refine: None,
        }
    }

    pub(crate) fn multiline(mut self) -> Self {
        self.multiline = true;
        self
    }

    /// The text, kept by the caller (`v-model`).
    #[must_use]
    pub fn model(mut self, model: impl Into<Model<String>>) -> Self {
        self.value = self.value.with_model(model);
        self
    }

    /// The text it starts with when no model is given (`default-value`).
    #[must_use]
    pub fn default_value(mut self, value: impl Into<String>) -> Self {
        self.value = self.value.with_default(value.into());
        self
    }

    /// Call `f` with the text after each edit (`@update:model-value`).
    #[must_use]
    pub fn on_change(mut self, f: impl Into<gui::Callback<String>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }

    /// Edit `field`, which the caller keeps: its text, caret and focus are
    /// the input's (a template ref on the element, as a form library or an
    /// input group takes one).
    #[must_use]
    pub fn field(mut self, field: TextField) -> Self {
        self.field = Some(field);
        self
    }

    /// Sets the hint displayed while the input is empty.
    #[must_use]
    pub fn placeholder<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.placeholder = Prop(value.into_value());
        self
    }

    /// `type="password"`: a bullet per character.
    #[must_use]
    pub fn input_type<M>(mut self, value: impl IntoValue<InputType, M>) -> Self {
        self.input_type = Prop(value.into_value());
        self
    }

    /// `readonly`: selected and copied, not edited.
    #[must_use]
    pub fn read_only<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.read_only = Prop(value.into_value());
        self
    }

    /// Controls whether the user can interact with the control.
    #[must_use]
    pub fn disabled<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.disabled = Prop(value.into_value());
        self
    }

    /// The name the debug tools and scripts find it by.
    #[must_use]
    pub fn named(mut self, name: &'static str) -> Self {
        self.name = name;
        self
    }

    /// Change the input as a node after its own classes and states (a state
    /// style, a key handler), each render.
    #[must_use]
    pub fn map(mut self, f: impl Fn(TextInput) -> TextInput + 'static) -> Self {
        let f: Refine = match self.refine.take() {
            Some(before) => Rc::new(move |el| f(before(el))),
            None => Rc::new(f),
        };
        self.refine = Some(f);
        self
    }

    fn render(&self, field: &TextField) -> TextInput {
        let t = use_theme();
        let mut el = text_input(field);
        let (style, bindings) = el.style_and_bindings();
        *style = self.style.clone();
        if let Some(bindings) = bindings {
            *bindings = self.bindings.clone();
        }
        let el = el
            .disabled(self.disabled.clone())
            .named(self.name)
            .placeholder(self.placeholder.clone())
            .placeholder_color(move || t.color(ColorRole::MutedForeground))
            .selection_color(move || t.color(ColorRole::Primary).opacity(0.35))
            .input_type(self.input_type.clone())
            .with_interaction(|mut d, i| {
                let (style, bindings) = d.style_and_bindings();
                let style = style.clone();
                let bindings = bindings.cloned().unwrap_or_default();
                d.border_color(move || {
                    if i.focus_visible() {
                        Some(t.color(ColorRole::Ring))
                    } else {
                        let mut style = style.clone();
                        bindings.apply_to(&mut style);
                        style.border_color
                    }
                })
                .ring(move || {
                    i.focus_visible()
                        .then(|| Ring::new(3.0, t.color(ColorRole::Ring).opacity(0.5)))
                })
                .dim_disabled(i, 0.5)
                .cursor_disabled(i)
            })
            .when(self.multiline, TextInput::multiline)
            .read_only(self.read_only.clone());
        match &self.refine {
            Some(f) => f(el),
            None => el,
        }
    }
}

impl Fluent for Input {}

impl Styled for Input {
    fn style_and_bindings(&mut self) -> (&mut Style, Option<&mut Bindings>) {
        (&mut self.style, Some(&mut self.bindings))
    }
}

impl IntoElement for Input {
    fn into_element(self) -> Element {
        let name = self.name;
        gui::component::once::component(move || {
            let value = gui::component::once::use_model(self.value.clone());
            let field = self
                .field
                .unwrap_or_else(|| TextField::new(value.get_untracked().unwrap_or_default()));
            crate::form::bind_field(field, value);
            self.render(&field)
        })
        .named(name)
        .into_element()
    }
}

/// A time input (`<Input type="time" step="1">`, its picker indicator
/// hidden as shadcn's demos hide it): the hour, minute and second fields in
/// the input's frame, the ring showing while one holds focus. Give it its
/// value as a [`TimeInput`]: `.model(…)` or `.default_value("10:30:00")`.
#[must_use]
pub fn input_time() -> TimeInput {
    let t = use_theme();
    frame(time_input())
        .map_field(move |d, i| {
            d.background(move || {
                i.focused().then(|| {
                    if t.colors().dark {
                        Color::hex(0x0055_79a1)
                    } else {
                        Color::hex(0x00b3_d7fe)
                    }
                })
            })
            .text_color_while(move || i.focused(), Color::BLACK)
        })
        // `focus-visible:` matches the input while one of its fields holds focus.
        .map_root(|d| {
            d.with_interaction(|d, i| {
                d.border_color(move || {
                    t.color(if i.focus_within() {
                        ColorRole::Ring
                    } else {
                        ColorRole::Input
                    })
                })
                .ring(move || {
                    i.focus_within()
                        .then(|| Ring::new(3.0, t.color(ColorRole::Ring).opacity(0.5)))
                })
            })
        })
}

/// A file input showing the file in `chosen`: the browser's "Choose File"
/// button, styled by the `file:` classes (`inline-flex h-7 text-sm
/// font-medium text-foreground`, 4px before the name), then the file's name.
/// `gui` has no native file dialog yet, so a click picks nothing; whoever
/// opens one sets `chosen`.
#[must_use]
pub fn input_file(chosen: Signal<Option<String>>) -> Div {
    let t = use_theme();
    // One line from the content box's top: the 28px button overhangs the
    // 26px box below, and the name sits on the button's baseline.
    let line = || div().height(28.0).display(Display::Flex).align_items(Align::Center);
    frame(div().named("input-file"))
        .display(Display::Flex)
        .align_items(Align::Start)
        .focusable()
        .with_interaction(|d, i| {
            d.bound_focus_ring(i, move || t.color(ColorRole::Input))
                .dim_disabled(i, 0.5)
                .cursor_disabled(i)
        })
        .child(line().margin_right(4.0).font_weight(500).child("Choose File"))
        .child(line().child(gui::text_bound(move || {
            chosen.get().unwrap_or_else(|| "No file chosen".to_owned())
        })))
}

/// The box all three draw: `border-input h-9 w-full min-w-0 rounded-md
/// border bg-transparent px-3 py-1 md:text-sm shadow-xs dark:bg-input/30`.
fn frame<S: Styled>(el: S) -> S {
    let t = use_theme();
    let design = use_design();
    el.transition(Properties::COLOR | Properties::SHADOW)
        .text_color(move || t.color(ColorRole::Foreground))
        .border_color(move || t.color(ColorRole::Input))
        .height(36.0)
        .width(pct(100.0))
        .min_width(0.0)
        .radius(8.0)
        .border(1.0)
        .background(move || {
            let colors = t.colors();
            if colors.dark {
                colors.input.opacity(0.3)
            } else {
                Color::TRANSPARENT
            }
        })
        .padding_x(move || design.field().padding[0])
        .padding_y(move || design.field().padding[1])
        .text_size(14.0)
        .line_height(20.0)
        .shadow(
            Shadow::default()
                .x(0.0)
                .y(1.0)
                .blur(2.0)
                .spread(0.0)
                .color(Color::BLACK.opacity(0.05)),
        )
}

/// A time input being built ([`input_time`]): Chrome's hour, minute and
/// second segments (`primitives::time_field`, which holds how they step and
/// are typed), drawn in a box the caller styles as a `Div`. Its value is a
/// [`Time`] to the second, the segments as they stand (`Time::value` is the
/// `HH:MM:SS` the input's `value` reads, empty until every segment has one),
/// its own (`default_value`) or the caller's (`model`, `v-model`). It tells
/// the time on 24 hours, as the reference's Chrome draws `type="time"`.
#[derive(Clone)]
pub struct TimeInput {
    value: Bind<Time>,
    root: Div,
    field: Option<SegmentLook>,
    strings: Option<Prop<DateStrings>>,
    availability: Rc<dyn Fn() -> Availability>,
    read_only: Prop<bool>,
}

/// What the caller adds to each segment's box, given its [`Interaction`].
type SegmentLook = Rc<dyn Fn(Div, Interaction) -> Div>;

/// Chrome sizes each segment 2 px × `devicePixelRatio` wider than the
/// widest value it can show (`DateTimeFieldElement::MaximumWidth`), while
/// drawing it with 1 px of padding a side: at the 2x a Retina screen and the
/// reference draw at, 2 px a side, the rest left empty after the segments.
const SIZING_PADDING: f32 = 2.0;

/// A time input: Chrome's segments, empty until given a value.
fn time_input() -> TimeInput {
    TimeInput {
        value: Bind::default().with_default(Time::empty(Precision::Second)),
        root: div()
            .named("time-input")
            .display(Display::Flex)
            .align_items(Align::Center),
        field: None,
        strings: None,
        availability: Rc::new(|| Availability::Enabled),
        read_only: Prop::fixed(false),
    }
}

impl TimeInput {
    /// The value, kept by the caller (`v-model`).
    #[must_use]
    pub fn model(mut self, model: impl Into<Model<Time>>) -> Self {
        self.value = self.value.with_model(model);
        self
    }

    /// The value it starts at when no model is given (`default-value`):
    /// a [`Time`], or its `HH:MM:SS`.
    #[must_use]
    pub fn default_value(mut self, value: impl Into<Time>) -> Self {
        self.value = self.value.with_default(value.into());
        self
    }

    /// Call `f` with each value written (`@update:model-value`), partly
    /// typed ones included.
    #[must_use]
    pub fn on_change(mut self, f: impl Into<gui::Callback<Time>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }

    /// `disabled`: no focus, no keys, not sent with a form.
    #[must_use]
    pub fn disabled<M>(self, disabled: impl IntoValue<bool, M>) -> Self {
        let disabled = Prop(disabled.into_value());
        self.availability(move || Availability::from_disabled(disabled.get()))
    }

    /// Whether it can be used ([`Availability`]), a value or a closure
    /// (read tracked, so it follows the signals it reads): an unavailable
    /// one keeps focus and moves between its segments, but is not changed.
    /// Give its `FormField` the same value or closure
    /// (`FormField::availability`), so the form and the input agree.
    #[must_use]
    pub fn availability<M>(mut self, availability: impl gui::value::IntoValue<Availability, M>) -> Self {
        self.availability = match availability.into_value() {
            gui::value::Value::Fixed(a) => Rc::new(move || a),
            gui::value::Value::Bound(f) => f,
        };
        self
    }

    /// `readonly`: focused and moved through, its value not changed.
    #[must_use]
    pub fn read_only<M>(mut self, read_only: impl IntoValue<bool, M>) -> Self {
        self.read_only = Prop(read_only.into_value());
        self
    }

    /// What a screen reader calls each segment, and an empty one (the
    /// locale's, Chrome's English strings, by default).
    #[must_use]
    pub fn strings<M>(mut self, strings: impl IntoValue<DateStrings, M>) -> Self {
        self.strings = Some(Prop(strings.into_value()));
        self
    }

    /// Add to each segment's box, given the [`Interaction`] its bindings
    /// read: the segment holding focus is the one whose `i.focused()` holds
    /// (`::-webkit-datetime-edit-hour-field:focus`).
    #[must_use]
    pub fn map_field(mut self, f: impl Fn(Div, Interaction) -> Div + 'static) -> Self {
        self.field = Some(Rc::new(f));
        self
    }

    /// Change the box as a `Div`.
    #[must_use]
    pub fn map_root(mut self, f: impl FnOnce(Div) -> Div) -> Self {
        self.root = f(self.root);
        self
    }
}

impl Fluent for TimeInput {}

impl Styled for TimeInput {
    fn style_and_bindings(&mut self) -> (&mut Style, Option<&mut Bindings>) {
        self.root.style_and_bindings()
    }
}

impl IntoElement for TimeInput {
    fn into_element(self) -> Element {
        gui::component::once::component(move || {
            let value = gui::component::once::use_model(self.value);
            let segments = TimeField::new(
                value,
                move || {
                    TimeFieldOptions::default()
                        .availability((self.availability)())
                        .readonly(self.read_only.get())
                        .hour_cycle(Some(HourCycle::H23))
                        .strings(self.strings.as_ref().map(Prop::get))
                },
                ReadDirection::fixed(gui::Direction::Ltr),
            );
            let fields = segment_row(segments, self.field, false);
            let sizer = segment_row(segments, None, true).invisible(true);
            segments
                .root(self.root)
                .opacity(move || if segments.availability().dimmed() { 0.5 } else { 1.0 })
                .cursor(move || {
                    if segments.availability().dimmed() {
                        Cursor::NotAllowed
                    } else {
                        Cursor::Default
                    }
                })
                .child(gui::stack(|lay| {
                    lay.child(SEGMENT_START, sizer);
                    lay.child(SEGMENT_START, fields);
                }))
        })
        .named("time-input")
        .into_element()
    }
}

/// Each literal is keyed by its position and each spin button by its segment.
/// Both rows use the same pieces so the invisible row sizes the editor.
fn segment_row(segments: TimeField, look: Option<SegmentLook>, sizing: bool) -> Div {
    gui::row(|lay| {
        lay.each(
            move || segments.pieces().into_iter().enumerate().collect::<Vec<_>>(),
            |(index, piece)| match piece {
                Piece::Literal(_) => (Some(*index), None),
                Piece::Segment(s) => (None, Some(*s)),
            },
            move |lay, row| match row.key() {
                (_, Some(s)) if sizing => {
                    lay.hug(
                        gui::stack(|lay| {
                            lay.child(SEGMENT_START, text("--"));
                            lay.child(
                                SEGMENT_START,
                                gui::text_bound(move || format!("{:02}", segments.bounds(s).1)),
                            );
                            lay.child(SEGMENT_START, gui::text_bound(move || segments.text(s)));
                        })
                        .padding_x(SIZING_PADDING),
                    );
                }
                (_, Some(s)) => {
                    let i = Interaction::new();
                    let node = segments.segment(
                        s,
                        div()
                            .interaction(i)
                            .padding(1.0)
                            .child(gui::text_bound(move || segments.text(s))),
                    );
                    lay.hug(match &look {
                        Some(f) => f(node, i),
                        None => node,
                    });
                }
                _ => {
                    lay.hug(
                        gui::text_bound(move || match row.item().1 {
                            Piece::Literal(text) => text.to_owned(),
                            Piece::Segment(_) => String::new(),
                        })
                        .aria_hidden(true),
                    );
                }
            },
        );
    })
    .align_items(Align::Center)
}
