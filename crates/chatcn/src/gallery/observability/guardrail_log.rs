//! Inspect an outbound block and the operator's release form.

use gui::{Element, IntoElement, Scenario, ScenarioError};

use crate::gallery::{click_named, example, page_frame};
use crate::observability::{GuardrailAction, GuardrailEntry, GuardrailLogProps, GuardrailOverride, guardrail_log};

/// Mount blocked, modified, and overridden decisions.
pub fn render() -> Element {
    let entries = vec![
        GuardrailEntry {
            id: "one".to_owned(),
            at: "09:30".to_owned(),
            rule: "Private reference".to_owned(),
            excerpt: "Ticket reference T-204 was included.".to_owned(),
            matches: std::iter::once(17..22).collect(),
            ..GuardrailEntry::default()
        },
        GuardrailEntry {
            id: "two".to_owned(),
            at: "09:31".to_owned(),
            rule: "Mail address".to_owned(),
            action: GuardrailAction::Modified,
            excerpt: "Use owen@example.invalid".to_owned(),
            matches: std::iter::once(4..24).collect(),
            replacement: Some("Use the support portal".to_owned()),
            ..GuardrailEntry::default()
        },
        GuardrailEntry {
            id: "three".to_owned(),
            at: "09:32".to_owned(),
            rule: "Private reference".to_owned(),
            excerpt: "A public reference matched the rule.".to_owned(),
            audit: Some(GuardrailOverride {
                actor: "Pat".to_owned(),
                at: "09:36".to_owned(),
                reason: "Reference is a public help article.".to_owned(),
            }),
            ..GuardrailEntry::default()
        },
    ];
    page_frame(
        "Guardrail log",
        "Review captured text and audit the reasons for releases.",
        [example(
            "Moderation events",
            guardrail_log(GuardrailLogProps::default().entries(entries).on_override(|_, _| {})),
        )],
    )
    .into_element()
}

/// Open a reason editor.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("decisions")?;
    click_named(s, "guardrail-log-override")?;
    s.frame("reason editor")?;
    Ok(())
}
