//! Approval inbox: five requests from three runs to filter, select and allow or deny in a batch, or expand to read
//! the reason and the input; then the empty inbox.

use gui::component::once;
use gui::prelude::*;
use gui::{Element, Icon, Scenario, ScenarioError, Signal, div};

use crate::gallery::{click_named, example, page_frame};
use crate::runs::{ApprovalInboxProps, PendingApproval, approval_inbox};

/// The demo's pending approvals.
#[must_use]
pub fn demo_approvals() -> Vec<PendingApproval> {
    vec![
        PendingApproval::new("migrate", "checkout", "Fix flaky checkout test", "run_command", "Run")
            .detail(Some("pnpm db:migrate --env preview".to_owned()))
            .reason(Some(
                "The checkout test reads a column the preview database does not have yet. The migration adds it."
                    .to_owned(),
            ))
            .input(Some(serde_json::json!({
                "command": "pnpm db:migrate --env preview",
                "cwd": "apps/web",
                "timeout": 120
            })))
            .requested(Some("2 m".to_owned())),
        PendingApproval::new("middleware", "next", "Upgrade to Next.js 16.4", "delete_file", "Delete")
            .detail(Some("src/middleware.ts".to_owned()))
            .reason(Some(
                "Next.js 16.4 moves middleware into proxy.ts; this file is now unused.".to_owned(),
            ))
            .input(Some(serde_json::json!({ "path": "src/middleware.ts" })))
            .requested(Some("5 m".to_owned()))
            .icon(Some(Icon::Trash2)),
        PendingApproval::new("push", "next", "Upgrade to Next.js 16.4", "git_push", "Push")
            .detail(Some("chore/next-16-4 to origin".to_owned()))
            .input(Some(
                serde_json::json!({ "branch": "chore/next-16-4", "remote": "origin" }),
            ))
            .requested(Some("5 m".to_owned()))
            .icon(Some(Icon::GitBranch)),
        PendingApproval::new("fetch", "vectors", "Research vector databases", "web_fetch", "Fetch")
            .detail(Some("benchmarks.pgvector.dev/10m".to_owned()))
            .reason(Some("A new domain the run has not visited.".to_owned()))
            .input(Some(
                serde_json::json!({ "url": "https://benchmarks.pgvector.dev/10m" }),
            ))
            .requested(Some("8 m".to_owned()))
            .icon(Some(Icon::Globe)),
        PendingApproval::new("install", "checkout", "Fix flaky checkout test", "run_command", "Run")
            .detail(Some("pnpm add -D @playwright/test@1.49".to_owned()))
            .input(Some(
                serde_json::json!({ "command": "pnpm add -D @playwright/test@1.49" }),
            ))
            .requested(Some("11 m".to_owned())),
    ]
}

/// The page.
pub fn render() -> Element {
    once::component(|| {
        let pending = Signal::new(demo_approvals());
        let drop = move |ids: Vec<String>| pending.update(|all| all.retain(|a| !ids.contains(&a.id)));
        let inbox = approval_inbox(move || ApprovalInboxProps::new(pending.get()))
            .on_approve(move |ids, _| drop(ids))
            .on_deny(move |ids, _| drop(ids));
        page_frame(
            "Approval inbox",
            "Every pending approval across runs: filter, select, allow or deny in a batch, or expand a row.",
            [
                example("Pending approvals", div().width(672.0).child(inbox)),
                example(
                    "Empty",
                    div().width(672.0).child(approval_inbox(ApprovalInboxProps::default())),
                ),
            ],
        )
    })
    .into_element()
}

/// Expand the first row, then allow it.
pub fn script(s: &mut Scenario) -> Result<(), ScenarioError> {
    s.frame("pending")?;
    click_named(s, "approval-inbox-expand")?;
    s.wait(std::time::Duration::from_millis(300));
    s.frame("expanded")?;
    click_named(s, "approval-inbox-allow")?;
    s.wait(std::time::Duration::from_millis(300));
    s.frame("allowed")?;
    Ok(())
}
