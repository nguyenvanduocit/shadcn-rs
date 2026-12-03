//! Toggle group (`ui/toggle-group`): a row of toggles, one or many pressed.
//!
//! [`toggle_group`](fn@crate::toggle_group) (reka's `type="single"`) or [`toggle_group_multiple`]
//! keeps which items are pressed: its own, from `default_value`, or the
//! caller's through `.model(…)` (`v-model`); `on_change` hears each press.
//! Its look (variant, size, spacing) and `disabled` go to every item, as
//! shadcn's `ToggleGroup` provides them. The group is one Tab stop, and the
//! arrow keys move focus between the items, wrapping, Home and End to the
//! ends (`primitives::toggle_group`, keymap `TOGGLE_GROUP`).

use crate::checkbox::Class;
use crate::form::Prop;
use crate::toggle::{ToggleSize, ToggleVariant, toggle_variants};
use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Callback, Div, Element, FocusHandle, Model, Signal, div};
pub use primitives::toggle_group::Pressing;
use primitives::toggle_group::ToggleGroup;
use primitives::{Availability, use_direction};
use std::rc::Rc;

/// Selection model accepted by the toggle group for string-valued items.
pub trait ToggleGroupModel: Pressing<String> + Default + std::fmt::Debug {}
impl<M: Pressing<String> + Default + std::fmt::Debug> ToggleGroupModel for M {}

/// Binds a collection of toggle buttons to a shared selection model.
#[derive(Clone)]
pub struct ToggleGroupRoot<M: ToggleGroupModel> {
    value: Bind<M>,
    variant: Prop<ToggleVariant>,
    size: Prop<ToggleSize>,
    spacing: Prop<f32>,
    disabled: Prop<bool>,
    root: Div,
    items: Vec<ToggleGroupItem>,
}

/// A group with at most one pressed value.
pub fn toggle_group() -> ToggleGroupRoot<Option<String>> {
    ToggleGroupRoot::new()
}
/// A group with any number of pressed values.
pub fn toggle_group_multiple() -> ToggleGroupRoot<Vec<String>> {
    ToggleGroupRoot::new()
}

impl<M: ToggleGroupModel> Fluent for ToggleGroupRoot<M> {}
impl<M: ToggleGroupModel> Styled for ToggleGroupRoot<M> {
    fn style_and_bindings(&mut self) -> (&mut gui::Style, Option<&mut gui::value::Bindings>) {
        self.root.style_and_bindings()
    }
}

impl<M: ToggleGroupModel> ToggleGroupRoot<M> {
    fn new() -> Self {
        let theme = crate::use_theme();
        let design = crate::use_design();
        Self {
            value: Bind::default(),
            variant: Prop::fixed(ToggleVariant::default()),
            size: Prop::fixed(ToggleSize::default()),
            spacing: Prop::fixed(2.0),
            disabled: Prop::fixed(false),
            root: div()
                .align_items(Align::Center)
                .radius(move || theme.corner(design.corners().control.default_size)),
            items: Vec::new(),
        }
    }

    /// Binds the current value to a caller-supplied model.
    pub fn model(mut self, model: impl Into<Model<M>>) -> Self {
        self.value = self.value.with_model(model);
        self
    }
    /// Sets the initial value for locally managed state.
    pub fn default_value(mut self, value: M) -> Self {
        self.value = self.value.with_default(value);
        self
    }
    /// Calls the supplied callback with the updated value.
    pub fn on_change(mut self, f: impl Into<Callback<M>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }
    /// Selects the visual treatment inherited by the group’s items.
    pub fn variant<K>(mut self, value: impl IntoValue<ToggleVariant, K>) -> Self {
        self.variant = Prop(value.into_value());
        self
    }
    /// Selects the control size inherited by the group’s items.
    pub fn size<K>(mut self, value: impl IntoValue<ToggleSize, K>) -> Self {
        self.size = Prop(value.into_value());
        self
    }
    /// Sets the spacing between adjacent controls.
    pub fn spacing<K>(mut self, value: impl IntoValue<f32, K>) -> Self {
        self.spacing = Prop(value.into_value());
        self
    }
    /// Controls whether the user can interact with the control.
    pub fn disabled<K>(mut self, value: impl IntoValue<bool, K>) -> Self {
        self.disabled = Prop(value.into_value());
        self
    }
    /// Adds the supplied child at this position in the component.
    pub fn child(mut self, item: ToggleGroupItem) -> Self {
        self.items.push(item);
        self
    }
    /// Appends the supplied children in iterator order.
    pub fn children(mut self, items: impl IntoIterator<Item = ToggleGroupItem>) -> Self {
        self.items.extend(items);
        self
    }
}

