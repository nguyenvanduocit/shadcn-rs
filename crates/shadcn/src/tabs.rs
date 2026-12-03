//! Tabs (`ui/tabs`): a row of triggers, each showing its own panel.
//!
//! The behaviour is `primitives::tabs` (reka's `Tabs`): [`tabs`](fn@crate::tabs) keeps
//! which tab is selected, its own from a default or the caller's through a
//! model (reka's `v-model`), the form fixed by the [`Bind`](gui::Bind) given; the
//! triggers are one Tab stop, the arrow keys (wrapping, swapped right to
//! left), Home and End move between them, and a trigger reached so is
//! selected unless the tabs are [`manual`](TabsRoot::manual); a press
//! selects as it goes down. This file draws the parts.
//!
//! Run-once (ADR-0026, D055): the body runs once and the parts are reached
//! only through the `cx` it is given, so a trigger outside a list or a
//! panel outside its tabs does not compile:
//!
//! ```ignore
//! tabs(Bind::default_value("a".to_owned()), |cx| {
//!     vec![
//!         cx.list(|l| vec![l.trigger("a", "A"), l.trigger("b", "B")]),
//!         cx.content("a").child("Panel A").finish(),
//!         cx.content("b").child("Panel B").finish(),
//!     ]
//! })
//! ```
//!
//! A change of tab runs only the bindings of the two triggers and the two
//! panels; panels kept mounted ([`TabsRoot::keep_mounted`]) mount nothing.

use std::hash::Hash;
use std::rc::Rc;

use gui::Properties;
use gui::component::once;
use gui::prelude::*;
use gui::style::Shadows;
use gui::value::{IntoValue, Value};
use gui::{Axis, Bind, Color, Div, Element, FocusHandle, Style, Styled, div};
use primitives::tabs::{Activation, Tabs, TabsOptions};
use primitives::{Availability, Wrap, use_direction};

use crate::focus::StateLook;
use crate::part::{Brand, PartContent, ScopedPart};

/// The placement scope of a tabs root's lists and panels.
pub enum TabsParent {}
/// A child accepted only by the matching tabs scope.
pub type TabsPart<'s> = ScopedPart<'s, TabsParent>;
use crate::theme::{ColorRole, use_theme};

/// The tabs as [`tabs`] returns them: style the root, set the fixed
/// options, and place it.
#[must_use]
pub struct TabsRoot<T: 'static = String> {
    root: Div,
    value: Bind<T>,
    options: TabsOptions,
    full_width_list: bool,
    body: Rc<dyn Fn(Tabs<T>, bool) -> Vec<Element>>,
}

/// What the body of [`tabs`] is given: the parts of these tabs. `Copy`.
#[derive(Debug, PartialEq)]
pub struct TabsCx<'s, T: 'static = String> {
    brand: Brand<'s>,
    full_width_list: bool,
    tabs: Tabs<T>,
}

/// What the closure of [`TabsCx::list`] is given: the triggers of the list.
/// `Copy`, so a trigger can be made in an `each` row.
#[derive(Debug, PartialEq)]
pub struct TabsListCx<'s, T: 'static = String> {
    brand: Brand<'s>,
    tabs: Tabs<T>,
}

/// The tabs selecting by `value` (its form fixed here: a model, a value the
/// caller keeps, or a default), their triggers and panels made by `body`,
/// once, in the tabs' own scope.
pub fn tabs<T: Clone + Eq + Hash + 'static>(
    value: impl Into<Bind<T>>,
    body: impl for<'s> Fn(TabsCx<'s, T>) -> Vec<TabsPart<'s>> + 'static,
) -> TabsRoot<T> {
    TabsRoot {
        root: div()
            .named("tabs")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(8.0),
        value: value.into(),
        options: TabsOptions::default(),
        full_width_list: false,
        body: Rc::new(move |tabs, full_width_list| {
            body(TabsCx {
                tabs,
                full_width_list,
                brand: Default::default(),
            })
            .into_iter()
            .map(ScopedPart::take)
            .collect()
        }),
    }
}

