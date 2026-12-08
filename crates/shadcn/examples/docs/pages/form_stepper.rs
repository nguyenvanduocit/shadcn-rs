//! `StepperForm.vue`: a vee-validate form in three steps, each step's own
//! schema checked before the stepper moves on.

use gui::prelude::*;
use gui::{InputType, ScenarioError, Signal, TextField, div};
use shadcn::{
    ButtonSize, ButtonVariant, FieldOrientation, FormEntry, FormField, StepOptions, StepperOptions, Unset, button,
    field, field_error, field_group, form_control, form_submit, input, select, stepper as stepper_root,
};

use super::form::vue_field_label;
use super::form_cards::{Json, Library, Pre, failing, is_email, submitted};
use super::stepper::horizontal_item;
use crate::{Render, Shot, demo, page};

const STEPS: [(usize, &str, &str); 3] = [
    (1, "Your details", "Provide your name and email"),
    (2, "Your password", "Choose a password"),
    (3, "Your Favorite Drink", "Choose a drink"),
];

/// zod's message for a missing value.
const REQUIRED: &str = "Required";

type Text = FormField<Unset<TextField>>;

/// A text field with no initial value, checked by `rule` once there is text.
fn text_field(rule: impl Fn(&str) -> Vec<String> + 'static) -> Text {
    FormField::new(
        Unset::new(TextField::new("")),
        Library::Vee.checks(),
        move |v: &Option<String>| v.as_deref().map_or_else(|| vec![REQUIRED.to_owned()], &rule),
    )
}

/// The fields of the three steps; their values stay as the steps change
/// (`keep-values`).
#[derive(Clone, Copy)]
struct Fields {
    full_name: Text,
    email: Text,
    password: Text,
    confirm: Text,
    drink_select: gui::Signal<Option<String>>,
    drink: FormField<Unset<gui::Signal<Option<String>>>>,
}

impl Fields {
    fn new() -> Self {
        let password = text_field(|v| {
            let n = v.chars().count();
            failing(&[
                (n >= 2, "String must contain at least 2 character(s)"),
                (n <= 50, "String must contain at most 50 character(s)"),
            ])
        });
        let typed = password.control().control();
        let drink_select = gui::Signal::new(None);
        Self {
            full_name: text_field(|_| Vec::new()),
            email: text_field(|v| failing(&[(is_email(v), "Invalid email")])),
            // The object's refine names the confirmation, once both are given.
            confirm: text_field(move |v| failing(&[(v == typed.text(), "Passwords must match!")])),
            password,
            drink: FormField::new(
                Unset::new(drink_select),
                Library::Vee.checks(),
                |v: &Option<Option<String>>| match v.as_ref().and_then(Option::as_deref) {
                    Some("coffee" | "tea" | "soda") => Vec::new(),
                    Some(_) => vec!["Invalid input".to_owned()],
                    None => vec![REQUIRED.to_owned()],
                },
            ),
            drink_select,
        }
    }

    /// The fields step `step`'s schema checks.
    fn of(&self, step: usize) -> Vec<&dyn FormEntry> {
        match step {
            1 => vec![&self.full_name, &self.email],
            2 => vec![&self.password, &self.confirm],
            _ => vec![&self.drink],
        }
    }

    /// Whether step `step` passes its schema now (vee-validate's `meta.valid`).
    fn valid(&self, step: usize) -> bool {
        match step {
            1 => self.full_name.valid() && self.email.valid(),
            2 => self.password.valid() && self.confirm.valid(),
            _ => self.drink.valid(),
        }
    }

    fn json(&self) -> Json {
        let text = |f: &Text| Json::Str(f.control().control().text());
        Json::Object(vec![
            ("fullName", text(&self.full_name)),
            ("email", text(&self.email)),
            ("password", text(&self.password)),
            ("confirmPassword", text(&self.confirm)),
            ("favoriteDrink", Json::Str(self.drink_select.get().unwrap_or_default())),
        ])
    }
}

/// A labelled input holding `kind` (its `type`), with its errors.
fn text_input(name: &str, f: &Text, kind: InputType) -> gui::Element {
    let f = *f;
    let invalid = move || f.invalid();
    field(FieldOrientation::Vertical, invalid)
        .child(vue_field_label(name))
        .child(form_control(
            input().field(f.control().control()).input_type(kind),
            invalid,
        ))
        .child(field_error(move || f.errors()))
        .into_element()
}

