//! A stepper's root owns its steps. A trigger joins the step whose builder adds it.

use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Axis, Bind, Div, FocusHandle, div, text, text_bound};
use primitives::separator::Separator;
pub use primitives::stepper::StepState;
use primitives::stepper::{StepLabels, Stepper};
use primitives::visually_hidden::{Hidden, visually_hidden};
use primitives::{Availability, use_direction};

use crate::part::{Brand, ScopedPart};
use crate::theme::{ColorRole, use_theme};

/// Controls movement between steps and the orientation of the sequence.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub struct StepperOptions {
    /// Restricts navigation to the allowed sequence of steps.
    pub linear: bool,
    /// Direction in which the steps are laid out.
    pub axis: Axis,
}

impl StepperOptions {
    setters!(const
        linear: bool,
        axis: Axis,
    );
}
impl Default for StepperOptions {
    fn default() -> Self {
        Self {
            linear: true,
            axis: Axis::Horizontal,
        }
    }
}

/// Supplies completion and interaction state for an individual step.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub struct StepOptions {
    /// Marks this step as complete.
    pub completed: bool,
    /// Prevents interaction while true.
    pub disabled: bool,
}

impl StepOptions {
    setters!(const
        completed: bool,
        disabled: bool,
    );
}

/// Brands children accepted by the step scope.
pub enum StepParent {}
/// A child accepted only by the matching step scope.
pub type StepPart<'s> = ScopedPart<'s, StepParent>;

/// Creates parts tied to one stepper instance.
pub struct StepperCx<'s> {
    state: Stepper,
    fixed_axis: Option<Axis>,
    brand: Brand<'s>,
}

/// A step's live state, shared by its indicator, labels and separator.
#[derive(Clone, Copy)]
pub struct StepperItem {
    /// Identifies the step in the sequence.
    pub step: usize,
    state: Stepper,
    options: gui::Computed<StepOptions>,
    labels: StepLabels,
}
impl StepperItem {
    /// Reads the current activation and completion state of this step.
    pub fn state(self) -> StepState {
        self.state.state(self.step, self.options.get().completed)
    }
    fn availability(self) -> Availability {
        Availability::from_disabled(self.options.get().disabled)
    }
    /// Returns whether the current navigation rules allow selecting this step.
    pub fn reachable(self) -> bool {
        self.state.reachable(self.step, self.availability())
    }
}

/// Collects content and controls belonging to one step.
pub struct StepperItemParts {
    item: StepperItem,
    children: Vec<gui::Element>,
}

impl StepperItemParts {
    /// Returns the step handle used to read state and style this item’s parts.
    pub fn item(&self) -> StepperItem {
        self.item
    }
    /// Adds the supplied child at this position in the component.
    pub fn child(&mut self, child: impl IntoElement) {
        self.children.push(child.into_element());
    }
    /// Connects the supplied trigger to the component’s interaction state.
    pub fn trigger(&mut self, control: impl Into<Div>) {
        let item = self.item;
        self.child(
            item.state
                .trigger(control.into(), item.step, FocusHandle::new(), move || {
                    item.availability()
                }),
        );
    }
}

/// Connects the current step to a scoped sequence of step controls.
pub fn stepper<M>(
    value: impl Into<Bind<usize>>,
    options: impl IntoValue<StepperOptions, M>,
    body: impl for<'s> FnOnce(StepperCx<'s>) -> Div + Clone + 'static,
) -> gui::ComponentElement {
    let value = value.into();
    let options = options.into_value();
    once::component(move || {
        let state = Stepper::new(once::use_model(value), use_direction(None));
        let fixed_axis = match options {
            Value::Fixed(o) => {
                state.set_layout(o.linear, o.axis);
                Some(o.axis)
            }
            Value::Bound(read) => {
                let initial = gui::untracked(|| read());
                state.set_layout(initial.linear, initial.axis);
                gui::watch(move || read(), move |o, _| state.set_layout(o.linear, o.axis));
                None
            }
        };
        body(StepperCx {
            state,
            fixed_axis,
            brand: Default::default(),
        })
    })
}

