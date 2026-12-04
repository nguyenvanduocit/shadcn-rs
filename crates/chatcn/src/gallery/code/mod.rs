//! Code pages. One `pub mod` and one `PAGES` line per element.

use std::rc::Rc;
use std::time::Duration;

use super::Page;

pub mod samples;

pub mod agent_commits;
pub mod changed_files;
pub mod ci_checks;
pub mod commit_card;
pub mod diff_viewer;
pub mod environment_variables;
pub mod file_tree;
pub mod findings_report;
pub mod package_info;
pub mod preview_toolbar;
pub mod request_inspector;
pub mod review_comment;
pub mod sandbox;
pub mod schema_display;
pub mod stack_trace;
pub mod terminal;
pub mod test_results;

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
