//! Toggle (`ui/toggle`): a two-state button, pressed or not.
//!
//! As reka's `Toggle` it keeps its own value (`default_pressed`), is bound
//! to the caller's (`model`, `v-model`), or shows one the caller keeps
//! (`pressed`, `:model-value`); `on_change` hears each click. Its behaviour
//! (a button with `aria-pressed`, flipped by a click, Space or Enter, never
//! while disabled) is `primitives::toggle`'s; this module draws it.

use gui::Properties;
use gui::prelude::*;
use gui::{Bind, Div, Element, Model, div};
use primitives::{Availability, toggle as part};

use crate::checkbox::Class;
use crate::focus::StateLook;
use crate::form::Prop;
use crate::theme::use_theme;
use gui::value::IntoValue;

/// Selects the visual treatment applied to the toggle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum ToggleVariant {
    /// Uses the preset’s standard toggle treatment.
    #[default]
    Default,
    /// Draws an outlined surface.
    Outline,
}

/// Selects the dimensions used to lay out the toggle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum ToggleSize {
    /// Uses the standard 36 px control size.
    #[default]
    Default,
    /// Uses the compact 32 px control size.
    Sm,
    /// Uses the large 40 px control size.
    Lg,
}

impl ToggleSize {
    pub(crate) fn step(self) -> crate::design::Size {
        match self {
            Self::Sm => crate::design::Size::Sm,
            Self::Default => crate::design::Size::Default,
            Self::Lg => crate::design::Size::Lg,
        }
    }

    pub(crate) fn padding(self, design: crate::DesignHandle) -> f32 {
        let padding = design.toggle().padding;
        match self {
            Self::Sm => padding.sm,
            Self::Default => padding.default_size,
            Self::Lg => padding.lg,
        }
    }
}

/// A toggle (`<Toggle>`): released and kept by itself until given a value.
/// A click, or Space while focused, flips it. Add its icon or label with
/// `.child`.
#[must_use]
pub fn toggle<V, S>(variant: impl IntoValue<ToggleVariant, V>, size: impl IntoValue<ToggleSize, S>) -> Toggle {
    Toggle {
        variant: Prop(variant.into_value()),
        size: Prop(size.into_value()),
        pressed: Bind::default(),
        shown: None,
        disabled: Prop::fixed(false),
        children: Vec::new(),
        class: None,
    }
}

/// A [`toggle`] being built.
#[derive(Clone)]
pub struct Toggle {
    variant: Prop<ToggleVariant>,
    size: Prop<ToggleSize>,
    pressed: Bind<bool>,
    shown: Option<Prop<bool>>,
    disabled: Prop<bool>,
    children: Vec<Element>,
    class: Option<Class>,
}

impl Toggle {
    /// Bound both ways to `model` (`v-model`).
    #[must_use]
    pub fn model(mut self, model: impl Into<Model<bool>>) -> Self {
        self.shown = None;
        self.pressed = self.pressed.with_model(model);
        self
    }

    /// Showing `pressed`, which the caller keeps (`:model-value`): a click
    /// only calls [`Toggle::on_change`].
    #[must_use]
    pub fn pressed<M>(mut self, pressed: impl IntoValue<bool, M>) -> Self {
        self.shown = Some(Prop(pressed.into_value()));
        self
    }

    /// Kept by the toggle, starting at `pressed` (`default-value`).
    #[must_use]
    pub fn default_pressed(mut self, pressed: bool) -> Self {
        self.shown = None;
        self.pressed = self.pressed.with_default(pressed);
        self
    }

    /// Call `f` with the value each click turns it to (`@update:model-value`).
    #[must_use]
    pub fn on_change(mut self, f: impl Into<gui::Callback<bool>>) -> Self {
        self.pressed = self.pressed.on_change(f);
        self
    }

    /// Controls whether the user can interact with the control.
    #[must_use]
    pub fn disabled<M>(mut self, disabled: impl IntoValue<bool, M>) -> Self {
        self.disabled = Prop(disabled.into_value());
        self
    }

    /// Adds the supplied child at this position in the component.
    #[must_use]
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.children.push(child.into_element());
        self
    }

    /// Transforms the styled toggle node before mounting.
    #[must_use]
    pub fn class(mut self, f: impl Fn(Div) -> Div + 'static) -> Self {
        self.class = Some(std::rc::Rc::new(f));
        self
    }
}

impl IntoElement for Toggle {
    fn into_element(self) -> Element {
        gui::component::once::component(move || {
            let (on, change) = crate::form::control_model(self.pressed, self.shown, |v| v.unwrap_or_default());
            let root = part::root_live(
                toggle_variants(self.variant, self.size, move || on.get()),
                move || on.get(),
                move || Availability::from_disabled(self.disabled.get()),
                move |v| {
                    change.call(v);
                },
            )
            .children(self.children);
            match self.class {
                Some(class) => class(root),
                None => root,
            }
        })
        .named("toggle")
        .into_element()
    }
}