impl<T: 'static> TabsRoot<T> {
    /// Stretch the list across the tabs and give each trigger an equal share.
    pub fn full_width_list(mut self) -> Self {
        self.full_width_list = true;
        self
    }

    /// The axis the list's arrow keys run along (horizontal unless set).
    pub fn orientation(mut self, orientation: Axis) -> Self {
        self.options.orientation = orientation;
        self
    }

    /// A tab focused from the keyboard is selected only by Enter or Space
    /// (reka's `activation-mode="manual"`).
    pub fn manual(mut self, manual: bool) -> Self {
        self.options.activation = if manual {
            Activation::Manual
        } else {
            Activation::Automatic
        };
        self
    }

    /// Inactive panels stay mounted, hidden and inert (reka's
    /// `unmount-on-hide="false"`); default false.
    pub fn keep_mounted(mut self, keep: bool) -> Self {
        self.options.keep_mounted = keep;
        self
    }
}

impl<T: 'static> Fluent for TabsRoot<T> {}

impl<T: 'static> Styled for TabsRoot<T> {
    fn style_and_bindings(&mut self) -> (&mut Style, Option<&mut gui::value::Bindings>) {
        self.root.style_and_bindings()
    }
}

impl<T: Clone + Eq + Hash + 'static> IntoElement for TabsRoot<T> {
    fn into_element(self) -> Element {
        let Self {
            root,
            value,
            options,
            full_width_list,
            body,
        } = self;
        once::component(move || {
            let options = options.wrap(Wrap::Around);
            let tabs = Tabs::new(once::use_model(value.clone()), move || options, use_direction(None));
            root.clone().children(body(tabs, full_width_list))
        })
        .named("tabs")
        .into_element()
    }
}

impl<'s, T: 'static> Copy for TabsCx<'s, T> {}
impl<'s, T: 'static> Clone for TabsCx<'s, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<'s, T: Clone + Eq + Hash + 'static> TabsCx<'s, T> {
    /// The tabs' primitive, for a look of its own.
    #[must_use]
    pub fn primitive(self) -> Tabs<T> {
        self.tabs
    }

    /// The row of triggers `triggers` makes. `w-fit` is `self_start`: in
    /// the column [`tabs`] lays out, the list takes its content's width
    /// instead of stretching.
    pub fn list(
        self,
        triggers: impl for<'list> FnOnce(TabsListCx<'list, T>) -> Vec<TabsTrigger<'list, T>>,
    ) -> TabsPart<'s> {
        let children = triggers(TabsListCx {
            tabs: self.tabs,
            brand: Default::default(),
        });
        let full = self.full_width_list;
        let root = gui::layout::lay::row(|r| {
            for child in children {
                place_trigger(full, r, child.build());
            }
        });
        ScopedPart::new(self.tabs.list(list_box(full, root)))
    }

    /// A keyed list with a fresh trigger scope for each mounted row.
    pub fn list_each<V, K>(
        self,
        items: impl Fn() -> Vec<V> + 'static,
        key: impl Fn(&V) -> K + 'static,
        trigger: impl for<'list> Fn(TabsListCx<'list, T>, gui::component::Row<V, K>) -> TabsTrigger<'list, T> + 'static,
    ) -> TabsPart<'s>
    where
        V: Clone + Eq + 'static,
        K: Clone + Eq + Hash + std::fmt::Debug + 'static,
    {
        let full = self.full_width_list;
        let tabs = self.tabs;
        let root = gui::layout::lay::row(|r| {
            r.each(items, key, move |r, row| {
                let child = trigger(
                    TabsListCx {
                        tabs,
                        brand: Default::default(),
                    },
                    row,
                );
                place_trigger(full, r, child.build());
            })
        });
        ScopedPart::new(tabs.list(list_box(full, root)))
    }

    /// The panel of `value`, shown while its tab is selected (reka
    /// unmounts it otherwise, unless kept mounted); fill it with `.child`.
    pub fn content(self, value: impl Into<T>) -> TabsContent<'s, T> {
        TabsContent {
            brand: Default::default(),
            tabs: self.tabs,
            value: value.into(),
            root: div().named("tabs-content").flex(Flex::grow(1.0)),
        }
    }
}

