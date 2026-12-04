//! Code pages. One `pub mod` and one `PAGES` line per element.

use std::rc::Rc;
use std::time::Duration;

use super::Page;

pub mod samples;

pub mod agent_commits;
pub mod agents_window;
pub mod best_of_n;
pub mod changed_files;
pub mod ci_checks;
pub mod cli_agent_replica;
pub mod commit_card;
pub mod deploy_status;
pub mod diff_viewer;
pub mod environment_picker;
pub mod environment_variables;
pub mod error_fix_card;
pub mod file_tree;
pub mod findings_report;
pub mod git_graph;
pub mod inline_hunk_review;
pub mod merge_conflict;
pub mod next_edit_ghost;
pub mod package_info;
pub mod pr_review;
pub mod preview_toolbar;
pub mod pull_request_card;
pub mod repo_map;
pub mod request_inspector;
pub mod review_comment;
pub mod sandbox;
pub mod sandbox_meters;
pub mod schema_display;
pub mod session_cost_footer;
pub mod stack_trace;
pub mod task_composer;
pub mod terminal;
pub mod test_results;
pub mod worktree_switcher;

/// The built pages.
pub const PAGES: &[Page] = &[
    Page::new("diff-viewer", diff_viewer::render, diff_viewer::script),
    Page::new("changed-files", changed_files::render, changed_files::script),
    Page::new("commit-card", commit_card::render, commit_card::script),
    Page::new("file-tree", file_tree::render, file_tree::script),
    Page::new("terminal", terminal::render, terminal::script),
    Page::new("test-results", test_results::render, test_results::script),
    Page::new("sandbox", sandbox::render, sandbox::script),
    Page::new("preview-toolbar", preview_toolbar::render, preview_toolbar::script),
    Page::new("stack-trace", stack_trace::render, stack_trace::script),
    Page::new(
        "environment-variables",
        environment_variables::render,
        environment_variables::script,
    ),
    Page::new("package-info", package_info::render, package_info::script),
    Page::new("schema-display", schema_display::render, schema_display::script),
    Page::new("findings-report", findings_report::render, findings_report::script),
    Page::new("ci-checks", ci_checks::render, ci_checks::script),
    Page::new("agent-commits", agent_commits::render, agent_commits::script),
    Page::new(
        "request-inspector",
        request_inspector::render,
        request_inspector::script,
    ),
    Page::new("review-comment", review_comment::render, review_comment::script),
    Page::new(
        "session-cost-footer",
        session_cost_footer::render,
        session_cost_footer::script,
    ),
    Page::new("sandbox-meters", sandbox_meters::render, sandbox_meters::script),
    Page::new("deploy-status", deploy_status::render, deploy_status::script),
    Page::new(
        "pull-request-card",
        pull_request_card::render,
        pull_request_card::script,
    ),
    Page::new(
        "environment-picker",
        environment_picker::render,
        environment_picker::script,
    ),
    Page::new("git-graph", git_graph::render, git_graph::script),
    Page::new("repo-map", repo_map::render, repo_map::script),
    Page::new(
        "inline-hunk-review",
        inline_hunk_review::render,
        inline_hunk_review::script,
    ),
    Page::new("merge-conflict", merge_conflict::render, merge_conflict::script),
    Page::new("pr-review", pr_review::render, pr_review::script),
    Page::new("best-of-n", best_of_n::render, best_of_n::script),
    Page::new(
        "worktree-switcher",
        worktree_switcher::render,
        worktree_switcher::script,
    ),
    Page::new("task-composer", task_composer::render, task_composer::script),
    Page::new(
        "cli-agent-replica",
        cli_agent_replica::render,
        cli_agent_replica::script,
    ),
    Page::new("error-fix-card", error_fix_card::render, error_fix_card::script),
    Page::new("next-edit-ghost", next_edit_ghost::render, next_edit_ghost::script),
    Page::new("agents-window", agents_window::render, agents_window::script),
];

/// Run `f` every `period` on `gui::clock` while it returns true: a demo's scripted progress.
pub(crate) fn tick(period: Duration, f: impl Fn() -> bool + 'static) {
    arm(period, Rc::new(f));
}

fn arm(period: Duration, f: Rc<dyn Fn() -> bool>) {
    let _ = gui::clock::after(period, move || {
        if f() {
            arm(period, f.clone());
        }
    });
}