pub fn render() -> Render {
    let stepper = Signal::labeled("stepper step", 1_usize);
    let fields = Fields::new();
    let last = STEPS.len();
    let header = stepper_root(stepper, StepperOptions::default(), move |cx| {
        cx.group(STEPS.map(|entry| {
            horizontal_item(&cx, entry, last, move || {
                let current = stepper.get();
                StepOptions::default().disabled(entry.0 > current && !fields.valid(current))
            })
        }))
        .width(pct(100.0))
    });
    let body = gui::component::dynamic_view(
        move || stepper.get(),
        move |&step| match step {
            1 => field_group()
                .margin_top(16.0)
                .child(text_input("Full Name", &fields.full_name, InputType::Text))
                .child(text_input("Email", &fields.email, InputType::Text)),
            2 => field_group()
                .margin_top(16.0)
                .child(text_input("Password", &fields.password, InputType::Password))
                .child(text_input("Confirm Password", &fields.confirm, InputType::Password)),
            _ => {
                let drink = fields.drink;
                let invalid = move || drink.invalid();
                field_group().margin_top(16.0).child(
                    field(FieldOrientation::Vertical, invalid)
                        .child(vue_field_label("Drink"))
                        .child(
                            select(fields.drink_select, |cx| {
                                vec![
                                    cx.value("Select a drink"),
                                    cx.content(|g| {
                                        vec![
                                            g.item("coffee", "Coffee").finish(),
                                            g.item("tea", "Tea").finish(),
                                            g.item("soda", "Soda").finish(),
                                        ]
                                    })
                                    .finish(),
                                ]
                            })
                            .width(pct(100.0))
                            .invalid(move || drink.invalid()),
                        )
                        .child(field_error(move || drink.errors())),
                )
            }
        },
    );
    let back = button(ButtonVariant::Outline, ButtonSize::Sm)
        .child("Back")
        .disabled(move || stepper.get() <= 1)
        .on_click(move |_| stepper.update(|s| *s = s.saturating_sub(1).max(1)));
    // Next moves on when the step passes, else submits to show why not;
    // Submit on the last step sends the whole form.
    let forward = {
        let label = gui::text_bound(move || if stepper.get() == last { "Submit" } else { "Next" }.to_owned());
        button(ButtonVariant::Default, ButtonSize::Sm)
            .child(label)
            .on_click(move |_| {
                let step = stepper.get_untracked();
                let passes = form_submit(&fields.of(step));
                if step == last && passes {
                    submitted(&fields.json(), Pre::Neutral950);
                } else if passes {
                    stepper.set(step.saturating_add(1));
                }
            })
    };
    page(
        "Form (stepper)",
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(32.0)
            .child(demo(
                "StepperForm.vue",
                div()
                    .width(pct(100.0))
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .child(header)
                    .child(body)
                    .child(
                        div()
                            .display(Display::Flex)
                            .align_items(Align::Center)
                            .justify_content(Justify::Between)
                            .margin_top(16.0)
                            .child(back)
                            .child(
                                div()
                                    .display(Display::Flex)
                                    .align_items(Align::Center)
                                    .gap(12.0)
                                    .child(forward),
                            ),
                    ),
            ))
            .child(crate::page_toaster()),
    )
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    s.click_text("Next")?;
    s.frame("next on empty step: required")?;
    let (x, y) = s.locate("Full Name")?;
    s.click(x, y + 28.0);
    s.type_text("Ada Lovelace");
    // The name's "Required" goes, and Email moves up with it: located
    // where the next frame lays it out, not where the last one did.
    s.settle()?;
    let (x, y) = s.locate("Email")?;
    s.click(x, y + 28.0);
    s.type_text("ada@example.com");
    s.frame("step 1 filled")?;
    s.click_text("Next")?;
    s.frame("step 2")?;
    let (x, y) = s.locate("Password")?;
    s.click(x, y + 28.0);
    s.type_text("secret");
    let (x, y) = s.locate("Confirm Password")?;
    s.click(x, y + 28.0);
    s.type_text("secreT");
    s.frame("passwords differ")?;
    s.press(gui::NamedKey::Backspace, gui::Modifiers::default());
    s.type_text("t");
    // The error under the confirmation goes, and Next moves up with it.
    s.settle()?;
    s.click_text("Next")?;
    s.frame("step 3")?;
    s.click_text("Submit")?;
    s.frame("submit without a drink")?;
    s.click_text("Select a drink")?;
    s.frame("drinks open")?;
    s.click_text("Tea")?;
    s.frame("tea chosen")?;
    s.click_text("Submit")?;
    s.frame("submitted")?;
    Ok(())
}

#[cfg(test)]
#[test]
fn verdict_forms_stepper_labels_position_the_two_inputs() -> Result<(), ScenarioError> {
    use super::form::verdict_bounds;

    let mut scene = Shot::measuring(
        || shadcn::with_design(|d| *d = shadcn::design::MIRA, render),
        960,
        480,
        1.0,
    )?;
    scene.settle()?;
    let form = verdict_bounds(&scene, "StepperForm.vue")?;
    let [name, email]: [gui::Bounds; 2] = scene
        .last()
        .nodes
        .iter()
        .filter(|node| node.name == Some("input"))
        .map(|node| node.bounds(gui::inspect::OUTSIDE))
        .collect::<Vec<_>>()
        .try_into()
        .map_err(|_| ScenarioError::TextNotFound("two stepper inputs".to_owned()))?;
    assert_eq!(name.y, form.y + 140.5);
    assert_eq!(email.y, form.y + 209.0);
    assert_eq!(form.height, 277.0);
    Ok(())
}
