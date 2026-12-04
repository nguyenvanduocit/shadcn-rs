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
    pub(crate) framed: bool,
    pub(crate) invalid: Prop<bool>,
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
            framed: true,
            invalid: Prop::fixed(false),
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

    fn render(&self, field: &TextField) -> Element {
        let t = use_theme();
        let look = FieldLook::new();
        let invalid = self.invalid.clone();
        let off = self.disabled.clone();
        let framed = self.framed;
        let mut el = text_input(field);
        let (style, bindings) = el.style_and_bindings();
        *style = self.style.clone();
        if let Some(bindings) = bindings {
            *bindings = self.bindings.clone();
        }
        let i = Interaction::new();
        let el = el
            .interaction(i)
            .aria_invalid(invalid.clone())
            .disabled(self.disabled.clone())
            .named(self.name)
            .placeholder(self.placeholder.clone())
            .placeholder_color(move || t.color(ColorRole::MutedForeground))
            .selection_color(move || t.color(ColorRole::Primary).opacity(0.35))
            .input_type(self.input_type.clone())
            .when(self.multiline, TextInput::multiline)
            .read_only(self.read_only.clone())
            .into_element()
            .restyle(move |mut s| {
                let focus = i.focus_visible();
                let error = invalid.get();
                if framed && off.get() && look.design.field().disabled_fill != look.design.field().fill {
                    s = s.background(look.fill(true, false));
                }
                if focus || error {
                    s = s.border_color(look.border(focus, error));
                }
                s.edge_bar(look.edge(focus, error))
                    .ring(look.ring(focus, error))
                    .when(i.disabled(), |s| s.opacity(0.5).cursor(Cursor::NotAllowed))
            });
        match (el, &self.refine) {
            (Element::Input(input), Some(refine)) => refine(Rc::unwrap_or_clone(input)).into_element(),
            (el, _) => el,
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
    let look = FieldLook::new();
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
        .map_root(|d| d.with_interaction(|d, i| look.state(d, move || i.focus_within(), || false)))
}

/// A file input showing the file in `chosen`: the browser's "Choose File"
/// button, styled by the `file:` classes (`inline-flex h-7 text-sm
/// font-medium text-foreground`, 4px before the name), then the file's name.
/// `gui` has no native file dialog yet, so a click picks nothing; whoever
/// opens one sets `chosen`.
#[must_use]
pub fn input_file(chosen: Signal<Option<String>>) -> Div {
    let look = FieldLook::new();
    // Align the filename to the file button's baseline.
    let line = || {
        div()
            .height(move || look.design.size().sm - look.design.input().file_button_inset)
            .display(Display::Flex)
            .align_items(Align::Center)
    };
    frame(div().named("input-file"))
        .display(Display::Flex)
        .align_items(Align::Start)
        .focusable()
        .with_interaction(|d, i| {
            look.state(d, move || i.focus_visible(), || false)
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
    let look = FieldLook::new();
    let design = look.design;
    look.surface(el)
        .text_color(move || t.color(ColorRole::Foreground))
        .height(move || design.size().default_size)
        .width(pct(100.0))
        .min_width(0.0)
        .padding(move || look.padding(false))
        .text_size(move || t.text(design.text().field).size)
        .line_height(move || t.text(design.text().field).line_height)
}

#[derive(Clone, Copy)]
pub(crate) struct FieldLook {
    design: crate::design::DesignHandle,
    theme: crate::theme::ThemeHandle,
}

impl FieldLook {
    pub(crate) fn new() -> Self {
        Self {
            design: use_design(),
            theme: use_theme(),
        }
    }

    pub(crate) fn underline(self) -> bool {
        self.design.field().kind == crate::design::FieldKind::Underline
    }

    pub(crate) fn edge(self, focused: bool, invalid: bool) -> Option<EdgeBar> {
        self.underline()
            .then(|| EdgeBar::new(gui::Side::Bottom, 1.0, self.stroke(focused, invalid)))
    }

    fn stroke(self, focused: bool, invalid: bool) -> Color {
        if invalid {
            self.theme.ink(self.design.field().invalid_border)
        } else {
            self.theme
                .color(if focused { ColorRole::Ring } else { ColorRole::Input })
        }
    }

    pub(crate) fn border(self, focused: bool, invalid: bool) -> Color {
        if self.underline() || (!focused && !invalid && self.design.field().kind == crate::design::FieldKind::Filled) {
            Color::TRANSPARENT
        } else {
            self.stroke(focused, invalid)
        }
    }

    pub(crate) fn state<S: Styled>(
        self,
        el: S,
        focused: impl Fn() -> bool + Copy + 'static,
        invalid: impl Fn() -> bool + Clone + 'static,
    ) -> S {
        let border = invalid.clone();
        let edge = invalid.clone();
        el.border_color(move || self.border(focused(), border()))
            .edge_bar(move || self.edge(focused(), edge()))
            .ring(move || self.ring(focused(), invalid()))
    }

    pub(crate) fn ring(self, focused: bool, invalid: bool) -> Option<Ring> {
        use crate::design::FieldKind;
        let kind = self.design.field().kind;
        if kind == FieldKind::Underline || !(focused || invalid && self.design.field().invalid_ring_at_rest) {
            return None;
        }
        let focus = self.design.focus();
        Some(Ring::new(
            focus.ring,
            if invalid {
                self.theme.ink(crate::design::INVALID.ring)
            } else {
                self.theme.color(ColorRole::Ring).opacity(focus.ring_alpha)
            },
        ))
    }

    pub(crate) fn fill(self, disabled: bool, hovered: bool) -> Color {
        let field = self.design.field();
        self.theme.ink(if disabled {
            field.disabled_fill
        } else if hovered {
            field.hover_fill
        } else {
            field.fill
        })
    }

    pub(crate) fn padding(self, multiline: bool) -> gui::style::Edges<f32> {
        let field = self.design.field();
        let [x, y] = if multiline {
            field.multiline_padding
        } else {
            field.padding
        };
        gui::style::Edges {
            left: x,
            right: x,
            top: y,
            bottom: y,
        }
    }

    pub(crate) fn surface<S: Styled>(self, el: S) -> S {
        el.border(1.0)
            .duration_ms(move || self.design.motion().duration.as_secs_f32() * 1000.0)
            .transition(move || {
                use crate::design::FieldTransition;
                match self.design.motion().field {
                    FieldTransition::AllColors => Properties::COLORS,
                    FieldTransition::TextAndRing => Properties::COLOR | Properties::SHADOW,
                    FieldTransition::TextRingAndFill => Properties::COLOR | Properties::SHADOW | Properties::BACKGROUND,
                    FieldTransition::TextAndBorder => Properties::COLOR | Properties::BORDER_COLOR,
                }
            })
            .border_color(move || self.border(false, false))
            .radius(move || self.theme.corner(self.design.corners().field))
            .background(move || self.fill(false, false))
            .shadow(move || self.theme.shadow(self.design.elevation().control))
    }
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

#[cfg(test)]
mod frame_tests {
    use super::*;
    use crate::design::{Corner, FieldKind, MenuFrame, OtpSlots};
    use crate::form::FormControl;
    use crate::theme::{Ink, Scheme, Tone};
    use gui::inspect::OUTSIDE;

    fn node<'a>(s: &'a gui::Scenario, name: &str) -> &'a gui::layout::FrameNode {
        s.last()
            .nodes
            .iter()
            .find(|n| n.name == Some(name))
            .expect("mounted frame")
    }

    #[test]
    fn field_and_slot_frames_follow_design_without_losing_the_edit() {
        let field = TextField::new("");
        let invalid = Signal::new(false);
        let grouped = TextField::new("");
        let mut s = gui::Scenario::measuring(
            move || {
                div()
                    .child(input().field(field).named("editing").invalid(move || invalid.get()))
                    .child(crate::textarea().disabled(true).named("disabled"))
                    .child(
                        crate::native_select(vec![crate::native_select_option("a", "A")])
                            .invalid(move || invalid.get()),
                    )
                    .child(crate::input_group(
                        crate::input_group_input(&grouped).invalid(move || invalid.get()),
                    ))
                    .child(crate::input_otp().child(crate::input_otp_group([
                        crate::input_otp_slot(0),
                        crate::input_otp_slot(1).invalid(move || invalid.get()),
                    ])))
                    .into_element()
            },
            320,
            240,
            1.0,
        )
        .unwrap();
        s.settle().unwrap();
        s.act("focus", || field.focus.focus());
        s.settle().unwrap();
        s.type_text("Ada");
        s.settle().unwrap();
        let id = node(&s, "editing").id;
        let stats = gui::component::stats();
        let theme = use_theme();
        let design = use_design();
        for (name, kind, height, width, alpha) in [
            ("luma", FieldKind::Filled, 36.0, 3.0, 0.3),
            ("rhea", FieldKind::Filled, 32.0, 3.0, 0.3),
            ("sera", FieldKind::Underline, 40.0, 2.0, 0.3),
            ("lyra", FieldKind::Outline, 32.0, 1.0, 0.5),
        ] {
            let underline = kind == FieldKind::Underline;
            s.act(name, || {
                design.update(|d| {
                    d.size.default_size = height;
                    d.field.kind = kind;
                    d.field.fill = match kind {
                        FieldKind::Filled => Tone::of(Ink::Alpha(ColorRole::Input, 0.5)),
                        FieldKind::Underline => Tone::CLEAR,
                        FieldKind::Outline => crate::VEGA.field.fill,
                    };
                    d.field.disabled_fill = if kind == FieldKind::Outline {
                        Tone::of(Ink::Alpha(ColorRole::Input, 0.5)).dark(Ink::Alpha(ColorRole::Input, 0.8))
                    } else {
                        d.field.fill
                    };
                    d.field.invalid_border = crate::design::INVALID.border;
                    d.field.invalid_ring_at_rest = true;
                    d.focus.ring = width;
                    d.focus.ring_alpha = alpha;
                    if underline {
                        d.corners.field = Corner::None;
                    }
                    d.parts.otp.slots = if underline {
                        OtpSlots::Separate { gap: 4.0 }
                    } else {
                        OtpSlots::Joined
                    };
                })
            });
            for scheme in [Scheme::Light, Scheme::Dark] {
                s.act("scheme", || theme.update(|t| t.scheme = scheme));
                for error in [false, true] {
                    s.act("validity", || invalid.set(error));
                    s.settle().unwrap();
                    let palette = theme.colors();
                    let n = node(&s, "editing");
                    assert_eq!(n.id, id);
                    assert_eq!(n.bounds(OUTSIDE).height, height);
                    let dark = scheme == Scheme::Dark;
                    let fill = match kind {
                        FieldKind::Filled => palette.input.opacity(0.5),
                        FieldKind::Outline if dark => palette.input.opacity(0.3),
                        _ => Color::TRANSPARENT,
                    };
                    assert_eq!(n.look.background, Some(fill));
                    let stroke = if error {
                        palette.destructive.opacity(if dark { 0.5 } else { 1.0 })
                    } else {
                        palette.ring
                    };
                    if underline {
                        assert_eq!(n.look.border_color, Some(Color::TRANSPARENT));
                        assert_eq!(
                            n.look.decoration.edge_bar,
                            Some(EdgeBar::new(gui::Side::Bottom, 1.0, stroke))
                        );
                        assert_eq!(n.look.ring, None);
                    } else {
                        assert_eq!(n.look.border_color, Some(stroke));
                        let ring = n.look.ring.unwrap();
                        assert_eq!(ring.width, width);
                        assert_eq!(
                            ring.color,
                            if error {
                                palette.destructive.opacity(if dark { 0.4 } else { 0.2 })
                            } else {
                                palette.ring.opacity(alpha)
                            }
                        );
                    }
                    let off = node(&s, "disabled");
                    assert_eq!(
                        off.look.background,
                        Some(if kind == FieldKind::Outline {
                            palette.input.opacity(if dark { 0.8 } else { 0.5 })
                        } else {
                            fill
                        })
                    );
                    assert_eq!(
                        off.look.border_color,
                        Some(if kind == FieldKind::Outline {
                            palette.input
                        } else {
                            Color::TRANSPARENT
                        })
                    );
                    for name in ["input-group", "native-select"] {
                        let rest = node(&s, name);
                        assert_eq!(rest.look.background, Some(fill), "{name}");
                        let border = if underline {
                            Color::TRANSPARENT
                        } else if error && name == "input-group" {
                            palette.destructive
                        } else if error {
                            stroke
                        } else if kind == FieldKind::Filled {
                            Color::TRANSPARENT
                        } else {
                            palette.input
                        };
                        assert_eq!(rest.look.border_color, Some(border), "{name}");
                        assert_eq!(
                            rest.look.ring.map(|r| r.width),
                            (error && !underline).then_some(width),
                            "{name}"
                        );
                    }
                    let group = node(&s, "input-otp-group");
                    assert_eq!(group.look.ring.map(|r| r.width), (error && !underline).then_some(width));
                    let slots: Vec<_> = s
                        .last()
                        .nodes
                        .iter()
                        .filter(|n| n.name == Some("input-otp-slot"))
                        .collect();
                    let a = slots[0].bounds(OUTSIDE);
                    let b = slots[1].bounds(OUTSIDE);
                    assert_eq!(a.width, height);
                    assert_eq!(b.x - a.x - a.width, if underline { 4.0 } else { 0.0 });
                    assert_eq!(slots[0].look.background, Some(fill));
                    assert_eq!(
                        slots[0].look.border_color,
                        Some(if underline { Color::TRANSPARENT } else { palette.input })
                    );
                    if error && underline {
                        assert_eq!(
                            slots[1].look.decoration.edge_bar,
                            Some(EdgeBar::new(gui::Side::Bottom, 1.0, stroke))
                        );
                    } else if error {
                        assert_eq!(slots[1].look.border_color, Some(palette.destructive));
                    }
                    s.act("check window focus", || assert!(field.focus.is_focused()));
                    assert_eq!(field.text(), "Ada");
                    assert_eq!(gui::component::stats(), stats);
                }
            }
        }
    }

    #[test]
    fn flush_menu_places_items_and_separators_against_the_panel() {
        let mut s = gui::Scenario::measuring(
            || {
                crate::dropdown_menu::menu_box(use_theme())
                    .named("panel")
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .child(div().named("first").height(18.0))
                    .child(crate::dropdown_menu_separator())
                    .child(div().named("last").height(18.0))
                    .child(crate::command().height(40.0).child(crate::command_input("Search")))
                    .into_element()
            },
            180,
            100,
            1.0,
        )
        .unwrap();
        s.settle().unwrap();
        let design = use_design();
        s.act("lyra", || design.update(|d| d.parts.menu.frame = MenuFrame::Flush));
        s.settle().unwrap();
        let panel = node(&s, "panel");
        let first = node(&s, "first").bounds(OUTSIDE);
        let sep = node(&s, "dropdown-menu-separator").bounds(OUTSIDE);
        let last = node(&s, "last").bounds(OUTSIDE);
        assert_eq!(first.x - panel.bounds(OUTSIDE).x, panel.look.border.left);
        assert_eq!(sep.y, first.y + first.height);
        assert_eq!(last.y, sep.y + 1.0);
        let wrapper = node(&s, "command-input-wrapper");
        assert_eq!(wrapper.look.border.bottom, 1.0);
        assert_eq!(wrapper.content_box(OUTSIDE).x, wrapper.bounds(OUTSIDE).x);
    }
}
