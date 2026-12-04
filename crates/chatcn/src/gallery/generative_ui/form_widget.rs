//! Form widget: details for a staging database, checked on blur and submit, then sent; and the streaming, sent and
//! dismissed states.

use std::time::Duration;

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError};

use crate::gallery::{click_named, example, page_frame};
use crate::generative_ui::{FieldOption, FieldType, FormField, FormStatus, FormWidgetProps, form_widget};

/// The staging database form's fields.
#[must_use]
pub fn fields() -> Vec<FormField> {
    vec![
        FormField::new("project", "Project name", FieldType::Text)
            .required(true)
            .half(true)
            .placeholder(Some("checkout-staging".to_owned()))
            .pattern(Some("[a-z0-9-]{3,40}".to_owned()))
            .pattern_message(Some("Use 3 to 40 lowercase letters, digits or dashes.".to_owned())),
        FormField::new("owner", "Owner email", FieldType::Email)
            .required(true)
            .half(true)
            .placeholder(Some("ada@example.com".to_owned())),
        FormField::new("region", "Region", FieldType::Select)
            .required(true)
            .options(vec![
                FieldOption::new("fra", "Frankfurt"),
                FieldOption::new("iad", "Virginia"),
                FieldOption::new("sin", "Singapore"),
            ]),
        FormField::new("size", "Storage in GB", FieldType::Number)
            .min(Some(1.0))
            .max(Some(500.0))
            .step(Some(1.0))
            .default_value(Some("20".to_owned())),
        FormField::new("notes", "Notes", FieldType::Textarea),
        FormField::new("backups", "Turn on nightly backups", FieldType::Checkbox),
    ]
}

/// The page.
#[must_use]
pub fn render() -> Element {
    let sent = crate::generative_ui::FormValues::from([
        ("project".to_owned(), crate::Json::from("checkout-staging")),
        ("owner".to_owned(), crate::Json::from("ada@example.com")),
        ("region".to_owned(), crate::Json::from("fra")),
    ]);
    page_frame(
        "Form widget",
        "A form the agent asks for: checked on blur and submit, sent once valid, then a summary.",
        [
            example(
                "Agent-requested form",
                form_widget(
                    FormWidgetProps::new(fields())
                        .title(Some("Details for the staging database".to_owned()))
                        .description(Some("The agent needs these to create it.".to_owned()))
                        .submit_label(Some("Create project".to_owned()))
                        .on_submit(|_, reply| {
                            let _timer = gui::clock::after(Duration::from_millis(800), move || reply.done(None));
                        })
                        .on_cancel(|| {}),
                ),
            ),
            example(
                "Streaming",
                form_widget(
                    FormWidgetProps::new(fields().into_iter().take(2).collect())
                        .title(Some("Still asking".to_owned()))
                        .streaming(true)
                        .expected_fields(Some(4)),
                ),
            ),
            example(
                "Sent",
                form_widget(
                    FormWidgetProps::new(fields().into_iter().take(3).collect())
                        .title(Some("Details for the staging database".to_owned()))
                        .status(Some(FormStatus::Submitted))
                        .values(Some(sent)),
                ),
            ),
            example(
                "Dismissed",
                form_widget(
                    FormWidgetProps::new(fields())
                        .title(Some("Details for the staging database".to_owned()))
                        .status(Some(FormStatus::Cancelled)),
                ),
            ),
        ],
    )
    .into_element()
}

/// Tries to submit the empty form.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "form-widget-submit")?;
    s.frame("errors")?;
    Ok(())
}
