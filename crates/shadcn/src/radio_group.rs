//! Radio group (`ui/radio-group`): a set of choices, one checked at a time.
//!
//! [`radio_group`](fn@crate::radio_group) keeps the checked value: its own, from `default_value`,
//! or the caller's through `.model(…)` (reka's `v-model`); `on_change`
//! hears each check. Its items read it. The group is one Tab stop, and the
//! arrow keys move to the next or previous item and check it, wrapping;
//! Home and End only move focus, as reka's (`primitives::radio_group`).

use gui::prelude::*;
use gui::value::IntoValue;
use gui::{Bind, Color, Div, Element, FocusHandle, Model, Properties, div};
use primitives::radio_group::RadioGroup;
use primitives::{Availability, use_direction};

use crate::design::RadioChecked;
use crate::focus::StateLook;
use crate::form::Prop;
use crate::theme::Ink;

type MakeRow = std::rc::Rc<dyn Fn(RadioGroup<String>, Prop<bool>) -> Element>;

/// A radio group. Each item supplies its own control to its row builder.
#[must_use]
pub fn radio_group() -> RadioGroupRoot {
    let design = crate::use_design();
    RadioGroupRoot {
        value: Bind::default(),
        disabled: Prop::fixed(false),
        required: Prop::fixed(false),
        root: div().gap(move || design.check().radio_gap),
        name: "radio-group",
        rows: Vec::new(),
    }
}

/// Binds a set of mutually exclusive choices to an optional selected string.
pub struct RadioGroupRoot {
    value: Bind<Option<String>>,
    disabled: Prop<bool>,
    required: Prop<bool>,
    root: Div,
    name: &'static str,
    rows: Vec<MakeRow>,
}

impl Fluent for RadioGroupRoot {}
impl Styled for RadioGroupRoot {
    fn style_and_bindings(&mut self) -> (&mut gui::Style, Option<&mut gui::value::Bindings>) {
        self.root.style_and_bindings()
    }
}

impl RadioGroupRoot {
    /// Binds the current value to a caller-supplied model.
    pub fn model(mut self, model: impl Into<Model<Option<String>>>) -> Self {
        self.value = self.value.with_model(model);
        self
    }

    /// Sets the initial value for locally managed state.
    pub fn default_value(mut self, value: impl Into<String>) -> Self {
        self.value = self.value.with_default(Some(value.into()));
        self
    }

    /// Calls the supplied callback with the updated value.
    pub fn on_change(mut self, f: impl Into<gui::Callback<Option<String>>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }

    /// Controls whether the user can interact with the control.
    pub fn disabled<M>(mut self, disabled: impl IntoValue<bool, M>) -> Self {
        self.disabled = Prop(disabled.into_value());
        self
    }

    /// Marks the group as requiring a selection.
    pub fn required<M>(mut self, required: impl IntoValue<bool, M>) -> Self {
        self.required = Prop(required.into_value());
        self
    }

    /// Sets the node name used by inspection and test queries.
    pub fn named(mut self, name: &'static str) -> Self {
        self.name = name;
        self
    }

    /// Place a radio in its row. The association names the radio and
    /// forwards a label press to the radio's mounted control.
    pub fn item<M, E: IntoElement>(
        mut self,
        value: impl IntoValue<String, M>,
        row: impl Fn(Div, crate::ControlLabel) -> E + 'static,
    ) -> Self {
        let value = Prop(value.into_value());
        self.rows.push(std::rc::Rc::new(move |group, disabled| {
            let pair = crate::ControlLabel::new();
            let source = value.clone();
            let value = gui::Computed::new(move || source.get());
            let checked = gui::Computed::new(move || group.checked(&value.get()));
            let control = group.item_bound(
                radio(checked),
                move || value.get(),
                FocusHandle::new(),
                move || Availability::from_disabled(disabled.get()),
            );
            row(pair.control(control), pair).into_element()
        }));
        self
    }
}

impl IntoElement for RadioGroupRoot {
    fn into_element(self) -> Element {
        gui::component::once::component(move || {
            let group = RadioGroup::new(gui::component::once::use_model(self.value), use_direction(None));
            let root = gui::column(|lay| {
                for row in self.rows {
                    lay.hug(row(group, self.disabled.clone()));
                }
            })
            .named(self.name);
            let root = crate::form::with_style_from(root, self.root);
            group.root(root, None, self.required)
        })
        .into_element()
    }
}

