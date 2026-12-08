//! Native select (`ui/native-select`): the browser's own `<select>`, styled
//! as an input with a chevron. The box is drawn here; the option list a
//! `<select>` opens is the operating system's, which `gui` has no way to
//! show, so the value changes with ArrowUp and ArrowDown on the focused box
//! (as Chromium does on Windows and Linux) and a click only focuses it.

use std::rc::Rc;

use gui::prelude::*;
use gui::{Bind, Div, Element, FocusHandle, Icon, Model, NamedKey, div, icon, text_bound};

use crate::design::use_design;
use crate::focus::StateLook;
use crate::form::Prop;
use crate::theme::use_theme;
use gui::value::IntoValue;

/// One `<option>` or `<optgroup>` of a native select.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NativeSelectEntry {
    /// A selectable entry with a stored value and a displayed label.
    Option {
        /// Value reported when the option is selected.
        value: String,
        /// Display label for this select entry.
        label: String,
        /// Prevents interaction while true.
        disabled: bool,
    },
    /// Groups options under a common label.
    Group {
        /// Display label for this select entry.
        label: String,
        /// Entries displayed under this group label.
        options: Vec<NativeSelectEntry>,
    },
}

/// `<option value>label</option>`.
#[must_use]
pub fn native_select_option(value: &str, label: &str) -> NativeSelectEntry {
    NativeSelectEntry::Option {
        value: value.to_owned(),
        label: label.to_owned(),
        disabled: false,
    }
}

/// `<optgroup label>` around `options`.
#[must_use]
pub fn native_select_opt_group(label: &str, options: impl IntoIterator<Item = NativeSelectEntry>) -> NativeSelectEntry {
    NativeSelectEntry::Group {
        label: label.to_owned(),
        options: options.into_iter().collect(),
    }
}

/// One option as the box knows it.
#[derive(Clone, PartialEq, Eq)]
struct Choice {
    value: String,
    /// Its text as Chromium sizes and shows it: four spaces in front inside
    /// an `<optgroup>` (`TextIndentedToRespectGroupLabel`).
    text: String,
    enabled: bool,
}

/// Every option, in order.
fn choices(entries: &[NativeSelectEntry], in_group: bool) -> Vec<Choice> {
    entries
        .iter()
        .flat_map(|e| match e {
            NativeSelectEntry::Option { value, label, disabled } => vec![Choice {
                value: value.clone(),
                text: if in_group {
                    format!("    {label}")
                } else {
                    label.clone()
                },
                enabled: !*disabled,
            }],
            NativeSelectEntry::Group { options, .. } => choices(options, true),
        })
        .collect()
}

/// Classes for the `<select>` and the column its chevron is centred in, as a
/// caller's `class` and `**:data-[slot=…]` selectors restyle them.
type BoxClass = Rc<dyn Fn(Div, Div) -> (Div, Div)>;

/// A native select of `entries` (`<NativeSelect>`): a box as wide as its
/// longest option (as a `<select>` sizes itself) showing the chosen option,
/// with the chevron at its right. As a `<select>` it keeps its own value
/// (`default_value`, empty by default), is bound to the caller's (`model`,
/// `v-model`), or shows one the caller keeps (`value`, `:model-value`);
/// `on_change` hears each change.
#[must_use]
pub fn native_select<M>(entries: impl IntoValue<Vec<NativeSelectEntry>, M>) -> NativeSelect {
    NativeSelect {
        value: Bind::default(),
        shown: None,
        entries: Prop(entries.into_value()),
        disabled: Prop::fixed(false),
        invalid: Prop::fixed(false),
        focus: None,
        class: None,
    }
}

/// A [`native_select`] being built.
#[derive(Clone)]
pub struct NativeSelect {
    value: Bind<String>,
    shown: Option<Prop<String>>,
    entries: Prop<Vec<NativeSelectEntry>>,
    disabled: Prop<bool>,
    /// `aria-invalid`: a destructive border and ring.
    invalid: Prop<bool>,
    focus: Option<FocusHandle>,
    class: Option<BoxClass>,
}

