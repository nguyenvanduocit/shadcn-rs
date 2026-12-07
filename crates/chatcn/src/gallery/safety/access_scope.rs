//! A travel assistant's live access with revoke on each grant. And the states.

use gui::component::once::component;
use gui::prelude::*;
use gui::{Element, Icon, IntoElement, Scenario, ScenarioError, div};

use super::{grid, labelled};
use crate::gallery::{click_named, example, page_frame};
use crate::safety::{AccessScopeProps, AccessScopeSize, Grant, Reach, access_scope};

fn grants() -> Vec<Grant> {
    vec![
        Grant::new("mail", "Mail", Reach::Write)
            .scope(Some("Read and draft, not send".to_owned()))
            .icon(Some(Icon::Mail)),
        Grant::new("cal", "Calendar", Reach::Read)
            .scope(Some("Work and Family calendars".to_owned()))
            .icon(Some(Icon::Calendar)),
        Grant::new("drive", "Drive", Reach::Read)
            .scope(Some("2 folders: Receipts 2026, Travel".to_owned()))
            .icon(Some(Icon::Folder)),
        Grant::new("card", "Card ending 4417", Reach::Act)
            .scope(Some("Pay up to 300 EUR per purchase".to_owned()))
            .expires(Some("until 18:00".to_owned()))
            .icon(Some(Icon::CreditCard)),
        Grant::new("term", "Terminal on studio-mac", Reach::Write)
            .scope(Some("Run commands in ~/trips, until you close this chat".to_owned()))
            .icon(Some(Icon::SquareTerminal)),
    ]
}

/// The demo and the states.
pub fn render() -> Element {
    component(|| {
        page_frame(
            "Access scope",
            "What the agent can reach right now in one line, expandable to a list with revoke.",
            [
                example(
                    "A travel assistant",
                    div().max_width(Length::Px(580.0)).child(
                        access_scope(AccessScopeProps::new(grants()).on_revoke(|_, reply| reply.done()))
                            .default_open(true),
                    ),
                ),
                example(
                    "States",
                    grid()
                        .child(labelled("Collapsed", access_scope(AccessScopeProps::new(grants()))))
                        .child(labelled(
                            "Read only, small",
                            access_scope(
                                AccessScopeProps::new(vec![
                                    Grant::new("cal", "Calendar", Reach::Read),
                                    Grant::new("web", "Web search", Reach::Read),
                                ])
                                .size(AccessScopeSize::Sm),
                            ),
                        ))
                        .child(labelled(
                            "Revoke fails",
                            access_scope(
                                AccessScopeProps::new(vec![
                                    Grant::new("drive", "Drive", Reach::Write)
                                        .scope(Some("Everything in Shared with me".to_owned()))
                                        .icon(Some(Icon::Folder)),
                                ])
                                .on_revoke(|_, reply| reply.failed("Drive did not answer. Try again.")),
                            )
                            .default_open(true),
                        ))
                        .child(labelled("No access", access_scope(AccessScopeProps::new(Vec::new())))),
                ),
            ],
        )
    })
    .into_element()
}

/// Revoke Mail.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("ready")?;
    click_named(s, "access-scope-revoke")?;
    s.frame("revoked")?;
    Ok(())
}
