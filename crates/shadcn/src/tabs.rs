//! Tabs (`ui/tabs`): a row of triggers, each showing its own panel.
//!
//! The behaviour is `primitives::tabs` (reka's `Tabs`): [`tabs`] keeps
//! which tab is selected, its own from a default or the caller's through a
//! model (reka's `v-model`), the form fixed by the [`Bind`] given; the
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
//!     [
//!         cx.list(|l| [l.trigger("a").child("A"), l.trigger("b").child("B")]).into_element(),
//!         cx.content("a").child("Panel A").into_element(),
//!         cx.content("b").child("Panel B").into_element(),
//!     ]
//! })
//! ```
//!
//! A change of tab runs only the bindings of the two triggers and the two
//! panels; panels kept mounted ([`TabsRoot::keep_mounted`]) mount nothing.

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
use crate::theme::{ColorRole, theme, use_theme};

/// The tabs as [`tabs`] returns them: style the root, set the fixed
/// options, and place it.
#[must_use]
pub struct TabsRoot {
    root: Div,
    value: Bind<String>,
    options: TabsOptions,
    body: Rc<dyn Fn(TabsCx) -> Vec<Element>>,
}

/// What the body of [`tabs`] is given: the parts of these tabs. `Copy`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabsCx {
    tabs: Tabs<String>,
}

/// What the closure of [`TabsCx::list`] is given: the triggers of the list.
/// `Copy`, so a trigger can be made in an `each` row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabsListCx {
    tabs: Tabs<String>,
}