impl<'s, T: 'static> Copy for TabsListCx<'s, T> {}
impl<'s, T: 'static> Clone for TabsListCx<'s, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<'s, T: Clone + Eq + Hash + 'static> TabsListCx<'s, T> {
    /// A trigger named by its visible text.
    /// The caller supplies a nonempty name, including after locale changes.
    /// A closure can return user data, so emptiness cannot be checked by its Rust type.
    pub fn trigger<M>(self, value: impl Into<T>, label: impl IntoValue<String, M>) -> TabsTrigger<'s, T> {
        let text = match label.into_value() {
            Value::Fixed(label) => gui::text(label),
            Value::Bound(read) => gui::text_bound(move || read()),
        };
        self.make_trigger(value, div().child(text))
    }

    /// A custom trigger, including an icon-only trigger, requires an accessible name.
    pub fn trigger_with<M>(
        self,
        value: impl Into<T>,
        label: impl IntoValue<String, M>,
        child: impl PartContent,
    ) -> TabsTrigger<'s, T> {
        let root = match label.into_value() {
            Value::Fixed(name) => div().aria_label(name),
            Value::Bound(read) => div().aria_label(move || read()),
        };
        self.make_trigger(value, root.child(child))
    }

    fn make_trigger(self, value: impl Into<T>, root: Div) -> TabsTrigger<'s, T> {
        TabsTrigger {
            brand: Default::default(),
            tabs: self.tabs,
            value: value.into(),
            disabled: Value::Fixed(false),
            root: root.named("tabs-trigger"),
        }
    }
}

/// A trigger as [`TabsListCx::trigger`] makes it.
#[must_use]
pub struct TabsTrigger<'s, T: 'static = String> {
    brand: Brand<'s>,
    tabs: Tabs<T>,
    value: T,
    disabled: Value<bool>,
    root: Div,
}

impl<'s, T: 'static> TabsTrigger<'s, T> {
    /// It takes no focus and no press, and the arrow keys, Home and End
    /// pass it by (reka's `disabled` on a trigger). A value or a closure.
    pub fn disabled<M>(mut self, disabled: impl IntoValue<bool, M>) -> Self {
        self.disabled = disabled.into_value();
        self
    }

    /// Adds the supplied child at this position in the component.
    pub fn child(mut self, child: impl PartContent) -> Self {
        self.root = self.root.child(child);
        self
    }

    /// Appends the supplied children in iterator order.
    pub fn children<E: PartContent>(mut self, children: impl IntoIterator<Item = E>) -> Self {
        self.root = self.root.children(children);
        self
    }
}

impl<'s, T: 'static> Fluent for TabsTrigger<'s, T> {}

impl<'s, T: 'static> Styled for TabsTrigger<'s, T> {
    fn style_and_bindings(&mut self) -> (&mut Style, Option<&mut gui::value::Bindings>) {
        self.root.style_and_bindings()
    }
}

impl<'s, T: Clone + Eq + Hash + 'static> TabsTrigger<'s, T> {
    fn build(self) -> Element {
        let Self {
            tabs,
            value,
            disabled,
            root,
            ..
        } = self;
        let look = trigger_look(root, tabs.selection(&value));
        let availability: Rc<dyn Fn() -> Availability> = match disabled {
            Value::Fixed(off) => {
                let a = Availability::from_disabled(off);
                Rc::new(move || a)
            }
            Value::Bound(f) => Rc::new(move || Availability::from_disabled(f())),
        };
        tabs.trigger(look, value, move || availability(), FocusHandle::new())
            .into_element()
    }
}

fn place_trigger(full_width: bool, row: &mut gui::layout::lay::Lay<gui::layout::lay::kind::Row>, child: Element) {
    if full_width {
        row.fill(1.0, child);
    } else {
        row.fit(1.0, child);
    }
}

fn list_box(full_width: bool, root: Div) -> Div {
    let design = crate::use_design();
    let th = use_theme();
    root.named("tabs-list")
        .background(move || th.color(ColorRole::Muted))
        .text_color(move || th.color(ColorRole::MutedForeground))
        .display(Display::Flex)
        .inline(true)
        .align_self(if full_width { Align::Stretch } else { Align::Start })
        .height(move || design.tabs().list_height)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .radius(move || th.corner(design.tabs().list_corner))
        .padding(move || design.tabs().list_padding)
}

