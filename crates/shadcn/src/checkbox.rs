//! Checkbox (`ui/checkbox`): a box that is checked, not, or indeterminate.
//!
//! As reka's `CheckboxRoot` it keeps its own value (`default_checked`), is
//! bound to the caller's (`model`, `v-model`), or shows one the caller
//! keeps (`checked`, `:model-value`); `on_change` hears each click. Its
//! behaviour (role, Space toggles and Enter does not, an indeterminate box
//! turns checked) is `primitives::checkbox`'s; this module draws it.

use std::rc::Rc;

use crate::form::Prop;
use gui::component::once;
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Div, Element, Icon, Model, icon};
pub use primitives::checkbox::CheckedState;
use primitives::{Availability, checkbox};

use crate::focus::StateLook;
use crate::theme::{ColorRole, use_theme};

/// Classes a caller adds after a control's own (Vue's `class` prop), run in
/// the control's render: what it reads there renders the control again.
pub type Class = Rc<dyn Fn(Div) -> Div>;

/// A checkbox (`<Checkbox>`): unchecked and kept by itself until given a
/// value. A click, or Space while focused, checks it unless it is checked
/// (reka checks an indeterminate one).
#[must_use]
pub fn checkbox() -> Checkbox {
    Checkbox {
        checked: Bind::default(),
        shown: None,
        indeterminate: Prop::fixed(false),
        disabled: Prop::fixed(false),
        required: Prop::fixed(false),
        class: None,
    }
}

/// A [`checkbox()`] being built.
#[derive(Clone)]
pub struct Checkbox {
    checked: Bind<bool>,
    shown: Option<Prop<CheckedState>>,
    indeterminate: Prop<bool>,
    disabled: Prop<bool>,
    required: Prop<bool>,
    class: Option<Class>,
}

impl Checkbox {
    /// Bound both ways to `model` (`v-model`).
    #[must_use]
    pub fn model(mut self, model: impl Into<Model<bool>>) -> Self {
        self.shown = None;
        self.checked = self.checked.with_model(model);
        self
    }

    /// Showing `checked`, which the caller keeps (`:model-value`): a click
    /// only calls [`Checkbox::on_change`].
    #[must_use]
    pub fn checked<M>(mut self, checked: impl IntoValue<CheckedState, M>) -> Self {
        self.shown = Some(Prop(checked.into_value()));
        self
    }

    /// Kept by the checkbox, starting at `checked` (`default-value`).
    #[must_use]
    pub fn default_checked(mut self, checked: bool) -> Self {
        self.shown = None;
        self.checked = self.checked.with_default(checked);
        self
    }

    /// Showing the indeterminate mark while unchecked.
    #[must_use]
    pub fn indeterminate<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.indeterminate = Prop(value.into_value());
        self
    }

    /// Call `f` with the value each click turns it to (`@update:model-value`).
    #[must_use]
    pub fn on_change(mut self, f: impl Into<gui::Callback<bool>>) -> Self {
        self.checked = self.checked.on_change(f);
        self
    }

    /// Controls whether the user can interact with the control.
    #[must_use]
    pub fn disabled<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.disabled = Prop(value.into_value());
        self
    }

    /// A form needs it checked (`required`): told to assistive technology;
    /// the check itself is the form field's rule
    /// (`primitives::checkbox::required`).
    #[must_use]
    pub fn required<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.required = Prop(value.into_value());
        self
    }

    /// Classes after the checkbox's own, its state's included.
    #[must_use]
    pub fn class(mut self, f: impl Fn(Div) -> Div + 'static) -> Self {
        self.class = Some(match self.class {
            Some(previous) => Rc::new(move |node| f(previous(node))),
            None => Rc::new(f),
        });
        self
    }
}

impl IntoElement for Checkbox {
    fn into_element(self) -> Element {
        once::component(move || {
            let (shown, change) =
                crate::form::control_model(self.checked, self.shown, |v| CheckedState::from(v.unwrap_or_default()));
            let state = gui::Computed::new(move || {
                let state = shown.get();
                if state == CheckedState::Unchecked && self.indeterminate.get() {
                    CheckedState::Indeterminate
                } else {
                    state
                }
            });
            let d = checkbox::root_live(
                look(state),
                move || state.get(),
                move || Availability::from_disabled(self.disabled.get()),
                self.required,
                move |v| {
                    change.call(v.is_checked());
                },
            );
            match self.class {
                Some(class) => class(d),
                None => d,
            }
        })
        .named("checkbox")
        .into_element()
    }
}

fn look(state: gui::Computed<CheckedState>) -> Div {
    let t = use_theme();
    let design = crate::use_design();
    let i = Interaction::new();
    gui::row(|lay| {
        lay.show(
            move || state.get().shows_indicator(),
            |lay| {
                lay.hug(icon(Icon::Check).named("checkbox-indicator").size(14.0).pass_through());
            },
        );
    })
    .named("checkbox")
    .interaction(i)
    .transition(Properties::SHADOW)
    .align_items(Align::Center)
    .justify_content(Justify::Center)
    .size(move || design.check().size)
    .flex_shrink(0.0)
    .radius(move || t.corner(design.check().corner))
    .border(1.0)
    .background(move || {
        if state.get().is_checked() {
            t.color(ColorRole::Primary)
        } else {
            t.ink(design.check().off)
        }
    })
    .text_color(move || state.get().is_checked().then(|| t.color(ColorRole::PrimaryForeground)))
    .border_color(move || {
        t.color(if state.get().is_checked() {
            ColorRole::Primary
        } else if i.focus_visible() {
            ColorRole::Ring
        } else {
            ColorRole::Input
        })
    })
    .ring(move || {
        i.focus_visible()
            .then(|| Ring::new(3.0, t.color(ColorRole::Ring).opacity(0.5)))
    })
    .shadow(
        Shadow::default()
            .x(0.0)
            .y(1.0)
            .blur(2.0)
            .spread(0.0)
            .color(gui::Color::BLACK.opacity(0.05)),
    )
    .dim_disabled(i, 0.5)
    .cursor_disabled(i)
}
