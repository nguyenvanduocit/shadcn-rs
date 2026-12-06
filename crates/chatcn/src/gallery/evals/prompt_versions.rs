//! Prompt versions gallery: production serves v12 and staging v14; promote v15 and the label moves with an undo.
//! Then a promotion that fails with its fix, read only on the first version, and no versions yet.

use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, div};

use crate::evals::{PromptVersionEntry, PromptVersionsProps, prompt_versions};
use crate::gallery::{click_named, example, page_frame};

/// 2026-06-15T12:00:00Z, the script clock's start.
const NOW: i64 = 1_781_524_800_000;
const HOUR: i64 = 3_600_000;

fn versions() -> Vec<PromptVersionEntry> {
    let base =
        "You are the support agent for {{shop}}. Greet {{name}} by first name.\nRefunds take five business days.";
    vec![
        PromptVersionEntry::new(
            "v15",
            "v15",
            "Mai",
            NOW - 2 * HOUR,
            "You are the support agent for {{shop}}. Greet the customer warmly.\nRefunds take up to ten business days after {{warehouse}} receives the parcel.",
        )
        .message(Some("Refund timing from the new warehouse".into()))
        .model(Some("Model large".into())),
        PromptVersionEntry::new("v14", "v14", "Tomás", NOW - 26 * HOUR, "You are the support agent for {{shop}}. Greet {{name}} warmly.\nRefunds take five business days.")
            .message(Some("Warmer greeting".into())),
        PromptVersionEntry::new("v13", "v13", "Mai", NOW - 3 * 24 * HOUR, base).message(Some("Shorter refund line".into())),
        PromptVersionEntry::new("v12", "v12", "Ana", NOW - 9 * 24 * HOUR, format!("{base} Never promise a date.")),
    ]
}

fn deployed() -> Vec<(String, String)> {
    vec![("production".into(), "v12".into()), ("staging".into(), "v14".into())]
}

/// The views.
pub fn render() -> Element {
    page_frame(
        "Prompt versions",
        "Saved versions of a prompt, their changes, and promotion with undo.",
        [
            example(
                "Production serves v12 and staging v14: promote v15 and the label moves",
                prompt_versions(
                    PromptVersionsProps::new(versions())
                        .default_deployments(deployed())
                        .now(Some(NOW))
                        .on_promote(|_, _| Ok(())),
                ),
            ),
            example(
                "A promotion that fails with its fix, read only on the first version, and no versions yet",
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(24.0)
                    .child(prompt_versions(
                        PromptVersionsProps::new(versions())
                            .default_deployments(deployed())
                            .now(Some(NOW))
                            .on_promote(|_, env| {
                                if env == "production" {
                                    Err(
                                        "Production is frozen until 18:00. Ask a release owner to lift the freeze."
                                            .into(),
                                    )
                                } else {
                                    Ok(())
                                }
                            }),
                    ))
                    .child(prompt_versions(
                        PromptVersionsProps::new(versions())
                            .default_deployments(deployed())
                            .default_selected_id(Some("v12".into()))
                            .now(Some(NOW)),
                    ))
                    .child(prompt_versions(PromptVersionsProps::new(Vec::new()))),
            ),
        ],
    )
    .into_element()
}

/// Promote the newest version.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.settle()?;
    s.frame("ready")?;
    click_named(s, "prompt-versions-promote")?;
    s.frame("promoted")?;
    Ok(())
}
