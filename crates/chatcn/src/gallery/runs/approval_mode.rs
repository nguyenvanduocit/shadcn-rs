//! Approval mode: the settings a browser agent asks by (Manual, Auto, Skip), the saved grants with Revoke, and
//! what stays blocked in every mode; then the hard block a run reaches, and the empty grants list.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Scenario, ScenarioError, Signal, div, text};

use crate::gallery::{click_named, example, page_frame};
use crate::runs::{
    ApprovalGrant, ApprovalGrantsProps, ApprovalModeProps, GrantKind, GrantScope, HardBlockNoticeProps,
    approval_grants, approval_hard_blocks, approval_mode, hard_block_notice,
};
use crate::theme::use_chatcn;

/// The demo's grants.
#[must_use]
pub fn demo_grants() -> Vec<ApprovalGrant> {
    vec![
        ApprovalGrant::new("gh", GrantKind::Site, "github.com")
            .scope(GrantScope::Always)
            .detail(Some("Granted last week in Triage flaky tests".to_owned())),
        ApprovalGrant::new("preview", GrantKind::Site, "preview-482.palletapp.dev")
            .scope(GrantScope::Session)
            .detail(Some("Until this session ends".to_owned())),
        ApprovalGrant::new("linear", GrantKind::Site, "linear.app")
            .scope(GrantScope::Once)
            .detail(Some("Used 4 m ago".to_owned())),
        ApprovalGrant::new("fill", GrantKind::Tool, "fill_form")
            .label(Some("Fill forms".to_owned()))
            .scope(GrantScope::Always)
            .detail(Some("Every site except payment pages".to_owned())),
        ApprovalGrant::new("download", GrantKind::Tool, "download_file")
            .label(Some("Download files".to_owned()))
            .scope(GrantScope::Session),
    ]
}

fn heading(title: &'static str, lead: &'static str) -> gui::Div {
    let c = use_chatcn();
    div()
        .display(Display::Flex)
        .flex_direction(FlexDirection::Column)
        .gap(4.0)
        .padding_x(4.0)
        .child(text(title).text_size(16.0).font_weight(500))
        .child(text(lead).text_size(13.0).text_color(move || c.get().fg_muted))
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let mode = Signal::new("auto".to_owned());
        let grants = Signal::new(demo_grants());
        let settings = div()
            .width(576.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(24.0)
            .child(
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(12.0)
                    .child(heading(
                        "Approvals",
                        "How often the browser agent stops to ask before it acts.",
                    ))
                    .child(approval_mode(ApprovalModeProps::default()).model(mode)),
            )
            .child(
                div()
                    .display(Display::Flex)
                    .flex_direction(FlexDirection::Column)
                    .gap(8.0)
                    .child(heading(
                        "Allowed without asking",
                        "Sites and tools you have allowed. Revoke one and the agent asks again next time.",
                    ))
                    .child(
                        approval_grants(move || ApprovalGrantsProps::new(grants.get()))
                            .on_revoke(move |g: ApprovalGrant| grants.update(|all| all.retain(|x| x.id != g.id)))
                            .on_revoke_all(move || grants.set(Vec::new())),
                    ),
            )
            .child(approval_hard_blocks(Vec::new()));
        let block = div()
            .width(576.0)
            .display(Display::Flex)
            .flex_direction(FlexDirection::Column)
            .gap(24.0)
            .child(hard_block_notice(
                HardBlockNoticeProps::new("Place order")
                    .target(Some("shop.harborgoods.co/checkout".to_owned()))
                    .on_take_over(|| {}),
            ))
            .child(approval_grants(ApprovalGrantsProps::default()));
        page_frame(
            "Approval mode",
            "Manual, Auto or Skip, saved grants per site and per tool, and the actions blocked in every mode.",
            [
                example("Approval settings", settings),
                example("Hard block in a run", block),
            ],
        )
    })
    .into_element()
}

/// Revoke a grant: it folds away.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("auto")?;
    click_named(s, "approval-grant-revoke")?;
    s.wait(std::time::Duration::from_millis(300));
    s.frame("revoked")?;
    Ok(())
}
