//! A disclosure button and its panel share the model of their enclosing root.

use crate::part::{Brand, ScopedPart};
use gui::component::once;
use gui::prelude::*;
use gui::value::{IntoValue, Value};
use gui::{Bind, Div, div};
use primitives::{Availability, collapsible::Collapsible};

/// Options that can change while the root remains mounted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CollapsibleOptions {
    pub disabled: bool,
    pub keep_mounted: bool,
}

pub enum CollapsibleParent {}
pub type CollapsiblePart<'s> = ScopedPart<'s, CollapsibleParent>;

pub struct CollapsibleCx<'s> {
    state: Collapsible,
    brand: Brand<'s>,
}

/// Mount a disclosure once. Its controls and panel can only be composed in this root.
pub fn collapsible<M>(
    open: impl Into<Bind<bool>>,
    options: impl IntoValue<CollapsibleOptions, M>,
    body: impl for<'s> FnOnce(CollapsibleCx<'s>) -> Div + Clone + 'static,
) -> gui::ComponentElement {
    let open = open.into();
    let options = options.into_value();
    once::component(move || {
        let read = move || match &options {
            Value::Fixed(v) => *v,
            Value::Bound(f) => f(),
        };
        let availability = read.clone();
        let state = Collapsible::new(
            once::use_model(open),
            move || Availability::from_disabled(availability().disabled),
            move || read().keep_mounted,
        );
        body(CollapsibleCx {
            state,
            brand: Default::default(),
        })
    })
}

impl<'s> CollapsibleCx<'s> {
    /// A column holding this disclosure's parts.
    pub fn column(&self, parts: impl IntoIterator<Item = CollapsiblePart<'s>>) -> Div {
        gui::column(|lay| {
            for part in parts {
                lay.hug(part.take());
            }
        })
        .named("collapsible")
    }

    pub fn child(&self, child: impl IntoElement) -> CollapsiblePart<'s> {
        ScopedPart::new(child)
    }

    pub fn trigger(&self, control: impl Into<Div>) -> CollapsiblePart<'s> {
        ScopedPart::new(self.state.trigger(control.into()))
    }

    /// Place the trigger inside a heading or another caller-owned box.
    pub fn trigger_in(&self, control: impl Into<Div>, wrap: impl FnOnce(Div) -> Div) -> CollapsiblePart<'s> {
        ScopedPart::new(wrap(self.state.trigger(control.into())))
    }

    pub fn content(&self, body: impl IntoElement) -> CollapsiblePart<'s> {
        ScopedPart::new(self.state.content(div().named("collapsible-content").child(body)))
    }
}
