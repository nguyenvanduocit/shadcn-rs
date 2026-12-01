//! Number field (`ui/number-field`): a number typed, or stepped with − and +.
//!
//! As reka's `NumberFieldRoot`, [`number_field`](fn@crate::number_field) keeps the value, its own
//! (`default_value`) or the caller's (`model`, `v-model`), with its bounds,
//! step and format; the input and the two buttons inside read it. Its
//! behaviour (commit on Enter and blur, steps from the typed text, snapping,
//! the keys, press-and-hold, the spin button's semantics) is
//! `primitives::number_field`'s; this module draws it. The value is NaN
//! while the field is empty, as it starts.

use std::rc::Rc;

use gui::layout::engine::typed::{Align as StackAlign, Anchor, Edge, Offset, Place};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Color, Div, Element, Icon, Model, div, icon, text_input};
use primitives::Availability;
use primitives::number_field::{NumberConfig, NumberField, StepDirection};
pub use primitives::number_format::{NumberFormat, NumberStyle, SignDisplay, UnitWidth};

use crate::focus::StateLook;
use crate::form::Prop;

/// Places the numeric editor and step controls in the field layout.
pub struct NumberFieldParts<'a> {
    field: NumberField,
    pair: crate::ControlLabel,
    lay: &'a mut gui::layout::lay::Lay<gui::layout::lay::kind::Stack>,
}

impl NumberFieldParts<'_> {
    /// Places the numeric editor in the field’s control stack.
    pub fn input(&mut self) {
        self.lay.child(
            Place {
                x: StackAlign::Start,
                y: StackAlign::Center,
            },
            self.pair.control(number_input(self.field)),
        );
    }

    /// Adds a plus button that advances the value by one step.
    pub fn increment(&mut self) {
        self.button(StepDirection::Up, "increment", Icon::Plus, Edge::End(Offset::ZERO));
    }

    /// Adds a minus button that reduces the value by one step.
    pub fn decrement(&mut self) {
        self.button(StepDirection::Down, "decrement", Icon::Minus, Edge::Start(Offset::ZERO));
    }

    fn button(&mut self, direction: StepDirection, name: &'static str, glyph: Icon, x: Edge) {
        let d = div()
            .named(name)
            .padding(12.0)
            .with_interaction(|d, i| d.dim_disabled(i, 0.2).cursor_disabled(i))
            .child(icon(glyph));
        self.lay.overlay(
            Anchor {
                x,
                y: Edge::Center(Offset::ZERO),
            },
            self.field.button(d, direction),
        );
    }
}

type Content = Rc<dyn Fn(&mut NumberFieldParts<'_>)>;

/// Binds the numeric editor and step buttons to one bounded numeric value.
#[derive(Clone)]
pub struct NumberFieldRoot {
    value: Bind<f64>,
    label: Div,
    parts: Content,
    root: Div,
    min: Option<Prop<f64>>,
    max: Option<Prop<f64>>,
    step: Prop<f64>,
    format: Prop<NumberFormat>,
    disabled: Prop<bool>,
    readonly: Prop<bool>,
}

/// Build the spin button and its step buttons in this number field's scope.
pub fn number_field<M>(
    label: impl IntoValue<String, M>,
    parts: impl Fn(&mut NumberFieldParts<'_>) + 'static,
) -> NumberFieldRoot {
    NumberFieldRoot {
        value: Bind::default_value(f64::NAN),
        label: crate::label(label),
        parts: Rc::new(parts),
        root: div().gap(6.0),
        min: None,
        max: None,
        step: Prop::fixed(1.0),
        format: Prop::fixed(NumberFormat::default()),
        disabled: Prop::fixed(false),
        readonly: Prop::fixed(false),
    }
}

impl Fluent for NumberFieldRoot {}
impl Styled for NumberFieldRoot {
    fn style_and_bindings(&mut self) -> (&mut gui::Style, Option<&mut gui::value::Bindings>) {
        self.root.style_and_bindings()
    }
}

impl NumberFieldRoot {
    /// Style the label while keeping its association with the spin button.
    pub fn label_style(mut self, style: impl FnOnce(Div) -> Div) -> Self {
        self.label = style(self.label);
        self
    }

    /// Binds the current value to a caller-supplied model.
    pub fn model(mut self, model: impl Into<Model<f64>>) -> Self {
        self.value = self.value.with_model(model);
        self
    }

    /// Sets the initial value for locally managed state.
    pub fn default_value(mut self, value: f64) -> Self {
        self.value = self.value.with_default(value);
        self
    }

    /// Calls the supplied callback with the updated value.
    pub fn on_change(mut self, f: impl Into<gui::Callback<f64>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }

    /// Sets the lower bound for the number field value.
    pub fn min<M>(mut self, value: impl IntoValue<f64, M>) -> Self {
        self.min = Some(Prop(value.into_value()));
        self
    }

    /// Sets the upper bound for the number field value.
    pub fn max<M>(mut self, value: impl IntoValue<f64, M>) -> Self {
        self.max = Some(Prop(value.into_value()));
        self
    }

    /// Sets the interval used when stepping the numeric value.
    pub fn step<M>(mut self, value: impl IntoValue<f64, M>) -> Self {
        self.step = Prop(value.into_value());
        self
    }

    /// Supplies the rules for displaying the numeric value.
    pub fn format<M>(mut self, value: impl IntoValue<NumberFormat, M>) -> Self {
        self.format = Prop(value.into_value());
        self
    }

    /// Controls whether the user can interact with the control.
    pub fn disabled<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.disabled = Prop(value.into_value());
        self
    }

    /// Prevents user edits while enabled.
    pub fn read_only<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.readonly = Prop(value.into_value());
        self
    }
}