impl<'s> StepperCx<'s> {
    /// Creates a numbered step with its own completion state, trigger and content.
    pub fn item<M>(
        &self,
        step: usize,
        options: impl IntoValue<StepOptions, M>,
        style: impl FnOnce(Div) -> Div,
        body: impl FnOnce(&mut StepperItemParts),
    ) -> StepPart<'s> {
        let options = options.into_value();
        let item = StepperItem {
            step,
            state: self.state,
            labels: self.state.labels(step),
            options: gui::Computed::new(move || match &options {
                Value::Fixed(v) => *v,
                Value::Bound(f) => f(),
            }),
        };
        let mut parts = StepperItemParts {
            item,
            children: Vec::new(),
        };
        body(&mut parts);
        ScopedPart::new(
            self.state
                .item(
                    style(
                        div()
                            .named("stepper-item")
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .gap(8.0),
                    ),
                    step,
                )
                .children(parts.children),
        )
    }

    /// Places the supplied steps in sequence along the configured axis.
    pub fn group(&self, steps: impl IntoIterator<Item = StepPart<'s>>) -> Div {
        let steps = steps.into_iter().map(ScopedPart::take);
        let state = self.state;
        let anchor = gui::layout::engine::typed::Anchor::FILL;
        let status = visually_hidden(state.status(div()), Hidden::Visually);
        // The status uses an absolute, clipped box and occupies no step slot.
        let root = match self.fixed_axis {
            Some(Axis::Horizontal) => gui::row(|r| {
                for step in steps {
                    r.fill(1.0, step);
                }
                r.overlay(anchor, status);
            }),
            Some(Axis::Vertical) => gui::column(|r| {
                for step in steps {
                    r.hug(step);
                }
                r.overlay(anchor, status);
            }),
            None => div()
                .display(Display::Flex)
                .flex_direction(move || {
                    if state.orientation() == Axis::Vertical {
                        FlexDirection::Column
                    } else {
                        FlexDirection::Row
                    }
                })
                .children(steps)
                .child(status),
        };
        state.root(root.named("stepper").gap(8.0))
    }
}

/// Displays a circular indicator whose fill and text colour follow the step state.
pub fn stepper_indicator(item: StepperItem) -> Div {
    let t = use_theme();
    div()
        .named("stepper-indicator")
        .display(Display::Flex)
        .inline(true)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .radius(9999.0)
        .size(32.0)
        .background(move || match item.state() {
            StepState::Active => Some(t.color(ColorRole::Primary)),
            StepState::Completed => Some(t.color(ColorRole::Accent)),
            StepState::Inactive => None,
        })
        .text_color(move || {
            if !item.reachable() {
                t.color(ColorRole::MutedForeground)
            } else {
                match item.state() {
                    StepState::Active => t.color(ColorRole::PrimaryForeground),
                    StepState::Completed => t.color(ColorRole::AccentForeground),
                    StepState::Inactive => t.color(ColorRole::MutedForeground).opacity(0.5),
                }
            }
        })
        .opacity(move || if item.reachable() { 1.0 } else { 0.5 })
}

/// Draws the connector between steps using the accent or muted tone.
pub fn stepper_separator(item: StepperItem) -> Div {
    let t = use_theme();
    Separator::DEFAULT
        .apply(div())
        .named("stepper-separator")
        .background(move || {
            t.color(if item.state() == StepState::Completed {
                ColorRole::Accent
            } else {
                ColorRole::Muted
            })
        })
        .opacity(move || if item.reachable() { 1.0 } else { 0.5 })
}

fn label<M>(v: impl IntoValue<String, M>) -> gui::Text {
    match v.into_value() {
        Value::Fixed(v) => text(v),
        Value::Bound(read) => text_bound(move || read()),
    }
}
/// Displays the bound step title in semibold text.
pub fn stepper_title<M>(item: StepperItem, title: impl IntoValue<String, M>) -> gui::Text {
    item.labels
        .title(label(title))
        .named("stepper-title")
        .font_weight(600)
        .nowrap(true)
}
/// Displays supporting text in the theme’s muted foreground.
pub fn stepper_description<M>(item: StepperItem, description: impl IntoValue<String, M>) -> gui::Text {
    let t = use_theme();
    item.labels
        .description(label(description))
        .named("stepper-description")
        .text_size(12.0)
        .line_height(16.0)
        .text_color(move || t.color(ColorRole::MutedForeground))
}
