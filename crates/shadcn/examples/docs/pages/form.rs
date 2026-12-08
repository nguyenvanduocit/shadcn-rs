//! vee-validate forms laid out with shadcn's `Form*` parts and with `Field`
//! around single controls (`FormDemo`, `InputForm`, `InputFormAutoAnimate`,
//! `NativeSelectFormDemo`, `NumberFieldFormDemo`).

use gui::prelude::*;
use gui::{ScenarioError, Signal, TextField, div};
use shadcn::{
    Button, ButtonSize, ButtonVariant, FieldOrientation, FormField, NumberFormat, Unset, button, field,
    field_description, field_error, field_group, field_label, form_control, form_description, form_item, form_label,
    form_message, form_submit, input, native_select, native_select_option, number_field, textarea,
};

use super::form_cards::{Json, Library, Pre, failing, is_email, submitted};
use crate::{Render, Shot, demo, page};

/// zod's message for a missing value.
const REQUIRED: &str = "Required";

/// A text field of a vee-validate form with no initial values, checked by
/// `rule` once there is text.
fn text_field(rule: fn(&str) -> Vec<String>) -> FormField<Unset<TextField>> {
    FormField::new(
        Unset::new(TextField::new("")),
        Library::Vee.checks(),
        move |v: &Option<String>| v.as_deref().map_or_else(|| vec![REQUIRED.to_owned()], rule),
    )
}

fn username(v: &str) -> Vec<String> {
    failing(&[(v.chars().count() >= 2, "Username must be at least 2 characters.")])
}

fn email(v: &str) -> Vec<String> {
    failing(&[(is_email(v), "Please enter a valid email address.")])
}

fn bio(v: &str) -> Vec<String> {
    let n = v.chars().count();
    failing(&[
        (n >= 10, "Bio must be at least 10 characters."),
        (n <= 160, "Bio must not be longer than 160 characters."),
    ])
}

/// A `FormItem` of one text field: its label, control, description and
/// first error; `area` makes the control a textarea.
fn text_item(
    name: &str,
    f: &FormField<Unset<TextField>>,
    placeholder: &str,
    description: &str,
    area: bool,
) -> gui::Div {
    let f = *f;
    let invalid = move || f.invalid();
    let control = f.control().control();
    let control = if area {
        textarea().field(control).placeholder(placeholder.to_owned())
    } else {
        input().field(control).placeholder(placeholder.to_owned())
    };
    form_item()
        .child(form_label(name.to_owned(), invalid))
        .child(form_control(control, invalid))
        .child(form_description(description.to_owned()))
        .child(form_message(move || f.errors().into_iter().next()))
}

/// The form's submit button; in a `space-y-*` form it keeps its own width.
fn submit_button(on_submit: impl Fn() + 'static) -> Button {
    button(ButtonVariant::Default, ButtonSize::Default)
        .align_self(Align::Start)
        .child("Submit")
        .on_click(move |_| on_submit())
}

/// The pinned Vue forms use snug leading on their field labels.
pub(super) fn vue_field_label(name: impl Into<String>) -> gui::Div {
    let (theme, design) = (shadcn::use_theme(), shadcn::use_design());
    field_label(name.into()).line_height(move || {
        theme
            .text(design.text().label.leading(shadcn::design::Leading::Snug))
            .line_height
    })
}

#[cfg(test)]
pub(super) fn verdict_bounds(scene: &Shot, name: &'static str) -> Result<gui::Bounds, ScenarioError> {
    scene
        .last()
        .nodes
        .iter()
        .find(|node| node.name == Some(name))
        .map(|node| node.bounds(gui::inspect::OUTSIDE))
        .ok_or_else(|| ScenarioError::TextNotFound(name.to_owned()))
}

#[cfg(test)]
#[test]
fn verdict_forms_country_label_places_select_and_submit() -> Result<(), ScenarioError> {
    let mut scene = Shot::measuring(
        || shadcn::with_design(|d| *d = shadcn::design::MIRA, render),
        960,
        1500,
        1.0,
    )?;
    scene.settle()?;
    let form = verdict_bounds(&scene, "NativeSelectFormDemo.vue")?;
    let select = verdict_bounds(&scene, "native-select")?;
    assert_eq!(select.y, form.y + 24.5);
    assert_eq!(form.height, 122.5);
    Ok(())
}