impl<M: ToggleGroupModel> IntoElement for ToggleGroupRoot<M> {
    fn into_element(self) -> Element {
        gui::component::once::component(move || {
            let group = ToggleGroup::new(gui::component::once::use_model(self.value), use_direction(None));
            let spacing = gui::Computed::new(move || self.spacing.get());
            let joined = move || spacing.get() == 0.0;
            let variant = gui::Computed::new(move || self.variant.get());
            let size = gui::Computed::new(move || self.size.get());
            let disabled = gui::Computed::new(move || self.disabled.get());
            let outline = move || variant.get() == ToggleVariant::Outline;
            let edges = Signal::new(None);
            group.items().on_laid_out(move |items| {
                if edges.is_alive() {
                    edges.set(items.first().zip(items.last()).map(|(a, b)| (a.focus, b.focus)));
                }
            });
            let theme = crate::use_theme();
            let design = crate::use_design();
            let step = move || match size.get() {
                ToggleSize::Sm => crate::design::Size::Sm,
                ToggleSize::Default => crate::design::Size::Default,
                ToggleSize::Lg => crate::design::Size::Lg,
            };
            let corner = move || {
                theme.corner(if joined() {
                    design.joined_toggle_corner()
                } else {
                    design.corners().control.get(step())
                })
            };
            let root = gui::row(|lay| {
                for item in self.items {
                    let focus = FocusHandle::new();
                    let first = move || edges.get().is_some_and(|(a, _)| a == focus);
                    let last = move || edges.get().is_some_and(|(_, b)| b == focus);
                    let value = gui::Computed::new(move || item.value.get());
                    let button = toggle_variants(
                        move || variant.get(),
                        move || size.get(),
                        move || group.pressed(&value.get()),
                    )
                    .named("toggle-group-item")
                    .width(Length::Auto)
                    .flex_shrink(0.0)
                    .padding_x(move || {
                        if joined() {
                            design.joined_toggle_padding()
                        } else {
                            design.toggle_padding().get(step())
                        }
                    })
                    .radius_left(move || if !joined() || first() { corner() } else { 0.0 })
                    .radius_right(move || if !joined() || last() { corner() } else { 0.0 })
                    .shadow(move || {
                        if !joined() && outline() {
                            theme.shadow(design.elevation().control)
                        } else {
                            Shadows::new()
                        }
                    })
                    .border_left(move || if outline() && (!joined() || first()) { 1.0 } else { 0.0 })
                    .children(item.children);
                    let button = group.item_bound(
                        button,
                        move || value.get(),
                        focus,
                        move || Availability::from_disabled(disabled.get() || item.disabled.get()),
                        move || {
                            if let Some(f) = &item.on_click {
                                f.call(());
                            }
                        },
                    );
                    lay.hug(match item.class {
                        Some(class) => class(button),
                        None => button,
                    });
                }
            });
            let root = crate::form::with_style_from(root, self.root);
            group.root(
                root.named("toggle-group")
                    .gap(move || spacing.get() * 4.0)
                    .shadow(move || {
                        if joined() && outline() {
                            theme.shadow(design.elevation().control)
                        } else {
                            Shadows::new()
                        }
                    }),
            )
        })
        .into_element()
    }
}

/// An item description accepted by the single and multiple toggle group roots.
pub fn toggle_group_item<K>(value: impl IntoValue<String, K>) -> ToggleGroupItem {
    ToggleGroupItem {
        value: Prop(value.into_value()),
        disabled: Prop::fixed(false),
        children: Vec::new(),
        class: None,
        on_click: None,
    }
}

/// Configures one selectable toggle within the group.
#[derive(Clone)]
pub struct ToggleGroupItem {
    value: Prop<String>,
    disabled: Prop<bool>,
    children: Vec<Element>,
    class: Option<Class>,
    on_click: Option<Callback<()>>,
}

impl ToggleGroupItem {
    /// Adds the supplied child at this position in the component.
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_element());
        self
    }
    /// Controls whether the user can interact with the control.
    pub fn disabled<K>(mut self, value: impl IntoValue<bool, K>) -> Self {
        self.disabled = Prop(value.into_value());
        self
    }
    /// Transforms the styled item node before mounting.
    pub fn class(mut self, f: impl Fn(Div) -> Div + 'static) -> Self {
        self.class = Some(Rc::new(f));
        self
    }
    /// Attaches a click handler to the underlying node.
    pub fn on_click(mut self, f: impl Into<Callback<()>>) -> Self {
        self.on_click = Some(f.into());
        self
    }
}
