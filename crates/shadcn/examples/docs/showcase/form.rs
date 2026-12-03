//! The form page: a new member's profile. Text, a long text, a select, a
//! combobox, a radio group, a checkbox, a switch, a slider and a date
//! picker; checked on submit (and again on each change once checked), a
//! toast when it is sent.

use std::sync::Arc;

use gui::prelude::*;
use gui::{Element, Icon, Signal, TextField, div, icon, text_bound};
use shadcn::{
    ButtonSize, ButtonVariant, CalendarDate, Checks, CommandItem, CommandSection, FieldOrientation, FieldStack,
    FormField, OnChange, Orientation, button, checkbox, combobox, combobox_items, combobox_list, field,
    field_description, field_error, field_group, field_label, form_reset, form_submit, input, label, radio_group,
    select, slider, switch, textarea, theme, toast,
};

use super::frame;

const DEFAULT_SEATS: f64 = 5.0;
const DEFAULT_NEWSLETTER: bool = true;

pub const ROLES: [(&str, &str); 3] = [("admin", "Admin"), ("editor", "Editor"), ("viewer", "Viewer")];
pub const FRAMEWORKS: [&str; 5] = ["Next.js", "SvelteKit", "Nuxt.js", "Remix", "Astro"];
pub const PLANS: [(&str, &str); 3] = [("free", "Free"), ("pro", "Pro"), ("team", "Team")];

/// Checked on submit; once checked, again on every change.
const CHECKS: Checks = Checks::new(false, OnChange::Recheck);

use shadcn::form::failing;

pub fn body() -> Element {
    let name = FormField::new(TextField::new(""), CHECKS, |v: &String| {
        shadcn::form::min_len(v.trim(), 2, "Name must be at least 2 characters.")
    });
    let email = FormField::new(TextField::new(""), CHECKS, |v: &String| {
        shadcn::form::email(v.trim(), "Enter a valid email address.")
    });
    let bio = FormField::new(TextField::new(""), CHECKS, |v: &String| {
        shadcn::form::min_len(v.trim(), 10, "Bio must be at least 10 characters.")
    });
    let role_value = Signal::labeled("role", None::<String>);
    let role = FormField::new(role_value, CHECKS, |v: &Option<String>| {
        failing(&[(v.is_some(), "Pick a role.")])
    });
    let framework_value = Signal::labeled("framework", None::<String>);
    let framework = FormField::new(framework_value, CHECKS, |v: &Option<String>| {
        failing(&[(v.is_some(), "Pick a framework.")])
    });
    let plan_value = Signal::labeled("plan", None::<String>);
    let plan = FormField::new(plan_value, CHECKS, |v: &Option<String>| {
        failing(&[(v.is_some(), "Pick a plan.")])
    });
    let terms_value = Signal::labeled("terms", false);
    let terms = FormField::new(terms_value, CHECKS, |v: &bool| {
        failing(&[(*v, "You must accept the terms.")])
    });
    let start_value = Signal::labeled("start date", None::<CalendarDate>);
    let start = FormField::new(start_value, CHECKS, |v: &Option<CalendarDate>| {
        failing(&[(v.is_some(), "Pick a start date.")])
    });
    let newsletter = Signal::labeled("newsletter", DEFAULT_NEWSLETTER);
    let seats = Signal::labeled("seats", vec![DEFAULT_SEATS]);
    let sent = Signal::labeled("sent", 0_u32);

    let submit = move || {
        if form_submit(&[&name, &email, &bio, &role, &framework, &plan, &terms, &start]) {
            sent.update(|n| *n = n.saturating_add(1));
            toast::success(format!("Profile saved for {}", name.control().text().trim()));
        } else {
            toast::error("Fix the errors in the form");
        }
        #[cfg(test)]
        crate::field_submission::field_submit_probe(&name.control().text());
    };
    let reset = move || {
        form_reset(&[&name, &email, &bio, &role, &framework, &plan, &terms, &start]);
        seats.set(vec![DEFAULT_SEATS]);
        newsletter.set(DEFAULT_NEWSLETTER);
    };

    let profile = field_group()
        .child(text_field("Name", "name", name, "Ada Lovelace", false))
        .child(text_field("Email", "email", email, "ada@example.com", false))
        .child(text_field("Bio", "bio", bio, "Tell us about yourself", true));
    let choices = field_group()
        .child(
            field(FieldOrientation::Vertical, false)
                .child(field_label("Role"))
                .child(role_select(role_value))
                .child(errors(role)),
        )
        .child(
            field(FieldOrientation::Vertical, false)
                .child(field_label("Framework"))
                .child(framework_combobox(framework_value))
                .child(errors(framework)),
        )
        .child(
            field(FieldOrientation::Vertical, false)
                .child(field_label("Plan"))
                .child(plan_radio(plan_value))
                .child(errors(plan)),
        )
        .child(
            field(FieldOrientation::Vertical, false)
                .child(field_label("Start date"))
                .child(shadcn::date_picker(start_value))
                .child(errors(start)),
        );
    let terms_label = shadcn::ControlLabel::new();
    let newsletter_label = shadcn::ControlLabel::new();
    let extras = field_group()
        .child(
            field(FieldOrientation::Vertical, false)
                .child(field_label("Seats"))
                .child(
                    slider(Orientation::Horizontal)
                        .named("seats")
                        .model(seats)
                        .min(1.0)
                        .max(50.0)
                        .step(1.0),
                )
                .child(
                    text_bound(move || format!("{} seats", seats.get().first().copied().unwrap_or(0.0)))
                        .named("seats-value")
                        .text_color(theme().muted_foreground),
                ),
        )
        .child(
            div()
                .display(Display::Flex)
                .align_items(Align::Center)
                .gap(8.0)
                .child(
                    switch()
                        .model(newsletter)
                        .class(move |d| newsletter_label.control(d.named("newsletter"))),
                )
                .child(newsletter_label.label(label("Send me the newsletter"))),
        )
        .child(
            field(FieldOrientation::Vertical, false)
                .child(
                    div()
                        .display(Display::Flex)
                        .align_items(Align::Center)
                        .gap(8.0)
                        .child(shadcn::form_control(
                            checkbox()
                                .model(terms_value)
                                .class(move |d| terms_label.control(d.named("terms"))),
                            move || terms.invalid(),
                        ))
                        .child(terms_label.label(label("Accept the terms and conditions"))),
                )
                .child(errors(terms)),
        );
    let t = theme();
    let form = shadcn::card(|card| {
        card.named("profile-form")
            .max_width(960.0)
            .header(|header| {
                header
                    .title("New member")
                    .description("Everything we need to set up the account.")
            })
            .content(|content| {
                content
                    .display(Display::Grid)
                    .grid_columns(Tracks::repeat(3, Track::Fr(1.0)))
                    .gap(24.0)
                    .child(profile)
                    .child(choices)
                    .child(extras)
            })
            .footer(|footer| {
                footer
                    .display(Display::Flex)
                    .gap(8.0)
                    .child(
                        button(ButtonVariant::Default, ButtonSize::Default)
                            .named("submit")
                            .on_click(move |_| submit())
                            .child("Submit"),
                    )
                    .child(
                        button(ButtonVariant::Outline, ButtonSize::Default)
                            .named("reset")
                            .on_click(move |_| reset())
                            .child("Reset"),
                    )
                    .child(
                        text_bound(move || match sent.get() {
                            0 => String::new(),
                            n => format!("Sent {n} time(s)"),
                        })
                        .named("sent")
                        .text_color(t.muted_foreground),
                    )
            })
    });
    frame("Form", "Add a member to the workspace.", form).into_element()
}