impl NativeSelect {
    /// Bound both ways to `model` (`v-model`).
    #[must_use]
    pub fn model(mut self, model: impl Into<Model<String>>) -> Self {
        self.shown = None;
        self.value = self.value.with_model(model);
        self
    }

    /// Showing `value`, which the caller keeps (`:model-value`): a change
    /// only calls [`NativeSelect::on_change`].
    #[must_use]
    pub fn value<M>(mut self, value: impl IntoValue<String, M>) -> Self {
        self.shown = Some(Prop(value.into_value()));
        self
    }

    /// Kept by the select, starting at `value` (`default-value`).
    #[must_use]
    pub fn default_value(mut self, value: impl Into<String>) -> Self {
        self.shown = None;
        self.value = self.value.with_default(value.into());
        self
    }

    /// Call `f` with each value chosen (`@change`).
    #[must_use]
    pub fn on_change(mut self, f: impl Into<gui::Callback<String>>) -> Self {
        self.value = self.value.on_change(f);
        self
    }

    /// Controls whether the user can interact with the control.
    #[must_use]
    pub fn disabled<M>(mut self, disabled: impl IntoValue<bool, M>) -> Self {
        self.disabled = Prop(disabled.into_value());
        self
    }

    /// `aria-invalid`: a destructive border and ring.
    #[must_use]
    pub fn invalid<M>(mut self, invalid: impl IntoValue<bool, M>) -> Self {
        self.invalid = Prop(invalid.into_value());
        self
    }

    /// Focus the box through `handle` (to focus it from elsewhere).
    #[must_use]
    pub fn focus(mut self, handle: FocusHandle) -> Self {
        self.focus = Some(handle);
        self
    }

    /// Restyle the `<select>` and its chevron's column, after their own classes.
    #[must_use]
    pub fn class(mut self, f: impl Fn(Div, Div) -> (Div, Div) + 'static) -> Self {
        self.class = Some(Rc::new(f));
        self
    }
}

impl IntoElement for NativeSelect {
    fn into_element(self) -> Element {
        gui::component::once::component(move || render(&self))
            .named("native_select")
            .into_element()
    }
}

