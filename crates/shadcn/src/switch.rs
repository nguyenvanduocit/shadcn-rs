//! Switch (`ui/switch`): an on/off control with a sliding thumb.
//!
//! As reka's `SwitchRoot` it keeps its own value (`default_checked`), is
//! bound to the caller's (`model`, `v-model`), or shows one the caller keeps
//! (`checked`, `:model-value`); `on_change` hears each flip. Its behaviour
//! (role, Space and Enter flip it) is `primitives::switch`'s; this module
//! draws it.

use std::rc::Rc;

use gui::prelude::*;
use gui::style::Calc;
use gui::{Bind, Color, Div, Element, Model, div};
use primitives::{Availability, switch as part};

use crate::checkbox::Class;
use crate::focus::StateLook;
use crate::form::Prop;
use crate::theme::use_theme;
use gui::value::IntoValue;

/// A switch (`<Switch>`): off and kept by itself until given a value. A
/// click, or Space while focused, flips it.
#[must_use]
pub fn switch() -> Switch {
    Switch {
        checked: Bind::default(),
        shown: None,
        disabled: Prop::fixed(false),
        required: Prop::fixed(false),
        small: Prop::fixed(false),
        class: None,
    }
}

/// A [`switch`] being built.
#[derive(Clone)]
pub struct Switch {
    checked: Bind<bool>,
    shown: Option<Prop<bool>>,
    disabled: Prop<bool>,
    required: Prop<bool>,
    small: Prop<bool>,
    class: Option<Class>,
}

impl Switch {
    /// Use the preset's small track and thumb.
    #[must_use]
    pub fn small<M>(mut self, small: impl IntoValue<bool, M>) -> Self {
        self.small = Prop(small.into_value());
        self
    }

    /// Bound both ways to `model` (`v-model`).
    #[must_use]
    pub fn model(mut self, model: impl Into<Model<bool>>) -> Self {
        self.shown = None;
        self.checked = self.checked.with_model(model);
        self
    }

    /// Showing `checked`, which the caller keeps (`:model-value`): a click
    /// only calls [`Switch::on_change`].
    #[must_use]
    pub fn checked<M>(mut self, checked: impl IntoValue<bool, M>) -> Self {
        self.shown = Some(Prop(checked.into_value()));
        self
    }

    /// Kept by the switch, starting at `checked` (`default-value`).
    #[must_use]
    pub fn default_checked(mut self, checked: bool) -> Self {
        self.shown = None;
        self.checked = self.checked.with_default(checked);
        self
    }

    /// Call `f` with the value each flip turns it to (`@update:model-value`).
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

    /// A form needs it on (`required`): told to assistive technology; the
    /// check itself is the form field's rule (`primitives::switch::required`).
    #[must_use]
    pub fn required<M>(mut self, value: impl IntoValue<bool, M>) -> Self {
        self.required = Prop(value.into_value());
        self
    }

    /// Classes after the switch's own, its state's included.
    #[must_use]
    pub fn class(mut self, f: impl Fn(Div) -> Div + 'static) -> Self {
        self.class = Some(match self.class {
            Some(previous) => Rc::new(move |node| f(previous(node))),
            None => Rc::new(f),
        });
        self
    }
}

impl IntoElement for Switch {
    fn into_element(self) -> Element {
        gui::component::once::component(move || {
            let (on, change) = crate::form::control_model(self.checked, self.shown, |v| v.unwrap_or_default());
            let d = part::root_live(
                look(on, self.small),
                move || on.get(),
                move || Availability::from_disabled(self.disabled.get()),
                self.required,
                move |v| {
                    change.call(v);
                },
            );
            match self.class {
                Some(f) => f(d),
                None => d,
            }
        })
        .named("switch")
        .into_element()
    }
}

/// The track and thumb, on or off.
fn look(on: gui::Computed<bool>, small: Prop<bool>) -> Div {
    let theme = use_theme();
    let design = crate::use_design();
    let track_size = {
        let small = small.clone();
        move || {
            let parts = design.switch();
            if small.get() { parts.track_small } else { parts.track }
        }
    };
    let track_width = track_size.clone();
    let track = move || {
        let t = theme.colors();
        if on.get() {
            t.primary
        } else {
            theme.ink(design.switch().off)
        }
    };
    let thumb = move || {
        let t = theme.colors();
        match (on.get(), t.dark) {
            (_, false) => t.background,
            (false, true) => t.foreground,
            (true, true) => t.primary_foreground,
        }
    };
    let i = Interaction::new();
    div()
        .named("switch")
        .interaction(i)
        .display(Display::Flex)
        .inline(true)
        .height(move || track_size()[1])
        .width(move || track_width()[0])
        .flex_shrink(0.0)
        .align_items(Align::Center)
        .radius(move || theme.corner(design.switch().corner))
        .border(move || design.switch().border)
        .border_color(Color::TRANSPARENT)
        .shadow(move || theme.shadow(design.elevation().control))
        .background(track)
        .transition(Properties::ALL)
        .border_color(move || {
            if i.focus_visible() {
                theme.colors().ring
            } else {
                Color::TRANSPARENT
            }
        })
        .ring(move || {
            i.focus_visible().then(|| {
                Ring::new(
                    design.focus().ring,
                    theme.colors().ring.opacity(design.focus().ring_alpha),
                )
            })
        })
        .dim_disabled(i, 0.5)
        .cursor_disabled(i)
        .child(
            part::thumb(div())
                .named("switch-thumb")
                .display(Display::Block)
                .transition(Properties::TRANSFORM)
                .into_element()
                .restyle(move |s| {
                    let parts = design.switch();
                    let travel = if on.get() {
                        Calc {
                            fraction: 1.0,
                            px: parts.checked_offset,
                            ch: 0.0,
                        }
                    } else {
                        Calc::px(parts.unchecked_offset)
                    };
                    let size = if small.get() { parts.thumb_small } else { parts.thumb };
                    s.width(size[0])
                        .height(size[1])
                        .radius(theme.corner(parts.corner))
                        .shadow(theme.shadow(parts.thumb_shadow))
                        .background(thumb())
                        .translate_x(travel)
                }),
        )
}

impl crate::form::FormControl for Switch {
    fn invalid<K>(self, invalid: impl gui::value::IntoValue<bool, K>) -> Self {
        let invalid = crate::form::Prop(invalid.into_value());
        self.class(move |el| crate::form::FormControl::invalid(el, invalid.clone()))
    }
}