impl IntoElement for NumberFieldRoot {
    fn into_element(self) -> Element {
        gui::component::once::component(move || {
            let config = move || {
                NumberConfig::default()
                    .min(self.min.as_ref().map(Prop::get))
                    .max(self.max.as_ref().map(Prop::get))
                    .step(self.step.get())
                    .format(self.format.get())
                    .read_only(self.readonly.get())
                    .availability(Availability::from_disabled(self.disabled.get()))
            };
            let field = NumberField::new(gui::component::once::use_model(self.value), gui::untracked(&config));
            gui::watch(config, move |c, _| field.set_config(c.clone()));
            let pair = crate::ControlLabel::new();
            let root = gui::column(|lay| {
                lay.hug(pair.label(self.label));
                lay.hug(
                    gui::stack(|lay| (self.parts)(&mut NumberFieldParts { field, pair, lay }))
                        .named("number-field-content")
                        .width(pct(100.0)),
                );
            })
            .named("number-field");
            let root = crate::form::with_style_from(root, self.root);
            field.root(root)
        })
        .into_element()
    }
}

fn number_input(field: NumberField) -> gui::TextInput {
    let t = crate::use_theme();
    let design = crate::use_design();
    let input = text_input(&field.field())
        .named("number-field-input")
        .transition(Properties::COLORS)
        .placeholder_color(move || t.colors().muted_foreground)
        .selection_color(move || t.colors().primary.opacity(0.35))
        .text_color(move || t.colors().foreground)
        .display(Display::Flex)
        .height(36.0)
        .width(pct(100.0))
        .radius(8.0)
        .border(1.0)
        .border_color(move || t.colors().input)
        .background(Color::TRANSPARENT)
        // `cn-input`'s inset: Chrome's input keeps its `size=20` width inside it.
        .padding_x(move || design.field().padding[0])
        .padding_y(4.0)
        .text_size(14.0)
        .line_height(20.0)
        .text_align(TextAlign::Center)
        .shadow([
            Shadow::default()
                .x(0.0)
                .y(1.0)
                .blur(3.0)
                .spread(0.0)
                .color(Color::BLACK.opacity(0.1)),
            Shadow::default()
                .x(0.0)
                .y(1.0)
                .blur(2.0)
                .spread(-1.0)
                .color(Color::BLACK.opacity(0.1)),
        ])
        .with_interaction(|mut d, i| {
            let base = d.style_mut().ring;

            d.ring(move || {
                if i.focus_visible() {
                    Some(Ring::new(1.0, t.colors().ring))
                } else {
                    base
                }
            })
            .dim_disabled(i, 0.5)
            .cursor_disabled(i)
        });

    field.input(input)
}