/// The first error of `f`, built again when its errors change.
fn errors<C: shadcn::FormValue>(f: FormField<C>) -> impl IntoElement {
    field_error(move || f.errors()).into_element()
}

/// A labelled text input (or textarea) and its error.
fn text_field(title: &str, id: &'static str, f: FormField<TextField>, placeholder: &str, area: bool) -> FieldStack {
    let control = if area {
        textarea()
            .named(id)
            .field(f.control())
            .placeholder(placeholder.to_owned())
    } else {
        input().named(id).field(f.control()).placeholder(placeholder.to_owned())
    };
    field(FieldOrientation::Vertical, move || f.invalid())
        .child(shadcn::form_label(title, move || f.invalid()))
        .child(shadcn::form_control(control, move || f.invalid()))
        .child(field_description(match id {
            "name" => "Shown to the rest of the workspace.",
            "email" => "Where the invitation goes.",
            _ => "At least 10 characters.",
        }))
        .child(errors(f))
}

/// The role select.
fn role_select(value: Signal<Option<String>>) -> impl IntoElement {
    select(value, |cx| {
        vec![
            cx.value("Select a role"),
            cx.content(|c| ROLES.map(|(v, l)| c.item(v, l).finish()).into_iter().collect())
                .finish(),
        ]
    })
    .width(pct(100.0))
}

/// The framework combobox: a searchable list in a popover.
fn framework_combobox(value: Signal<Option<String>>) -> impl IntoElement {
    let list = Arc::new(vec![
        CommandSection::empty("No framework found."),
        CommandSection::group(None, FRAMEWORKS.map(CommandItem::new)),
    ]);
    combobox(
        button(ButtonVariant::Outline, ButtonSize::Default)
            .width(pct(100.0))
            .justify_content(Justify::Between)
            .font_weight(400)
            .child(text_bound(move || {
                value.get().unwrap_or_else(|| String::from("Select framework..."))
            }))
            .child(icon(Icon::ChevronsUpDown).opacity(0.5)),
        combobox_list(
            "Search framework...",
            combobox_items(list, |item, row, indicator| {
                row.child(item.value.clone()).child(indicator)
            }),
        ),
    )
    .model(value)
}

/// The plan radio group; a press on a label picks its plan.
fn plan_radio(value: Signal<Option<String>>) -> impl IntoElement {
    PLANS
        .into_iter()
        .fold(radio_group().model(value).named("plan"), |group, (v, l)| {
            group.item(v, move |control, pair| {
                gui::row(|lay| {
                    lay.hug(control);
                    lay.hug(pair.label(label(l)));
                })
                .align_items(Align::Center)
                .gap(8.0)
            })
        })
}

#[cfg(test)]
mod tests {
    #[test]
    fn email_rule() {
        assert!(shadcn::form::email("ada@example.com", "email").is_empty());
        assert!(!shadcn::form::email("ada", "email").is_empty());
        assert!(!shadcn::form::email("ada@example", "email").is_empty());
    }
}