fn trigger_look(root: Div, selected: gui::Computed<bool>) -> Div {
    let th = use_theme();
    let design = crate::use_design();
    let sel = move || selected.get();
    let (a, b, c, d) = (sel, sel, sel, sel);
    let dark = move || th.colors().dark;
    root.transition(Properties::COLOR | Properties::SHADOW)
        .display(Display::Flex)
        .inline(true)
        // `h-[calc(100%-1px)]` of the list's 30px inside its 3px padding.
        .height(move || {
            let tabs = design.tabs();
            tabs.list_height - 2.0 * tabs.list_padding - 1.0
        })
        .flex(Flex::grow(1.0))
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        .gap(6.0)
        .radius(move || th.corner(design.tabs().trigger))
        .border(1.0)
        .padding_x(move || design.tabs().trigger_padding[0])
        .padding_y(move || design.tabs().trigger_padding[1])
        .provide_content(th.bind_text(move || design.text().control.default_size))
        .nowrap(true)
        .text_color(move || {
            if dark() && !a() {
                th.color(ColorRole::MutedForeground)
            } else {
                th.color(ColorRole::Foreground)
            }
        })
        .background(move || match (b(), dark()) {
            (true, true) => th.color(ColorRole::Input).opacity(0.3),
            (true, false) => th.color(ColorRole::Background),
            (false, _) => Color::TRANSPARENT,
        })
        // Over the border the active tab has (`dark:data-[state=active]:border-input`).
        .shadow(move || {
            if d() {
                th.shadow(design.tabs().active_shadow)
            } else {
                Shadows::default()
            }
        })
        .with_interaction(|d, i| {
            d.dim_disabled(i, 0.5).bound_focus_ring(i, move || {
                if dark() && c() {
                    th.color(ColorRole::Input)
                } else {
                    Color::TRANSPARENT
                }
            })
        })
}

/// A panel as [`TabsCx::content`] makes it.
#[must_use]
pub struct TabsContent<'s, T: 'static = String> {
    brand: Brand<'s>,
    tabs: Tabs<T>,
    value: T,
    root: Div,
}

impl<'s, T: 'static> TabsContent<'s, T> {
    /// Adds the supplied child at this position in the component.
    pub fn child(mut self, child: impl PartContent) -> Self {
        self.root = self.root.child(child);
        self
    }

    /// Appends the supplied children in iterator order.
    pub fn children<E: PartContent>(mut self, children: impl IntoIterator<Item = E>) -> Self {
        self.root = self.root.children(children);
        self
    }
}

impl<'s, T: 'static> Fluent for TabsContent<'s, T> {}

impl<'s, T: 'static> Styled for TabsContent<'s, T> {
    fn style_and_bindings(&mut self) -> (&mut Style, Option<&mut gui::value::Bindings>) {
        self.root.style_and_bindings()
    }
}

impl<'s, T: Clone + Eq + Hash + 'static> TabsContent<'s, T> {
    /// Return the panel to the tabs that supplied its context.
    pub fn finish(self) -> TabsPart<'s> {
        ScopedPart::new(self.tabs.panel(self.root, &self.value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gui::{Modifiers, NamedKey, Scenario, Signal};

    #[test]
    fn a_disabled_trigger_is_passed_by_the_keys_and_takes_no_press() {
        let value = Signal::new("a".to_owned());
        let mut s = Scenario::measuring(
            move || {
                tabs(value, |cx| {
                    vec![cx.list(|l| {
                        vec![
                            l.trigger("a", "A"),
                            l.trigger("b", "B").disabled(true),
                            l.trigger("c", "C"),
                        ]
                    })]
                })
                .into_element()
            },
            400,
            300,
            1.0,
        )
        .expect("a scenario");
        s.settle().expect("settled");
        s.press(NamedKey::Tab, Modifiers::default());
        s.settle().expect("settled");
        s.press(NamedKey::ArrowRight, Modifiers::default());
        s.settle().expect("settled");
        assert_eq!(value.get_untracked(), "c", "ArrowRight passes the disabled B");
        s.press(NamedKey::ArrowLeft, Modifiers::default());
        s.settle().expect("settled");
        assert_eq!(value.get_untracked(), "a");
        assert!(s.click_text("B").is_err(), "B takes no press");
        assert_eq!(value.get_untracked(), "a");
    }
}