/// The select showing `value`; `on_change` takes the value an arrow key moves to.
fn render(p: &NativeSelect) -> Div {
    let theme = use_theme();
    let design = use_design();
    let invalid = gui::Computed::new({
        let prop = p.invalid.clone();
        move || prop.get()
    });
    let disabled = gui::Computed::new({
        let prop = p.disabled.clone();
        move || prop.get()
    });
    let supplied = p.shown.as_ref().map(|prop| prop.map(|v| Some(v.clone())));
    let (selected, change) = crate::form::control_model(p.value.clone(), supplied, |v| v);
    let entries = p.entries.clone();
    let all = gui::Computed::new(move || choices(&entries.get(), false));
    let enabled = gui::Computed::new(move || {
        all.with(|choices| {
            choices
                .iter()
                .filter(|choice| choice.enabled)
                .map(|choice| choice.value.clone())
                .collect::<Vec<_>>()
        })
    });
    let labels = gui::component::each(
        move || {
            // Values may repeat in separate option groups. Their occurrence in
            // display order distinguishes them without keying on localized text.
            let mut occurrences = std::collections::HashMap::<String, usize>::new();
            all.with(|choices| {
                choices
                    .iter()
                    .map(|choice| {
                        let ordinal = occurrences.entry(choice.value.clone()).or_default();
                        let key = (choice.value.clone(), *ordinal);
                        *ordinal = ordinal.saturating_add(1);
                        (key, choice.text.clone())
                    })
                    .collect()
            })
        },
        |(key, _)| key.clone(),
        move |row| {
            let (key, _) = row.key();
            let hidden = gui::Computed::new(move || selected.with(|v| v.as_ref() != Some(&key)));
            text_bound(move || row.with_item(|(_, label)| label.clone()))
                .width_rounds_up()
                .grid_column_start(1)
                .grid_row_start(1)
                .nowrap(true)
                .invisible(move || hidden.get())
        },
    );
    let i = Interaction::new();
    let look = crate::input::FieldLook::new();
    let field = look
        .state(look.surface(div()), move || i.focus_visible(), move || invalid.get())
        // The native select shows its invalid ring before focus.
        .ring(move || look.ring(i.focus_visible() || invalid.get(), invalid.get()))
        .display(Display::Grid)
        .height(move || design.size().default_size)
        .width(pct(100.0))
        .min_width(0.0)
        .background(move || look.fill(false, !disabled.get() && i.hovered()))
        .padding_left(move || design.field().padding[0])
        .padding_y(move || design.field().padding[1])
        .padding_right(move || design.select().native_end)
        .text_size(move || theme.text(design.text().field).size)
        .line_height(move || theme.text(design.text().field).line_height)
        .align_items(Align::Center)
        .child(labels);
    // Centre the style's default control glyph on the box.
    let chevron = div()
        .position(Position::Absolute)
        .top(0.0)
        .bottom(0.0)
        .right(move || design.select().native_icon_end)
        .display(Display::Flex)
        .align_items(Align::Center)
        .pass_through()
        .child(
            icon(Icon::ChevronDown)
                .named("native-select-icon")
                .size(move || design.spacing().glyph.default_size)
                .text_color(move || theme.colors().muted_foreground)
                .pass_through(),
        );
    let (field, chevron) = match &p.class {
        Some(f) => f(field, chevron),
        None => (field, chevron),
    };
    // A class may wrap the visible box with padding. The whole field owns input.
    let field = field
        .named("native-select")
        .interaction(i)
        .disabled(move || disabled.get())
        .aria_invalid(move || invalid.get())
        .cursor_disabled(i)
        .focusable()
        .when_some(p.focus, Div::track_focus)
        .on_key_down(move |ev| {
            let forward = ev.is(NamedKey::ArrowDown);
            if !forward && !ev.is(NamedKey::ArrowUp) {
                return false;
            }
            let next_value = enabled.with(|enabled| {
                let at = selected.with(|current| {
                    current
                        .as_ref()
                        .and_then(|v| enabled.iter().position(|choice| choice == v))
                });
                let next = match (at, forward) {
                    (None, _) => Some(0),
                    (Some(i), true) => i.checked_add(1),
                    (Some(i), false) => i.checked_sub(1),
                };
                next.and_then(|i| enabled.get(i).cloned())
            });
            if let Some(v) = next_value {
                change.call(v);
            }
            true
        });
    div()
        .named("native-select-wrapper")
        .position(Position::Relative)
        .opacity(move || if disabled.get() { 0.5 } else { 1.0 })
        .child(field)
        .child(chevron)
}

impl crate::form::FormControl for NativeSelect {
    fn invalid<K>(self, invalid: impl gui::value::IntoValue<bool, K>) -> Self {
        self.invalid(invalid)
    }
}

#[cfg(test)]
#[test]
fn intrinsic_flags_invalid_native_select_matches_chrome_widths() -> Result<(), gui::ScenarioError> {
    let mut scene = gui::Scenario::measuring(
        || {
            div().child(
                div().width(Length::FitContent).child(
                    native_select(vec![
                        native_select_option("", "Error state"),
                        native_select_option("apple", "Apple"),
                        native_select_option("banana", "Banana"),
                        native_select_option("blueberry", "Blueberry"),
                    ])
                    .invalid(true),
                ),
            )
        },
        400,
        120,
        1.0,
    )?;
    for (design, expected) in [
        (crate::design::MIRA, 94.0),
        (crate::design::NOVA, 114.0),
        (crate::VEGA, 114.0),
        (crate::design::LYRA, 104.0),
        (crate::design::MAIA, 116.0),
        (crate::design::LUMA, 116.0),
        (crate::design::RHEA, 114.0),
        (crate::design::SERA, 104.0),
    ] {
        scene.act("change native select style", || use_design().set(design));
        scene.settle()?;
        let field = scene
            .last()
            .nodes
            .iter()
            .find(|node| node.name == Some("native-select"))
            .expect("native-select");
        assert_eq!(field.bounds(gui::inspect::OUTSIDE).width, expected);
    }
    Ok(())
}
