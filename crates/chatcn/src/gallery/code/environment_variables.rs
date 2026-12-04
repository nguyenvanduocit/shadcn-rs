//! Environment variables: a checkout app's keys with one required secret missing; then everything set with
//! peek, and an empty list.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::code::{EnvironmentVariable, EnvironmentVariablesProps, environment_variables};
use crate::gallery::{click_named, example, page_frame};

fn vars(all_set: bool) -> Vec<EnvironmentVariable> {
    vec![
        EnvironmentVariable::new(
            "DATABASE_URL",
            Some("postgres://checkout:5f2a@db.internal:5432/checkout"),
        )
        .required(true),
        EnvironmentVariable::new("STRIPE_SECRET_KEY", Some("sk_test_51NzQ8vKp3rT9a7Lx")).required(true),
        EnvironmentVariable::new("STRIPE_WEBHOOK_SECRET", all_set.then_some("whsec_9b1e04d7c3"))
            .required(true)
            .description(Some("From stripe listen".to_owned())),
        EnvironmentVariable::new("NEXT_PUBLIC_SITE_URL", Some("http://localhost:3000")),
        EnvironmentVariable::new("LOG_LEVEL", Some("debug")).secret(Some(false)),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let demo =
            environment_variables(EnvironmentVariablesProps::new(vars(false)).source(Some(".env.local".to_owned())));
        let states = div()
            .display(Display::Flex)
            .gap(24.0)
            .align_items(Align::Start)
            .child(
                div().width(460.0).child(environment_variables(
                    EnvironmentVariablesProps::new(vars(true))
                        .peek(true)
                        .source(Some(".env.local".to_owned())),
                )),
            )
            .child(
                div()
                    .width(320.0)
                    .child(environment_variables(EnvironmentVariablesProps::default())),
            );
        page_frame(
            "Environment variables",
            "Keys and masked values, with missing required keys called out.",
            [
                example("Environment variables", div().width(560.0).child(demo)),
                example("All set, peek and empty", states),
            ],
        )
    })
    .into_element()
}

/// Reveal one value, then all.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("masked")?;
    click_named(s, "environment-variable-reveal")?;
    s.frame("one revealed")?;
    click_named(s, "environment-variables-reveal-all")?;
    s.frame("all revealed")?;
    Ok(())
}