pub fn render() -> Render {
    // FormDemo.vue
    let (demo_user, demo_email, demo_bio) = (text_field(username), text_field(email), text_field(bio));
    // InputFormAutoAnimate.vue
    let (animate_user, animate_email) = (text_field(username), text_field(email));
    // NativeSelectFormDemo.vue
    let country_select = Signal::labeled("native select value", String::new());
    let country = FormField::new(
        Unset::new(country_select),
        Library::Vee.checks(),
        |v: &Option<String>| {
            v.as_deref().map_or_else(
                || vec![REQUIRED.to_owned()],
                |c| failing(&[(c.chars().count() >= 2, "Select a country.")]),
            )
        },
    );
    let countries = vec![
        native_select_option("", "Select a country"),
        native_select_option("us", "United States"),
        native_select_option("uk", "United Kingdom"),
        native_select_option("ca", "Canada"),
    ];
    // NumberFieldFormDemo.vue
    let payment_value = Signal::labeled("payment", 10.0);
    let payment = FormField::new(payment_value, Library::Vee.checks(), |v: &f64| {
        failing(&[
            (*v >= 10.0, "Min 10 euros to send payment"),
            (*v <= 5000.0, "Max 5000 euros to send payment"),
        ])
    });
    let form_demo = {
        let (u, e, b) = (demo_user, demo_email, demo_bio);
        div()
            .width(pct(100.0))
            .max_width(384.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(24.0)
            .child(text_item(
                "Username",
                &demo_user,
                "shadcn",
                "This is your public display name.",
                false,
            ))
            .child(text_item(
                "Email",
                &demo_email,
                "your@email.com",
                "We'll never share your email with anyone else.",
                false,
            ))
            .child(text_item(
                "Bio",
                &demo_bio,
                "Tell us a little bit about yourself",
                "You can @mention other users and organizations.",
                true,
            ))
            .child(
                submit_button(move || {
                    form_submit(&[&u, &e, &b]);
                })
                .width(pct(100.0)),
            )
    };
    let input_form = {
        let entry = |title: &'static str, hint: &'static str| {
            field(FieldOrientation::Vertical, false)
                .child(field_label(title))
                .child(input().placeholder(hint))
        };
        field_group()
            .width(pct(100.0))
            .max_width(384.0)
            .child(entry("Name", "Evil Rabbit"))
            .child(
                entry("Email", "john@example.com")
                    .child(field_description("We'll never share your email with anyone.")),
            )
            .child(
                div()
                    .display(Display::Grid)
                    .grid_columns(Tracks::repeat(2, Track::Fr(1.0)))
                    .gap(16.0)
                    .child(entry("Phone", "+1 (555) 123-4567"))
                    .child(
                        field(FieldOrientation::Vertical, false)
                            .child(field_label("Country"))
                            .child(shadcn::select(gui::Bind::default_value(Some("us".to_owned())), |cx| {
                                vec![
                                    cx.value("Country"),
                                    cx.content(|parts| {
                                        [("us", "United States"), ("uk", "United Kingdom"), ("ca", "Canada")]
                                            .map(|(value, name)| parts.item(value, name).finish())
                                            .into()
                                    })
                                    .finish(),
                                ]
                            })),
                    ),
            )
            .child(entry("Address", "123 Main St"))
            .child(
                field(FieldOrientation::Horizontal, false)
                    .child(button(ButtonVariant::Outline, ButtonSize::Default).child("Cancel"))
                    .child(button(ButtonVariant::Default, ButtonSize::Default).child("Submit")),
            )
    };
    let animate_form = {
        let (u, e) = (animate_user, animate_email);
        div()
            .width(Length::Fraction(2.0 / 3.0))
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(24.0)
            .child(text_item(
                "Username",
                &animate_user,
                "shadcn",
                "This is your public display name.",
                false,
            ))
            .child(text_item(
                "Email",
                &animate_email,
                "your@email.com",
                "We'll never share your email with anyone else.",
                false,
            ))
            .child(submit_button(move || {
                form_submit(&[&u, &e]);
            }))
    };
    let native_select_form = {
        let invalid = move || country.invalid();
        let c = country;
        div().width(pct(100.0)).max_width(384.0).child(
            field_group()
                .child(
                    field(FieldOrientation::Vertical, invalid)
                        .child(vue_field_label("Country"))
                        .child(native_select(countries).model(country_select).invalid(invalid))
                        .child(field_description("Select a country"))
                        .child(field_error(move || country.errors())),
                )
                .child(
                    field(FieldOrientation::Vertical, false).child(
                        submit_button(move || {
                            if form_submit(&[&c]) {
                                let value = c.control().control().get();
                                submitted(&Json::Object(vec![("country", Json::Str(value))]), Pre::Neutral900);
                            }
                        })
                        .width(pct(100.0)),
                    ),
                ),
        )
    };
    let number_form = {
        let invalid = move || payment.invalid();
        let p = payment;
        div()
            .width(Length::Fraction(2.0 / 3.0))
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(24.0)
            .child(
                field(FieldOrientation::Vertical, invalid)
                    .width(300.0)
                    .child(
                        number_field("Payment", |parts| {
                            parts.input();
                            parts.decrement();
                            parts.increment();
                        })
                        .model(payment_value)
                        .min(0.0)
                        .format(NumberFormat::currency("EUR", true))
                        .label_style(|label| label.line_height(gui::LineHeight::Relative(1.375)))
                        .gap(|| shadcn::use_design().space().s3),
                    )
                    .child(field_description("Enter value between 10 and 5000."))
                    .child(field_error(move || payment.errors())),
            )
            .child(submit_button(move || {
                if form_submit(&[&p]) {
                    submitted(
                        &Json::Object(vec![("payment", Json::Num(p.control().get()))]),
                        Pre::Neutral950,
                    );
                }
            }))
    };
    page(
        "Form",
        div()
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(32.0)
            .child(demo("FormDemo.vue", form_demo))
            .child(demo("InputForm.vue", input_form))
            .child(demo("InputFormAutoAnimate.vue", animate_form))
            .child(demo("NativeSelectFormDemo.vue", native_select_form))
            .child(demo("NumberFieldFormDemo.vue", number_form))
            .child(crate::page_toaster()),
    )
}

pub fn script(s: &mut Shot) -> Result<(), ScenarioError> {
    s.frame("default")?;
    s.click_text("Submit")?;
    s.frame("submitted untouched: required")?;
    let (x, y) = s.locate("your@email.com")?;
    s.click(x, y);
    s.type_text("not-an-email");
    s.frame("email typed invalid")?;
    let (x, y) = s.locate("shadcn")?;
    s.click(x, y);
    s.type_text("r");
    s.frame("username short, email blurred")?;
    s.type_text("emit");
    s.frame("username fixed")?;
    Ok(())
}