fn radio(checked: gui::Computed<bool>) -> Div {
    let t = crate::use_theme();
    let design = crate::use_design();
    let i = Interaction::new();
    let filled = move || matches!(design.check().radio_checked, RadioChecked::Filled { .. });
    gui::stack(|lay| {
        lay.show(
            move || checked.get(),
            move |lay| {
                use gui::layout::engine::typed::{Align, Place};
                lay.child(
                    Place {
                        x: Align::Center,
                        y: Align::Center,
                    },
                    div()
                        .named("radio-group-indicator")
                        .pass_through()
                        .radius(9999.0)
                        .size(move || match design.check().radio_checked {
                            RadioChecked::Filled { light, dark } => match t.scheme() {
                                crate::theme::Scheme::Light => light,
                                crate::theme::Scheme::Dark => dark,
                            },
                            RadioChecked::Dot(size) => size,
                        })
                        .background(move || {
                            if filled() {
                                t.colors().primary_foreground
                            } else {
                                t.colors().primary
                            }
                        }),
                );
            },
        );
    })
    .named("radio-group-item")
    .interaction(i)
    .transition(Properties::COLOR | Properties::SHADOW)
    .aspect_ratio(1.0)
    .size(move || design.check().size)
    .flex_shrink(0.0)
    .radius(9999.0)
    .border(1.0)
    .text_color(move || t.colors().primary)
    .background(move || {
        if !checked.get() {
            return t.ink(design.check().off);
        }
        let colors = t.colors();
        if filled() {
            colors.primary
        } else if colors.dark {
            colors.input.opacity(0.3)
        } else {
            Color::TRANSPARENT
        }
    })
    .shadow(
        Shadow::default()
            .x(0.0)
            .y(1.0)
            .blur(2.0)
            .spread(0.0)
            .color(Color::BLACK.opacity(0.05)),
    )
    .bound_focus_ring(i, move || {
        if checked.get() {
            if filled() { t.colors().primary } else { t.colors().input }
        } else if design.check().off.light == Ink::Clear {
            t.colors().input
        } else {
            Color::TRANSPARENT
        }
    })
    .dim_disabled(i, 0.5)
    .cursor_disabled(i)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::design::{LUMA, LYRA, MAIA, MIRA, NOVA, VEGA};
    use crate::theme::Scheme;
    use gui::{Scenario, ScenarioError};

    #[test]
    fn checked_dot_follows_the_scheme_on_the_mounted_radio() -> Result<(), ScenarioError> {
        let mut scene = Scenario::measuring(
            || {
                radio_group()
                    .default_value("choice")
                    .item("choice", |control, _| control)
                    .into_element()
            },
            80,
            60,
            1.0,
        )?;
        let mut id = None;
        for (preset, dark) in [(LUMA, 10.0), (VEGA, 8.0)] {
            scene.act(preset.name, || crate::use_design().set(preset));
            for (scheme, diameter) in [(Scheme::Light, 8.0), (Scheme::Dark, dark), (Scheme::Light, 8.0)] {
                scene.act("radio scheme", || crate::use_theme().update(|t| t.scheme = scheme));
                scene.settle()?;
                let dot = scene
                    .last()
                    .nodes
                    .iter()
                    .find(|n| n.name == Some("radio-group-indicator"))
                    .expect("checked dot");
                let bounds = dot.bounds(gui::inspect::OUTSIDE);
                assert_eq!((bounds.width, bounds.height), (diameter, diameter), "{scheme:?}");
                assert_eq!(*id.get_or_insert(dot.id), dot.id);
            }
        }
        Ok(())
    }

    #[test]
    fn unchecked_radio_follows_mounted_preset_and_scheme() -> Result<(), ScenarioError> {
        let mut scene = Scenario::measuring(
            || radio_group().item("choice", |control, _| control).into_element(),
            80,
            60,
            1.0,
        )?;
        scene.settle()?;
        let design = crate::use_design();
        let theme = crate::use_theme();
        let radio = |scene: &Scenario| {
            let node = scene
                .last()
                .nodes
                .iter()
                .find(|node| node.name == Some("radio-group-item"))
                .expect("mounted radio");
            (node.id, node.look.background, node.look.border_color)
        };
        let id = radio(&scene).0;
        for (preset, fill, border) in [
            (VEGA, [0.0, 0.3], true),
            (NOVA, [0.0, 0.3], true),
            (MAIA, [0.0, 0.3], true),
            (LYRA, [0.0, 0.3], true),
            (MIRA, [0.0, 0.3], true),
            (LUMA, [0.9, 0.9], false),
        ] {
            let name = preset.name;
            scene.act(name, || design.set(preset));
            for (scheme, opacity) in [Scheme::Light, Scheme::Dark].into_iter().zip(fill) {
                scene.act("radio scheme", || theme.update(|value| value.scheme = scheme));
                scene.settle()?;
                let input = theme.colors().input;
                let expected_fill = if opacity == 0.0 {
                    Color::TRANSPARENT
                } else {
                    input.opacity(opacity)
                };
                let expected_border = if border { input } else { Color::TRANSPARENT };
                assert_eq!(
                    radio(&scene),
                    (id, Some(expected_fill), Some(expected_border)),
                    "{name} in {scheme:?}"
                );
            }
        }
        Ok(())
    }
}