/// `toggleVariants`: the look of a toggle that is `on` or not, without its
/// behaviour (`primitives::toggle::root` adds it); a toggle group's items
/// share it.
#[must_use]
pub fn toggle_variants<V, S, O>(
    variant: impl IntoValue<ToggleVariant, V>,
    size: impl IntoValue<ToggleSize, S>,
    on: impl IntoValue<bool, O>,
) -> Div {
    let variant = Prop(variant.into_value());
    let outline = gui::Computed::new(move || variant.get() == ToggleVariant::Outline);
    let size = Prop(size.into_value());
    let design = crate::use_design();
    let size = gui::Computed::new(move || size.get());
    let side = gui::Computed::new(move || design.size().get(size.get().step()));
    let on = Prop(on.into_value());
    let on = gui::Computed::new(move || on.get());
    let t = use_theme();
    let i = Interaction::new();
    let text = t.bind_text(move || match size.get() {
        ToggleSize::Sm => design.toggle().small_text,
        other => crate::design::TextRole {
            leading: crate::design::Leading::Step,
            ..design.text().control.get(other.step())
        },
    });
    let d = div()
        .named("toggle")
        .interaction(i)
        .transition(Properties::COLOR | Properties::SHADOW)
        .display(Display::Flex)
        .inline(true)
        .align_items(Align::Center)
        .justify_content(Justify::Center)
        // vega `cn-toggle`: `gap-1 rounded-md` (style-vega.css:1254).
        .gap(4.0)
        .radius(move || t.corner(design.corners().control.get(size.get().step())))
        .provide_content(move || {
            let glyph = if size.get() == ToggleSize::Sm {
                design.toggle().small_glyph
            } else {
                // The unsized SVG on both default and large toggles matches the
                // large control glyph in all eight sheets (16 px, or 14 in Sera).
                design.spacing().glyph.lg
            };
            text().icon_size(Some(glyph))
        })
        .nowrap(true)
        .dim_disabled(i, 0.5)
        .border(move || if outline.get() { 1.0 } else { 0.0 })
        .border_color(move || {
            let t = t.colors();
            if i.focus_visible() {
                t.ring
            } else if outline.get() {
                t.input
            } else {
                t.border
            }
        })
        .shadow(move || {
            if outline.get() {
                t.shadow(design.elevation().control)
            } else {
                Default::default()
            }
        })
        .ring(move || i.focus_visible().then(|| Ring::new(3.0, t.colors().ring.opacity(0.5))))
        .background(move || {
            let t = t.colors();
            if on.get() {
                Some(t.muted)
            } else if i.hovered() {
                Some(if outline.get() { t.accent } else { t.muted })
            } else {
                None
            }
        })
        .text_color(move || {
            let t = t.colors();
            if on.get() {
                Some(t.accent_foreground)
            } else if i.hovered() {
                Some(if outline.get() {
                    t.accent_foreground
                } else {
                    t.muted_foreground
                })
            } else {
                None
            }
        });
    // Vega cn-toggle-size-* uses px-2.5 at every size.
    d.height(move || side.get())
        .min_width(move || side.get())
        .padding_x(move || size.get().padding(design))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_supported_size_selects_its_padding() -> Result<(), gui::ScenarioError> {
        let mut scene = gui::Scenario::measuring(
            || {
                div()
                    .children(
                        [ToggleSize::Sm, ToggleSize::Default, ToggleSize::Lg]
                            .map(|size| toggle(ToggleVariant::Default, size)),
                    )
                    .into_element()
            },
            600,
            100,
            1.0,
        )?;
        scene.act("set distinct reachable paddings", || {
            crate::use_design().update(|d| {
                d.parts.toggle.padding = crate::design::TogglePadding::new(50.0, 60.0, 70.0);
            })
        });
        scene.settle()?;
        let widths: Vec<_> = scene
            .last()
            .walk()
            .filter(|n| n.name == Some("toggle"))
            .map(|n| n.bounds(gui::inspect::OUTSIDE).width)
            .collect();
        assert_eq!(widths, [100.0, 120.0, 140.0]);
        Ok(())
    }

    #[test]
    fn pressed_fill_uses_muted_with_a_distinct_accent() -> Result<(), gui::ScenarioError> {
        let mut scene = gui::Scenario::measuring(
            || {
                toggle(ToggleVariant::Outline, ToggleSize::Default)
                    .pressed(true)
                    .child("On")
                    .into_element()
            },
            160,
            60,
            1.0,
        )?;
        let theme = use_theme();
        for preset in [
            &crate::design::VEGA,
            &crate::design::NOVA,
            &crate::design::MAIA,
            &crate::design::LYRA,
        ] {
            scene.act("select preset", || crate::use_design().set(preset.clone()));
            for scheme in [crate::Scheme::Light, crate::Scheme::Dark] {
                scene.act("distinct accent", || {
                    theme.update(|t| {
                        t.mode = scheme.into();
                        t.colors.light.accent = t.colors.light.destructive;
                        t.colors.dark.accent = t.colors.dark.destructive;
                    })
                });
                scene.settle()?;
                let node = scene
                    .last()
                    .walk()
                    .find(|n| n.name == Some("toggle") && n.look.background.is_some())
                    .expect("toggle");
                assert_ne!(theme.colors().muted, theme.colors().accent);
                assert_eq!(
                    node.look.background,
                    Some(theme.colors().muted),
                    "{} {scheme:?}",
                    preset.name
                );
            }
        }
        Ok(())
    }
}