/// The tabs selecting by `value` (its form fixed here: a model, a value the
/// caller keeps, or a default), their triggers and panels made by `body`,
/// once, in the tabs' own scope.
pub fn tabs<I, E>(value: impl Into<Bind<String>>, body: impl Fn(TabsCx) -> I + 'static) -> TabsRoot
where
    I: IntoIterator<Item = E>,
    E: IntoElement,
{
    TabsRoot {
        root: div()
            .named("tabs")
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(8.0),
        value: value.into(),
        options: TabsOptions::default(),
        body: Rc::new(move |cx| body(cx).into_iter().map(IntoElement::into_element).collect()),
    }
}

impl TabsRoot {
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

impl Fluent for TabsRoot {}

impl Styled for TabsRoot {
    fn style_and_bindings(&mut self) -> (&mut Style, Option<&mut gui::value::Bindings>) {
        self.root.style_and_bindings()
    }
}

impl IntoElement for TabsRoot {
    fn into_element(self) -> Element {
        let Self {
            root,
            value,
            options,
            body,
        } = self;
        once::component(move || {
            let options = TabsOptions {
                wrap: Wrap::Around,
                ..options
            };
            let tabs = Tabs::new(once::use_model(value.clone()), move || options, use_direction(None));
            root.clone().children(body(TabsCx { tabs }))
        })
        .named("tabs")
        .into_element()
    }
}

impl TabsCx {
    /// The tabs' primitive, for a look of its own.
    #[must_use]
    pub fn primitive(self) -> Tabs<String> {
        self.tabs
    }

    /// The row of triggers `triggers` makes. `w-fit` is `self_start`: in
    /// the column [`tabs`] lays out, the list takes its content's width
    /// instead of stretching.
    pub fn list<I, E>(self, triggers: impl FnOnce(TabsListCx) -> I) -> Div
    where
        I: IntoIterator<Item = E>,
        E: IntoElement,
    {
        let th = use_theme();
        let root = div()
            .named("tabs-list")
            .background(move || th.color(ColorRole::Muted))
            .text_color(move || th.color(ColorRole::MutedForeground))
            .display(Display::Flex)
            .inline(true)
            .align_self(Align::Start)
            .height(36.0)
            .align_items(Align::Center)
            .justify_content(Justify::Center)
            .radius(10.0)
            .padding(3.0);
        self.tabs.list(root).children(triggers(TabsListCx { tabs: self.tabs }))
    }

    /// The panel of `value`, shown while its tab is selected (reka
    /// unmounts it otherwise, unless kept mounted); fill it with `.child`.
    pub fn content(self, value: impl Into<String>) -> TabsContent {
        TabsContent {
            tabs: self.tabs,
            value: value.into(),
            root: div().named("tabs-content").flex(Flex::grow(1.0)),
        }
    }
}

impl TabsListCx {
    /// The trigger selecting `value`; add its label with `.child`.
    pub fn trigger(self, value: impl Into<String>) -> TabsTrigger {
        TabsTrigger {
            tabs: self.tabs,
            value: value.into(),
            disabled: Value::Fixed(false),
            root: div().named("tabs-trigger"),
        }
    }
}

/// A trigger as [`TabsListCx::trigger`] makes it.
#[must_use]
pub struct TabsTrigger {
    tabs: Tabs<String>,
    value: String,
    disabled: Value<bool>,
    root: Div,
}

impl TabsTrigger {
    /// It takes no focus and no press, and the arrow keys, Home and End
    /// pass it by (reka's `disabled` on a trigger). A value or a closure.
    pub fn disabled<M>(mut self, disabled: impl IntoValue<bool, M>) -> Self {
        self.disabled = disabled.into_value();
        self
    }

    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.root = self.root.child(child);
        self
    }

    pub fn children<E: IntoElement>(mut self, children: impl IntoIterator<Item = E>) -> Self {
        self.root = self.root.children(children);
        self
    }
}

impl Fluent for TabsTrigger {}

impl Styled for TabsTrigger {
    fn style_and_bindings(&mut self) -> (&mut Style, Option<&mut gui::value::Bindings>) {
        self.root.style_and_bindings()
    }
}

/// The active trigger's shadow (`data-[state=active]:shadow-sm`).
fn active_shadow() -> Shadows {
    Shadows::from([
        Shadow {
            x: 0.0,
            y: 1.0,
            blur: 3.0,
            spread: 0.0,
            color: Color::BLACK.opacity(0.1),
        },
        Shadow {
            x: 0.0,
            y: 1.0,
            blur: 2.0,
            spread: -1.0,
            color: Color::BLACK.opacity(0.1),
        },
    ])
}

impl IntoElement for TabsTrigger {
    fn into_element(self) -> Element {
        let Self {
            tabs,
            value,
            disabled,
            root,
        } = self;
        let th = use_theme();
        let t = theme();
        let selected = tabs.selection(&value);
        let sel = move || selected.get();
        let (a, b, c, d) = (sel, sel, sel, sel);
        let dark = move || th.colors().dark;
        let look = root
            .transition(Properties::COLOR | Properties::SHADOW)
            .display(Display::Flex)
            .inline(true)
            // `h-[calc(100%-1px)]` of the list's 30px inside its 3px padding.
            .height(29.0)
            .flex(Flex::grow(1.0))
            .align_items(Align::Center)
            .justify_content(Justify::Center)
            .gap(6.0)
            .radius(8.0)
            .border(1.0)
            .padding_x(8.0)
            .padding_y(4.0)
            .text_size(14.0)
            .line_height(20.0)
            .font_weight(500)
            .nowrap(true)
            .text_color(move || match (a(), dark()) {
                (true, true) => th.color(ColorRole::Foreground),
                (false, true) => th.color(ColorRole::MutedForeground),
                (_, false) => th.color(ColorRole::Foreground),
            })
            .background(move || match (b(), dark()) {
                (true, true) => th.color(ColorRole::Input).opacity(0.3),
                (true, false) => th.color(ColorRole::Background),
                (false, _) => Color::TRANSPARENT,
            })
            // Over the border the active tab has (`dark:data-[state=active]:border-input`).
            .border_color(move || {
                if c() && dark() {
                    th.color(ColorRole::Input)
                } else {
                    Color::TRANSPARENT
                }
            })
            .shadow(move || if d() { active_shadow() } else { Shadows::default() })
            .with_interaction(|d, i| d.dim_disabled(i, 0.5).focus_ring_on(i, &t));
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

/// A panel as [`TabsCx::content`] makes it.
#[must_use]
pub struct TabsContent {
    tabs: Tabs<String>,
    value: String,
    root: Div,
}

impl TabsContent {
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.root = self.root.child(child);
        self
    }

    pub fn children<E: IntoElement>(mut self, children: impl IntoIterator<Item = E>) -> Self {
        self.root = self.root.children(children);
        self
    }
}

impl Fluent for TabsContent {}

impl Styled for TabsContent {
    fn style_and_bindings(&mut self) -> (&mut Style, Option<&mut gui::value::Bindings>) {
        self.root.style_and_bindings()
    }
}

impl IntoElement for TabsContent {
    fn into_element(self) -> Element {
        self.tabs.panel(self.root, &self.value)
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
                    [cx.list(|l| {
                        [
                            l.trigger("a").child("A"),
                            l.trigger("b").disabled(true).child("B"),
                            l.trigger("c").child("C"),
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
